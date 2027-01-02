//! Design-system linter, multi-URL reference merger, W3C DTCG/CSS/Tailwind v4
//! token exporters, UX pattern lookup, and responsive breakpoint table.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::colors::{contrast, parse_color};

use super::{
    ColorTokens, ConfidenceTier, DesignSpec, MotionDna, SpacingScaleType, SpacingSpec,
    TypographySpec, synth,
};

/// Severity of a `DESIGN.md` lint finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DesignLintSeverity {
    Error,
    Warning,
    Info,
}

/// Single finding emitted by [`lint_design_md`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignLintFinding {
    pub severity: DesignLintSeverity,
    pub rule: String,
    pub message: String,
}

/// Complete report from [`lint_design_md`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignLintReport {
    pub score: u8,
    pub findings: Vec<DesignLintFinding>,
    pub summary: String,
}

/// Lints a `DESIGN.md` document for missing tokens, contrast failures, and spacing drift.
#[must_use]
pub fn lint_design_md(markdown: &str) -> DesignLintReport {
    let lower = markdown.to_ascii_lowercase();
    let mut findings = Vec::new();
    let mut penalties = 0i32;

    // 1. Check required sections.
    for (needle, rule, label) in [
        ("color", "missing-colors", "Color token section"),
        ("typograph", "missing-typography", "Typography section"),
        ("spacing", "missing-spacing", "Spacing scale section"),
        ("radius", "missing-radius", "Border-radius token section"),
    ] {
        if !lower.contains(needle) {
            let sev = if rule == "missing-radius" {
                penalties += 5;
                DesignLintSeverity::Warning
            } else {
                penalties += 20;
                DesignLintSeverity::Error
            };
            findings.push(DesignLintFinding {
                severity: sev,
                rule: rule.to_string(),
                message: format!("{label} is missing from DESIGN.md."),
            });
        }
    }

    // 2. Check optional best-practice sections.
    if !lower.contains("motion") && !lower.contains("transition") && !lower.contains("animation") {
        penalties += 5;
        findings.push(DesignLintFinding {
            severity: DesignLintSeverity::Info,
            rule: "missing-motion".to_string(),
            message: "No motion/transition DNA documented.".to_string(),
        });
    }
    if !lower.contains("breakpoint") && !lower.contains("responsive") && !lower.contains("mobile") {
        penalties += 5;
        findings.push(DesignLintFinding {
            severity: DesignLintSeverity::Info,
            rule: "missing-breakpoints".to_string(),
            message: "No responsive breakpoints documented (recommend 390px mobile-first)."
                .to_string(),
        });
    }

    // 3. Extract simple key: #hex pairs for contrast verification.
    let mut semantic: BTreeMap<String, String> = BTreeMap::new();
    for line in markdown.lines() {
        let trimmed = line.trim().trim_start_matches(['-', '*']).trim();
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim().trim_matches(['"', '\'', '`']).to_ascii_lowercase();
            let val = v.trim().trim_matches(['"', '\'', '`', ',']);
            if parse_color(val).is_ok() {
                semantic.insert(key, val.to_string());
            }
        }
    }

    let bg = semantic
        .get("background")
        .or_else(|| semantic.get("bg"))
        .or_else(|| semantic.get("surface"));
    if let Some(bg_hex) = bg {
        for role in ["text", "foreground", "primary", "accent"] {
            if let Some(fg_hex) = semantic.get(role)
                && let Ok(report) = contrast(fg_hex, bg_hex)
            {
                let min_ratio = if role == "text" || role == "foreground" {
                    4.5
                } else {
                    3.0
                };
                if report.ratio < min_ratio {
                    penalties += 15;
                    findings.push(DesignLintFinding {
                        severity: DesignLintSeverity::Error,
                        rule: "contrast-fail".to_string(),
                        message: format!(
                            "Role '{role}' ({}) on background ({}) has WCAG contrast {:.2}:1 (minimum {min_ratio:.1}:1).",
                            report.foreground, report.background, report.ratio
                        ),
                    });
                }
            }
        }
    }

    // 4. Detect spacing drift (px values not on a 4px grid).
    let mut drifted_px = BTreeSet::new();
    for line in markdown.lines() {
        if !line.to_ascii_lowercase().contains("spac")
            && !line.to_ascii_lowercase().contains("gap")
            && !line.to_ascii_lowercase().contains("pad")
        {
            continue;
        }
        for tok in line.split(|c: char| !c.is_ascii_alphanumeric()) {
            if let Some(num) = tok.strip_suffix("px")
                && let Ok(val) = num.parse::<u32>()
                && val > 2
                && !val.is_multiple_of(4)
            {
                drifted_px.insert(val);
            }
        }
    }
    if !drifted_px.is_empty() {
        penalties += 10;
        let list: Vec<String> = drifted_px.into_iter().map(|v| format!("{v}px")).collect();
        findings.push(DesignLintFinding {
            severity: DesignLintSeverity::Warning,
            rule: "spacing-drift".to_string(),
            message: format!(
                "Off-grid spacing values detected (not multiples of 4px): {}.",
                list.join(", ")
            ),
        });
    }

    let score = (100 - penalties).clamp(0, 100) as u8;
    let errors = findings
        .iter()
        .filter(|f| f.severity == DesignLintSeverity::Error)
        .count();
    let warnings = findings
        .iter()
        .filter(|f| f.severity == DesignLintSeverity::Warning)
        .count();
    let summary = format!("DESIGN.md score {score}/100 ({errors} error(s), {warnings} warning(s))");

    DesignLintReport {
        score,
        findings,
        summary,
    }
}

/// Merges multiple [`DesignSpec`] references into one unified specification.
#[must_use]
pub fn merge_design_specs(specs: &[DesignSpec]) -> Option<DesignSpec> {
    let first = specs.first()?;
    let mut semantic = BTreeMap::new();
    let mut custom_properties = BTreeMap::new();
    let mut palette_set = BTreeSet::new();
    let mut styles = Vec::new();
    let mut seen_styles = BTreeSet::new();
    let mut px_set = BTreeSet::new();
    let mut radius_set = BTreeSet::new();
    let mut transitions = BTreeSet::new();
    let mut animations = BTreeSet::new();
    let mut easings = BTreeSet::new();
    let mut scroll_timelines = BTreeSet::new();
    let mut view_transitions = BTreeSet::new();
    let mut prefers_reduced_motion = false;
    let mut libraries = BTreeSet::new();
    let mut shadows = BTreeSet::new();
    let mut urls = Vec::new();
    let mut score_sum = 0.0f32;
    let mut cdp_used = false;

    for spec in specs {
        urls.push(spec.url.as_str());
        score_sum += spec.confidence_score;
        cdp_used |= spec.cdp_used;
        for (k, v) in &spec.colors.semantic {
            semantic.entry(k.clone()).or_insert_with(|| v.clone());
        }
        for (k, v) in &spec.colors.custom_properties {
            custom_properties
                .entry(k.clone())
                .or_insert_with(|| v.clone());
        }
        for hex in &spec.colors.palette {
            palette_set.insert(hex.clone());
        }
        for st in &spec.typography.styles {
            let key = (
                st.context.clone(),
                st.family.clone(),
                st.size.clone(),
                st.weight,
            );
            if seen_styles.insert(key) {
                styles.push(st.clone());
            }
        }
        for &px in &spec.spacing.common_px {
            px_set.insert(px);
        }
        for r in &spec.border_radius {
            radius_set.insert(r.clone());
        }
        for t in &spec.motion_dna.transitions {
            transitions.insert(t.clone());
        }
        for a in &spec.motion_dna.animations {
            animations.insert(a.clone());
        }
        for e in &spec.motion_dna.easings {
            easings.insert(e.clone());
        }
        for st in &spec.motion_dna.scroll_timelines {
            scroll_timelines.insert(st.clone());
        }
        for vt in &spec.motion_dna.view_transitions {
            view_transitions.insert(vt.clone());
        }
        prefers_reduced_motion |= spec.motion_dna.prefers_reduced_motion;
        for lib in &spec.motion_dna.libraries {
            libraries.insert(lib.clone());
        }
        for s in &spec.motion_dna.shadows {
            shadows.insert(s.clone());
        }
    }

    let common_px: Vec<u32> = px_set.into_iter().collect();
    let scale_type = if common_px.len() >= 2 && common_px.iter().all(|v| v.is_multiple_of(4)) {
        SpacingScaleType::Linear
    } else if common_px.len() >= 3 {
        SpacingScaleType::Modular
    } else {
        first.spacing.scale_type
    };
    let avg_score = (score_sum / specs.len() as f32).clamp(0.0, 1.0);
    let confidence = if avg_score >= 0.75 {
        ConfidenceTier::High
    } else if avg_score >= 0.45 {
        ConfidenceTier::Medium
    } else {
        ConfidenceTier::Low
    };

    let mut merged = DesignSpec {
        url: urls.join(" + "),
        confidence,
        confidence_score: avg_score,
        cdp_used,
        colors: ColorTokens {
            semantic,
            custom_properties,
            palette: palette_set.into_iter().collect(),
        },
        typography: TypographySpec { styles },
        spacing: SpacingSpec {
            common_px,
            scale_type,
        },
        border_radius: radius_set.into_iter().collect(),
        motion_dna: MotionDna {
            transitions: transitions.into_iter().collect(),
            animations: animations.into_iter().collect(),
            easings: easings.into_iter().collect(),
            scroll_timelines: scroll_timelines.into_iter().collect(),
            view_transitions: view_transitions.into_iter().collect(),
            prefers_reduced_motion,
            libraries: libraries.into_iter().collect(),
            shadows: shadows.into_iter().collect(),
        },
        design_md: String::new(),
    };
    merged.design_md = synth::synthesize_design_md(&merged);
    Some(merged)
}

/// Exports a [`DesignSpec`] in W3C DTCG JSON token format (`$value` / `$type`).
#[must_use]
pub fn export_dtcg_json(spec: &DesignSpec) -> Value {
    let mut color_map = Map::new();
    for (role, hex) in &spec.colors.semantic {
        color_map.insert(role.clone(), json!({ "$value": hex, "$type": "color" }));
    }
    for (idx, hex) in spec.colors.palette.iter().enumerate() {
        let key = format!("palette-{idx}");
        color_map
            .entry(key)
            .or_insert_with(|| json!({ "$value": hex, "$type": "color" }));
    }

    let mut spacing_map = Map::new();
    for px in &spec.spacing.common_px {
        spacing_map.insert(
            format!("space-{px}"),
            json!({ "$value": format!("{px}px"), "$type": "dimension" }),
        );
    }

    let mut radius_map = Map::new();
    for (idx, r) in spec.border_radius.iter().enumerate() {
        radius_map.insert(
            format!("radius-{idx}"),
            json!({ "$value": r, "$type": "dimension" }),
        );
    }

    let mut type_map = Map::new();
    for style in &spec.typography.styles {
        type_map.insert(
            style.context.clone(),
            json!({
                "$type": "typography",
                "$value": {
                    "fontFamily": style.family,
                    "fontSize": style.size,
                    "fontWeight": style.weight,
                    "lineHeight": style.line_height.clone().unwrap_or_else(|| "1.5".to_string()),
                }
            }),
        );
    }

    json!({
        "$extensions": {
            "beast-search": {
                "source": spec.url,
                "confidence": spec.confidence,
            }
        },
        "color": color_map,
        "spacing": spacing_map,
        "borderRadius": radius_map,
        "typography": type_map,
    })
}

/// Exports a [`DesignSpec`] as standard CSS custom properties (`:root { ... }`).
#[must_use]
pub fn export_css_vars(spec: &DesignSpec) -> String {
    let mut lines = vec![":root {".to_string()];
    for (role, val) in &spec.colors.semantic {
        lines.push(format!("  --color-{}: {val};", slug(role)));
    }
    for &px in &spec.spacing.common_px {
        lines.push(format!("  --space-{px}: {px}px;"));
    }
    for (idx, r) in spec.border_radius.iter().enumerate() {
        lines.push(format!("  --radius-{idx}: {r};"));
    }
    for style in &spec.typography.styles {
        let ctx = slug(&style.context);
        lines.push(format!(
            "  --font-{ctx}: \"{}\", system-ui, sans-serif;",
            style.family
        ));
        lines.push(format!("  --text-{ctx}: {};", style.size));
    }
    lines.push("}".to_string());
    lines.join("\n")
}

/// Exports a [`DesignSpec`] as a Tailwind CSS v4 `@theme { ... }` block.
#[must_use]
pub fn export_tailwind_v4_theme(spec: &DesignSpec) -> String {
    let mut lines = vec!["@theme {".to_string()];
    for (role, val) in &spec.colors.semantic {
        lines.push(format!("  --color-{}: {val};", slug(role)));
    }
    for &px in &spec.spacing.common_px {
        lines.push(format!("  --spacing-{px}: {px}px;"));
    }
    for (idx, r) in spec.border_radius.iter().enumerate() {
        lines.push(format!("  --radius-{idx}: {r};"));
    }
    for style in &spec.typography.styles {
        let ctx = slug(&style.context);
        lines.push(format!("  --font-{ctx}: \"{}\", sans-serif;", style.family));
    }
    lines.push("}".to_string());
    lines.join("\n")
}

fn slug(raw: &str) -> String {
    raw.trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

/// Curated UX flow / interaction pattern.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UxPattern {
    pub id: String,
    pub name: String,
    pub category: String,
    pub problem: String,
    pub best_practices: Vec<String>,
    pub anti_patterns: Vec<String>,
}

/// Looks up curated UX flows and interaction patterns by keyword.
#[must_use]
pub fn lookup_ux_patterns(query: &str) -> Vec<UxPattern> {
    let catalog = vec![
        UxPattern {
            id: "onboarding".into(),
            name: "Progressive Onboarding".into(),
            category: "activation".into(),
            problem: "New users abandon multi-step setup before seeing core value.".into(),
            best_practices: vec![
                "Show value in <= 3 steps before asking for optional profile details.".into(),
                "Persist draft state and allow skipping non-essential steps.".into(),
                "Provide one realistic sample workspace or template.".into(),
            ],
            anti_patterns: vec![
                "Blocking modals over an empty screen.".into(),
                "Upfront 10-field signup forms.".into(),
            ],
        },
        UxPattern {
            id: "empty-states".into(),
            name: "Actionable Empty States".into(),
            category: "feedback".into(),
            problem: "Blank lists or tables confuse users about whether data failed to load."
                .into(),
            best_practices: vec![
                "Explain why the view is empty in one plain sentence.".into(),
                "Include a single primary CTA (e.g. Create first project or Import CSV).".into(),
                "Distinguish zero-data from zero-search-results (offer Clear Filters).".into(),
            ],
            anti_patterns: vec!["Raw 'No data' text with no next action.".into()],
        },
        UxPattern {
            id: "search-filter".into(),
            name: "Faceted Search & Filtering".into(),
            category: "discovery".into(),
            problem: "Users struggle to narrow large catalogs without losing context.".into(),
            best_practices: vec![
                "Sync filters to URL query params for shareable links.".into(),
                "Display active filter chips with one-click removal and Clear All.".into(),
                "Show result counts next to facets and preserve scroll position.".into(),
            ],
            anti_patterns: vec!["Resetting all filters after viewing a detail page.".into()],
        },
        UxPattern {
            id: "checkout".into(),
            name: "Low-Friction Checkout".into(),
            category: "conversion".into(),
            problem: "Unexpected fees and rigid forms cause cart abandonment.".into(),
            best_practices: vec![
                "Support guest checkout and auto-fill postal/address fields.".into(),
                "Show total cost (shipping + tax) before requesting payment details.".into(),
                "Keep inline validation calm and specific to the failing field.".into(),
            ],
            anti_patterns: vec![
                "Forced account creation before payment.".into(),
                "Clearing card inputs on validation error.".into(),
            ],
        },
        UxPattern {
            id: "command-palette".into(),
            name: "Keyboard Command Palette".into(),
            category: "power-user".into(),
            problem: "Deep navigation slows repeat users down.".into(),
            best_practices: vec![
                "Bind Cmd/Ctrl+K with fuzzy matching across actions, pages, and recent items."
                    .into(),
                "Keep arrow navigation, Enter to execute, Escape to close predictable.".into(),
                "Display keyboard shortcut hints inline.".into(),
            ],
            anti_patterns: vec![
                "Hiding essential workflows exclusively behind keyboard shortcuts.".into(),
            ],
        },
        UxPattern {
            id: "error-recovery".into(),
            name: "Graceful Error Recovery".into(),
            category: "resilience".into(),
            problem: "Generic error banners leave users stuck with lost work.".into(),
            best_practices: vec![
                "State what happened, preserve user input, and offer a Retry or Fallback action."
                    .into(),
                "Show human-readable messages with an optional collapsible technical reference ID."
                    .into(),
            ],
            anti_patterns: vec!["Exposing raw stack traces or silently swallowing errors.".into()],
        },
        UxPattern {
            id: "danger-zone".into(),
            name: "Destructive Action Safeguard".into(),
            category: "safety".into(),
            problem: "Accidental clicks cause irreversible data loss.".into(),
            best_practices: vec![
                "Use Undo toasts for recoverable deletes instead of modal spam.".into(),
                "Require typed resource confirmation only for irreversible high-blast actions."
                    .into(),
            ],
            anti_patterns: vec!["Styling destructive buttons identically to primary CTAs.".into()],
        },
    ];

    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return catalog;
    }
    catalog
        .into_iter()
        .filter(|p| {
            let hay = format!(
                "{} {} {} {} {}",
                p.id,
                p.name,
                p.category,
                p.problem,
                p.best_practices.join(" ")
            )
            .to_ascii_lowercase();
            q.split_whitespace().all(|tok| hay.contains(tok))
        })
        .collect()
}

/// Mobile-first responsive breakpoint specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreakpointEntry {
    pub token: String,
    pub min_width_px: u32,
    pub max_container_px: Option<u32>,
    pub columns: u8,
    pub gutter_px: u8,
    pub target_device: String,
}

/// Returns the standard mobile-first responsive breakpoint table.
#[must_use]
pub fn responsive_breakpoints() -> Vec<BreakpointEntry> {
    vec![
        BreakpointEntry {
            token: "xs".into(),
            min_width_px: 390,
            max_container_px: None,
            columns: 4,
            gutter_px: 16,
            target_device: "Phone portrait (baseline)".into(),
        },
        BreakpointEntry {
            token: "sm".into(),
            min_width_px: 640,
            max_container_px: Some(640),
            columns: 6,
            gutter_px: 16,
            target_device: "Large phone / small tablet".into(),
        },
        BreakpointEntry {
            token: "md".into(),
            min_width_px: 768,
            max_container_px: Some(768),
            columns: 8,
            gutter_px: 20,
            target_device: "Tablet portrait".into(),
        },
        BreakpointEntry {
            token: "lg".into(),
            min_width_px: 1024,
            max_container_px: Some(1024),
            columns: 12,
            gutter_px: 24,
            target_device: "Laptop / tablet landscape".into(),
        },
        BreakpointEntry {
            token: "xl".into(),
            min_width_px: 1280,
            max_container_px: Some(1280),
            columns: 12,
            gutter_px: 24,
            target_device: "Desktop".into(),
        },
        BreakpointEntry {
            token: "2xl".into(),
            min_width_px: 1536,
            max_container_px: Some(1440),
            columns: 12,
            gutter_px: 32,
            target_device: "Wide desktop".into(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_spec(url: &str, primary: &str) -> DesignSpec {
        let mut semantic = BTreeMap::new();
        semantic.insert("primary".into(), primary.into());
        semantic.insert("background".into(), "#ffffff".into());
        semantic.insert("text".into(), "#111827".into());
        DesignSpec {
            url: url.into(),
            confidence: ConfidenceTier::High,
            confidence_score: 0.9,
            cdp_used: false,
            colors: ColorTokens {
                semantic,
                custom_properties: BTreeMap::new(),
                palette: vec![primary.into(), "#ffffff".into(), "#111827".into()],
            },
            typography: TypographySpec { styles: vec![] },
            spacing: SpacingSpec {
                common_px: vec![4, 8, 16, 24],
                scale_type: SpacingScaleType::Linear,
            },
            border_radius: vec!["8px".into()],
            motion_dna: MotionDna {
                transitions: vec!["150ms ease".into()],
                ..Default::default()
            },
            design_md: String::new(),
        }
    }

    #[test]
    fn lints_missing_tokens_contrast_and_spacing_drift() {
        let bad = "# Design\n- background: #ffffff\n- text: #eeeeee\n- spacing: 13px\n";
        let report = lint_design_md(bad);
        assert!(report.score < 60);
        assert!(report.findings.iter().any(|f| f.rule == "contrast-fail"));
        assert!(report.findings.iter().any(|f| f.rule == "spacing-drift"));
    }

    #[test]
    fn merges_specs_and_exports_dtcg_css_tailwind() {
        let a = sample_spec("https://a.dev", "#2563eb");
        let b = sample_spec("https://b.dev", "#dc2626");
        let merged = merge_design_specs(&[a, b]).unwrap();
        assert!(merged.url.contains("a.dev"));
        assert!(merged.url.contains("b.dev"));
        assert!(merged.colors.palette.contains(&"#dc2626".to_string()));

        let dtcg = export_dtcg_json(&merged);
        assert_eq!(dtcg["color"]["primary"]["$type"], "color");
        let css = export_css_vars(&merged);
        assert!(css.contains(":root {"));
        let tw = export_tailwind_v4_theme(&merged);
        assert!(tw.contains("@theme {"));
    }

    #[test]
    fn finds_ux_patterns_and_breakpoints() {
        let empty = lookup_ux_patterns("empty");
        assert_eq!(empty.len(), 1);
        assert_eq!(empty[0].id, "empty-states");
        let bps = responsive_breakpoints();
        assert_eq!(bps[0].min_width_px, 390);
    }
}

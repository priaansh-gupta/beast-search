//! Deterministic typography grading and heuristic font personality psychology.
//!
//! Reuses [`audit_typography_hygiene`], [`TypeScaleRatio`], and [`get_font`] from [`super`].

use serde::{Deserialize, Serialize};

use super::{
    FontCategory, TypeScaleRatio, TypographyHygieneReport, audit_typography_hygiene, get_font,
};

/// Input measurements describing a typography system for [`grade_typography`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypographyGradeInput {
    pub heading_family: String,
    pub body_family: String,
    #[serde(default)]
    pub mono_family: Option<String>,
    pub heading_px: f64,
    pub body_px: f64,
    /// Optional ascending font sizes (px) representing the active type scale.
    #[serde(default)]
    pub scale_sizes_px: Vec<f64>,
    #[serde(default)]
    pub weights_used: Vec<u16>,
    pub line_height: f64,
    pub measure_chars: usize,
    #[serde(default)]
    pub fallback_stack: Vec<String>,
    #[serde(default)]
    pub uses_tabular_nums: bool,
}

/// Single deterministic typography rule finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontGradeFinding {
    pub rule_id: String,
    /// `"pass"`, `"warn"`, or `"fail"`.
    pub severity: String,
    pub deduction: u8,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix_hint: Option<String>,
}

/// Complete typography scorecard returned by [`grade_typography`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypographyGradeReport {
    pub score: u8,
    pub grade: String,
    pub findings: Vec<FontGradeFinding>,
    pub hygiene: TypographyHygieneReport,
    pub detected_ratio: Option<f64>,
    pub closest_scale_ratio: Option<TypeScaleRatio>,
    pub summary: String,
}

/// Heuristic font psychology and pairing compatibility report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontPsychologyReport {
    /// Always `true`: heuristic typographic design guidance.
    pub is_heuristic: bool,
    pub disclaimer: String,
    pub heading_family: String,
    pub body_family: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mono_family: Option<String>,
    pub personalities: Vec<String>,
    /// `"strong"`, `"balanced"`, or `"tension"`.
    pub pairing_fit: String,
    pub fit_rationale: String,
    pub clash_notes: Vec<String>,
}

const KNOWN_RATIOS: &[TypeScaleRatio] = &[
    TypeScaleRatio::MinorSecond,
    TypeScaleRatio::MajorSecond,
    TypeScaleRatio::MinorThird,
    TypeScaleRatio::MajorThird,
    TypeScaleRatio::PerfectFourth,
    TypeScaleRatio::AugmentedFourth,
    TypeScaleRatio::PerfectFifth,
    TypeScaleRatio::GoldenRatio,
];

fn letter_grade(score: u8) -> &'static str {
    match score {
        90..=100 => "A",
        80..=89 => "B",
        70..=79 => "C",
        60..=69 => "D",
        _ => "F",
    }
}

fn closest_ratio(avg: f64) -> TypeScaleRatio {
    KNOWN_RATIOS
        .iter()
        .copied()
        .min_by(|a, b| (a.value() - avg).abs().total_cmp(&(b.value() - avg).abs()))
        .unwrap_or(TypeScaleRatio::MajorThird)
}

/// Grades a typography system deterministically on a `0..=100` (`A`-`F`) scale.
#[must_use]
pub fn grade_typography(input: &TypographyGradeInput) -> TypographyGradeReport {
    let mut distinct_families = vec![input.heading_family.to_ascii_lowercase()];
    let body_low = input.body_family.to_ascii_lowercase();
    if !distinct_families.contains(&body_low) {
        distinct_families.push(body_low);
    }
    if let Some(mono) = &input.mono_family {
        let m_low = mono.to_ascii_lowercase();
        if !m_low.is_empty() && !distinct_families.contains(&m_low) {
            distinct_families.push(m_low);
        }
    }

    let hygiene = audit_typography_hygiene(
        input.body_px,
        input.line_height,
        input.measure_chars,
        distinct_families.len(),
        input.uses_tabular_nums,
    );

    let mut findings = Vec::new();
    let mut deductions: u32 = 0;

    // 1. Scale ratio consistency
    let (detected_ratio, closest_scale_ratio) = if input.scale_sizes_px.len() >= 3 {
        let mut sorted = input.scale_sizes_px.clone();
        sorted.retain(|v| v.is_finite() && *v > 0.0);
        sorted.sort_by(f64::total_cmp);
        let ratios: Vec<f64> = sorted.windows(2).map(|w| w[1] / w[0]).collect();
        if !ratios.is_empty() {
            let avg = ratios.iter().sum::<f64>() / ratios.len() as f64;
            let closest = closest_ratio(avg);
            let max_dev = ratios
                .iter()
                .map(|r| (r - closest.value()).abs())
                .fold(0.0f64, f64::max);
            if max_dev > 0.25 {
                deductions += 12;
                findings.push(FontGradeFinding {
                    rule_id: "TYPE-SCALE-CONSISTENCY".to_string(),
                    severity: "warn".to_string(),
                    deduction: 12,
                    message: format!(
                        "Type scale step ratios deviate by {max_dev:.2} from closest standard ratio ({:.3}).",
                        closest.value()
                    ),
                    fix_hint: Some("Snap sizes to a modular scale generated via generate_type_scale().".to_string()),
                });
            }
            (Some((avg * 1000.0).round() / 1000.0), Some(closest))
        } else {
            (None, None)
        }
    } else {
        (None, None)
    };

    // 2. Heading-to-body jump
    let body_safe = if input.body_px > 0.0 {
        input.body_px
    } else {
        16.0
    };
    let jump = input.heading_px / body_safe;
    if jump < 1.25 {
        deductions += 16;
        findings.push(FontGradeFinding {
            rule_id: "TYPE-HEADING-JUMP".to_string(),
            severity: "fail".to_string(),
            deduction: 16,
            message: format!(
                "Heading-to-body ratio ({jump:.2}x) is too flat for clear visual hierarchy."
            ),
            fix_hint: Some("Target >= 1.5x between body copy and primary headings.".to_string()),
        });
    } else if jump < 1.5 {
        deductions += 6;
        findings.push(FontGradeFinding {
            rule_id: "TYPE-HEADING-JUMP".to_string(),
            severity: "warn".to_string(),
            deduction: 6,
            message: format!("Heading-to-body ratio ({jump:.2}x) is modest; consider >= 1.5x."),
            fix_hint: None,
        });
    }

    // 3. Minimum body size
    if input.body_px < 14.0 {
        deductions += 20;
        findings.push(FontGradeFinding {
            rule_id: "TYPE-BODY-SIZE".to_string(),
            severity: "fail".to_string(),
            deduction: 20,
            message: format!(
                "Body size ({:.1}px) is below readable minimum (14px; target 16px).",
                input.body_px
            ),
            fix_hint: Some(
                "Set body font-size to 16px (1rem) to prevent iOS auto-zoom and eye strain."
                    .to_string(),
            ),
        });
    } else if input.body_px < 16.0 {
        deductions += 5;
        findings.push(FontGradeFinding {
            rule_id: "TYPE-BODY-SIZE".to_string(),
            severity: "warn".to_string(),
            deduction: 5,
            message: format!(
                "Body size ({:.1}px) is legible but slightly below the 16px standard.",
                input.body_px
            ),
            fix_hint: None,
        });
    }

    // 4. Font weight count
    let mut unique_weights = input.weights_used.clone();
    unique_weights.sort_unstable();
    unique_weights.dedup();
    if unique_weights.len() > 6 {
        deductions += 12;
        findings.push(FontGradeFinding {
            rule_id: "TYPE-WEIGHT-BUDGET".to_string(),
            severity: "fail".to_string(),
            deduction: 12,
            message: format!(
                "Using {} font weights adds excessive payload.",
                unique_weights.len()
            ),
            fix_hint: Some(
                "Consolidate to 3-4 weights (e.g. 400, 500, 600, 700) or a variable font."
                    .to_string(),
            ),
        });
    } else if unique_weights.len() > 4 {
        deductions += 4;
        findings.push(FontGradeFinding {
            rule_id: "TYPE-WEIGHT-BUDGET".to_string(),
            severity: "warn".to_string(),
            deduction: 4,
            message: format!(
                "Using {} font weights; trimming to <= 4 improves load speed.",
                unique_weights.len()
            ),
            fix_hint: None,
        });
    }

    // 5. Font family count
    if distinct_families.len() > 3 {
        deductions += 12;
        findings.push(FontGradeFinding {
            rule_id: "TYPE-FAMILY-COUNT".to_string(),
            severity: "fail".to_string(),
            deduction: 12,
            message: format!(
                "Using {} distinct font families exceeds the 2-3 family budget.",
                distinct_families.len()
            ),
            fix_hint: Some(
                "Keep one heading, one body, and optional monospace family.".to_string(),
            ),
        });
    }

    // 6. Line height & measure (mirrors hygiene report with deductions)
    if !(1.4..=1.8).contains(&input.line_height) {
        deductions += 10;
        findings.push(FontGradeFinding {
            rule_id: "TYPE-LINE-HEIGHT".to_string(),
            severity: "warn".to_string(),
            deduction: 10,
            message: format!(
                "Body line-height ({:.2}) is outside optimal 1.4-1.8 range.",
                input.line_height
            ),
            fix_hint: Some("Use line-height: 1.5–1.65 for body paragraphs.".to_string()),
        });
    }
    if !(45..=75).contains(&input.measure_chars) {
        deductions += 8;
        findings.push(FontGradeFinding {
            rule_id: "TYPE-MEASURE".to_string(),
            severity: "warn".to_string(),
            deduction: 8,
            message: format!(
                "Line measure ({}ch) falls outside optimal 45-75ch.",
                input.measure_chars
            ),
            fix_hint: Some("Constrain body prose with max-width: 65ch.".to_string()),
        });
    }

    // 7. Fallback stack quality
    let has_generic = input.fallback_stack.iter().any(|f| {
        matches!(
            f.trim().to_ascii_lowercase().as_str(),
            "sans-serif"
                | "serif"
                | "monospace"
                | "system-ui"
                | "ui-sans-serif"
                | "ui-serif"
                | "ui-monospace"
        )
    });
    if !input.fallback_stack.is_empty() && !has_generic {
        deductions += 8;
        findings.push(FontGradeFinding {
            rule_id: "TYPE-FALLBACK-STACK".to_string(),
            severity: "warn".to_string(),
            deduction: 8,
            message:
                "Fallback font stack is missing a generic CSS family (e.g. system-ui, sans-serif)."
                    .to_string(),
            fix_hint: Some(
                "Append system-ui, sans-serif (or serif/monospace) at the end of font-family."
                    .to_string(),
            ),
        });
    }

    let score = 100u8.saturating_sub(deductions.min(100) as u8);
    let grade = letter_grade(score).to_string();
    let summary = format!(
        "Typography grade {grade} ({score}/100) — {} finding(s).",
        findings.len()
    );

    TypographyGradeReport {
        score,
        grade,
        findings,
        hygiene,
        detected_ratio,
        closest_scale_ratio,
        summary,
    }
}

fn classify_family_personality(family: &str) -> (&'static str, Vec<&'static str>) {
    let low = family.to_ascii_lowercase();
    if let Some(entry) = get_font(family) {
        return match entry.category {
            FontCategory::Serif => (
                "editorial-serif",
                vec!["editorial serif", "authority", "warmth"],
            ),
            FontCategory::Mono => (
                "mono-technical",
                vec!["mono technicality", "precision", "utility"],
            ),
            FontCategory::Display => (
                "display-expressive",
                vec!["expressive display", "brand voice"],
            ),
            FontCategory::Handwriting => ("script-personal", vec!["personal warmth", "informal"]),
            FontCategory::SansSerif => {
                if low.contains("jakarta")
                    || low.contains("outfit")
                    || low.contains("poppins")
                    || low.contains("grotesk")
                    || low.contains("dm sans")
                {
                    ("geometric-sans", vec!["geometric sans", "modern clarity"])
                } else {
                    (
                        "humanist-sans",
                        vec!["humanist sans", "legibility", "neutral warmth"],
                    )
                }
            }
        };
    }

    if low.contains("mono") || low.contains("code") || low.contains("courier") {
        ("mono-technical", vec!["mono technicality", "precision"])
    } else if low.contains("serif")
        || low.contains("playfair")
        || low.contains("georgia")
        || low.contains("garamond")
        || low.contains("fraunces")
    {
        (
            "editorial-serif",
            vec!["editorial serif", "authority", "warmth"],
        )
    } else if low.contains("jakarta")
        || low.contains("outfit")
        || low.contains("poppins")
        || low.contains("futura")
        || low.contains("geist")
    {
        ("geometric-sans", vec!["geometric sans", "modern precision"])
    } else {
        ("humanist-sans", vec!["humanist sans", "screen legibility"])
    }
}

/// Produces explicitly labeled **heuristic** font psychology and pairing guidance.
#[must_use]
pub fn font_psychology(
    heading_family: &str,
    body_family: &str,
    mono_family: Option<&str>,
) -> FontPsychologyReport {
    let (h_kind, h_tags) = classify_family_personality(heading_family);
    let (b_kind, b_tags) = classify_family_personality(body_family);

    let mut personalities: Vec<String> = h_tags
        .into_iter()
        .chain(b_tags)
        .map(ToString::to_string)
        .collect();
    if mono_family.is_some() {
        personalities.push("mono technicality".to_string());
    }
    personalities.sort();
    personalities.dedup();

    let mut clash_notes = Vec::new();
    let (pairing_fit, fit_rationale) = if h_kind == "editorial-serif"
        && (b_kind == "humanist-sans" || b_kind == "geometric-sans")
    {
        (
            "strong",
            "High-tension contrast between editorial serif headings and clean sans body copy creates hierarchy and warmth.".to_string(),
        )
    } else if h_kind == "geometric-sans" && b_kind == "humanist-sans" {
        (
            "strong",
            "Geometric display headlines paired with humanist/neutral sans body keep modern SaaS voice legible.".to_string(),
        )
    } else if heading_family.eq_ignore_ascii_case(body_family) {
        (
            "balanced",
            "Single-family system ensures maximum visual harmony; rely on size, weight, and tracking for hierarchy.".to_string(),
        )
    } else if h_kind == "display-expressive" && b_kind == "display-expressive" {
        clash_notes.push(
            "Two expressive display faces compete for attention and hurt long-form readability."
                .to_string(),
        );
        (
            "tension",
            "Pairing two display faces creates visual competition; swap body copy to a calm sans or serif.".to_string(),
        )
    } else if h_kind == "mono-technical" && b_kind == "mono-technical" {
        clash_notes.push("All-monospace body copy slows sustained prose reading.".to_string());
        (
            "tension",
            "Reserve monospace for code, metrics, and labels; pair with a sans-serif body for prose.".to_string(),
        )
    } else {
        (
            "balanced",
            format!(
                "Combines {h_kind} headings with {b_kind} body; verify optical size and x-height alignment."
            ),
        )
    };

    FontPsychologyReport {
        is_heuristic: true,
        disclaimer: "Heuristic design guidance only — typographic personality varies with weight, tracking, and visual context.".to_string(),
        heading_family: heading_family.to_string(),
        body_family: body_family.to_string(),
        mono_family: mono_family.map(ToString::to_string),
        personalities,
        pairing_fit: pairing_fit.to_string(),
        fit_rationale,
        clash_notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grades_good_and_poor_typography_systems() {
        let good = TypographyGradeInput {
            heading_family: "Plus Jakarta Sans".to_string(),
            body_family: "Inter".to_string(),
            mono_family: Some("JetBrains Mono".to_string()),
            heading_px: 36.0,
            body_px: 16.0,
            scale_sizes_px: vec![12.8, 16.0, 20.0, 25.0, 31.25],
            weights_used: vec![400, 500, 700],
            line_height: 1.55,
            measure_chars: 65,
            fallback_stack: vec!["system-ui".to_string(), "sans-serif".to_string()],
            uses_tabular_nums: true,
        };
        let good_r = grade_typography(&good);
        assert!(good_r.score >= 90, "got {}", good_r.score);
        assert_eq!(good_r.grade, "A");
        assert_eq!(good_r.closest_scale_ratio, Some(TypeScaleRatio::MajorThird));

        let poor = TypographyGradeInput {
            heading_family: "A".to_string(),
            body_family: "B".to_string(),
            mono_family: Some("C".to_string()),
            heading_px: 13.0,
            body_px: 11.0,
            scale_sizes_px: vec![11.0, 12.0, 36.0],
            weights_used: vec![100, 200, 300, 400, 500, 600, 700],
            line_height: 1.05,
            measure_chars: 115,
            fallback_stack: vec!["CustomFallback".to_string()],
            uses_tabular_nums: false,
        };
        let poor_r = grade_typography(&poor);
        assert!(poor_r.score < 60, "got {}", poor_r.score);
        assert_eq!(poor_r.grade, "F");
        assert!(
            poor_r
                .findings
                .iter()
                .any(|f| f.rule_id == "TYPE-BODY-SIZE")
        );
        assert!(
            poor_r
                .findings
                .iter()
                .any(|f| f.rule_id == "TYPE-FALLBACK-STACK")
        );
    }

    #[test]
    fn font_psychology_reports_heuristic_pairing_fit() {
        let strong = font_psychology("Playfair Display", "Inter", Some("JetBrains Mono"));
        assert!(strong.is_heuristic);
        assert_eq!(strong.pairing_fit, "strong");
        assert!(strong.personalities.iter().any(|p| p.contains("serif")));
        assert!(strong.personalities.iter().any(|p| p.contains("mono")));

        let tension = font_psychology("JetBrains Mono", "Space Mono", None);
        assert_eq!(tension.pairing_fit, "tension");
        assert!(!tension.clash_notes.is_empty());
    }
}

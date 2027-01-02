//! Unified design-system report card combining color grading, typography grading,
//! and dark-mode parity checks.

use serde::{Deserialize, Serialize};

use crate::colors::{PaletteGradeReport, PaletteSwatch, grade_palette, parse_color, rgb_to_oklch};
use crate::fonts::{TypographyGradeInput, TypographyGradeReport, grade_typography};

use super::DesignSpec;

/// Assessment of dark/light mode token parity inside a [`DesignSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DarkModeParityReport {
    pub has_dark_tokens: bool,
    pub has_prefers_color_scheme: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light_bg_hex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark_bg_hex: Option<String>,
    pub parity_hints: Vec<String>,
}

/// Unified design grading report card returned by [`grade_design`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesignGradeReport {
    pub url: String,
    pub overall_score: u8,
    pub grade: String,
    pub color_grade: PaletteGradeReport,
    pub typography_grade: TypographyGradeReport,
    pub dark_mode_parity: DarkModeParityReport,
    pub summary: String,
}

fn letter_grade(score: u8) -> &'static str {
    match score {
        90..=100 => "A",
        80..=89 => "B",
        70..=79 => "C",
        60..=69 => "D",
        _ => "F",
    }
}

fn parse_px_opt(raw: &str) -> Option<f64> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if let Some(num) = trimmed.strip_suffix("px") {
        num.trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0)
    } else if let Some(num) = trimmed.strip_suffix("rem") {
        num.trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0)
            .map(|v| v * 16.0)
    } else {
        None
    }
}

fn parse_line_height(raw: Option<&str>) -> f64 {
    let Some(s) = raw else {
        return 1.5;
    };
    let trimmed = s.trim().to_ascii_lowercase();
    if let Ok(v) = trimmed.parse::<f64>()
        && v.is_finite()
        && v > 0.5
        && v < 4.0
    {
        return v;
    }
    if let Some(pct) = trimmed.strip_suffix('%')
        && let Ok(v) = pct.trim().parse::<f64>()
        && v.is_finite()
        && v > 50.0
    {
        return v / 100.0;
    }
    1.5
}

fn evaluate_dark_mode_parity(spec: &DesignSpec) -> DarkModeParityReport {
    let has_dark_tokens = spec
        .colors
        .custom_properties
        .keys()
        .any(|k| k.to_ascii_lowercase().contains("dark"));
    let has_prefers_color_scheme = spec
        .design_md
        .to_ascii_lowercase()
        .contains("prefers-color-scheme");

    let mut light_bg_hex = None;
    let mut dark_bg_hex = None;
    for (k, v) in &spec.colors.semantic {
        let kl = k.to_ascii_lowercase();
        if (kl.contains("bg") || kl.contains("background") || kl.contains("surface"))
            && let Ok(rgb) = parse_color(v)
        {
            let lch = rgb_to_oklch(rgb);
            if lch.l >= 0.7 && light_bg_hex.is_none() {
                light_bg_hex = Some(v.clone());
            } else if lch.l <= 0.3 && dark_bg_hex.is_none() {
                dark_bg_hex = Some(v.clone());
            }
        }
    }

    let mut parity_hints = Vec::new();
    if !has_dark_tokens && (light_bg_hex.is_none() || dark_bg_hex.is_none()) {
        parity_hints.push(
            "Define matching light and dark surface/text semantic tokens (e.g. --bg, --surface, --fg) for seamless theme switching."
                .to_string(),
        );
    }
    if light_bg_hex.is_some() && dark_bg_hex.is_some() && !has_dark_tokens {
        parity_hints.push(
            "Verify dark-mode contrast parity: avoid pure #000000/#ffffff pairs and re-check accent contrast on both surfaces."
                .to_string(),
        );
    }

    DarkModeParityReport {
        has_dark_tokens,
        has_prefers_color_scheme,
        light_bg_hex,
        dark_bg_hex,
        parity_hints,
    }
}

/// Grades an entire [`DesignSpec`] by combining color grading, typography grading, and dark-mode parity.
#[must_use]
pub fn grade_design(spec: &DesignSpec) -> DesignGradeReport {
    let mut swatches = Vec::new();
    for (role, hex) in &spec.colors.semantic {
        swatches.push(PaletteSwatch::new(role.clone(), hex.clone()).with_role(role.clone()));
    }
    for (idx, hex) in spec.colors.palette.iter().take(12).enumerate() {
        if !swatches.iter().any(|s| s.hex.eq_ignore_ascii_case(hex)) {
            swatches.push(PaletteSwatch::new(format!("palette-{idx}"), hex.clone()));
        }
    }
    let color_grade = grade_palette(&swatches);

    let body = spec.typography.styles.iter().find(|s| s.context == "body");
    let heading = spec
        .typography
        .styles
        .iter()
        .find(|s| s.context == "heading");
    let code = spec.typography.styles.iter().find(|s| s.context == "code");

    let body_px = body.and_then(|b| parse_px_opt(&b.size)).unwrap_or(16.0);
    let heading_px = heading
        .and_then(|h| parse_px_opt(&h.size))
        .unwrap_or(body_px * 1.75);
    let mut weights_used: Vec<u16> = spec.typography.styles.iter().map(|s| s.weight).collect();
    if weights_used.is_empty() {
        weights_used.extend([400, 700]);
    }
    let scale_sizes_px: Vec<f64> = spec
        .typography
        .styles
        .iter()
        .filter_map(|s| parse_px_opt(&s.size))
        .collect();

    let type_input = TypographyGradeInput {
        heading_family: heading
            .map(|h| h.family.clone())
            .or_else(|| body.map(|b| b.family.clone()))
            .unwrap_or_else(|| "sans-serif".to_string()),
        body_family: body
            .map(|b| b.family.clone())
            .unwrap_or_else(|| "sans-serif".to_string()),
        mono_family: code.map(|c| c.family.clone()),
        heading_px,
        body_px,
        scale_sizes_px,
        weights_used,
        line_height: parse_line_height(body.and_then(|b| b.line_height.as_deref())),
        measure_chars: 65,
        fallback_stack: vec!["system-ui".to_string(), "sans-serif".to_string()],
        uses_tabular_nums: false,
    };
    let typography_grade = grade_typography(&type_input);
    let dark_mode_parity = evaluate_dark_mode_parity(spec);

    let parity_penalty = if dark_mode_parity.has_dark_tokens {
        0
    } else {
        5
    };
    let weighted =
        (u32::from(color_grade.score) * 55 + u32::from(typography_grade.score) * 45) / 100;
    let overall_score = (weighted.saturating_sub(parity_penalty)).min(100) as u8;
    let grade = letter_grade(overall_score).to_string();
    let summary = format!(
        "Design grade {grade} ({overall_score}/100) — color {}/100 ({}), typography {}/100 ({}).",
        color_grade.score, color_grade.grade, typography_grade.score, typography_grade.grade
    );

    DesignGradeReport {
        url: spec.url.clone(),
        overall_score,
        grade,
        color_grade,
        typography_grade,
        dark_mode_parity,
        summary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::extract_static_design;

    #[test]
    fn grade_design_combines_color_type_and_dark_mode_parity() {
        let html = r#"
        <html><head><style>
            :root {
                --color-bg: #f8fafc;
                --color-text: #0f172a;
                --color-primary: #1d4ed8;
                --dark-bg: #0f172a;
            }
            body { font-family: Inter, system-ui, sans-serif; font-size: 16px; line-height: 1.55; }
            h1 { font-family: "Plus Jakarta Sans", system-ui, sans-serif; font-size: 36px; font-weight: 700; }
        </style></head><body><h1>Hello</h1></body></html>
        "#;
        let spec = extract_static_design("https://example.dev", html);
        let report = grade_design(&spec);
        assert!(report.overall_score >= 70, "got {}", report.overall_score);
        assert!(report.dark_mode_parity.has_dark_tokens);
        assert!(report.summary.contains("Design grade"));
    }
}

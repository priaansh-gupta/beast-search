//! Deterministic palette grading, nearest-OKLCH WCAG auto-fix, and heuristic color psychology.
//!
//! Reuses existing conversions, contrast ratios, APCA-W3, OKLab Delta-E, and Machado (2009)
//! CVD simulations from [`super`].

use std::fmt;

use serde::{Deserialize, Serialize};

use super::{
    ColorError, ContrastReport, CvdKind, OkLch, Rgb, apca_contrast, clamp_oklch_chroma, contrast,
    diff, oklch_to_rgb, parse_color, rgb_to_hex, rgb_to_oklab, rgb_to_oklch, simulate_cvd,
};

/// Severity classification for a palette grading rule finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GradeSeverity {
    Pass,
    Warn,
    Fail,
}

/// Letter grade mapped from a `0..=100` score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GradeLetter {
    A,
    B,
    C,
    D,
    F,
}

impl GradeLetter {
    /// Converts a `0..=100` score into an `A`-`F` letter grade.
    #[must_use]
    pub const fn from_score(score: u8) -> Self {
        match score {
            90..=100 => Self::A,
            80..=89 => Self::B,
            70..=79 => Self::C,
            60..=69 => Self::D,
            _ => Self::F,
        }
    }
}

impl fmt::Display for GradeLetter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
            Self::F => "F",
        })
    }
}

/// Named color swatch supplied to [`grade_palette`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaletteSwatch {
    pub name: String,
    pub hex: String,
    #[serde(default)]
    pub role: Option<String>,
    /// Optional proportional area (`0.0..=100.0`) used for 60-30-10 balance auditing.
    #[serde(default)]
    pub usage_pct: Option<f64>,
}

impl PaletteSwatch {
    /// Creates a swatch with name and color string.
    #[must_use]
    pub fn new(name: impl Into<String>, hex: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            hex: hex.into(),
            role: None,
            usage_pct: None,
        }
    }

    /// Attaches a semantic role (`background`, `surface`, `text`, `primary`, `secondary`, `accent`, `border`, `muted`).
    #[must_use]
    pub fn with_role(mut self, role: impl Into<String>) -> Self {
        self.role = Some(role.into());
        self
    }

    /// Attaches an estimated viewport usage percentage (`0.0..=100.0`).
    #[must_use]
    pub fn with_usage_pct(mut self, pct: f64) -> Self {
        self.usage_pct = Some(pct);
        self
    }
}

/// Single deterministic rule evaluation emitted by [`grade_palette`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradeRuleFinding {
    pub rule_id: String,
    pub severity: GradeSeverity,
    pub deduction: u8,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix_diff: Option<String>,
}

/// APCA-W3 (WCAG 3) perceptual lightness contrast check result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApcaCheck {
    pub foreground: String,
    pub background: String,
    pub lc: f64,
    pub abs_lc: f64,
    pub level: String,
}

/// Pairwise color-vision-deficiency distinguishability issue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CvdPairIssue {
    pub kind: CvdKind,
    pub color_a: String,
    pub color_b: String,
    pub oklab_delta_e: f64,
    /// `"safe"`, `"warn"`, or `"fail"`.
    pub status: String,
}

/// Nearest OKLCH lightness adjustment suggestion preserving hue and chroma.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OklchFixSuggestion {
    pub original_hex: String,
    pub background_hex: String,
    pub target_ratio: f64,
    pub fixed_hex: String,
    pub fixed_oklch_css: String,
    pub achieved_ratio: f64,
    pub css_diff: String,
}

/// Complete deterministic palette scorecard returned by [`grade_palette`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaletteGradeReport {
    pub score: u8,
    pub grade: GradeLetter,
    pub findings: Vec<GradeRuleFinding>,
    pub wcag_checks: Vec<ContrastReport>,
    pub apca_checks: Vec<ApcaCheck>,
    pub cvd_issues: Vec<CvdPairIssue>,
    pub fix_suggestions: Vec<OklchFixSuggestion>,
    pub summary: String,
}

/// Target industry archetypes for heuristic color psychology guidance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorIndustry {
    Fintech,
    Clinical,
    LuxuryEditorial,
    PlayfulConsumer,
    DevtoolPrecision,
}

impl ColorIndustry {
    /// Parses an industry identifier loosely.
    #[must_use]
    pub fn parse_loose(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "fintech" | "finance" | "banking" => Some(Self::Fintech),
            "clinical" | "health" | "healthcare" | "medical" => Some(Self::Clinical),
            "luxury_editorial" | "luxury" | "editorial" | "fashion" => Some(Self::LuxuryEditorial),
            "playful_consumer" | "playful" | "consumer" | "lifestyle" => {
                Some(Self::PlayfulConsumer)
            }
            "devtool_precision" | "devtool" | "devtools" | "developer" | "cli" => {
                Some(Self::DevtoolPrecision)
            }
            _ => None,
        }
    }
}

impl fmt::Display for ColorIndustry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Fintech => "fintech",
            Self::Clinical => "clinical",
            Self::LuxuryEditorial => "luxury_editorial",
            Self::PlayfulConsumer => "playful_consumer",
            Self::DevtoolPrecision => "devtool_precision",
        })
    }
}

/// Cultural interpretation note for a color palette.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CulturalNote {
    pub region: String,
    pub note: String,
}

/// Heuristic color psychology guidance (explicitly flagged as non-scientific heuristic advice).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColorPsychologyReport {
    /// Always `true`: heuristic design guidance, not empirical fact.
    pub is_heuristic: bool,
    pub disclaimer: String,
    pub industry: Option<ColorIndustry>,
    pub dominant_mood: String,
    pub tone_mismatches: Vec<String>,
    pub cultural_notes: Vec<CulturalNote>,
    pub recommendations: Vec<String>,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn format_oklch_css(lch: OkLch) -> String {
    format!("oklch({:.2}% {:.4} {:.2})", lch.l * 100.0, lch.c, lch.h)
}

fn oklab_dist(a: Rgb, b: Rgb) -> f64 {
    let la = rgb_to_oklab(a);
    let lb = rgb_to_oklab(b);
    ((la.l - lb.l).powi(2) + (la.a - lb.a).powi(2) + (la.b - lb.b).powi(2)).sqrt()
}

/// Computes the nearest OKLCH lightness adjustment preserving hue and chroma to satisfy `target_ratio`.
pub fn suggest_oklch_wcag_fix(
    fg: &str,
    bg: &str,
    target_ratio: f64,
) -> Result<OklchFixSuggestion, ColorError> {
    let fg_rgb = parse_color(fg)?;
    let bg_rgb = parse_color(bg)?;
    let fg_hex = rgb_to_hex(fg_rgb);
    let bg_hex = rgb_to_hex(bg_rgb);
    let orig_lch = rgb_to_oklch(fg_rgb);
    let current = contrast(&fg_hex, &bg_hex)?;

    if current.ratio >= target_ratio {
        return Ok(OklchFixSuggestion {
            original_hex: fg_hex.clone(),
            background_hex: bg_hex,
            target_ratio,
            fixed_hex: fg_hex.clone(),
            fixed_oklch_css: format_oklch_css(orig_lch),
            achieved_ratio: current.ratio,
            css_diff: format!(
                "/* already passes {target_ratio:.1}:1 ({:.2}:1) */",
                current.ratio
            ),
        });
    }

    let search_dir = |go_darker: bool| -> Option<(f64, OkLch, Rgb, f64)> {
        let mut lo = if go_darker { 0.0 } else { orig_lch.l };
        let mut hi = if go_darker { orig_lch.l } else { 1.0 };
        let mut best: Option<(OkLch, Rgb, f64)> = None;

        for _ in 0..24 {
            let mid = (lo + hi) * 0.5;
            let lch = clamp_oklch_chroma(OkLch {
                l: mid,
                c: orig_lch.c,
                h: orig_lch.h,
            });
            let rgb = oklch_to_rgb(lch);
            let hex = rgb_to_hex(rgb);
            let ratio = contrast(&hex, &bg_hex).map(|r| r.ratio).unwrap_or(1.0);
            if ratio >= target_ratio {
                best = Some((lch, rgb, ratio));
                if go_darker {
                    lo = mid;
                } else {
                    hi = mid;
                }
            } else if go_darker {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        best.map(|(lch, rgb, ratio)| ((lch.l - orig_lch.l).abs(), lch, rgb, ratio))
    };

    let candidate = match (search_dir(true), search_dir(false)) {
        (Some(d), Some(l)) => Some(if d.0 <= l.0 { d } else { l }),
        (Some(d), None) => Some(d),
        (None, Some(l)) => Some(l),
        (None, None) => None,
    };

    let (fixed_lch, fixed_rgb, achieved_ratio) = if let Some((_, lch, rgb, ratio)) = candidate {
        (lch, rgb, ratio)
    } else {
        let black = Rgb::new(0, 0, 0);
        let white = Rgb::new(255, 255, 255);
        let rb = contrast("#000000", &bg_hex).map(|r| r.ratio).unwrap_or(1.0);
        let rw = contrast("#ffffff", &bg_hex).map(|r| r.ratio).unwrap_or(1.0);
        if rb >= rw {
            (rgb_to_oklch(black), black, rb)
        } else {
            (rgb_to_oklch(white), white, rw)
        }
    };

    let fixed_hex = rgb_to_hex(fixed_rgb);
    let fixed_oklch_css = format_oklch_css(fixed_lch);
    let css_diff = format!(
        "- color: {fg_hex}; /* {:.2}:1 */\n+ color: {fixed_hex}; /* {fixed_oklch_css}, {:.2}:1 */",
        current.ratio, achieved_ratio
    );

    Ok(OklchFixSuggestion {
        original_hex: fg_hex,
        background_hex: bg_hex,
        target_ratio,
        fixed_hex,
        fixed_oklch_css,
        achieved_ratio,
        css_diff,
    })
}

/// Evaluates a palette deterministically across WCAG 2.2, APCA-W3, CVD, balance, and visual hygiene.
#[must_use]
pub fn grade_palette(swatches: &[PaletteSwatch]) -> PaletteGradeReport {
    let mut parsed: Vec<(&PaletteSwatch, Rgb, OkLch)> = Vec::new();
    let mut findings = Vec::new();
    let mut deductions: u32 = 0;
    let mut wcag_checks = Vec::new();
    let mut apca_checks = Vec::new();
    let mut cvd_issues = Vec::new();
    let mut fix_suggestions = Vec::new();

    for sw in swatches {
        match parse_color(&sw.hex) {
            Ok(rgb) => parsed.push((sw, rgb, rgb_to_oklch(rgb))),
            Err(_) => {
                deductions += 10;
                findings.push(GradeRuleFinding {
                    rule_id: "INVALID-COLOR".to_string(),
                    severity: GradeSeverity::Fail,
                    deduction: 10,
                    message: format!("Swatch '{}' has invalid color '{}'.", sw.name, sw.hex),
                    fix_diff: None,
                });
            }
        }
    }

    if parsed.len() < 2 {
        let score = 100u8.saturating_sub(deductions.min(100) as u8);
        return PaletteGradeReport {
            score,
            grade: GradeLetter::from_score(score),
            findings,
            wcag_checks,
            apca_checks,
            cvd_issues,
            fix_suggestions,
            summary: format!(
                "Palette grade {} ({score}/100) — insufficient swatches.",
                GradeLetter::from_score(score)
            ),
        };
    }

    let find_role = |names: &[&str]| -> Option<(&PaletteSwatch, Rgb, OkLch)> {
        parsed.iter().copied().find(|(sw, _, _)| {
            sw.role
                .as_deref()
                .is_some_and(|r| names.iter().any(|n| r.eq_ignore_ascii_case(n)))
        })
    };

    let bg = find_role(&["background", "bg", "canvas"]).unwrap_or_else(|| {
        *parsed
            .iter()
            .max_by(|a, b| a.2.l.total_cmp(&b.2.l))
            .expect("non-empty")
    });
    let fg = find_role(&["text", "foreground", "fg", "ink"]).unwrap_or_else(|| {
        *parsed
            .iter()
            .min_by(|a, b| a.2.l.total_cmp(&b.2.l))
            .expect("non-empty")
    });

    let bg_hex = rgb_to_hex(bg.1);
    let fg_hex = rgb_to_hex(fg.1);

    // 1. WCAG 2.2 Body contrast (4.5 AA / 7.0 AAA)
    if let Ok(c) = contrast(&fg_hex, &bg_hex) {
        let lc = apca_contrast(fg.1, bg.1);
        let abs_lc = lc.abs();
        apca_checks.push(ApcaCheck {
            foreground: fg_hex.clone(),
            background: bg_hex.clone(),
            lc: round2(lc),
            abs_lc: round2(abs_lc),
            level: if abs_lc >= 90.0 {
                "AAA/Fluent".to_string()
            } else if abs_lc >= 75.0 {
                "Body".to_string()
            } else if abs_lc >= 60.0 {
                "Body Min".to_string()
            } else if abs_lc >= 45.0 {
                "Large".to_string()
            } else {
                "Fail".to_string()
            },
        });

        if c.ratio < 4.5 {
            let fix = suggest_oklch_wcag_fix(&fg_hex, &bg_hex, 4.5).ok();
            let diff_txt = fix.as_ref().map(|f| f.css_diff.clone());
            if let Some(f) = fix {
                fix_suggestions.push(f);
            }
            deductions += 25;
            findings.push(GradeRuleFinding {
                rule_id: "WCAG-BODY-AA".to_string(),
                severity: GradeSeverity::Fail,
                deduction: 25,
                message: format!(
                    "Body text {fg_hex} on {bg_hex} has WCAG contrast {:.2}:1 (minimum 4.5:1 AA).",
                    c.ratio
                ),
                fix_diff: diff_txt,
            });
        } else if c.ratio < 7.0 {
            deductions += 4;
            findings.push(GradeRuleFinding {
                rule_id: "WCAG-BODY-AAA".to_string(),
                severity: GradeSeverity::Warn,
                deduction: 4,
                message: format!(
                    "Body text {fg_hex} on {bg_hex} passes AA ({:.2}:1) but falls short of AAA (7.0:1).",
                    c.ratio
                ),
                fix_diff: suggest_oklch_wcag_fix(&fg_hex, &bg_hex, 7.0)
                    .ok()
                    .map(|f| f.css_diff),
            });
        }

        // APCA-W3 Body check
        if abs_lc < 60.0 {
            deductions += 15;
            findings.push(GradeRuleFinding {
                rule_id: "APCA-BODY-FAIL".to_string(),
                severity: GradeSeverity::Fail,
                deduction: 15,
                message: format!(
                    "APCA-W3 body contrast |Lc|={abs_lc:.1} between {fg_hex} and {bg_hex} fails minimum body threshold (60)."
                ),
                fix_diff: None,
            });
        } else if abs_lc < 75.0 {
            deductions += 5;
            findings.push(GradeRuleFinding {
                rule_id: "APCA-BODY-WARN".to_string(),
                severity: GradeSeverity::Warn,
                deduction: 5,
                message: format!(
                    "APCA-W3 body contrast |Lc|={abs_lc:.1} is below recommended fluent body target (75; AAA 90)."
                ),
                fix_diff: None,
            });
        }
        wcag_checks.push(c);
    }

    // 2. Large text & UI non-text checks for accent / primary / secondary / border / muted
    for (sw, rgb, _) in &parsed {
        let role = sw.role.as_deref().unwrap_or("").to_ascii_lowercase();
        let hex = rgb_to_hex(*rgb);
        if hex == bg_hex || hex == fg_hex {
            continue;
        }
        if matches!(
            role.as_str(),
            "primary" | "secondary" | "accent" | "border" | "muted"
        ) && let Ok(c) = contrast(&hex, &bg_hex)
        {
            let lc = apca_contrast(*rgb, bg.1);
            let abs_lc = lc.abs();
            apca_checks.push(ApcaCheck {
                foreground: hex.clone(),
                background: bg_hex.clone(),
                lc: round2(lc),
                abs_lc: round2(abs_lc),
                level: if abs_lc >= 60.0 {
                    "Large Ideal".to_string()
                } else if abs_lc >= 45.0 {
                    "Large".to_string()
                } else if abs_lc >= 30.0 {
                    "UI".to_string()
                } else {
                    "Fail".to_string()
                },
            });
            wcag_checks.push(c.clone());

            let min_wcag = 3.0;
            let is_ui_only = role == "border" || role == "muted";
            if c.ratio < min_wcag {
                let fix = suggest_oklch_wcag_fix(&hex, &bg_hex, min_wcag).ok();
                let diff_txt = fix.as_ref().map(|f| f.css_diff.clone());
                if let Some(f) = fix {
                    fix_suggestions.push(f);
                }
                let rule = if is_ui_only {
                    "WCAG-UI-NONTEXT"
                } else {
                    "WCAG-LARGE-AA"
                };
                let pen = if is_ui_only { 5 } else { 8 };
                deductions += pen;
                findings.push(GradeRuleFinding {
                    rule_id: rule.to_string(),
                    severity: GradeSeverity::Warn,
                    deduction: pen as u8,
                    message: format!(
                        "Role '{role}' ({hex}) on {bg_hex} has WCAG contrast {:.2}:1 (minimum 3.0:1).",
                        c.ratio
                    ),
                    fix_diff: diff_txt,
                });
            }
            if !is_ui_only && abs_lc < 45.0 {
                deductions += 4;
                findings.push(GradeRuleFinding {
                    rule_id: "APCA-LARGE-LOW".to_string(),
                    severity: GradeSeverity::Warn,
                    deduction: 4,
                    message: format!(
                        "APCA-W3 contrast |Lc|={abs_lc:.1} for '{role}' ({hex}) on {bg_hex} is below large-text minimum (45)."
                    ),
                    fix_diff: None,
                });
            } else if is_ui_only && abs_lc < 30.0 {
                deductions += 3;
                findings.push(GradeRuleFinding {
                    rule_id: "APCA-UI-LOW".to_string(),
                    severity: GradeSeverity::Warn,
                    deduction: 3,
                    message: format!(
                        "APCA-W3 non-text contrast |Lc|={abs_lc:.1} for '{role}' ({hex}) on {bg_hex} is below UI minimum (30)."
                    ),
                    fix_diff: None,
                });
            }
        }
    }

    // 3. CVD distinguishability across Protanopia / Deuteranopia / Tritanopia
    let chromatic: Vec<(&PaletteSwatch, Rgb, OkLch)> = parsed
        .iter()
        .copied()
        .filter(|(_, _, lch)| lch.c >= 0.05)
        .collect();
    let mut cvd_failed = false;
    let mut cvd_warned = false;
    for i in 0..chromatic.len() {
        for j in (i + 1)..chromatic.len() {
            let a = chromatic[i];
            let b = chromatic[j];
            for kind in [
                CvdKind::Protanopia,
                CvdKind::Deuteranopia,
                CvdKind::Tritanopia,
            ] {
                let sa = simulate_cvd(a.1, kind);
                let sb = simulate_cvd(b.1, kind);
                let de = oklab_dist(Rgb::new(sa[0], sa[1], sa[2]), Rgb::new(sb[0], sb[1], sb[2]));
                let status = if de < 0.05 {
                    cvd_failed = true;
                    "fail"
                } else if de < 0.08 {
                    cvd_warned = true;
                    "warn"
                } else {
                    "safe"
                };
                if status != "safe" {
                    cvd_issues.push(CvdPairIssue {
                        kind,
                        color_a: rgb_to_hex(a.1),
                        color_b: rgb_to_hex(b.1),
                        oklab_delta_e: round2(de * 100.0) / 100.0,
                        status: status.to_string(),
                    });
                }
            }
        }
    }
    if cvd_failed {
        deductions += 12;
        findings.push(GradeRuleFinding {
            rule_id: "CVD-DISTINGUISHABILITY".to_string(),
            severity: GradeSeverity::Fail,
            deduction: 12,
            message: format!(
                "{} chromatic pair(s) collapse under simulated color vision deficiency (OKLab ΔE < 0.05).",
                cvd_issues.iter().filter(|i| i.status == "fail").count()
            ),
            fix_diff: Some("/* Separate hue or shift OKLCH lightness by >= 0.15 between paired accents */".to_string()),
        });
    } else if cvd_warned {
        deductions += 5;
        findings.push(GradeRuleFinding {
            rule_id: "CVD-DISTINGUISHABILITY".to_string(),
            severity: GradeSeverity::Warn,
            deduction: 5,
            message: "Some chromatic pairs fall in the CVD caution band (0.05 <= OKLab ΔE < 0.08)."
                .to_string(),
            fix_diff: None,
        });
    }

    // 4. 60-30-10 balance check (when usage_pct is supplied on >= 2 swatches)
    let mut pcts: Vec<f64> = parsed
        .iter()
        .filter_map(|(sw, _, _)| sw.usage_pct)
        .collect();
    if pcts.len() >= 2 {
        pcts.sort_by(|a, b| b.total_cmp(a));
        let top = pcts[0];
        let accent = pcts.last().copied().unwrap_or(0.0);
        if !(45.0..=75.0).contains(&top) || accent > 25.0 {
            deductions += 6;
            findings.push(GradeRuleFinding {
                rule_id: "BALANCE-60-30-10".to_string(),
                severity: GradeSeverity::Warn,
                deduction: 6,
                message: format!(
                    "Usage distribution drifts from 60-30-10 (dominant {top:.0}%, smallest accent {accent:.0}%)."
                ),
                fix_diff: Some("/* Target ~60% dominant surface, ~30% secondary, ~10% accent */".to_string()),
            });
        }
    }

    // 5. Near-duplicate clustering (OKLab ΔE < 0.04)
    let mut dup_pairs = Vec::new();
    for i in 0..parsed.len() {
        for j in (i + 1)..parsed.len() {
            let ha = rgb_to_hex(parsed[i].1);
            let hb = rgb_to_hex(parsed[j].1);
            if ha == hb {
                dup_pairs.push(format!("{ha}={hb}"));
            } else if let Ok(d) = diff(&ha, &hb)
                && d.oklab_delta_e < 0.04
            {
                dup_pairs.push(format!("{ha}~{hb} (ΔE={:.3})", d.oklab_delta_e));
            }
        }
    }
    if !dup_pairs.is_empty() {
        deductions += 5;
        findings.push(GradeRuleFinding {
            rule_id: "NEAR-DUPLICATE".to_string(),
            severity: GradeSeverity::Warn,
            deduction: 5,
            message: format!("Near-duplicate swatch pair(s): {}.", dup_pairs.join(", ")),
            fix_diff: None,
        });
    }

    // 6. Chroma / neon overload
    let high_chroma = parsed.iter().filter(|(_, _, lch)| lch.c >= 0.22).count();
    if high_chroma >= 3 || (high_chroma >= 2 && parsed.len() <= 4) {
        deductions += 8;
        findings.push(GradeRuleFinding {
            rule_id: "CHROMA-OVERLOAD".to_string(),
            severity: GradeSeverity::Warn,
            deduction: 8,
            message: format!(
                "{high_chroma} swatch(es) exceed high OKLCH chroma (>= 0.22), risking neon eye fatigue."
            ),
            fix_diff: Some("/* Lower secondary accent chroma below 0.16 in OKLCH */".to_string()),
        });
    }

    // 7. Missing neutral ramp (needs both light and dark low-chroma neutrals)
    let has_light_neutral = parsed
        .iter()
        .any(|(_, _, lch)| lch.c < 0.04 && lch.l >= 0.80);
    let has_dark_neutral = parsed
        .iter()
        .any(|(_, _, lch)| lch.c < 0.04 && lch.l <= 0.28);
    if !has_light_neutral || !has_dark_neutral {
        deductions += 6;
        findings.push(GradeRuleFinding {
            rule_id: "MISSING-NEUTRAL-RAMP".to_string(),
            severity: GradeSeverity::Warn,
            deduction: 6,
            message: "Palette lacks a balanced light+dark neutral anchor (low-chroma OKLCH C < 0.04).".to_string(),
            fix_diff: Some("/* Add a light neutral (L >= 0.90, C < 0.02) and dark neutral (L <= 0.20, C < 0.02) */".to_string()),
        });
    }

    // 8. Pure #000000 / #ffffff halation risk
    let has_pure_black = parsed.iter().any(|(_, rgb, _)| *rgb == Rgb::new(0, 0, 0));
    let has_pure_white = parsed
        .iter()
        .any(|(_, rgb, _)| *rgb == Rgb::new(255, 255, 255));
    if has_pure_black && has_pure_white {
        deductions += 4;
        findings.push(GradeRuleFinding {
            rule_id: "HALATION-RISK".to_string(),
            severity: GradeSeverity::Warn,
            deduction: 4,
            message:
                "Pure #000000 paired with pure #ffffff can cause glare/halation on OLED displays."
                    .to_string(),
            fix_diff: Some(
                "- color: #000000; background: #ffffff;\n+ color: #111827; background: #f8fafc;"
                    .to_string(),
            ),
        });
    }

    let score = 100u8.saturating_sub(deductions.min(100) as u8);
    let grade = GradeLetter::from_score(score);
    let fails = findings
        .iter()
        .filter(|f| f.severity == GradeSeverity::Fail)
        .count();
    let warns = findings
        .iter()
        .filter(|f| f.severity == GradeSeverity::Warn)
        .count();
    let summary =
        format!("Palette grade {grade} ({score}/100) — {fails} fail(s), {warns} warning(s).");

    PaletteGradeReport {
        score,
        grade,
        findings,
        wcag_checks,
        apca_checks,
        cvd_issues,
        fix_suggestions,
        summary,
    }
}

/// Generates explicitly labeled **heuristic** color psychology guidance for a palette and optional industry.
#[must_use]
pub fn color_psychology(
    swatches: &[PaletteSwatch],
    industry: Option<ColorIndustry>,
) -> ColorPsychologyReport {
    let mut parsed = Vec::new();
    for sw in swatches {
        if let Ok(rgb) = parse_color(&sw.hex) {
            parsed.push(rgb_to_oklch(rgb));
        }
    }

    let max_chroma = parsed.iter().map(|lch| lch.c).fold(0.0f64, f64::max);
    let avg_l = if parsed.is_empty() {
        0.5
    } else {
        parsed.iter().map(|lch| lch.l).sum::<f64>() / parsed.len() as f64
    };
    let has_blue = parsed
        .iter()
        .any(|l| l.c >= 0.06 && (210.0..=275.0).contains(&l.h));
    let has_red = parsed
        .iter()
        .any(|l| l.c >= 0.08 && (l.h <= 35.0 || l.h >= 340.0));
    let has_green = parsed
        .iter()
        .any(|l| l.c >= 0.06 && (120.0..=185.0).contains(&l.h));
    let has_warm = parsed
        .iter()
        .any(|l| l.c >= 0.06 && (35.0..=95.0).contains(&l.h));

    let dominant_mood = if max_chroma >= 0.22 {
        "energetic-vibrant"
    } else if avg_l < 0.35 {
        "technical-dark"
    } else if has_blue && max_chroma < 0.18 {
        "calm-trustworthy"
    } else if has_warm && max_chroma < 0.16 {
        "editorial-warm"
    } else if has_green {
        "balanced-organic"
    } else {
        "neutral-restrained"
    }
    .to_string();

    let mut tone_mismatches = Vec::new();
    let mut recommendations = Vec::new();

    if let Some(ind) = industry {
        match ind {
            ColorIndustry::Fintech => {
                if !has_blue && !has_green {
                    tone_mismatches.push("Fintech palettes typically anchor trust with cool blue/slate or emerald accents.".to_string());
                }
                if max_chroma > 0.22 {
                    tone_mismatches.push("Very high neon chroma may undermine institutional credibility in financial workflows.".to_string());
                }
                recommendations.push("Reserve red strictly for negative deltas, losses, or destructive confirmations.".to_string());
            }
            ColorIndustry::Clinical => {
                if has_red && max_chroma > 0.18 {
                    tone_mismatches.push("Saturated red dominates clinical calmness and can read as an emergency alert.".to_string());
                }
                if avg_l < 0.35 {
                    tone_mismatches.push("Heavy dark surfaces can reduce perceived hygiene and legibility in clinical apps.".to_string());
                }
                recommendations.push("Prefer calm off-white grounds with muted teal/blue cues and WCAG AAA text contrast.".to_string());
            }
            ColorIndustry::LuxuryEditorial => {
                if max_chroma > 0.18 {
                    tone_mismatches.push(
                        "High-saturation accents conflict with restrained editorial luxury pacing."
                            .to_string(),
                    );
                }
                recommendations.push("Lean on warm paper or obsidian neutrals with one restrained metallic or earth accent.".to_string());
            }
            ColorIndustry::PlayfulConsumer => {
                if max_chroma < 0.10 {
                    tone_mismatches.push("Low-chroma monochrome palette may feel overly sterile for playful consumer branding.".to_string());
                }
                recommendations.push("Keep one bright primary accent on clean light surfaces to preserve energy without clutter.".to_string());
            }
            ColorIndustry::DevtoolPrecision => {
                if max_chroma > 0.22 {
                    tone_mismatches.push("Over-saturated accents compete with syntax highlighting and status indicators.".to_string());
                }
                recommendations.push("Use slate/zinc/obsidian neutrals with a single disciplined accent for primary CTAs and focus rings.".to_string());
            }
        }
    }

    let cultural_notes = vec![
        CulturalNote {
            region: "Western".to_string(),
            note: "White signals cleanliness/minimalism; blue signals institutional trust; red signals urgency or errors.".to_string(),
        },
        CulturalNote {
            region: "East Asian".to_string(),
            note: "Red can signify prosperity and celebration (and rising stock prices in some markets); pure white has traditional mourning associations.".to_string(),
        },
        CulturalNote {
            region: "South Asian".to_string(),
            note: "Warm saffron, gold, and crimson carry celebratory and auspicious tones; muted neutrals work best as supporting grounds.".to_string(),
        },
        CulturalNote {
            region: "Middle Eastern".to_string(),
            note: "Green carries strong positive cultural resonance; gold/ivory conveys prestige and craftsmanship.".to_string(),
        },
    ];

    ColorPsychologyReport {
        is_heuristic: true,
        disclaimer: "Heuristic design guidance only — cultural and brand associations vary by audience and should be validated with user testing.".to_string(),
        industry,
        dominant_mood,
        tone_mismatches,
        cultural_notes,
        recommendations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grades_accessible_palette_high_and_poor_palette_low() {
        let good = vec![
            PaletteSwatch::new("bg", "#f8fafc")
                .with_role("background")
                .with_usage_pct(60.0),
            PaletteSwatch::new("surface", "#e2e8f0")
                .with_role("surface")
                .with_usage_pct(30.0),
            PaletteSwatch::new("text", "#0f172a").with_role("text"),
            PaletteSwatch::new("primary", "#1d4ed8")
                .with_role("primary")
                .with_usage_pct(10.0),
        ];
        let good_report = grade_palette(&good);
        assert!(good_report.score >= 85, "got {}", good_report.score);
        assert!(matches!(good_report.grade, GradeLetter::A | GradeLetter::B));

        let bad = vec![
            PaletteSwatch::new("bg", "#ffffff").with_role("background"),
            PaletteSwatch::new("text", "#bbbbbb").with_role("text"),
            PaletteSwatch::new("black", "#000000"),
            PaletteSwatch::new("dup", "#fdfdfd"),
        ];
        let bad_report = grade_palette(&bad);
        assert!(bad_report.score < 70, "got {}", bad_report.score);
        assert!(
            bad_report
                .findings
                .iter()
                .any(|f| f.rule_id == "WCAG-BODY-AA")
        );
        assert!(
            bad_report
                .findings
                .iter()
                .any(|f| f.rule_id == "HALATION-RISK")
        );
        assert!(!bad_report.fix_suggestions.is_empty());
    }

    #[test]
    fn oklch_wcag_fix_preserves_hue_and_hits_target() {
        let fix = suggest_oklch_wcag_fix("#94a3b8", "#ffffff", 4.5).expect("valid fix");
        assert!(fix.achieved_ratio >= 4.5, "ratio={}", fix.achieved_ratio);
        assert!(fix.css_diff.contains("oklch("));
    }

    #[test]
    fn detects_cvd_collision_and_emits_heuristic_psychology() {
        let red_green = vec![
            PaletteSwatch::new("bg", "#f8fafc").with_role("background"),
            PaletteSwatch::new("text", "#0f172a").with_role("text"),
            PaletteSwatch::new("red", "#cc2222").with_role("primary"),
            PaletteSwatch::new("green", "#228822").with_role("accent"),
        ];
        let report = grade_palette(&red_green);
        assert!(
            !report.cvd_issues.is_empty(),
            "expected CVD issue for red/green pair"
        );

        let psych = color_psychology(&red_green, Some(ColorIndustry::Fintech));
        assert!(psych.is_heuristic);
        assert_eq!(psych.cultural_notes.len(), 4);
        assert!(
            psych
                .cultural_notes
                .iter()
                .any(|n| n.region == "East Asian")
                && psych
                    .cultural_notes
                    .iter()
                    .any(|n| n.region == "Middle Eastern")
        );
    }
}

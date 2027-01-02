//! Macro-expanded integration test matrix for `bs-dev` v0.5.5 grading, motion DNA,
//! icon URL validation, and OpenAPI UTF-8 safety.

use bs_dev::colors::grade::{
    ColorIndustry, GradeLetter, PaletteSwatch, color_psychology, grade_palette,
    suggest_oklch_wcag_fix,
};
use bs_dev::colors::{HarmonyScheme, harmony, parse_color, rgb_to_hex, rgb_to_oklch};
use bs_dev::design::{extract_static_design, grade_design};
use bs_dev::docs::openapi::{is_openapi_spec, openapi_to_markdown};
use bs_dev::fonts::TypeScaleRatio;
use bs_dev::fonts::grade::{TypographyGradeInput, font_psychology, grade_typography};
use bs_dev::ui::icons::{
    IconError, IconifySearchQuery, build_commons_search_url, build_iconify_search_url,
    build_iconify_svg_url, format_commons_attribution, validate_commons_url, validate_iconify_url,
};

fn has_rule(swatches: &[PaletteSwatch], rule_id: &str) -> bool {
    grade_palette(swatches)
        .findings
        .iter()
        .any(|f| f.rule_id == rule_id)
}

fn default_typo_input() -> TypographyGradeInput {
    TypographyGradeInput {
        heading_family: "Plus Jakarta Sans".to_string(),
        body_family: "Inter".to_string(),
        mono_family: Some("JetBrains Mono".to_string()),
        heading_px: 32.0,
        body_px: 16.0,
        scale_sizes_px: vec![12.8, 16.0, 20.0, 25.0],
        weights_used: vec![400, 500, 700],
        line_height: 1.55,
        measure_chars: 65,
        fallback_stack: vec!["system-ui".to_string(), "sans-serif".to_string()],
        uses_tabular_nums: true,
    }
}

// ============================================================================
// 1. colors::grade — GradeLetter boundary matrix
// ============================================================================

macro_rules! grade_letter_tests {
    ($($name:ident => $score:expr, $expected:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(GradeLetter::from_score($score), $expected);
            }
        )*
    };
}

grade_letter_tests! {
    grade_letter_0_is_f => 0, GradeLetter::F;
    grade_letter_59_is_f => 59, GradeLetter::F;
    grade_letter_60_is_d => 60, GradeLetter::D;
    grade_letter_69_is_d => 69, GradeLetter::D;
    grade_letter_70_is_c => 70, GradeLetter::C;
    grade_letter_79_is_c => 79, GradeLetter::C;
    grade_letter_80_is_b => 80, GradeLetter::B;
    grade_letter_89_is_b => 89, GradeLetter::B;
    grade_letter_90_is_a => 90, GradeLetter::A;
    grade_letter_100_is_a => 100, GradeLetter::A;
}

// ============================================================================
// 2. colors::grade — grade_palette scenarios
// ============================================================================

#[test]
fn palette_accessible_light_slate_scores_a() {
    let swatches = vec![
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
    let report = grade_palette(&swatches);
    assert!(report.score >= 90, "score={}", report.score);
    assert_eq!(report.grade, GradeLetter::A);
    assert!(report.fix_suggestions.is_empty());
}

#[test]
fn palette_accessible_dark_obsidian_scores_high() {
    let swatches = vec![
        PaletteSwatch::new("bg", "#0f172a")
            .with_role("background")
            .with_usage_pct(65.0),
        PaletteSwatch::new("surface", "#1e293b")
            .with_role("surface")
            .with_usage_pct(25.0),
        PaletteSwatch::new("text", "#f1f5f9").with_role("text"),
        PaletteSwatch::new("accent", "#60a5fa")
            .with_role("accent")
            .with_usage_pct(10.0),
    ];
    let report = grade_palette(&swatches);
    assert!(report.score >= 85, "score={}", report.score);
    assert!(!has_rule(&swatches, "HALATION-RISK"));
}

#[test]
fn palette_pure_black_white_triggers_halation_risk() {
    let swatches = vec![
        PaletteSwatch::new("bg", "#ffffff").with_role("background"),
        PaletteSwatch::new("fg", "#000000").with_role("text"),
    ];
    assert!(has_rule(&swatches, "HALATION-RISK"));
}

#[test]
fn palette_single_swatch_returns_insufficient_summary() {
    let swatches = vec![PaletteSwatch::new("only", "#1e293b")];
    let report = grade_palette(&swatches);
    assert_eq!(report.score, 100);
    assert!(report.summary.contains("insufficient"));
}

#[test]
fn palette_invalid_color_deducts_and_reports_rule() {
    let swatches = vec![
        PaletteSwatch::new("bad", "not-a-color"),
        PaletteSwatch::new("bg", "#f8fafc").with_role("background"),
        PaletteSwatch::new("fg", "#0f172a").with_role("text"),
    ];
    assert!(has_rule(&swatches, "INVALID-COLOR"));
    let report = grade_palette(&swatches);
    assert!(report.score <= 90);
}

#[test]
fn palette_aa_only_body_triggers_aaa_warning_not_aa_fail() {
    let swatches = vec![
        PaletteSwatch::new("bg", "#f8fafc").with_role("background"),
        PaletteSwatch::new("fg", "#595959").with_role("text"),
        PaletteSwatch::new("dark", "#0f172a"),
    ];
    assert!(!has_rule(&swatches, "WCAG-BODY-AA"));
    assert!(has_rule(&swatches, "WCAG-BODY-AAA"));
}

#[test]
fn palette_monochrome_lacks_zero_cvd_issues() {
    let swatches = vec![
        PaletteSwatch::new("n50", "#f8fafc").with_role("background"),
        PaletteSwatch::new("n200", "#cbd5e1").with_role("border"),
        PaletteSwatch::new("n500", "#64748b").with_role("muted"),
        PaletteSwatch::new("n900", "#0f172a").with_role("text"),
    ];
    let report = grade_palette(&swatches);
    assert!(report.cvd_issues.is_empty());
}

#[test]
fn palette_undefined_hue_black_white_do_not_panic_in_grade_or_psych() {
    let swatches = vec![
        PaletteSwatch::new("white", "#fff").with_role("background"),
        PaletteSwatch::new("black", "#000").with_role("text"),
        PaletteSwatch::new("gray", "#808080").with_role("muted"),
    ];
    let report = grade_palette(&swatches);
    assert!(report.findings.iter().any(|f| f.rule_id == "HALATION-RISK"));
    let psych = color_psychology(&swatches, Some(ColorIndustry::PlayfulConsumer));
    assert!(psych.is_heuristic);
    assert_eq!(psych.dominant_mood, "neutral-restrained");
}

macro_rules! cvd_collision_tests {
    ($($name:ident => $a:expr, $b:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let swatches = vec![
                    PaletteSwatch::new("bg", "#f8fafc").with_role("background"),
                    PaletteSwatch::new("fg", "#0f172a").with_role("text"),
                    PaletteSwatch::new("a", $a).with_role("primary"),
                    PaletteSwatch::new("b", $b).with_role("accent"),
                ];
                let report = grade_palette(&swatches);
                assert!(
                    !report.cvd_issues.is_empty(),
                    "expected CVD issue between {} and {}",
                    $a,
                    $b
                );
            }
        )*
    };
}

cvd_collision_tests! {
    cvd_collision_red_green_classic => "#cc2222", "#228822";
    cvd_collision_red_olive => "#b91c1c", "#657a1e";
    cvd_collision_crimson_forest => "#c23b22", "#3a8f2f";
    cvd_collision_blue_indigo_close => "#2563eb", "#4338ca";
}

macro_rules! neon_overload_tests {
    ($($name:ident => [$($hex:expr),+], $expect_overload:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let mut swatches = vec![
                    PaletteSwatch::new("bg", "#f8fafc").with_role("background"),
                    PaletteSwatch::new("fg", "#0f172a").with_role("text"),
                ];
                for (i, h) in [$($hex),+].iter().enumerate() {
                    swatches.push(PaletteSwatch::new(format!("c{i}"), *h));
                }
                assert_eq!(
                    has_rule(&swatches, "CHROMA-OVERLOAD"),
                    $expect_overload,
                    "unexpected CHROMA-OVERLOAD for {:?}",
                    [$($hex),+]
                );
            }
        )*
    };
}

neon_overload_tests! {
    neon_overload_three_saturated_triggers => ["#ff0000", "#00ff00", "#0000ff"], true;
    neon_overload_two_saturated_in_four_triggers => ["#ff0088", "#00ff00"], true;
    neon_overload_one_saturated_is_ok => ["#2563eb", "#64748b", "#cbd5e1"], false;
    neon_overload_muted_accents_are_ok => ["#475569", "#3b82f6", "#10b981"], false;
}

macro_rules! near_dup_tests {
    ($($name:ident => $a:expr, $b:expr, $expect_dup:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let swatches = vec![
                    PaletteSwatch::new("bg", "#f8fafc").with_role("background"),
                    PaletteSwatch::new("fg", "#0f172a").with_role("text"),
                    PaletteSwatch::new("x", $a),
                    PaletteSwatch::new("y", $b),
                ];
                assert_eq!(has_rule(&swatches, "NEAR-DUPLICATE"), $expect_dup);
            }
        )*
    };
}

near_dup_tests! {
    near_dup_exact_match => "#336699", "#336699", true;
    near_dup_tiny_shift => "#f8fafc", "#f7f9fb", true;
    near_dup_distinct_blues => "#1d4ed8", "#93c5fd", false;
    near_dup_opposite_hues => "#dc2626", "#16a34a", false;
}

macro_rules! neutral_ramp_tests {
    ($($name:ident => [$($hex:expr),+], $expect_missing:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let swatches: Vec<PaletteSwatch> = [$($hex),+]
                    .iter()
                    .enumerate()
                    .map(|(i, h)| PaletteSwatch::new(format!("s{i}"), *h))
                    .collect();
                assert_eq!(has_rule(&swatches, "MISSING-NEUTRAL-RAMP"), $expect_missing);
            }
        )*
    };
}

neutral_ramp_tests! {
    neutral_ramp_both_present => ["#f8fafc", "#0f172a", "#1d4ed8"], false;
    neutral_ramp_missing_dark => ["#f8fafc", "#94a3b8", "#1d4ed8"], true;
    neutral_ramp_missing_light => ["#475569", "#0f172a", "#1d4ed8"], true;
    neutral_ramp_missing_both => ["#ef4444", "#22c55e", "#3b82f6"], true;
}

macro_rules! balance_60_30_10_tests {
    ($($name:ident => $p1:expr, $p2:expr, $p3:expr, $expect_warn:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let swatches = vec![
                    PaletteSwatch::new("bg", "#f8fafc").with_role("background").with_usage_pct($p1),
                    PaletteSwatch::new("sec", "#cbd5e1").with_role("surface").with_usage_pct($p2),
                    PaletteSwatch::new("acc", "#1d4ed8").with_role("primary").with_usage_pct($p3),
                ];
                assert_eq!(has_rule(&swatches, "BALANCE-60-30-10"), $expect_warn);
            }
        )*
    };
}

balance_60_30_10_tests! {
    balance_exact_60_30_10 => 60.0, 30.0, 10.0, false;
    balance_within_band_70_20_10 => 70.0, 20.0, 10.0, false;
    balance_within_band_50_30_20 => 50.0, 30.0, 20.0, false;
    balance_skewed_dominant_90 => 90.0, 5.0, 5.0, true;
    balance_skewed_equal_thirds => 34.0, 33.0, 33.0, true;
    balance_oversized_accent => 46.0, 27.0, 27.0, true;
}

macro_rules! role_contrast_tests {
    ($($name:ident => $role:expr, $hex:expr, $expected_rule:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let swatches = vec![
                    PaletteSwatch::new("bg", "#f8fafc").with_role("background"),
                    PaletteSwatch::new("fg", "#0f172a").with_role("text"),
                    PaletteSwatch::new("r", $hex).with_role($role),
                ];
                assert!(has_rule(&swatches, $expected_rule));
            }
        )*
    };
}

role_contrast_tests! {
    role_primary_low_contrast => "primary", "#e2e8f0", "WCAG-LARGE-AA";
    role_secondary_low_contrast => "secondary", "#d1d5db", "WCAG-LARGE-AA";
    role_accent_low_contrast => "accent", "#e5e7eb", "WCAG-LARGE-AA";
    role_border_low_contrast => "border", "#f1f5f9", "WCAG-UI-NONTEXT";
    role_muted_low_contrast => "muted", "#e2e8f0", "WCAG-UI-NONTEXT";
}

// ============================================================================
// 3. colors::grade — suggest_oklch_wcag_fix matrix
// ============================================================================

macro_rules! oklch_fix_tests {
    ($($name:ident => $fg:expr, $bg:expr, $target:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let fix = suggest_oklch_wcag_fix($fg, $bg, $target).expect("valid fix");
                assert!(
                    fix.achieved_ratio >= $target,
                    "fg={} bg={} target={} achieved={}",
                    $fg,
                    $bg,
                    $target,
                    fix.achieved_ratio
                );
                assert!(fix.fixed_oklch_css.starts_with("oklch("));
            }
        )*
    };
}

oklch_fix_tests! {
    oklch_fix_already_passing_black_white => "#000000", "#ffffff", 4.5;
    oklch_fix_slate_400_on_white_aa => "#94a3b8", "#ffffff", 4.5;
    oklch_fix_slate_400_on_white_aaa => "#94a3b8", "#ffffff", 7.0;
    oklch_fix_slate_600_on_dark_aa => "#475569", "#0f172a", 4.5;
    oklch_fix_blue_300_on_light_aa => "#93c5fd", "#f8fafc", 4.5;
    oklch_fix_red_300_on_white_large => "#fca5a5", "#ffffff", 3.0;
    oklch_fix_mid_gray_on_mid_gray => "#808080", "#888888", 4.5;
    oklch_fix_extreme_ratio_15 => "#aaaaaa", "#ffffff", 15.0;
}

#[test]
fn oklch_fix_rejects_invalid_color() {
    assert!(suggest_oklch_wcag_fix("not-a-color", "#ffffff", 4.5).is_err());
    assert!(suggest_oklch_wcag_fix("#000000", "zzz", 4.5).is_err());
}

// ============================================================================
// 4. colors::grade — color_psychology across all 5 industries
// ============================================================================

macro_rules! industry_parse_tests {
    ($($name:ident => $raw:expr, $expected:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(ColorIndustry::parse_loose($raw), $expected);
            }
        )*
    };
}

industry_parse_tests! {
    industry_parse_fintech => "fintech", Some(ColorIndustry::Fintech);
    industry_parse_banking => "BANKING", Some(ColorIndustry::Fintech);
    industry_parse_clinical => "clinical", Some(ColorIndustry::Clinical);
    industry_parse_medical => "healthcare", Some(ColorIndustry::Clinical);
    industry_parse_luxury => "luxury-editorial", Some(ColorIndustry::LuxuryEditorial);
    industry_parse_fashion => "fashion", Some(ColorIndustry::LuxuryEditorial);
    industry_parse_playful => "playful_consumer", Some(ColorIndustry::PlayfulConsumer);
    industry_parse_lifestyle => "lifestyle", Some(ColorIndustry::PlayfulConsumer);
    industry_parse_devtool => "devtool-precision", Some(ColorIndustry::DevtoolPrecision);
    industry_parse_cli => "cli", Some(ColorIndustry::DevtoolPrecision);
    industry_parse_unknown => "astronomy", None;
}

macro_rules! industry_psych_tests {
    ($($name:ident => $ind:expr, [$($hex:expr),+], $expect_mismatch:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let swatches: Vec<PaletteSwatch> = [$($hex),+]
                    .iter()
                    .enumerate()
                    .map(|(i, h)| PaletteSwatch::new(format!("c{i}"), *h))
                    .collect();
                let r = color_psychology(&swatches, Some($ind));
                assert!(r.is_heuristic);
                assert_eq!(r.industry, Some($ind));
                assert_eq!(r.cultural_notes.len(), 4);
                assert!(!r.recommendations.is_empty());
                assert_eq!(
                    !r.tone_mismatches.is_empty(),
                    $expect_mismatch,
                    "industry={} mismatches={:?}",
                    $ind,
                    r.tone_mismatches
                );
            }
        )*
    };
}

industry_psych_tests! {
    psych_fintech_blue_ok => ColorIndustry::Fintech, ["#f8fafc", "#0f172a", "#1d4ed8"], false;
    psych_fintech_no_blue_green_mismatch => ColorIndustry::Fintech, ["#f8fafc", "#0f172a", "#b45309"], true;
    psych_fintech_neon_mismatch => ColorIndustry::Fintech, ["#f8fafc", "#0f172a", "#0000ff"], true;
    psych_clinical_calm_ok => ColorIndustry::Clinical, ["#f8fafc", "#0f172a", "#0e7490"], false;
    psych_clinical_red_mismatch => ColorIndustry::Clinical, ["#f8fafc", "#0f172a", "#ff0000"], true;
    psych_clinical_dark_mismatch => ColorIndustry::Clinical, ["#020617", "#0f172a", "#1e293b"], true;
    psych_luxury_restrained_ok => ColorIndustry::LuxuryEditorial, ["#fafaf9", "#1c1917", "#78716c"], false;
    psych_luxury_neon_mismatch => ColorIndustry::LuxuryEditorial, ["#fafaf9", "#1c1917", "#00ff88"], true;
    psych_playful_bright_ok => ColorIndustry::PlayfulConsumer, ["#fffbeb", "#1e1b4b", "#f97316"], false;
    psych_playful_mono_mismatch => ColorIndustry::PlayfulConsumer, ["#f8fafc", "#64748b", "#0f172a"], true;
    psych_devtool_slate_ok => ColorIndustry::DevtoolPrecision, ["#0f172a", "#e2e8f0", "#38bdf8"], false;
    psych_devtool_neon_mismatch => ColorIndustry::DevtoolPrecision, ["#0f172a", "#e2e8f0", "#ff00ff"], true;
}

// ============================================================================
// 5. colors::harmony — ALL 6 schemes incl. Monochromatic
// ============================================================================

macro_rules! harmony_scheme_tests {
    ($($name:ident => $base:expr, $scheme:expr, $expected_len:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let report = harmony($base, $scheme).expect("valid harmony");
                assert_eq!(report.scheme, $scheme);
                assert_eq!(report.colors.len(), $expected_len);
                let expected_base = rgb_to_hex(parse_color($base).unwrap());
                assert_eq!(report.base, expected_base);
            }
        )*
    };
}

harmony_scheme_tests! {
    harmony_comp_blue => "#2563eb", HarmonyScheme::Complementary, 2;
    harmony_triadic_blue => "#2563eb", HarmonyScheme::Triadic, 3;
    harmony_analog_blue => "#2563eb", HarmonyScheme::Analogous, 3;
    harmony_split_blue => "#2563eb", HarmonyScheme::SplitComplementary, 3;
    harmony_tetradic_blue => "#2563eb", HarmonyScheme::Tetradic, 4;
    harmony_mono_blue => "#2563eb", HarmonyScheme::Monochromatic, 5;
    harmony_comp_red => "#dc2626", HarmonyScheme::Complementary, 2;
    harmony_triadic_green => "#16a34a", HarmonyScheme::Triadic, 3;
    harmony_analog_amber => "#f59e0b", HarmonyScheme::Analogous, 3;
    harmony_split_violet => "#7c3aed", HarmonyScheme::SplitComplementary, 3;
    harmony_tetradic_teal => "#0d9488", HarmonyScheme::Tetradic, 4;
    harmony_mono_emerald => "#059669", HarmonyScheme::Monochromatic, 5;
    harmony_mono_black => "#000000", HarmonyScheme::Monochromatic, 5;
    harmony_mono_white => "#ffffff", HarmonyScheme::Monochromatic, 5;
    harmony_mono_gray => "#808080", HarmonyScheme::Monochromatic, 5;
    harmony_comp_black => "#000000", HarmonyScheme::Complementary, 2;
    harmony_tetradic_magenta => "#ff00ff", HarmonyScheme::Tetradic, 4;
    harmony_analog_cyan => "#00ffff", HarmonyScheme::Analogous, 3;
}

#[test]
fn harmony_monochromatic_spreads_lightness_monotonically() {
    let report = harmony("#2563eb", HarmonyScheme::Monochromatic).unwrap();
    let ls: Vec<f64> = report
        .colors
        .iter()
        .map(|c| rgb_to_oklch(c.rgb).l)
        .collect();
    assert_eq!(ls.len(), 5);
    for pair in ls.windows(2) {
        assert!(pair[0] <= pair[1] + 1e-3, "expected ascending L: {:?}", ls);
    }
    assert!(ls[4] - ls[0] > 0.35);
}

macro_rules! harmony_parse_tests {
    ($($name:ident => $raw:expr, $expected:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(HarmonyScheme::parse_loose($raw), $expected);
            }
        )*
    };
}

harmony_parse_tests! {
    hparse_comp => "comp", Some(HarmonyScheme::Complementary);
    hparse_triad => "triad", Some(HarmonyScheme::Triadic);
    hparse_analog => "analog", Some(HarmonyScheme::Analogous);
    hparse_split => "split_comp", Some(HarmonyScheme::SplitComplementary);
    hparse_tetrad => "square", Some(HarmonyScheme::Tetradic);
    hparse_mono => "mono", Some(HarmonyScheme::Monochromatic);
    hparse_invalid => "neon", None;
}

// ============================================================================
// 6. fonts::grade — grade_typography matrix
// ============================================================================

#[test]
fn typo_baseline_good_scores_a() {
    let r = grade_typography(&default_typo_input());
    assert!(r.score >= 95, "score={}", r.score);
    assert_eq!(r.grade, "A");
    assert_eq!(r.closest_scale_ratio, Some(TypeScaleRatio::MajorThird));
}

macro_rules! typo_weight_budget_tests {
    ($($name:ident => [$($w:expr),+], $expected_sev:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let mut inp = default_typo_input();
                inp.weights_used = vec![$($w),+];
                let r = grade_typography(&inp);
                let found = r.findings.iter().find(|f| f.rule_id == "TYPE-WEIGHT-BUDGET");
                match $expected_sev {
                    Some(sev) => assert_eq!(found.map(|f| f.severity.as_str()), Some(sev)),
                    None => assert!(found.is_none(), "unexpected weight finding"),
                }
            }
        )*
    };
}

typo_weight_budget_tests! {
    typo_weights_2_ok => [400, 700], None;
    typo_weights_4_ok => [400, 500, 600, 700], None;
    typo_weights_5_warn => [300, 400, 500, 600, 700], Some("warn");
    typo_weights_6_warn => [200, 300, 400, 500, 600, 700], Some("warn");
    typo_weights_7_fail => [100, 200, 300, 400, 500, 600, 700], Some("fail");
    typo_weights_dedup_ok => [400, 400, 700, 700, 700], None;
}

macro_rules! typo_line_height_tests {
    ($($name:ident => $lh:expr, $expect_warn:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let mut inp = default_typo_input();
                inp.line_height = $lh;
                let r = grade_typography(&inp);
                assert_eq!(
                    r.findings.iter().any(|f| f.rule_id == "TYPE-LINE-HEIGHT"),
                    $expect_warn
                );
            }
        )*
    };
}

typo_line_height_tests! {
    typo_lh_1_0_warn => 1.0, true;
    typo_lh_1_39_warn => 1.39, true;
    typo_lh_1_4_ok => 1.4, false;
    typo_lh_1_6_ok => 1.6, false;
    typo_lh_1_8_ok => 1.8, false;
    typo_lh_1_81_warn => 1.81, true;
    typo_lh_2_2_warn => 2.2, true;
}

macro_rules! typo_measure_tests {
    ($($name:ident => $m:expr, $expect_warn:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let mut inp = default_typo_input();
                inp.measure_chars = $m;
                let r = grade_typography(&inp);
                assert_eq!(
                    r.findings.iter().any(|f| f.rule_id == "TYPE-MEASURE"),
                    $expect_warn
                );
            }
        )*
    };
}

typo_measure_tests! {
    typo_measure_30_warn => 30, true;
    typo_measure_44_warn => 44, true;
    typo_measure_45_ok => 45, false;
    typo_measure_65_ok => 65, false;
    typo_measure_75_ok => 75, false;
    typo_measure_76_warn => 76, true;
    typo_measure_110_warn => 110, true;
}

macro_rules! typo_body_size_tests {
    ($($name:ident => $px:expr, $expected_sev:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let mut inp = default_typo_input();
                inp.body_px = $px;
                inp.heading_px = $px * 2.0;
                let r = grade_typography(&inp);
                let found = r.findings.iter().find(|f| f.rule_id == "TYPE-BODY-SIZE");
                match $expected_sev {
                    Some(sev) => assert_eq!(found.map(|f| f.severity.as_str()), Some(sev)),
                    None => assert!(found.is_none()),
                }
            }
        )*
    };
}

typo_body_size_tests! {
    typo_body_10_fail => 10.0, Some("fail");
    typo_body_13_9_fail => 13.9, Some("fail");
    typo_body_14_warn => 14.0, Some("warn");
    typo_body_15_9_warn => 15.9, Some("warn");
    typo_body_16_ok => 16.0, None;
    typo_body_18_ok => 18.0, None;
}

macro_rules! typo_heading_jump_tests {
    ($($name:ident => $hpx:expr, $expected_sev:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let mut inp = default_typo_input();
                inp.body_px = 16.0;
                inp.heading_px = $hpx;
                let r = grade_typography(&inp);
                let found = r.findings.iter().find(|f| f.rule_id == "TYPE-HEADING-JUMP");
                match $expected_sev {
                    Some(sev) => assert_eq!(found.map(|f| f.severity.as_str()), Some(sev)),
                    None => assert!(found.is_none()),
                }
            }
        )*
    };
}

typo_heading_jump_tests! {
    typo_jump_1_0_fail => 16.0, Some("fail");
    typo_jump_1_24_fail => 19.84, Some("fail");
    typo_jump_1_25_warn => 20.0, Some("warn");
    typo_jump_1_49_warn => 23.84, Some("warn");
    typo_jump_1_5_ok => 24.0, None;
    typo_jump_2_5_ok => 40.0, None;
}

#[test]
fn typo_fallback_stack_missing_generic_warns() {
    let mut inp = default_typo_input();
    inp.fallback_stack = vec!["MyCustomFont".to_string(), "AnotherFont".to_string()];
    let r = grade_typography(&inp);
    assert!(
        r.findings
            .iter()
            .any(|f| f.rule_id == "TYPE-FALLBACK-STACK")
    );
}

#[test]
fn typo_inconsistent_scale_warns() {
    let mut inp = default_typo_input();
    inp.scale_sizes_px = vec![12.0, 13.0, 42.0];
    let r = grade_typography(&inp);
    assert!(
        r.findings
            .iter()
            .any(|f| f.rule_id == "TYPE-SCALE-CONSISTENCY")
    );
}

// ============================================================================
// 7. fonts::grade — font_psychology matrix
// ============================================================================

macro_rules! font_psych_tests {
    ($($name:ident => $h:expr, $b:expr, $m:expr, $fit:expr, $expect_clash:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let r = font_psychology($h, $b, $m);
                assert!(r.is_heuristic);
                assert_eq!(r.pairing_fit, $fit, "h={} b={}", $h, $b);
                assert_eq!(!r.clash_notes.is_empty(), $expect_clash);
            }
        )*
    };
}

font_psych_tests! {
    fpsych_playfair_inter_strong => "Playfair Display", "Inter", Some("JetBrains Mono"), "strong", false;
    fpsych_jakarta_inter_strong => "Plus Jakarta Sans", "Inter", None, "strong", false;
    fpsych_same_family_balanced => "Inter", "Inter", None, "balanced", false;
    fpsych_double_mono_tension => "JetBrains Mono", "Space Mono", None, "tension", true;
    fpsych_double_display_tension => "Clash Display", "Silkscreen", None, "tension", true;
    fpsych_unknown_serif_sans_strong => "Mystery Serif", "Mystery Sans", None, "strong", false;
    fpsych_unknown_pair_balanced => "FooFont", "BarFont", None, "balanced", false;
    fpsych_unknown_mono_pair_tension => "Alpha Mono", "Beta Code", None, "tension", true;
}

// ============================================================================
// 8. design::grade & MotionDna detection matrix
// ============================================================================

#[test]
fn design_grade_detects_dark_tokens_and_high_score() {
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
    </style></head><body><h1>Title</h1></body></html>
    "#;
    let spec = extract_static_design("https://example.dev", html);
    let report = grade_design(&spec);
    assert!(report.overall_score >= 70);
    assert!(report.dark_mode_parity.has_dark_tokens);
    assert_eq!(report.url, "https://example.dev");
}

#[test]
fn design_grade_flags_missing_dark_tokens() {
    let html = r#"
    <html><head><style>
        :root { --color-bg: #f8fafc; --color-text: #0f172a; }
        body { font-size: 16px; line-height: 1.5; }
    </style></head><body><p>Text</p></body></html>
    "#;
    let spec = extract_static_design("https://example.dev", html);
    let report = grade_design(&spec);
    assert!(!report.dark_mode_parity.has_dark_tokens);
    assert!(!report.dark_mode_parity.parity_hints.is_empty());
}

#[test]
fn motion_dna_detects_keyframes_easings_scroll_view_and_reduced_motion() {
    let html = r#"
    <html><head><style>
        @keyframes fadeUp { from { opacity: 0; } to { opacity: 1; } }
        .hero {
            animation: fadeUp 0.6s cubic-bezier(0.22, 1, 0.36, 1) forwards;
            transition: transform 200ms linear(0, 0.5, 1);
            scroll-timeline-name: --hero-scroll;
            view-transition-name: hero-card;
        }
        @media (prefers-reduced-motion: reduce) {
            .hero { animation: none; }
        }
    </style></head><body><div class="hero"></div></body></html>
    "#;
    let spec = extract_static_design("https://motion.dev", html);
    let dna = &spec.motion_dna;
    assert!(dna.animations.iter().any(|a| a.contains("fadeUp")));
    assert!(dna.easings.iter().any(|e| e.starts_with("cubic-bezier(")));
    assert!(dna.easings.iter().any(|e| e.starts_with("linear(")));
    assert!(!dna.scroll_timelines.is_empty());
    assert!(dna.view_transitions.iter().any(|v| v == "hero-card"));
    assert!(dna.prefers_reduced_motion);
}

macro_rules! motion_library_tests {
    ($($name:ident => $marker:expr, $expected_lib:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let html = format!("<html><body>{}</body></html>", $marker);
                let spec = extract_static_design("https://lib.dev", &html);
                assert!(
                    spec.motion_dna.libraries.iter().any(|l| l == $expected_lib),
                    "expected {} in {:?}",
                    $expected_lib,
                    spec.motion_dna.libraries
                );
            }
        )*
    };
}

motion_library_tests! {
    motion_lib_gsap => "<script src='gsap.min.js'></script>", "gsap";
    motion_lib_scrolltrigger => "/* ScrollTrigger */", "gsap";
    motion_lib_framer => "<div data-framer-appear-id='abc'></div>", "framer-motion";
    motion_lib_lottie => "<script src='dotlottie.js'></script>", "lottie";
    motion_lib_lenis => "<script src='lenis.min.js'></script>", "lenis";
    motion_lib_aos => "<div data-aos='fade-up'></div>", "aos";
    motion_lib_swiper => "<div class='swiper'></div>", "swiper";
    motion_lib_three => "<script src='three.min.js'></script>", "three";
    motion_lib_animejs => "<script src='anime.min.js'></script>", "animejs";
    motion_lib_rive => "<script src='rive.wasm'></script>", "rive";
}

// ============================================================================
// 9. ui::icons — URL builders, validation, host spoofing & attribution
// ============================================================================

macro_rules! iconify_svg_ok_tests {
    ($($name:ident => $prefix:expr, $icon:expr, $expected:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(build_iconify_svg_url($prefix, $icon).unwrap(), $expected);
            }
        )*
    };
}

iconify_svg_ok_tests! {
    iconify_svg_lucide_arrow => "lucide", "arrow-right", "https://api.iconify.design/lucide/arrow-right.svg";
    iconify_svg_mdi_home => "MDI", "HOME_OUTLINE", "https://api.iconify.design/mdi/home_outline.svg";
    iconify_svg_digits => "fa6-solid", "123-check", "https://api.iconify.design/fa6-solid/123-check.svg";
}

macro_rules! iconify_svg_err_tests {
    ($($name:ident => $prefix:expr, $icon:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert!(build_iconify_svg_url($prefix, $icon).is_err());
            }
        )*
    };
}

iconify_svg_err_tests! {
    iconify_svg_err_empty_prefix => "", "arrow";
    iconify_svg_err_empty_name => "lucide", "";
    iconify_svg_err_traversal => "../etc", "passwd";
    iconify_svg_err_slash_name => "lucide", "a/b";
    iconify_svg_err_space_name => "lucide", "arrow right";
    iconify_svg_err_query_inject => "lucide", "arrow?x=1";
    iconify_svg_err_over_64 => "lucide", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
}

#[test]
fn iconify_search_clamps_limit_and_validates_query() {
    let mut low = IconifySearchQuery::new("check");
    low.limit = 0;
    assert!(build_iconify_search_url(&low).unwrap().contains("limit=1"));

    let mut high = IconifySearchQuery::new("check");
    high.limit = 9999;
    assert!(
        build_iconify_search_url(&high)
            .unwrap()
            .contains("limit=999")
    );

    assert!(matches!(
        build_iconify_search_url(&IconifySearchQuery::new("   ")),
        Err(IconError::EmptyQuery)
    ));
}

macro_rules! host_spoof_iconify_tests {
    ($($name:ident => $url:expr, $expect_ok:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(validate_iconify_url($url).is_ok(), $expect_ok, "url={}", $url);
            }
        )*
    };
}

host_spoof_iconify_tests! {
    iconify_host_valid => "https://api.iconify.design/search?query=home", true;
    iconify_host_http_rejected => "http://api.iconify.design/search?query=home", false;
    iconify_host_evil_suffix => "https://api.iconify.design.evil.com/search", false;
    iconify_host_evil_prefix => "https://evil-api.iconify.design/search", false;
    iconify_host_userinfo_spoof => "https://api.iconify.design@evil.com/search", false;
    iconify_host_subdomain => "https://sub.api.iconify.design/search", false;
    iconify_host_malformed => "not-a-url", false;
}

macro_rules! host_spoof_commons_tests {
    ($($name:ident => $url:expr, $expect_ok:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(validate_commons_url($url).is_ok(), $expect_ok, "url={}", $url);
            }
        )*
    };
}

host_spoof_commons_tests! {
    commons_host_api_valid => "https://commons.wikimedia.org/w/api.php?action=query", true;
    commons_host_upload_valid => "https://upload.wikimedia.org/wikipedia/commons/a/a0/Test.svg", true;
    commons_host_http_rejected => "http://commons.wikimedia.org/w/api.php", false;
    commons_host_evil_suffix => "https://commons.wikimedia.org.evil.com/a.svg", false;
    commons_host_evil_prefix => "https://fake-commons.wikimedia.org/a.svg", false;
    commons_host_userinfo_spoof => "https://commons.wikimedia.org@evil.com/a.svg", false;
}

#[test]
fn commons_search_clamps_limit_and_rejects_empty() {
    assert!(
        build_commons_search_url("rust", 0)
            .unwrap()
            .contains("gsrlimit=1")
    );
    assert!(
        build_commons_search_url("rust", 120)
            .unwrap()
            .contains("gsrlimit=50")
    );
    assert!(matches!(
        build_commons_search_url("", 5),
        Err(IconError::EmptyQuery)
    ));
}

#[test]
fn commons_attribution_formats_with_and_without_license_url() {
    let a = format_commons_attribution(
        "Ferris",
        "Rustacean",
        "CC0",
        None,
        "https://commons.wikimedia.org/wiki/File:Ferris.svg",
    );
    assert!(a.license_url.is_none());
    assert!(a.attribution_text.contains("\"Ferris\" by Rustacean"));
    assert!(a.attribution_text.contains("CC0"));

    let b = format_commons_attribution(
        "Logo",
        "Org",
        "CC BY-SA 4.0",
        Some("https://creativecommons.org/licenses/by-sa/4.0/".to_string()),
        "https://commons.wikimedia.org/wiki/File:Logo.svg",
    );
    assert!(b.license_url.is_some());
    assert!(b.attribution_text.contains("CC BY-SA 4.0"));
}

// ============================================================================
// 10. docs::openapi — UTF-8 multibyte boundary safety
// ============================================================================

macro_rules! openapi_utf8_boundary_tests {
    ($($name:ident => $pad_len:expr, $ch:expr, $openapi_before:expr, $expect:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let mut doc = if $openapi_before {
                    "openapi: 3.1.0\n".to_string()
                } else {
                    String::new()
                };
                while doc.len() < $pad_len {
                    doc.push('a');
                }
                doc.push($ch);
                if !$openapi_before {
                    doc.push_str("\nopenapi: 3.1.0");
                }
                assert_eq!(
                    is_openapi_spec(&doc, "spec.yaml", "application/yaml"),
                    $expect
                );
            }
        )*
    };
}

openapi_utf8_boundary_tests! {
    openapi_utf8_2byte_after_straddle => 2047, 'é', false, false;
    openapi_utf8_2byte_before_straddle => 2047, 'é', true, true;
    openapi_utf8_3byte_after_straddle => 2047, '中', false, false;
    openapi_utf8_3byte_before_straddle => 2046, '€', true, true;
    openapi_utf8_4byte_after_straddle => 2047, '🚀', false, false;
    openapi_utf8_4byte_before_straddle => 2045, '🚀', true, true;
}

#[test]
fn openapi_to_markdown_preserves_multibyte_utf8() {
    let spec = r#"{
        "openapi": "3.1.0",
        "info": { "title": "Café API ☕", "version": "1.0.0", "description": "日本語 & naïve résumé" },
        "paths": {
            "/menu": {
                "get": {
                    "summary": "List entrées",
                    "responses": { "200": { "description": "Succès 🎉" } }
                }
            }
        }
    }"#;
    let md = openapi_to_markdown(spec).unwrap();
    assert!(md.contains("Café API ☕"));
    assert!(md.contains("日本語 & naïve résumé"));
    assert!(md.contains("List entrées"));
    assert!(md.contains("Succès 🎉"));
}

// ============================================================================
// 11. Extended coverage matrix (APCA, harmony hues, TypeScale, OpenAPI, icons)
// ============================================================================

macro_rules! apca_level_tests {
    ($($name:ident => $fg:expr, $bg:expr, $expected_level:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let swatches = vec![
                    PaletteSwatch::new("bg", $bg).with_role("background"),
                    PaletteSwatch::new("fg", $fg).with_role("text"),
                ];
                let report = grade_palette(&swatches);
                assert_eq!(report.apca_checks[0].level, $expected_level, "fg={} bg={} lc={}", $fg, $bg, report.apca_checks[0].abs_lc);
            }
        )*
    };
}

apca_level_tests! {
    apca_level_aaa_fluent_dark_on_light => "#111827", "#f8fafc", "AAA/Fluent";
    apca_level_aaa_fluent_light_on_dark => "#f8fafc", "#0f172a", "AAA/Fluent";
    apca_level_body_slate_on_white => "#334155", "#ffffff", "AAA/Fluent";
    apca_level_body_min_mid_slate => "#475569", "#f8fafc", "Body";
    apca_level_large_gray => "#64748b", "#f8fafc", "Body Min";
    apca_level_fail_low_contrast => "#cbd5e1", "#f8fafc", "Fail";
}

macro_rules! oklch_fix_extended_tests {
    ($($name:ident => $fg:expr, $bg:expr, $target:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let fix = suggest_oklch_wcag_fix($fg, $bg, $target).expect("valid fix");
                assert!(
                    fix.achieved_ratio >= $target,
                    "fg={} bg={} target={} achieved={}",
                    $fg,
                    $bg,
                    $target,
                    fix.achieved_ratio
                );
                assert!(fix.fixed_hex.starts_with('#') && fix.fixed_hex.len() == 7);
            }
        )*
    };
}

oklch_fix_extended_tests! {
    oklch_fix_ext_emerald_on_white_aa => "#6ee7b7", "#ffffff", 4.5;
    oklch_fix_ext_amber_on_white_aa => "#fcd34d", "#ffffff", 4.5;
    oklch_fix_ext_rose_on_white_aaa => "#fda4af", "#ffffff", 7.0;
    oklch_fix_ext_indigo_on_dark_aa => "#312e81", "#0f172a", 4.5;
    oklch_fix_ext_cyan_on_dark_aaa => "#083344", "#020617", 7.0;
    oklch_fix_ext_violet_on_cream_large => "#c4b5fd", "#fafaf9", 3.0;
    oklch_fix_ext_neutral_on_white_10 => "#d4d4d8", "#ffffff", 10.0;
    oklch_fix_ext_charcoal_on_black_aa => "#27272a", "#000000", 4.5;
}

macro_rules! harmony_full_hue_tests {
    ($($name:ident => $base:expr, $scheme:expr, $expected_len:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let report = harmony($base, $scheme).expect("valid harmony");
                assert_eq!(report.colors.len(), $expected_len);
                assert_eq!(report.scheme, $scheme);
                for c in &report.colors {
                    assert!(c.hex.starts_with('#') && c.hex.len() == 7);
                    assert!(c.relative_luminance >= 0.0 && c.relative_luminance <= 1.0);
                }
            }
        )*
    };
}

harmony_full_hue_tests! {
    hmat_coral_comp => "#f97316", HarmonyScheme::Complementary, 2;
    hmat_coral_triad => "#f97316", HarmonyScheme::Triadic, 3;
    hmat_coral_analog => "#f97316", HarmonyScheme::Analogous, 3;
    hmat_coral_split => "#f97316", HarmonyScheme::SplitComplementary, 3;
    hmat_coral_tetrad => "#f97316", HarmonyScheme::Tetradic, 4;
    hmat_coral_mono => "#f97316", HarmonyScheme::Monochromatic, 5;
    hmat_rose_comp => "#e11d48", HarmonyScheme::Complementary, 2;
    hmat_rose_triad => "#e11d48", HarmonyScheme::Triadic, 3;
    hmat_rose_analog => "#e11d48", HarmonyScheme::Analogous, 3;
    hmat_rose_split => "#e11d48", HarmonyScheme::SplitComplementary, 3;
    hmat_rose_tetrad => "#e11d48", HarmonyScheme::Tetradic, 4;
    hmat_rose_mono => "#e11d48", HarmonyScheme::Monochromatic, 5;
    hmat_indigo_comp => "#4f46e5", HarmonyScheme::Complementary, 2;
    hmat_indigo_triad => "#4f46e5", HarmonyScheme::Triadic, 3;
    hmat_indigo_analog => "#4f46e5", HarmonyScheme::Analogous, 3;
    hmat_indigo_split => "#4f46e5", HarmonyScheme::SplitComplementary, 3;
    hmat_indigo_tetrad => "#4f46e5", HarmonyScheme::Tetradic, 4;
    hmat_indigo_mono => "#4f46e5", HarmonyScheme::Monochromatic, 5;
    hmat_lime_comp => "#84cc16", HarmonyScheme::Complementary, 2;
    hmat_lime_triad => "#84cc16", HarmonyScheme::Triadic, 3;
    hmat_lime_analog => "#84cc16", HarmonyScheme::Analogous, 3;
    hmat_lime_split => "#84cc16", HarmonyScheme::SplitComplementary, 3;
    hmat_lime_tetrad => "#84cc16", HarmonyScheme::Tetradic, 4;
    hmat_lime_mono => "#84cc16", HarmonyScheme::Monochromatic, 5;
}

macro_rules! typo_scale_ratio_tests {
    ($($name:ident => $ratio:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let r = $ratio.value();
                let mut inp = default_typo_input();
                inp.scale_sizes_px = vec![16.0, 16.0 * r, 16.0 * r * r, 16.0 * r * r * r];
                let report = grade_typography(&inp);
                assert_eq!(report.closest_scale_ratio, Some($ratio));
                assert!(!report.findings.iter().any(|f| f.rule_id == "TYPE-SCALE-CONSISTENCY"));
            }
        )*
    };
}

typo_scale_ratio_tests! {
    typo_scale_minor_second => TypeScaleRatio::MinorSecond;
    typo_scale_major_second => TypeScaleRatio::MajorSecond;
    typo_scale_minor_third => TypeScaleRatio::MinorThird;
    typo_scale_major_third => TypeScaleRatio::MajorThird;
    typo_scale_perfect_fourth => TypeScaleRatio::PerfectFourth;
    typo_scale_augmented_fourth => TypeScaleRatio::AugmentedFourth;
    typo_scale_perfect_fifth => TypeScaleRatio::PerfectFifth;
    typo_scale_golden_ratio => TypeScaleRatio::GoldenRatio;
}

macro_rules! typo_family_count_tests {
    ($($name:ident => $h:expr, $b:expr, $m:expr, $expect_fail:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let mut inp = default_typo_input();
                inp.heading_family = $h.to_string();
                inp.body_family = $b.to_string();
                inp.mono_family = $m.map(str::to_string);
                let report = grade_typography(&inp);
                assert_eq!(
                    report.findings.iter().any(|f| f.rule_id == "TYPE-FAMILY-COUNT"),
                    $expect_fail
                );
            }
        )*
    };
}

typo_family_count_tests! {
    typo_families_1_ok => "Inter", "Inter", None, false;
    typo_families_2_ok => "Plus Jakarta Sans", "Inter", None, false;
    typo_families_3_ok => "Plus Jakarta Sans", "Inter", Some("JetBrains Mono"), false;
    typo_families_3_dedup_mono_empty => "Plus Jakarta Sans", "Inter", Some(""), false;
}

#[test]
fn design_grade_handles_rem_font_sizes_and_percentage_line_height() {
    let html = r#"
    <html><head><style>
        :root {
            --color-bg: #f8fafc;
            --color-text: #0f172a;
            --color-primary: #1d4ed8;
            --dark-surface: #0f172a;
        }
        body { font-family: Inter, sans-serif; font-size: 1rem; line-height: 155%; }
        h1 { font-family: "Plus Jakarta Sans", sans-serif; font-size: 2.25rem; font-weight: 700; }
    </style></head><body><h1>Rem Test</h1></body></html>
    "#;
    let spec = extract_static_design("https://rem.dev", html);
    let report = grade_design(&spec);
    assert!(report.overall_score >= 65, "score={}", report.overall_score);
    assert!(report.dark_mode_parity.has_dark_tokens);
}

macro_rules! iconify_prefix_validation_tests {
    ($($name:ident => $prefix:expr, $expect_ok:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let mut q = IconifySearchQuery::new("star");
                q.prefixes = vec![$prefix.to_string()];
                assert_eq!(build_iconify_search_url(&q).is_ok(), $expect_ok);
            }
        )*
    };
}

iconify_prefix_validation_tests! {
    icon_prefix_lucide_ok => "lucide", true;
    icon_prefix_mdi_ok => "mdi", true;
    icon_prefix_heroicons_ok => "heroicons-outline", true;
    icon_prefix_underscore_ok => "my_icons", true;
    icon_prefix_upper_normalized_ok => "TABLER", true;
    icon_prefix_empty_err => "", false;
    icon_prefix_space_err => "my icons", false;
    icon_prefix_slash_err => "a/b", false;
    icon_prefix_dot_err => "a.b", false;
    icon_prefix_colon_err => "lucide:home", false;
    icon_prefix_comma_err => "lucide,mdi", false;
}

macro_rules! openapi_detection_matrix_tests {
    ($($name:ident => $body:expr, $path:expr, $ct:expr, $expect:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(is_openapi_spec($body, $path, $ct), $expect);
            }
        )*
    };
}

openapi_detection_matrix_tests! {
    oapi_det_json_openapi => r#"{"openapi":"3.1.0"}"#, "api.json", "application/json", true;
    oapi_det_json_swagger => r#"{"swagger":"2.0"}"#, "swagger.json", "application/json", true;
    oapi_det_yaml_openapi => "openapi: 3.0.3\ninfo:\n  title: X", "openapi.yaml", "text/plain", true;
    oapi_det_yml_swagger => "swagger: '2.0'\ninfo:\n  title: X", "api.yml", "text/plain", true;
    oapi_det_ct_openapi => r#"{"openapi":"3.1.0"}"#, "docs", "application/vnd.oai.openapi+json", true;
    oapi_det_query_stripped => r#"{"openapi":"3.1.0"}"#, "api.json?v=1#top", "text/plain", true;
    oapi_det_html_rejected => "<html>openapi: 3.1.0</html>", "index.html", "text/html", false;
    oapi_det_plain_txt_rejected => "openapi: 3.1.0", "notes.txt", "text/plain", false;
    oapi_det_json_without_key => r#"{"name":"pkg","version":"1.0.0"}"#, "package.json", "application/json", false;
    oapi_det_empty_json => "{}", "empty.json", "application/json", false;
}

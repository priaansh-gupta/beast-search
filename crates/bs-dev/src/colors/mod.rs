//! Pure-Rust color engineering toolkit (zero external runtime dependencies, zero API keys).
//!
//! Provides exact sRGB / linear RGB / HSL / OKLab / OKLCH conversions, WCAG 2.1 contrast
//! checks, perceptual Delta-E diffs (OKLab + CIE76), OKLCH color harmonies, perceptual
//! OKLab mixing, Tailwind-style 11-step (`50`..`950`) shade scales, and curated palettes.

pub mod grade;
pub mod palette_extract;
pub mod theme;

use std::fmt;
use std::path::Path;
use std::sync::LazyLock;

use bs_core::overlay::{OverlayDiagnostic, OverlayEntry, load_overlay_dir, resolve_sources_dir};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use crate::design::references::mdn_bcd_url;
pub use grade::{
    ApcaCheck, ColorIndustry, ColorPsychologyReport, CulturalNote, CvdPairIssue, GradeLetter,
    GradeRuleFinding, GradeSeverity, OklchFixSuggestion, PaletteGradeReport, PaletteSwatch,
    color_psychology, grade_palette, suggest_oklch_wcag_fix,
};
pub use palette_extract::{
    ExtractedPalette, ExtractedSwatch, ImageExtractError, extract_palette_from_bytes,
    extract_palette_from_file, extract_palette_from_rgb,
};
pub use theme::{AccessiblePair, ShadcnTheme, accessible_palette_combinations, emit_shadcn_theme};

/// Error returned when parsing a color string fails.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ColorError {
    #[error(
        "invalid color format: '{0}' (expected hex like #2563eb, rgb(...), hsl(...), or oklch(...))"
    )]
    InvalidFormat(String),
}

/// 8-bit sRGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn to_hex(self) -> String {
        rgb_to_hex(self)
    }
}

/// Cylindrical HSL representation (`h` in `[0, 360)`, `s` and `l` in `[0, 100]`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Hsl {
    pub h: f64,
    pub s: f64,
    pub l: f64,
}

/// Perceptual OKLab representation (`l` in `[0, 1]`, `a` and `b` roughly in `[-0.4, 0.4]`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OkLab {
    pub l: f64,
    pub a: f64,
    pub b: f64,
}

/// Cylindrical OKLCH representation (`l` in `[0, 1]`, `c` >= 0, `h` in `[0, 360)`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OkLch {
    pub l: f64,
    pub c: f64,
    pub h: f64,
}

/// Complete multi-space conversion output for a single color.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColorConversion {
    pub hex: String,
    pub rgb: Rgb,
    pub rgb_css: String,
    pub hsl: Hsl,
    pub hsl_css: String,
    pub oklab: OkLab,
    pub oklch: OkLch,
    pub oklch_css: String,
    pub relative_luminance: f64,
}

/// WCAG 2.1 contrast evaluation result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContrastReport {
    pub foreground: String,
    pub background: String,
    pub ratio: f64,
    pub aa_normal: bool,
    pub aa_large: bool,
    pub aaa_normal: bool,
    pub aaa_large: bool,
    pub grade: String,
}

/// Perceptual color difference metrics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColorDiffReport {
    pub color_a: String,
    pub color_b: String,
    pub oklab_delta_e: f64,
    pub cie76_delta_e: f64,
    pub rating: String,
}

/// Supported geometric harmony schemes (computed in perceptual OKLCH hue space).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HarmonyScheme {
    Complementary,
    Triadic,
    Analogous,
    SplitComplementary,
    Tetradic,
    Monochromatic,
}

impl HarmonyScheme {
    /// Parse a harmony scheme name loosely.
    pub fn parse_loose(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "complementary" | "complement" | "comp" => Some(Self::Complementary),
            "triadic" | "triad" => Some(Self::Triadic),
            "analogous" | "analog" => Some(Self::Analogous),
            "split-complementary" | "split" | "split-comp" => Some(Self::SplitComplementary),
            "tetradic" | "square" | "tetrad" => Some(Self::Tetradic),
            "monochromatic" | "mono" => Some(Self::Monochromatic),
            _ => None,
        }
    }

    /// Hue angle offsets in degrees for this harmony scheme.
    pub fn angles(self) -> &'static [f64] {
        match self {
            Self::Complementary => &[0.0, 180.0],
            Self::Triadic => &[0.0, 120.0, 240.0],
            Self::Analogous => &[-30.0, 0.0, 30.0],
            Self::SplitComplementary => &[0.0, 150.0, 210.0],
            Self::Tetradic => &[0.0, 90.0, 180.0, 270.0],
            Self::Monochromatic => &[0.0],
        }
    }
}

impl fmt::Display for HarmonyScheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Complementary => f.write_str("complementary"),
            Self::Triadic => f.write_str("triadic"),
            Self::Analogous => f.write_str("analogous"),
            Self::SplitComplementary => f.write_str("split-complementary"),
            Self::Tetradic => f.write_str("tetradic"),
            Self::Monochromatic => f.write_str("monochromatic"),
        }
    }
}

/// Generated harmony swatch list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarmonyReport {
    pub base: String,
    pub scheme: HarmonyScheme,
    pub colors: Vec<ColorConversion>,
}

/// Result of perceptually mixing two colors in OKLab space.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColorMixReport {
    pub color_a: String,
    pub color_b: String,
    pub ratio: f64,
    pub result: ColorConversion,
}

/// Single step in a Tailwind-style shade scale.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShadeStep {
    pub step: u16,
    pub hex: String,
    pub oklch_css: String,
    pub contrast_on_white: f64,
    pub contrast_on_black: f64,
}

/// 11-step (`50`..`950`) Tailwind-style shade scale generated in OKLCH.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShadeScale {
    pub base: String,
    pub steps: Vec<ShadeStep>,
}

/// Named swatch inside a curated palette.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteColor {
    pub role: String,
    pub name: String,
    pub hex: String,
}

/// Curated cohesive multi-color palette.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColorPalette {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub mood: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub colors: Vec<PaletteColor>,
}

impl OverlayEntry for ColorPalette {
    fn id(&self) -> &str {
        &self.id
    }
}

// ---------------------------------------------------------------------------
// Parsing & formatting helpers
// ---------------------------------------------------------------------------

/// Parse a color string in `#RGB`, `#RRGGBB`, `#RRGGBBAA`, `rgb(...)`, `hsl(...)`, or `oklch(...)` format.
pub fn parse_color(input: &str) -> Result<Rgb, ColorError> {
    let s = input.trim();
    if s.is_empty() {
        return Err(ColorError::InvalidFormat(input.to_string()));
    }

    if let Some(hex) = parse_hex(s) {
        return Ok(hex);
    }

    let lower = s.to_ascii_lowercase();
    if let Some(inner) = lower
        .strip_prefix("rgb(")
        .and_then(|v| v.strip_suffix(')'))
        .or_else(|| {
            lower
                .strip_prefix("rgba(")
                .and_then(|v| v.strip_suffix(')'))
        })
    {
        let parts: Vec<&str> = inner
            .split(|c: char| c == ',' || c == '/' || c.is_whitespace())
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() >= 3 {
            let r = parse_u8_channel(parts[0])?;
            let g = parse_u8_channel(parts[1])?;
            let b = parse_u8_channel(parts[2])?;
            return Ok(Rgb::new(r, g, b));
        }
    }

    if let Some(inner) = lower
        .strip_prefix("hsl(")
        .and_then(|v| v.strip_suffix(')'))
        .or_else(|| {
            lower
                .strip_prefix("hsla(")
                .and_then(|v| v.strip_suffix(')'))
        })
    {
        let parts: Vec<&str> = inner
            .split(|c: char| c == ',' || c == '/' || c.is_whitespace())
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() >= 3 {
            let h = parts[0]
                .trim_end_matches("deg")
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| ColorError::InvalidFormat(input.to_string()))?;
            let sat = parts[1]
                .trim_end_matches('%')
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| ColorError::InvalidFormat(input.to_string()))?;
            let lig = parts[2]
                .trim_end_matches('%')
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| ColorError::InvalidFormat(input.to_string()))?;
            return Ok(hsl_to_rgb(Hsl {
                h: h.rem_euclid(360.0),
                s: sat.clamp(0.0, 100.0),
                l: lig.clamp(0.0, 100.0),
            }));
        }
    }

    if let Some(inner) = lower
        .strip_prefix("oklch(")
        .and_then(|v| v.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner
            .split(|c: char| c == ',' || c == '/' || c.is_whitespace())
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() >= 3 {
            let l_raw = parts[0];
            let l = if let Some(pct) = l_raw.strip_suffix('%') {
                pct.parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| ColorError::InvalidFormat(input.to_string()))?
                    / 100.0
            } else {
                l_raw
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| ColorError::InvalidFormat(input.to_string()))?
            };
            let c = parts[1]
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| ColorError::InvalidFormat(input.to_string()))?;
            let h = parts[2]
                .trim_end_matches("deg")
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| ColorError::InvalidFormat(input.to_string()))?;
            return Ok(oklch_to_rgb(OkLch {
                l: l.clamp(0.0, 1.0),
                c: c.max(0.0),
                h: h.rem_euclid(360.0),
            }));
        }
    }

    Err(ColorError::InvalidFormat(input.to_string()))
}

fn parse_u8_channel(raw: &str) -> Result<u8, ColorError> {
    if let Some(pct) = raw.strip_suffix('%') {
        let v = pct
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| ColorError::InvalidFormat(raw.to_string()))?;
        return Ok((v.clamp(0.0, 100.0) * 2.55).round() as u8);
    }
    let v = raw
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| ColorError::InvalidFormat(raw.to_string()))?;
    Ok(v.clamp(0.0, 255.0).round() as u8)
}

fn parse_hex(s: &str) -> Option<Rgb> {
    let raw = s.strip_prefix('#').unwrap_or(s);
    if !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match raw.len() {
        3 => {
            let b = raw.as_bytes();
            let r = u8::from_str_radix(&format!("{}{}", b[0] as char, b[0] as char), 16).ok()?;
            let g = u8::from_str_radix(&format!("{}{}", b[1] as char, b[1] as char), 16).ok()?;
            let bl = u8::from_str_radix(&format!("{}{}", b[2] as char, b[2] as char), 16).ok()?;
            Some(Rgb::new(r, g, bl))
        }
        6 | 8 => {
            let r = u8::from_str_radix(&raw[0..2], 16).ok()?;
            let g = u8::from_str_radix(&raw[2..4], 16).ok()?;
            let b = u8::from_str_radix(&raw[4..6], 16).ok()?;
            Some(Rgb::new(r, g, b))
        }
        _ => None,
    }
}

/// Format an sRGB color as lowercase `#rrggbb`.
pub fn rgb_to_hex(rgb: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb.r, rgb.g, rgb.b)
}

// ---------------------------------------------------------------------------
// Core color-space math
// ---------------------------------------------------------------------------

#[inline]
fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(c: f64) -> f64 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

#[inline]
fn round_to(v: f64, decimals: u32) -> f64 {
    let factor = 10_f64.powi(decimals as i32);
    (v * factor).round() / factor
}

/// Convert sRGB to HSL (`h` in `[0, 360)`, `s` in `[0, 100]`, `l` in `[0, 100]`).
pub fn rgb_to_hsl(rgb: Rgb) -> Hsl {
    let r = rgb.r as f64 / 255.0;
    let g = rgb.g as f64 / 255.0;
    let b = rgb.b as f64 / 255.0;

    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let l = (max + min) * 0.5;

    if delta == 0.0 {
        return Hsl {
            h: 0.0,
            s: 0.0,
            l: round_to(l * 100.0, 2),
        };
    }

    let s = if l < 0.5 {
        delta / (max + min)
    } else {
        delta / (2.0 - max - min)
    };

    let h = if (max - r).abs() < f64::EPSILON {
        ((g - b) / delta).rem_euclid(6.0)
    } else if (max - g).abs() < f64::EPSILON {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    } * 60.0;

    Hsl {
        h: round_to(h.rem_euclid(360.0), 2),
        s: round_to(s * 100.0, 2),
        l: round_to(l * 100.0, 2),
    }
}

/// Convert HSL (`h` in `[0, 360)`, `s` and `l` in `[0, 100]`) to sRGB.
pub fn hsl_to_rgb(hsl: Hsl) -> Rgb {
    let h = hsl.h.rem_euclid(360.0);
    let s = (hsl.s / 100.0).clamp(0.0, 1.0);
    let l = (hsl.l / 100.0).clamp(0.0, 1.0);

    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = l - c * 0.5;

    let (r1, g1, b1) = match h {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };

    Rgb::new(
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

/// Convert sRGB to OKLab using Björn Ottosson's standard matrices.
pub fn rgb_to_oklab(rgb: Rgb) -> OkLab {
    let r = srgb_to_linear(rgb.r as f64 / 255.0);
    let g = srgb_to_linear(rgb.g as f64 / 255.0);
    let b = srgb_to_linear(rgb.b as f64 / 255.0);

    let l = 0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b;
    let m = 0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b;
    let s = 0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b;

    let l_ = l.cbrt();
    let m_ = m.cbrt();
    let s_ = s.cbrt();

    OkLab {
        l: 0.210_454_255_3 * l_ + 0.793_617_785_0 * m_ - 0.004_072_046_8 * s_,
        a: 1.977_998_495_1 * l_ - 2.428_592_205_0 * m_ + 0.450_593_709_9 * s_,
        b: 0.025_904_037_1 * l_ + 0.782_771_766_2 * m_ - 0.808_675_766_0 * s_,
    }
}

fn oklab_to_linear_srgb(lab: OkLab) -> (f64, f64, f64) {
    let l_ = lab.l + 0.396_337_777_4 * lab.a + 0.215_803_757_3 * lab.b;
    let m_ = lab.l - 0.105_561_345_8 * lab.a - 0.063_854_172_8 * lab.b;
    let s_ = lab.l - 0.089_484_177_5 * lab.a - 1.291_485_548_0 * lab.b;

    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;

    let r = 4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s;
    let g = -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s;
    let b = -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s;
    (r, g, b)
}

#[inline]
fn in_srgb_gamut(r: f64, g: f64, b: f64) -> bool {
    const EPS: f64 = 1e-6;
    (-EPS..=1.0 + EPS).contains(&r)
        && (-EPS..=1.0 + EPS).contains(&g)
        && (-EPS..=1.0 + EPS).contains(&b)
}

/// Convert OKLab to sRGB with clamping.
pub fn oklab_to_rgb(lab: OkLab) -> Rgb {
    let (r, g, b) = oklab_to_linear_srgb(lab);
    Rgb::new(
        (linear_to_srgb(r) * 255.0).round().clamp(0.0, 255.0) as u8,
        (linear_to_srgb(g) * 255.0).round().clamp(0.0, 255.0) as u8,
        (linear_to_srgb(b) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

/// Convert OKLab to OKLCH.
pub fn oklab_to_oklch(lab: OkLab) -> OkLch {
    let c = lab.a.hypot(lab.b);
    let h = if c < 1e-6 {
        0.0
    } else {
        lab.b.atan2(lab.a).to_degrees().rem_euclid(360.0)
    };
    OkLch { l: lab.l, c, h }
}

/// Convert OKLCH to OKLab.
pub fn oklch_to_oklab(lch: OkLch) -> OkLab {
    let h_rad = lch.h.to_radians();
    OkLab {
        l: lch.l,
        a: lch.c * h_rad.cos(),
        b: lch.c * h_rad.sin(),
    }
}

/// Convert sRGB to OKLCH.
pub fn rgb_to_oklch(rgb: Rgb) -> OkLch {
    oklab_to_oklch(rgb_to_oklab(rgb))
}

/// Convert OKLCH to sRGB with chroma binary-search gamut mapping to preserve lightness and hue.
pub fn oklch_to_rgb(lch: OkLch) -> Rgb {
    let l = lch.l.clamp(0.0, 1.0);
    let c = lch.c.max(0.0);
    let h = lch.h.rem_euclid(360.0);

    let (r0, g0, b0) = oklab_to_linear_srgb(oklch_to_oklab(OkLch { l, c, h }));
    if in_srgb_gamut(r0, g0, b0) {
        return Rgb::new(
            (linear_to_srgb(r0) * 255.0).round().clamp(0.0, 255.0) as u8,
            (linear_to_srgb(g0) * 255.0).round().clamp(0.0, 255.0) as u8,
            (linear_to_srgb(b0) * 255.0).round().clamp(0.0, 255.0) as u8,
        );
    }

    let mut lo = 0.0;
    let mut hi = c;
    for _ in 0..18 {
        let mid = (lo + hi) * 0.5;
        let (r, g, b) = oklab_to_linear_srgb(oklch_to_oklab(OkLch { l, c: mid, h }));
        if in_srgb_gamut(r, g, b) {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    oklab_to_rgb(oklch_to_oklab(OkLch { l, c: lo, h }))
}

/// Convert sRGB to CIE Lab (D65) for approximate CIE76 Delta-E computation.
fn rgb_to_cielab(rgb: Rgb) -> (f64, f64, f64) {
    let r = srgb_to_linear(rgb.r as f64 / 255.0);
    let g = srgb_to_linear(rgb.g as f64 / 255.0);
    let b = srgb_to_linear(rgb.b as f64 / 255.0);

    let x = 0.412_456_4 * r + 0.357_576_1 * g + 0.180_437_5 * b;
    let y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175_0 * b;
    let z = 0.019_333_9 * r + 0.119_192_0 * g + 0.950_304_1 * b;

    let f = |t: f64| -> f64 {
        const DELTA: f64 = 6.0 / 29.0;
        if t > DELTA * DELTA * DELTA {
            t.cbrt()
        } else {
            t / (3.0 * DELTA * DELTA) + 4.0 / 29.0
        }
    };

    let fx = f(x / 0.950_47);
    let fy = f(y);
    let fz = f(z / 1.088_83);

    let l = 116.0 * fy - 16.0;
    let a = 500.0 * (fx - fy);
    let bb = 200.0 * (fy - fz);
    (l, a, bb)
}

/// Compute WCAG 2.1 relative luminance for an sRGB color.
pub fn relative_luminance(rgb: Rgb) -> f64 {
    let r = srgb_to_linear(rgb.r as f64 / 255.0);
    let g = srgb_to_linear(rgb.g as f64 / 255.0);
    let b = srgb_to_linear(rgb.b as f64 / 255.0);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Compute APCA-W3 (WCAG 3) perceptual lightness contrast (`Lc`) between text and background.
///
/// Positive values indicate dark text on a light background (normal polarity, e.g. black on white ≈ `+106.0`).
/// Negative values indicate light text on a dark background (reverse polarity, e.g. white on black ≈ `-107.9`).
pub fn apca_contrast(text_rgb: Rgb, bg_rgb: Rgb) -> f64 {
    const MAIN_TRC: f64 = 2.4;
    const S_R_CO: f64 = 0.212_672_9;
    const S_G_CO: f64 = 0.715_152_2;
    const S_B_CO: f64 = 0.072_175_0;

    const NORM_BG: f64 = 0.56;
    const NORM_TXT: f64 = 0.57;
    const REV_TXT: f64 = 0.62;
    const REV_BG: f64 = 0.65;

    const BLK_THRS: f64 = 0.022;
    const BLK_CLMP: f64 = 1.414;
    const SCALE_BOW: f64 = 1.14;
    const SCALE_WOB: f64 = 1.14;
    const LO_BOW_OFFSET: f64 = 0.027;
    const LO_WOB_OFFSET: f64 = 0.027;
    const LO_CLIP: f64 = 0.1;
    const DELTA_Y_MIN: f64 = 0.0005;

    let lum = |rgb: Rgb| -> f64 {
        let r = (rgb.r as f64 / 255.0).powf(MAIN_TRC);
        let g = (rgb.g as f64 / 255.0).powf(MAIN_TRC);
        let b = (rgb.b as f64 / 255.0).powf(MAIN_TRC);
        let y = S_R_CO * r + S_G_CO * g + S_B_CO * b;
        if y < BLK_THRS {
            y + (BLK_THRS - y).powf(BLK_CLMP)
        } else {
            y
        }
    };

    let y_txt = lum(text_rgb);
    let y_bg = lum(bg_rgb);

    if (y_bg - y_txt).abs() < DELTA_Y_MIN {
        return 0.0;
    }

    let output = if y_bg > y_txt {
        let sapc = (y_bg.powf(NORM_BG) - y_txt.powf(NORM_TXT)) * SCALE_BOW;
        if sapc < LO_CLIP {
            0.0
        } else {
            sapc - LO_BOW_OFFSET
        }
    } else {
        let sapc = (y_bg.powf(REV_BG) - y_txt.powf(REV_TXT)) * SCALE_WOB;
        if sapc > -LO_CLIP {
            0.0
        } else {
            sapc + LO_WOB_OFFSET
        }
    };

    output * 100.0
}

/// Color vision deficiency (CVD) simulation modes (severe dichromacy).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CvdKind {
    Protanopia,
    Deuteranopia,
    Tritanopia,
}

/// Simulate severe color vision deficiency on an sRGB color using Machado (2009) linear-RGB matrices.
pub fn simulate_cvd(rgb: Rgb, kind: CvdKind) -> [u8; 3] {
    let r = srgb_to_linear(rgb.r as f64 / 255.0);
    let g = srgb_to_linear(rgb.g as f64 / 255.0);
    let b = srgb_to_linear(rgb.b as f64 / 255.0);

    let m: [[f64; 3]; 3] = match kind {
        CvdKind::Protanopia => [
            [0.152_286, 1.052_583, -0.204_868],
            [0.114_503, 0.786_281, 0.099_216],
            [-0.003_882, -0.048_116, 1.051_998],
        ],
        CvdKind::Deuteranopia => [
            [0.367_322, 0.860_646, -0.227_968],
            [0.280_085, 0.672_501, 0.047_413],
            [-0.011_820, 0.042_940, 0.968_881],
        ],
        CvdKind::Tritanopia => [
            [1.255_528, -0.076_749, -0.178_779],
            [-0.078_411, 0.930_809, 0.147_602],
            [0.004_733, 0.691_367, 0.303_900],
        ],
    };

    let sim_r = m[0][0] * r + m[0][1] * g + m[0][2] * b;
    let sim_g = m[1][0] * r + m[1][1] * g + m[1][2] * b;
    let sim_b = m[2][0] * r + m[2][1] * g + m[2][2] * b;

    [
        (linear_to_srgb(sim_r) * 255.0).round().clamp(0.0, 255.0) as u8,
        (linear_to_srgb(sim_g) * 255.0).round().clamp(0.0, 255.0) as u8,
        (linear_to_srgb(sim_b) * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

/// Clamp an OKLCH color's chromaticity into the sRGB gamut while preserving lightness and hue.
pub fn clamp_oklch_chroma(lch: OkLch) -> OkLch {
    let l = if lch.l.is_finite() {
        lch.l.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let c = if lch.c.is_finite() {
        lch.c.max(0.0)
    } else {
        0.0
    };
    let h = if lch.h.is_finite() {
        lch.h.rem_euclid(360.0)
    } else {
        0.0
    };

    let (r0, g0, b0) = oklab_to_linear_srgb(oklch_to_oklab(OkLch { l, c, h }));
    if in_srgb_gamut(r0, g0, b0) {
        return OkLch { l, c, h };
    }

    let mut lo = 0.0;
    let mut hi = c;
    for _ in 0..20 {
        let mid = (lo + hi) * 0.5;
        let (r, g, b) = oklab_to_linear_srgb(oklch_to_oklab(OkLch { l, c: mid, h }));
        if in_srgb_gamut(r, g, b) {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    OkLch { l, c: lo, h }
}

/// Clamp an OKLCH color into the sRGB `[0..=255]` gamut while preserving lightness and hue.
pub fn clamp_oklch_to_srgb(lch: OkLch) -> Rgb {
    oklab_to_rgb(oklch_to_oklab(clamp_oklch_chroma(lch)))
}

fn sanitize_css_ident(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_dash = false;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// Emit a compact Tailwind v4 `@theme` CSS custom-properties block from named sRGB tokens.
pub fn emit_css_theme_vars(prefix: &str, tokens: &[(&str, Rgb)]) -> String {
    let p = sanitize_css_ident(prefix);
    let mut out = String::from("@theme {\n");
    for &(name, rgb) in tokens {
        let n = sanitize_css_ident(name);
        if n.is_empty() {
            continue;
        }
        if p.is_empty() {
            out.push_str(&format!("  --color-{n}: {};\n", rgb_to_hex(rgb)));
        } else {
            out.push_str(&format!("  --color-{p}-{n}: {};\n", rgb_to_hex(rgb)));
        }
    }
    out.push('}');
    out
}

fn build_conversion(rgb: Rgb) -> ColorConversion {
    let hex = rgb_to_hex(rgb);
    let hsl = rgb_to_hsl(rgb);
    let oklab_raw = rgb_to_oklab(rgb);
    let oklch_raw = oklab_to_oklch(oklab_raw);

    let oklab = OkLab {
        l: round_to(oklab_raw.l, 4),
        a: round_to(oklab_raw.a, 4),
        b: round_to(oklab_raw.b, 4),
    };
    let oklch = OkLch {
        l: round_to(oklch_raw.l, 4),
        c: round_to(oklch_raw.c, 4),
        h: round_to(oklch_raw.h, 2),
    };

    ColorConversion {
        hex,
        rgb,
        rgb_css: format!("rgb({}, {}, {})", rgb.r, rgb.g, rgb.b),
        hsl,
        hsl_css: format!("hsl({:.1} {:.1}% {:.1}%)", hsl.h, hsl.s, hsl.l),
        oklab,
        oklch,
        oklch_css: format!(
            "oklch({:.2}% {:.4} {:.2})",
            oklch.l * 100.0,
            oklch.c,
            oklch.h
        ),
        relative_luminance: round_to(relative_luminance(rgb), 4),
    }
}

// ---------------------------------------------------------------------------
// Public toolkit operations
// ---------------------------------------------------------------------------

/// Convert any supported color string into HEX, RGB, HSL, OKLab, and OKLCH representations.
pub fn convert(input: &str) -> Result<ColorConversion, ColorError> {
    let rgb = parse_color(input)?;
    Ok(build_conversion(rgb))
}

/// Evaluate WCAG 2.1 contrast ratio and AA/AAA compliance between foreground and background colors.
pub fn contrast(fg: &str, bg: &str) -> Result<ContrastReport, ColorError> {
    let fg_rgb = parse_color(fg)?;
    let bg_rgb = parse_color(bg)?;

    let l1 = relative_luminance(fg_rgb);
    let l2 = relative_luminance(bg_rgb);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    let ratio = (hi + 0.05) / (lo + 0.05);

    let aa_normal = ratio >= 4.5;
    let aa_large = ratio >= 3.0;
    let aaa_normal = ratio >= 7.0;
    let aaa_large = ratio >= 4.5;

    let grade = if aaa_normal {
        "AAA"
    } else if aa_normal {
        "AA"
    } else if aa_large {
        "AA Large"
    } else {
        "Fail"
    }
    .to_string();

    Ok(ContrastReport {
        foreground: rgb_to_hex(fg_rgb),
        background: rgb_to_hex(bg_rgb),
        ratio: round_to(ratio, 2),
        aa_normal,
        aa_large,
        aaa_normal,
        aaa_large,
        grade,
    })
}

/// Compute perceptual color difference using OKLab Euclidean Delta-E and CIE76 Delta-E.
pub fn diff(color_a: &str, color_b: &str) -> Result<ColorDiffReport, ColorError> {
    let rgb_a = parse_color(color_a)?;
    let rgb_b = parse_color(color_b)?;

    let ok_a = rgb_to_oklab(rgb_a);
    let ok_b = rgb_to_oklab(rgb_b);
    let oklab_delta_e =
        ((ok_a.l - ok_b.l).powi(2) + (ok_a.a - ok_b.a).powi(2) + (ok_a.b - ok_b.b).powi(2)).sqrt();

    let (l1, a1, b1) = rgb_to_cielab(rgb_a);
    let (l2, a2, b2) = rgb_to_cielab(rgb_b);
    let cie76_delta_e = ((l1 - l2).powi(2) + (a1 - a2).powi(2) + (b1 - b2).powi(2)).sqrt();

    let rating = if oklab_delta_e < 0.02 {
        "imperceptible"
    } else if oklab_delta_e < 0.05 {
        "subtle"
    } else if oklab_delta_e < 0.15 {
        "noticeable"
    } else if oklab_delta_e < 0.30 {
        "distinct"
    } else {
        "strong"
    }
    .to_string();

    Ok(ColorDiffReport {
        color_a: rgb_to_hex(rgb_a),
        color_b: rgb_to_hex(rgb_b),
        oklab_delta_e: round_to(oklab_delta_e, 4),
        cie76_delta_e: round_to(cie76_delta_e, 2),
        rating,
    })
}

/// Generate a geometric color harmony in perceptual OKLCH hue space.
pub fn harmony(base: &str, scheme: HarmonyScheme) -> Result<HarmonyReport, ColorError> {
    let base_rgb = parse_color(base)?;
    let base_lch = rgb_to_oklch(base_rgb);

    let colors = if scheme == HarmonyScheme::Monochromatic {
        let steps: &[(f64, f64)] = &[
            (-0.28, 0.65),
            (-0.14, 0.85),
            (0.0, 1.0),
            (0.14, 0.78),
            (0.28, 0.50),
        ];
        steps
            .iter()
            .map(|(dl, cs)| {
                let rgb = if *dl == 0.0 && (*cs - 1.0).abs() < f64::EPSILON {
                    base_rgb
                } else {
                    oklch_to_rgb(OkLch {
                        l: (base_lch.l + dl).clamp(0.08, 0.96),
                        c: (base_lch.c * cs).max(0.0),
                        h: base_lch.h,
                    })
                };
                build_conversion(rgb)
            })
            .collect()
    } else {
        scheme
            .angles()
            .iter()
            .map(|offset| {
                let rgb = if *offset == 0.0 {
                    base_rgb
                } else {
                    oklch_to_rgb(OkLch {
                        l: base_lch.l,
                        c: base_lch.c,
                        h: (base_lch.h + offset).rem_euclid(360.0),
                    })
                };
                build_conversion(rgb)
            })
            .collect()
    };

    Ok(HarmonyReport {
        base: rgb_to_hex(base_rgb),
        scheme,
        colors,
    })
}

/// Perceptually mix two colors in OKLab space with ratio `t` clamped to `[0.0, 1.0]`.
///
/// `t = 0.0` returns `color_a`; `t = 1.0` returns `color_b`.
pub fn mix(color_a: &str, color_b: &str, t: f64) -> Result<ColorMixReport, ColorError> {
    let rgb_a = parse_color(color_a)?;
    let rgb_b = parse_color(color_b)?;
    let t = t.clamp(0.0, 1.0);

    let mixed_rgb = if t == 0.0 {
        rgb_a
    } else if t == 1.0 {
        rgb_b
    } else {
        let a = rgb_to_oklab(rgb_a);
        let b = rgb_to_oklab(rgb_b);
        oklab_to_rgb(OkLab {
            l: a.l * (1.0 - t) + b.l * t,
            a: a.a * (1.0 - t) + b.a * t,
            b: a.b * (1.0 - t) + b.b * t,
        })
    };

    Ok(ColorMixReport {
        color_a: rgb_to_hex(rgb_a),
        color_b: rgb_to_hex(rgb_b),
        ratio: round_to(t, 4),
        result: build_conversion(mixed_rgb),
    })
}

/// Generate a Tailwind-style 11-step (`50`..`950`) shade scale in OKLCH space.
pub fn lightness(base: &str) -> Result<ShadeScale, ColorError> {
    const SCALE_TARGETS: &[(u16, f64, f64)] = &[
        (50, 0.975, 0.16),
        (100, 0.935, 0.30),
        (200, 0.870, 0.50),
        (300, 0.780, 0.72),
        (400, 0.680, 0.90),
        (500, 0.580, 1.00),
        (600, 0.480, 0.98),
        (700, 0.390, 0.88),
        (800, 0.310, 0.72),
        (900, 0.240, 0.56),
        (950, 0.170, 0.40),
    ];

    let base_rgb = parse_color(base)?;
    let base_lch = rgb_to_oklch(base_rgb);
    let white = Rgb::new(255, 255, 255);
    let black = Rgb::new(0, 0, 0);

    let steps = SCALE_TARGETS
        .iter()
        .map(|&(step, target_l, chroma_factor)| {
            let lch = OkLch {
                l: target_l,
                c: base_lch.c * chroma_factor,
                h: base_lch.h,
            };
            let rgb = oklch_to_rgb(lch);
            let actual_lch = rgb_to_oklch(rgb);

            let lum = relative_luminance(rgb);
            let lum_w = relative_luminance(white);
            let lum_b = relative_luminance(black);
            let cw = (lum_w.max(lum) + 0.05) / (lum_w.min(lum) + 0.05);
            let cb = (lum.max(lum_b) + 0.05) / (lum.min(lum_b) + 0.05);

            ShadeStep {
                step,
                hex: rgb_to_hex(rgb),
                oklch_css: format!(
                    "oklch({:.2}% {:.4} {:.2})",
                    actual_lch.l * 100.0,
                    actual_lch.c,
                    actual_lch.h
                ),
                contrast_on_white: round_to(cw, 2),
                contrast_on_black: round_to(cb, 2),
            }
        })
        .collect();

    Ok(ShadeScale {
        base: rgb_to_hex(base_rgb),
        steps,
    })
}

// ---------------------------------------------------------------------------
// Curated palettes (20 cohesive built-in palettes)
// ---------------------------------------------------------------------------

struct PaletteDef {
    id: &'static str,
    name: &'static str,
    mood: &'static str,
    description: &'static str,
    tags: &'static [&'static str],
    colors: &'static [(&'static str, &'static str, &'static str)],
}

const CURATED_PALETTES: &[PaletteDef] = &[
    PaletteDef {
        id: "linear-slate",
        name: "Linear Slate",
        mood: "minimal-dark",
        description: "Crisp dark product UI palette anchored by cool obsidian surfaces and indigo accents.",
        tags: &["saas", "dark", "developer", "minimal"],
        colors: &[
            ("background", "Obsidian", "#0b0d12"),
            ("surface", "Graphite", "#141821"),
            ("border", "Steel", "#262c3a"),
            ("primary", "Electric Indigo", "#5e6ad2"),
            ("text", "Mist", "#e6e9f2"),
        ],
    },
    PaletteDef {
        id: "editorial-ivory",
        name: "Editorial Ivory",
        mood: "editorial-warm",
        description: "Classic print-inspired palette pairing warm paper stock with deep ink and vermilion.",
        tags: &["editorial", "light", "magazine", "warm"],
        colors: &[
            ("background", "Paper", "#f8f4ec"),
            ("surface", "Cream", "#efe8da"),
            ("text", "Ink", "#1d1b18"),
            ("primary", "Vermilion", "#c84630"),
            ("accent", "Sage", "#5c7063"),
        ],
    },
    PaletteDef {
        id: "nordic-fjord",
        name: "Nordic Fjord",
        mood: "calm-cool",
        description: "Scandinavian coastal blues balanced with crisp snow neutrals and muted lichen.",
        tags: &["minimal", "cool", "light", "trust"],
        colors: &[
            ("background", "Frost", "#f4f7f9"),
            ("surface", "Ice", "#e4edf2"),
            ("primary", "Fjord Blue", "#2b5b84"),
            ("accent", "Sea Glass", "#6fa8b5"),
            ("text", "Deep Pine", "#1b2832"),
        ],
    },
    PaletteDef {
        id: "solarized-botanical",
        name: "Botanical Studio",
        mood: "organic",
        description: "Grounded forest greens and warm terracotta ideal for wellness and sustainability brands.",
        tags: &["organic", "nature", "brand", "warm"],
        colors: &[
            ("background", "Linen", "#f6f3ee"),
            ("primary", "Forest", "#234236"),
            ("secondary", "Moss", "#52796f"),
            ("accent", "Terracotta", "#c97a57"),
            ("text", "Bark", "#1e1f1c"),
        ],
    },
    PaletteDef {
        id: "cyber-terminal",
        name: "Cyber Terminal",
        mood: "tech-dark",
        description: "High-contrast developer console aesthetic with phosphor emerald on midnight slate.",
        tags: &["developer", "cli", "dark", "cyber"],
        colors: &[
            ("background", "Void", "#090b0f"),
            ("surface", "Console", "#11161d"),
            ("primary", "Phosphor", "#10b981"),
            ("accent", "Amber Pulse", "#f59e0b"),
            ("text", "Terminal White", "#e2e8f0"),
        ],
    },
    PaletteDef {
        id: "swiss-poster",
        name: "Swiss Poster",
        mood: "bold-graphic",
        description: "International Typographic Style clarity with stark contrast and signal red.",
        tags: &["brutalist", "editorial", "bold", "swiss"],
        colors: &[
            ("background", "Off White", "#f5f5f3"),
            ("text", "Carbon", "#111111"),
            ("primary", "Signal Red", "#e63926"),
            ("muted", "Concrete", "#8c8c88"),
            ("accent", "Cobalt", "#1d4ed8"),
        ],
    },
    PaletteDef {
        id: "fintech-trust",
        name: "Fintech Trust",
        mood: "corporate-clean",
        description: "Confident banking navy paired with crisp white surfaces and emerald growth accents.",
        tags: &["fintech", "enterprise", "saas", "light"],
        colors: &[
            ("background", "Pure", "#ffffff"),
            ("surface", "Cloud", "#f1f5f9"),
            ("primary", "Trust Navy", "#0f2a4a"),
            ("accent", "Growth Emerald", "#059669"),
            ("text", "Slate", "#0f172a"),
        ],
    },
    PaletteDef {
        id: "sunset-gradient",
        name: "Desert Sunset",
        mood: "vibrant-warm",
        description: "Warm apricot, coral, and plum dusk tones tailored for consumer and creative apps.",
        tags: &["warm", "creative", "vibrant", "consumer"],
        colors: &[
            ("background", "Sand", "#fff7ed"),
            ("primary", "Coral Flame", "#ea580c"),
            ("secondary", "Rosewood", "#be123c"),
            ("accent", "Dusk Plum", "#4a1d4e"),
            ("text", "Espresso", "#291811"),
        ],
    },
    PaletteDef {
        id: "luxury-obsidian",
        name: "Luxury Obsidian",
        mood: "luxury-dark",
        description: "Editorial elegance combining matte charcoal with brushed champagne gold.",
        tags: &["luxury", "fashion", "dark", "gold"],
        colors: &[
            ("background", "Obsidian", "#0e0e10"),
            ("surface", "Velvet", "#1a191b"),
            ("primary", "Champagne", "#c9a86a"),
            ("muted", "Warm Stone", "#8b857b"),
            ("text", "Ivory", "#f3efe8"),
        ],
    },
    PaletteDef {
        id: "ocean-saas",
        name: "Ocean SaaS",
        mood: "modern-clean",
        description: "Crisp sky blue and deep teal palette crafted for high-clarity B2B dashboards.",
        tags: &["saas", "dashboard", "cool", "accessible"],
        colors: &[
            ("background", "Ice White", "#f8fafc"),
            ("surface", "Slate Mist", "#e2e8f0"),
            ("primary", "Azure", "#0284c7"),
            ("secondary", "Deep Teal", "#0f766e"),
            ("text", "Ink Slate", "#0f172a"),
        ],
    },
    PaletteDef {
        id: "matcha-latte",
        name: "Matcha Cafe",
        mood: "soft-warm",
        description: "Gentle muted matcha greens and oat neutrals for friendly lifestyle products.",
        tags: &["organic", "friendly", "soft", "light"],
        colors: &[
            ("background", "Oat Milk", "#f7f5ee"),
            ("surface", "Biscuit", "#eae5d6"),
            ("primary", "Matcha", "#607c4b"),
            ("accent", "Honey", "#d4a359"),
            ("text", "Roasted Bean", "#2e2b24"),
        ],
    },
    PaletteDef {
        id: "lavender-dusk",
        name: "Lavender Dusk",
        mood: "calm-modern",
        description: "Refined violet and soft periwinkle balanced with slate for AI and productivity tools.",
        tags: &["ai", "saas", "modern", "purple"],
        colors: &[
            ("background", "Ghost", "#f9f8fc"),
            ("surface", "Soft Lilac", "#efecf8"),
            ("primary", "Royal Violet", "#6d28d9"),
            ("accent", "Periwinkle", "#818cf8"),
            ("text", "Night Plum", "#1e1b2e"),
        ],
    },
    PaletteDef {
        id: "brutalist-acid",
        name: "Brutalist Acid",
        mood: "loud-energetic",
        description: "High-voltage acid lime paired with stark jet black for experimental agency sites.",
        tags: &["brutalist", "agency", "bold", "dark"],
        colors: &[
            ("background", "Jet", "#0a0a0a"),
            ("surface", "Charcoal", "#171717"),
            ("primary", "Acid Lime", "#bef264"),
            ("accent", "Hot Magenta", "#ec4899"),
            ("text", "Paper White", "#fafafa"),
        ],
    },
    PaletteDef {
        id: "tokyo-neon",
        name: "Tokyo Neon",
        mood: "night-cyber",
        description: "Electric cyan and neon rose glowing over deep indigo night skies.",
        tags: &["cyber", "gaming", "dark", "neon"],
        colors: &[
            ("background", "Midnight", "#090b1a"),
            ("surface", "Deep Indigo", "#141830"),
            ("primary", "Neon Cyan", "#22d3ee"),
            ("accent", "Sakura Neon", "#f43f5e"),
            ("text", "Starlight", "#f1f5f9"),
        ],
    },
    PaletteDef {
        id: "monochrome-ink",
        name: "Monochrome Ink",
        mood: "pure-minimal",
        description: "Timeless grayscale scale relying purely on typography, space, and contrast.",
        tags: &["minimal", "portfolio", "editorial", "monochrome"],
        colors: &[
            ("background", "Snow", "#ffffff"),
            ("surface", "Alabaster", "#f4f4f5"),
            ("border", "Silver", "#d4d4d8"),
            ("muted", "Ash", "#71717a"),
            ("text", "Obsidian", "#09090b"),
        ],
    },
    PaletteDef {
        id: "cobalt-blueprint",
        name: "Cobalt Blueprint",
        mood: "technical-crisp",
        description: "Architectural blueprint blue paired with chalk white and drafting cyan.",
        tags: &["developer", "docs", "technical", "blue"],
        colors: &[
            ("background", "Blueprint", "#0c2d6b"),
            ("surface", "Draft Navy", "#123b87"),
            ("border", "Grid Line", "#2b59b5"),
            ("accent", "Cyan Chalk", "#7dd3fc"),
            ("text", "Chalk White", "#f0f7ff"),
        ],
    },
    PaletteDef {
        id: "autumn-library",
        name: "Autumn Library",
        mood: "classic-cozy",
        description: "Scholarly walnut, burgundy, and parchment shades suited for longform reading apps.",
        tags: &["reading", "classic", "warm", "academic"],
        colors: &[
            ("background", "Parchment", "#f6efe2"),
            ("surface", "Aged Paper", "#e9dec9"),
            ("primary", "Burgundy", "#6e2639"),
            ("accent", "Ochre", "#b07d3c"),
            ("text", "Walnut", "#2b211a"),
        ],
    },
    PaletteDef {
        id: "arctic-minimal",
        name: "Arctic Minimal",
        mood: "crisp-light",
        description: "Airy cool neutrals and glacier cyan designed for clean healthcare and science UIs.",
        tags: &["healthcare", "clean", "light", "accessible"],
        colors: &[
            ("background", "Arctic", "#f7fbfc"),
            ("surface", "Glacier", "#e6f2f5"),
            ("primary", "Cerulean", "#0e7490"),
            ("accent", "Mint", "#14b8a6"),
            ("text", "Slate Dark", "#0f242c"),
        ],
    },
    PaletteDef {
        id: "espresso-copper",
        name: "Espresso Copper",
        mood: "craft-warm",
        description: "Rich dark roast neutrals highlighted with burnished copper and warm cream.",
        tags: &["craft", "luxury", "dark", "warm"],
        colors: &[
            ("background", "Dark Roast", "#181311"),
            ("surface", "Mocha", "#261e1b"),
            ("primary", "Copper", "#c87d55"),
            ("accent", "Amber Cream", "#e8c8a9"),
            ("text", "Latte Foam", "#f5ede6"),
        ],
    },
    PaletteDef {
        id: "playful-candy",
        name: "Playful Candy",
        mood: "cheerful-bright",
        description: "Crisp sunlit yellow, coral, and sky blue for approachable consumer and edu apps.",
        tags: &["playful", "education", "consumer", "light"],
        colors: &[
            ("background", "Cream White", "#fffdf7"),
            ("primary", "Sky Pop", "#0ea5e9"),
            ("secondary", "Coral Pop", "#f97316"),
            ("accent", "Sunny", "#facc15"),
            ("text", "Ink", "#1e293b"),
        ],
    },
];

fn palette_from_def(def: &PaletteDef) -> ColorPalette {
    ColorPalette {
        id: def.id.to_string(),
        name: def.name.to_string(),
        mood: def.mood.to_string(),
        description: def.description.to_string(),
        tags: def.tags.iter().map(|s| (*s).to_string()).collect(),
        colors: def
            .colors
            .iter()
            .map(|&(role, name, hex)| PaletteColor {
                role: role.to_string(),
                name: name.to_string(),
                hex: hex.to_string(),
            })
            .collect(),
    }
}

static PALETTE_CATALOG: LazyLock<Vec<ColorPalette>> =
    LazyLock::new(|| load_palettes_from_dir(resolve_sources_dir().as_deref()).0);

/// Loads the built-in palettes merged with an optional `colors.toml` / `colors.json` overlay directory.
#[must_use]
#[optimize(size)]
pub fn load_palettes_from_dir(dir: Option<&Path>) -> (Vec<ColorPalette>, Vec<OverlayDiagnostic>) {
    let defaults: Vec<ColorPalette> = CURATED_PALETTES.iter().map(palette_from_def).collect();
    let Some(dir) = dir else {
        return (defaults, Vec::new());
    };
    let overlay = load_overlay_dir(dir, "colors", "palettes", defaults);
    (overlay.items, overlay.diagnostics)
}

/// Return the number of curated palettes (including overlays).
pub fn palette_count() -> usize {
    PALETTE_CATALOG.len()
}

/// List curated palettes, optionally filtered by mood, tag, name, or id substring.
/// If `filter` matches no curated palette but parses as a color literal (e.g. `#3b82f6`),
/// returns a synthesized harmony palette anchored on that color.
#[optimize(size)]
pub fn list_palettes(filter: Option<&str>) -> Vec<ColorPalette> {
    let q = filter
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    let matches: Vec<ColorPalette> = PALETTE_CATALOG
        .iter()
        .filter(|def| match &q {
            None => true,
            Some(needle) => {
                def.id.to_ascii_lowercase().contains(needle)
                    || def.name.to_ascii_lowercase().contains(needle)
                    || def.mood.to_ascii_lowercase().contains(needle)
                    || def.description.to_ascii_lowercase().contains(needle)
                    || def
                        .tags
                        .iter()
                        .any(|t| t.to_ascii_lowercase().contains(needle))
            }
        })
        .cloned()
        .collect();

    if !matches.is_empty() {
        return matches;
    }

    if let Some(needle) = q.as_deref()
        && let Ok(rgb) = parse_color(needle)
        && let Ok(comp) = harmony(&rgb_to_hex(rgb), HarmonyScheme::Complementary)
        && let Ok(ana) = harmony(&rgb_to_hex(rgb), HarmonyScheme::Analogous)
    {
        let base_hex = rgb_to_hex(rgb);
        let text_hex = if relative_luminance(rgb) > 0.45 {
            "#0f172a"
        } else {
            "#f8fafc"
        };
        let mut colors = vec![PaletteColor {
            role: "primary".to_string(),
            name: "Base".to_string(),
            hex: base_hex.clone(),
        }];
        if let Some(c) = ana.colors.first() {
            colors.push(PaletteColor {
                role: "analogous-left".to_string(),
                name: "Analogous -30".to_string(),
                hex: c.hex.clone(),
            });
        }
        if let Some(c) = ana.colors.get(2) {
            colors.push(PaletteColor {
                role: "analogous-right".to_string(),
                name: "Analogous +30".to_string(),
                hex: c.hex.clone(),
            });
        }
        if let Some(c) = comp.colors.get(1) {
            colors.push(PaletteColor {
                role: "accent".to_string(),
                name: "Complementary".to_string(),
                hex: c.hex.clone(),
            });
        }
        colors.push(PaletteColor {
            role: "text".to_string(),
            name: "Contrast Text".to_string(),
            hex: text_hex.to_string(),
        });

        return vec![ColorPalette {
            id: format!("generated-{}", base_hex.trim_start_matches('#')),
            name: format!("Generated {base_hex}"),
            mood: "generated".to_string(),
            description: format!("Synthesized OKLCH harmony palette anchored on {base_hex}."),
            tags: vec!["generated".to_string(), "harmony".to_string()],
            colors,
        }];
    }

    matches
}

/// Look up a single curated palette by exact id or name (case-insensitive).
pub fn get_palette(id_or_name: &str) -> Option<ColorPalette> {
    let needle = id_or_name.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return None;
    }
    let slug = needle.replace(' ', "-");
    PALETTE_CATALOG
        .iter()
        .find(|def| {
            def.id.eq_ignore_ascii_case(&needle)
                || def.id.eq_ignore_ascii_case(&slug)
                || def.name.eq_ignore_ascii_case(&needle)
        })
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_rgb_hsl_oklch_roundtrips() {
        let samples = [
            "#000000", "#ffffff", "#ff0000", "#00ff00", "#0000ff", "#2563eb", "#10b981", "#f59e0b",
            "#7c3aed", "#ec4899",
        ];
        for hex in samples {
            let rgb = parse_color(hex).expect("valid hex");
            assert_eq!(rgb_to_hex(rgb), hex);

            // RGB -> HSL -> RGB
            let hsl = rgb_to_hsl(rgb);
            let rgb_from_hsl = hsl_to_rgb(hsl);
            assert!(
                (rgb.r as i16 - rgb_from_hsl.r as i16).abs() <= 1
                    && (rgb.g as i16 - rgb_from_hsl.g as i16).abs() <= 1
                    && (rgb.b as i16 - rgb_from_hsl.b as i16).abs() <= 1,
                "HSL roundtrip mismatch for {hex}: {rgb:?} -> {hsl:?} -> {rgb_from_hsl:?}"
            );

            // RGB -> OKLCH -> RGB
            let lch = rgb_to_oklch(rgb);
            let rgb_from_lch = oklch_to_rgb(lch);
            assert!(
                (rgb.r as i16 - rgb_from_lch.r as i16).abs() <= 1
                    && (rgb.g as i16 - rgb_from_lch.g as i16).abs() <= 1
                    && (rgb.b as i16 - rgb_from_lch.b as i16).abs() <= 1,
                "OKLCH roundtrip mismatch for {hex}: {rgb:?} -> {lch:?} -> {rgb_from_lch:?}"
            );
        }

        // Shorthand & CSS inputs
        assert_eq!(parse_color("#fff").unwrap(), Rgb::new(255, 255, 255));
        assert_eq!(
            parse_color("rgb(37, 99, 235)").unwrap(),
            Rgb::new(37, 99, 235)
        );
        assert_eq!(parse_color("2563eb").unwrap(), Rgb::new(37, 99, 235));
    }

    #[test]
    fn wcag_contrast_black_white_is_21() {
        let rep = contrast("#000000", "#ffffff").unwrap();
        assert!((rep.ratio - 21.0).abs() < 0.01, "got {}", rep.ratio);
        assert!(rep.aa_normal);
        assert!(rep.aa_large);
        assert!(rep.aaa_normal);
        assert!(rep.aaa_large);
        assert_eq!(rep.grade, "AAA");

        let same = contrast("#336699", "#336699").unwrap();
        assert!((same.ratio - 1.0).abs() < 0.01);
        assert!(!same.aa_normal);
        assert!(!same.aa_large);
        assert_eq!(same.grade, "Fail");
    }

    #[test]
    fn harmony_angles_and_counts() {
        let base = "#2563eb";
        let base_h = rgb_to_oklch(parse_color(base).unwrap()).h;

        let comp = harmony(base, HarmonyScheme::Complementary).unwrap();
        assert_eq!(comp.colors.len(), 2);
        let diff_comp = (comp.colors[1].oklch.h - base_h).rem_euclid(360.0);
        assert!((diff_comp - 180.0).abs() < 2.0, "got {diff_comp}");

        let tri = harmony(base, HarmonyScheme::Triadic).unwrap();
        assert_eq!(tri.colors.len(), 3);

        let ana = harmony(base, HarmonyScheme::Analogous).unwrap();
        assert_eq!(ana.colors.len(), 3);

        let split = harmony(base, HarmonyScheme::SplitComplementary).unwrap();
        assert_eq!(split.colors.len(), 3);

        let tet = harmony(base, HarmonyScheme::Tetradic).unwrap();
        assert_eq!(tet.colors.len(), 4);

        let mono = harmony(base, HarmonyScheme::Monochromatic).unwrap();
        assert_eq!(mono.colors.len(), 5);
        assert_eq!(
            HarmonyScheme::parse_loose("monochromatic"),
            Some(HarmonyScheme::Monochromatic)
        );
        assert_eq!(HarmonyScheme::Monochromatic.to_string(), "monochromatic");
        assert!(mono.colors.iter().any(|c| c.hex == base));
        // Hue stays tightly anchored across monochromatic ramp.
        for c in &mono.colors {
            let dh = (c.oklch.h - base_h).rem_euclid(360.0);
            let dh_min = dh.min(360.0 - dh);
            assert!(dh_min < 5.0, "hue drifted by {dh_min} deg");
        }
    }

    #[test]
    fn mix_endpoints_and_midpoint() {
        let m0 = mix("#000000", "#ffffff", 0.0).unwrap();
        assert_eq!(m0.result.hex, "#000000");

        let m1 = mix("#000000", "#ffffff", 1.0).unwrap();
        assert_eq!(m1.result.hex, "#ffffff");

        let mid = mix("#000000", "#ffffff", 0.5).unwrap();
        assert!((mid.result.oklab.l - 0.5).abs() < 0.02);
    }

    #[test]
    fn diff_identical_is_zero_and_opposite_is_high() {
        let zero = diff("#2563eb", "#2563eb").unwrap();
        assert_eq!(zero.oklab_delta_e, 0.0);
        assert_eq!(zero.cie76_delta_e, 0.0);
        assert_eq!(zero.rating, "imperceptible");

        let high = diff("#000000", "#ffffff").unwrap();
        assert!(high.oklab_delta_e > 0.9);
        assert!(high.cie76_delta_e > 95.0);
        assert_eq!(high.rating, "strong");
    }

    #[test]
    fn lightness_generates_11_monotonic_steps() {
        let scale = lightness("#3b82f6").unwrap();
        assert_eq!(scale.steps.len(), 11);
        let expected_steps = [50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 950];
        for (i, step) in scale.steps.iter().enumerate() {
            assert_eq!(step.step, expected_steps[i]);
            assert!(step.hex.starts_with('#') && step.hex.len() == 7);
        }

        // Luminance strictly decreases from 50 (lightest) to 950 (darkest)
        for pair in scale.steps.windows(2) {
            let l_prev = relative_luminance(parse_color(&pair[0].hex).unwrap());
            let l_next = relative_luminance(parse_color(&pair[1].hex).unwrap());
            assert!(
                l_prev > l_next,
                "expected decreasing luminance from {} ({l_prev}) to {} ({l_next})",
                pair[0].step,
                pair[1].step
            );
        }
    }

    #[test]
    fn palettes_have_at_least_16_valid_entries() {
        let all = list_palettes(None);
        assert!(
            all.len() >= 16,
            "expected >= 16 palettes, got {}",
            all.len()
        );
        assert_eq!(all.len(), palette_count());

        for p in &all {
            assert!(!p.colors.is_empty());
            for c in &p.colors {
                assert!(
                    parse_color(&c.hex).is_ok(),
                    "invalid hex {} in palette {}",
                    c.hex,
                    p.id
                );
            }
        }

        assert!(get_palette("linear-slate").is_some());
        assert!(get_palette("Linear Slate").is_some());
        let dark = list_palettes(Some("dark"));
        assert!(!dark.is_empty());
    }

    #[test]
    fn colors_overlay_merges_disables_and_handles_missing_dir() {
        let missing =
            std::env::temp_dir().join(format!("bs_dev_colors_missing_{}", std::process::id()));
        let (defaults, diags) = load_palettes_from_dir(Some(&missing));
        assert!(diags.is_empty());
        assert!(defaults.iter().any(|p| p.id == "linear-slate"));

        let dir =
            std::env::temp_dir().join(format!("bs_dev_colors_overlay_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let toml = r##"
disable = ["linear-slate"]

[[palettes]]
id = "custom-neon"
name = "Custom Neon"
mood = "bright"
tags = ["custom"]
colors = [{ role = "primary", name = "Neon", hex = "#00ff88" }]
"##;
        std::fs::write(dir.join("colors.toml"), toml).unwrap();

        let (merged, diags) = load_palettes_from_dir(Some(&dir));
        let _ = std::fs::remove_dir_all(&dir);

        assert!(diags.is_empty());
        assert!(!merged.iter().any(|p| p.id == "linear-slate"));
        assert!(merged.iter().any(|p| p.id == "custom-neon"));
    }

    #[test]
    fn apca_contrast_polarity_and_reference_values() {
        let black = Rgb::new(0, 0, 0);
        let white = Rgb::new(255, 255, 255);
        let gray = Rgb::new(128, 128, 128);

        let bow = apca_contrast(black, white);
        assert!(
            (bow - 106.04).abs() < 0.5,
            "expected black-on-white APCA Lc ≈ +106, got {bow}"
        );

        let wob = apca_contrast(white, black);
        assert!(
            (wob + 107.88).abs() < 0.5,
            "expected white-on-black APCA Lc ≈ -108, got {wob}"
        );

        let eq = apca_contrast(gray, gray);
        assert!(
            eq.abs() < 1e-6,
            "expected equal-color APCA Lc ≈ 0, got {eq}"
        );

        // Tiny difference below deltaYmin returns 0
        assert_eq!(
            apca_contrast(Rgb::new(100, 100, 100), Rgb::new(100, 100, 100)),
            0.0
        );
    }

    #[test]
    fn simulate_cvd_preserves_achromatic_and_shifts_primaries() {
        let white = Rgb::new(255, 255, 255);
        let black = Rgb::new(0, 0, 0);
        let red = Rgb::new(255, 0, 0);
        let green = Rgb::new(0, 255, 0);
        let blue = Rgb::new(0, 0, 255);

        for kind in [
            CvdKind::Protanopia,
            CvdKind::Deuteranopia,
            CvdKind::Tritanopia,
        ] {
            let w = simulate_cvd(white, kind);
            assert!(
                w.iter().all(|&c| c >= 253),
                "expected white preserved under {kind:?}, got {w:?}"
            );
            assert_eq!(simulate_cvd(black, kind), [0, 0, 0]);
        }

        // Protanopia drastically reduces perceived red intensity
        let red_protan = simulate_cvd(red, CvdKind::Protanopia);
        assert!(
            red_protan[0] < 160,
            "expected protan red R dimmed, got {red_protan:?}"
        );

        // Deuteranopia mixes green heavily into red/green channels
        let green_deutan = simulate_cvd(green, CvdKind::Deuteranopia);
        assert!(
            green_deutan[0] > 180,
            "expected deutan green to gain R, got {green_deutan:?}"
        );

        // Tritanopia shifts pure blue strongly toward green/cyan
        let blue_tritan = simulate_cvd(blue, CvdKind::Tritanopia);
        assert!(
            blue_tritan[1] > 80,
            "expected tritan blue to gain G, got {blue_tritan:?}"
        );
    }

    #[test]
    fn oklch_gamut_clamp_preserves_lightness_and_hue() {
        // Extremely high chroma well outside sRGB gamut
        let wide = OkLch {
            l: 0.65,
            c: 0.45,
            h: 145.0,
        };
        let clamped_lch = clamp_oklch_chroma(wide);
        assert!(
            clamped_lch.c < wide.c,
            "chroma should be reduced to fit sRGB"
        );
        assert!((clamped_lch.l - wide.l).abs() < 1e-9);
        assert!((clamped_lch.h - wide.h).abs() < 1e-9);

        let rgb = clamp_oklch_to_srgb(wide);
        let roundtrip = rgb_to_oklch(rgb);
        assert!(
            (roundtrip.l - wide.l).abs() < 0.02,
            "lightness drifted: {} vs {}",
            roundtrip.l,
            wide.l
        );
        let hue_diff = (roundtrip.h - wide.h).abs();
        let wrapped = hue_diff.min(360.0 - hue_diff);
        assert!(wrapped < 2.0, "hue drifted: {} vs {}", roundtrip.h, wide.h);

        // Already in-gamut color keeps its exact chroma
        let in_gamut = rgb_to_oklch(Rgb::new(37, 99, 235));
        let unchanged = clamp_oklch_chroma(in_gamut);
        assert!((unchanged.c - in_gamut.c).abs() < 1e-6);
    }

    #[test]
    fn emit_css_theme_vars_formats_tailwind_v4_theme() {
        let css = emit_css_theme_vars(
            "Brand Core",
            &[
                ("Primary", Rgb::new(37, 99, 235)),
                ("Surface Light", Rgb::new(248, 250, 252)),
                ("   ", Rgb::new(0, 0, 0)),
            ],
        );
        assert_eq!(
            css,
            "@theme {\n  --color-brand-core-primary: #2563eb;\n  --color-brand-core-surface-light: #f8fafc;\n}"
        );

        let no_prefix = emit_css_theme_vars("", &[("ink", Rgb::new(17, 17, 17))]);
        assert_eq!(no_prefix, "@theme {\n  --color-ink: #111111;\n}");
    }
}

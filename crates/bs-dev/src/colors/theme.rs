//! Accessible color combination generator and `shadcn/ui` CSS theme emitter.

use serde::{Deserialize, Serialize};

use super::{
    ColorError, Rgb, apca_contrast, contrast, lightness, parse_color, rgb_to_hex, rgb_to_hsl,
};

/// Single foreground/background pairing verified with both WCAG 2.1 and APCA Lc.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccessiblePair {
    pub role: String,
    pub foreground: String,
    pub background: String,
    pub wcag_ratio: f64,
    pub wcag_grade: String,
    pub apca_lc: f64,
}

/// Complete `shadcn/ui` CSS theme output (`:root` + `.dark`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShadcnTheme {
    pub name: String,
    pub primary: String,
    pub css: String,
}

/// Generates accessible foreground/background combinations derived from `base_hex`.
///
/// Uses the existing OKLCH 11-step shade scale (`lightness`), WCAG 2.1 (`contrast`),
/// and APCA Lc (`apca_contrast`).
pub fn accessible_palette_combinations(base_hex: &str) -> Result<Vec<AccessiblePair>, ColorError> {
    let scale = lightness(base_hex)?;
    let by_step = |step: u16| -> Option<&str> {
        scale
            .steps
            .iter()
            .find(|s| s.step == step)
            .map(|s| s.hex.as_str())
    };

    let candidates = [
        (
            "Primary button (light)",
            "#ffffff",
            by_step(600).unwrap_or(base_hex),
        ),
        (
            "Primary button (dark ink)",
            "#0f172a",
            by_step(300).unwrap_or(base_hex),
        ),
        (
            "Soft badge",
            by_step(800).unwrap_or("#1e293b"),
            by_step(100).unwrap_or("#f1f5f9"),
        ),
        (
            "Dark surface text",
            by_step(100).unwrap_or("#f8fafc"),
            by_step(950).unwrap_or("#09090b"),
        ),
        (
            "Muted accent on white",
            by_step(700).unwrap_or("#334155"),
            "#ffffff",
        ),
        (
            "Highlight on dark",
            by_step(200).unwrap_or("#e2e8f0"),
            by_step(900).unwrap_or("#0f172a"),
        ),
    ];

    let mut pairs = Vec::with_capacity(candidates.len());
    for (role, fg, bg) in candidates {
        let fg_rgb = parse_color(fg)?;
        let bg_rgb = parse_color(bg)?;
        let report = contrast(fg, bg)?;
        let lc = (apca_contrast(fg_rgb, bg_rgb) * 10.0).round() / 10.0;
        pairs.push(AccessiblePair {
            role: role.to_string(),
            foreground: report.foreground,
            background: report.background,
            wcag_ratio: report.ratio,
            wcag_grade: report.grade,
            apca_lc: lc,
        });
    }
    Ok(pairs)
}

/// Emits a `shadcn/ui`-compatible CSS variable theme (`:root` + `.dark`) using HSL triplets.
pub fn emit_shadcn_theme(
    name: &str,
    primary_hex: &str,
    bg_light_hex: Option<&str>,
    bg_dark_hex: Option<&str>,
) -> Result<ShadcnTheme, ColorError> {
    let primary = parse_color(primary_hex)?;
    let scale = lightness(primary_hex)?;
    let bg_light = parse_color(bg_light_hex.unwrap_or("#ffffff"))?;
    let bg_dark = parse_color(bg_dark_hex.unwrap_or("#09090b"))?;

    let pick_fg = |bg: Rgb| -> Rgb {
        let white_c = contrast("#ffffff", &rgb_to_hex(bg))
            .map(|r| r.ratio)
            .unwrap_or(1.0);
        let black_c = contrast("#09090b", &rgb_to_hex(bg))
            .map(|r| r.ratio)
            .unwrap_or(1.0);
        if white_c >= black_c {
            Rgb::new(255, 255, 255)
        } else {
            Rgb::new(9, 9, 11)
        }
    };

    let hsl_triplet = |rgb: Rgb| -> String {
        let hsl = rgb_to_hsl(rgb);
        format!("{:.1} {:.1}% {:.1}%", hsl.h, hsl.s, hsl.l)
    };

    let step_rgb = |step: u16, fallback: Rgb| -> Rgb {
        scale
            .steps
            .iter()
            .find(|s| s.step == step)
            .and_then(|s| parse_color(&s.hex).ok())
            .unwrap_or(fallback)
    };

    let primary_fg = pick_fg(primary);
    let light_fg = pick_fg(bg_light);
    let dark_fg = pick_fg(bg_dark);
    let light_muted = step_rgb(100, Rgb::new(241, 245, 249));
    let light_border = step_rgb(200, Rgb::new(226, 232, 240));
    let light_muted_fg = step_rgb(600, Rgb::new(71, 85, 105));
    let dark_muted = step_rgb(900, Rgb::new(30, 41, 59));
    let dark_border = step_rgb(800, Rgb::new(51, 65, 85));
    let dark_muted_fg = step_rgb(300, Rgb::new(148, 163, 184));
    let destructive = Rgb::new(220, 38, 38);

    let css = format!(
        r#"/* shadcn/ui theme: {name} */
:root {{
  --background: {};
  --foreground: {};
  --card: {};
  --card-foreground: {};
  --popover: {};
  --popover-foreground: {};
  --primary: {};
  --primary-foreground: {};
  --secondary: {};
  --secondary-foreground: {};
  --muted: {};
  --muted-foreground: {};
  --accent: {};
  --accent-foreground: {};
  --destructive: {};
  --destructive-foreground: 0 0% 98%;
  --border: {};
  --input: {};
  --ring: {};
  --radius: 0.5rem;
}}

.dark {{
  --background: {};
  --foreground: {};
  --card: {};
  --card-foreground: {};
  --popover: {};
  --popover-foreground: {};
  --primary: {};
  --primary-foreground: {};
  --secondary: {};
  --secondary-foreground: {};
  --muted: {};
  --muted-foreground: {};
  --accent: {};
  --accent-foreground: {};
  --destructive: 0 62.8% 30.6%;
  --destructive-foreground: 0 0% 98%;
  --border: {};
  --input: {};
  --ring: {};
}}"#,
        hsl_triplet(bg_light),
        hsl_triplet(light_fg),
        hsl_triplet(bg_light),
        hsl_triplet(light_fg),
        hsl_triplet(bg_light),
        hsl_triplet(light_fg),
        hsl_triplet(primary),
        hsl_triplet(primary_fg),
        hsl_triplet(light_muted),
        hsl_triplet(light_fg),
        hsl_triplet(light_muted),
        hsl_triplet(light_muted_fg),
        hsl_triplet(light_muted),
        hsl_triplet(light_fg),
        hsl_triplet(destructive),
        hsl_triplet(light_border),
        hsl_triplet(light_border),
        hsl_triplet(primary),
        hsl_triplet(bg_dark),
        hsl_triplet(dark_fg),
        hsl_triplet(bg_dark),
        hsl_triplet(dark_fg),
        hsl_triplet(bg_dark),
        hsl_triplet(dark_fg),
        hsl_triplet(primary),
        hsl_triplet(primary_fg),
        hsl_triplet(dark_muted),
        hsl_triplet(dark_fg),
        hsl_triplet(dark_muted),
        hsl_triplet(dark_muted_fg),
        hsl_triplet(dark_muted),
        hsl_triplet(dark_fg),
        hsl_triplet(dark_border),
        hsl_triplet(dark_border),
        hsl_triplet(primary),
    );

    Ok(ShadcnTheme {
        name: name.to_string(),
        primary: rgb_to_hex(primary),
        css,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_accessible_pairs_and_shadcn_theme() {
        let pairs = accessible_palette_combinations("#2563eb").unwrap();
        assert!(pairs.len() >= 5);
        assert!(pairs.iter().any(|p| p.wcag_ratio >= 4.5));

        let theme = emit_shadcn_theme("Brand Blue", "#2563eb", None, None).unwrap();
        assert!(theme.css.contains(":root {"));
        assert!(theme.css.contains(".dark {"));
        assert!(theme.css.contains("--primary:"));
        assert!(theme.css.contains("--ring:"));
    }
}

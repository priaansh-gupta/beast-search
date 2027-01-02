//! Static CSS & DOM design token extractor (Tier 1).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use bs_extract::Selector;
use regex::Regex;

static RE_STYLE_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<style[^>]*>(.*?)</style>").expect("valid style regex"));
static RE_CSS_COMMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)/\*.*?\*/").expect("valid comment regex"));
static RE_CUSTOM_PROP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(--[a-zA-Z0-9_-]+)\s*:\s*([^;\}]+)").expect("valid custom prop regex")
});
static RE_HEX_COLOR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"#[0-9a-fA-F]{3,8}\b").expect("valid hex regex"));
static RE_CSS_RULE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)([^{}]+)\{([^}]*)\}").expect("valid rule regex"));
static RE_COLOR_TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(#[0-9a-f]{3,8}\b|rgba?\([^)]+\)|hsla?\([^)]+\))").expect("valid color re")
});
static RE_SPACING_DECL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:padding|margin|gap|row-gap|column-gap)\s*:\s*([^;\}]+)")
        .expect("valid spacing regex")
});
static RE_PX_VALUE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d+(?:\.\d+)?)px").expect("valid px regex"));
static RE_BORDER_RADIUS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)border-radius\s*:\s*([^;\}]+)").expect("valid radius regex"));
static RE_TRANSITION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)transition\s*:\s*([^;\}]+)").expect("valid transition regex")
});
static RE_KEYFRAMES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)@keyframes\s+([a-zA-Z0-9_-]+)").expect("valid keyframes regex")
});
static RE_ANIMATION_DECL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\banimation(?:-name)?\s*:\s*([^;\}]+)").expect("valid animation regex")
});
static RE_EASING_FN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(cubic-bezier\([^)]+\)|linear\([^)]+\))").expect("valid easing regex")
});
static RE_SCROLL_TIMELINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:scroll-timeline(?:-name)?|animation-timeline)\s*:\s*([^;\}]+)")
        .expect("valid scroll-timeline regex")
});
static RE_VIEW_TRANSITION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)view-transition-name\s*:\s*([^;\}]+)").expect("valid view-transition regex")
});
static RE_BOX_SHADOW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)box-shadow\s*:\s*([^;\}]+)").expect("valid shadow regex"));
static RE_FONT_SHORTHAND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:\b([1-9]00|bold)\b\s+)?(\d+(?:\.\d+)?(?:px|rem|em|%))(?:\s*/\s*(\d+(?:\.\d+)?(?:px|rem|em|%)?))?\s+(.+)",
    )
    .expect("valid font shorthand regex")
});

use super::{
    ColorTokens, ConfidenceTier, DesignSpec, MotionDna, SpacingScaleType, SpacingSpec,
    TypographySpec, TypographyStyle, synth::synthesize_design_md,
};

/// Extracts static CSS tokens, typography, spacing, and motion DNA from HTML.
#[must_use]
pub fn extract_static_design(url: &str, html: &str) -> DesignSpec {
    extract_static_design_with_sheets(url, html, &[])
}

/// Extracts static CSS tokens from HTML plus up to 3 pre-fetched same-origin stylesheets.
#[must_use]
pub fn extract_static_design_with_sheets(
    url: &str,
    html: &str,
    external_sheets: &[String],
) -> DesignSpec {
    let sel = Selector::parse(html, url);
    let mut css_chunks = Vec::new();

    for sheet in external_sheets.iter().take(3) {
        if !sheet.trim().is_empty() {
            css_chunks.push(sheet.clone());
        }
    }

    if let Ok(elements) = sel.css("style") {
        for el in elements {
            let text = el.text();
            if !text.trim().is_empty() {
                css_chunks.push(text);
            }
        }
    }
    if let Ok(elements) = sel.css("[style]") {
        for el in elements {
            if let Some(val) = el.attr("style") {
                css_chunks.push(format!("inline {{ {val} }}"));
            }
        }
    }

    // Fallback raw `<style>...</style>` scan in case HTML parser drops CSS text.
    if css_chunks.is_empty() || !html.contains("style") {
        for cap in RE_STYLE_TAG.captures_iter(html) {
            css_chunks.push(cap[1].to_string());
        }
    }

    let raw_css = css_chunks.join("\n");
    let css = strip_css_comments(&raw_css);
    let custom_props = parse_custom_properties(&css);
    let colors = extract_colors(&css, &custom_props);
    let typography = extract_typography(&css, &custom_props);
    let spacing = extract_spacing(&css);
    let border_radius = extract_border_radii(&css);
    let motion_dna = extract_motion_dna_from_sources(&css, html);

    let mut score = 0.35_f32;
    if !custom_props.is_empty() {
        score += 0.25;
    }
    if colors.semantic.len() >= 3 {
        score += 0.20;
    } else if colors.semantic.len() >= 2 || !colors.palette.is_empty() {
        score += 0.12;
    }
    if !typography.styles.is_empty() {
        score += 0.15;
    }
    if !spacing.common_px.is_empty() {
        score += 0.05;
    }
    if !external_sheets.is_empty() {
        score += 0.05;
    }
    let all_core_empty =
        colors.semantic.is_empty() && typography.styles.is_empty() && border_radius.is_empty();
    let effective_score = if all_core_empty {
        score.min(0.40)
    } else {
        score.min(1.0)
    };
    let confidence = if all_core_empty {
        ConfidenceTier::Low
    } else if effective_score >= 0.75 {
        ConfidenceTier::High
    } else if effective_score >= 0.45 {
        ConfidenceTier::Medium
    } else {
        ConfidenceTier::Low
    };

    let mut spec = DesignSpec {
        url: url.to_string(),
        confidence,
        confidence_score: effective_score,
        cdp_used: false,
        colors,
        typography,
        spacing,
        border_radius,
        motion_dna,
        design_md: String::new(),
    };
    spec.design_md = synthesize_design_md(&spec);
    spec
}

/// Discovers up to 3 same-origin linked `.css` stylesheet URLs from HTML.
#[must_use]
pub fn discover_same_origin_stylesheets(page_url: &str, html: &str) -> Vec<String> {
    let Ok(base) = url::Url::parse(page_url) else {
        return Vec::new();
    };
    let sel = Selector::parse(html, page_url);
    let Ok(links) = sel.css(r#"link[rel*="stylesheet"]"#) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for el in links {
        let Some(href) = el.attr("href") else {
            continue;
        };
        let Ok(resolved) = base.join(href.trim()) else {
            continue;
        };
        if resolved.scheme() != base.scheme()
            || resolved.host_str() != base.host_str()
            || resolved.port_or_known_default() != base.port_or_known_default()
        {
            continue;
        }
        let s = resolved.to_string();
        if seen.insert(s.clone()) {
            out.push(s);
            if out.len() >= 3 {
                break;
            }
        }
    }
    out
}

fn strip_css_comments(css: &str) -> String {
    RE_CSS_COMMENT.replace_all(css, "").into_owned()
}

fn parse_custom_properties(css: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for cap in RE_CUSTOM_PROP.captures_iter(css) {
        let key = cap[1].trim().to_string();
        let val = cap[2].trim().to_string();
        map.entry(key).or_insert(val);
    }
    map
}

fn resolve_var(val: &str, custom_props: &BTreeMap<String, String>) -> String {
    let trimmed = val.trim();
    if let Some(inner) = trimmed
        .strip_prefix("var(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let (var_name, fallback) = inner
            .split_once(',')
            .map_or((inner.trim(), None), |(n, f)| (n.trim(), Some(f.trim())));
        if let Some(resolved) = custom_props.get(var_name) {
            return resolved.clone();
        }
        if let Some(fb) = fallback {
            return fb.to_string();
        }
    }
    trimmed.to_string()
}

fn extract_colors(css: &str, custom_props: &BTreeMap<String, String>) -> ColorTokens {
    let mut semantic = BTreeMap::new();
    let mut palette_set = BTreeSet::new();

    for m in RE_HEX_COLOR.find_iter(css) {
        palette_set.insert(m.as_str().to_ascii_lowercase());
    }

    for (k, v) in custom_props {
        let kl = k.to_ascii_lowercase();
        let val = resolve_var(v, custom_props);
        if (kl.contains("primary") || kl.contains("brand")) && !semantic.contains_key("primary") {
            semantic.insert("primary".to_string(), val.clone());
        } else if (kl == "--bg" || kl.contains("background") || kl.contains("surface"))
            && !semantic.contains_key("background")
        {
            semantic.insert("background".to_string(), val.clone());
        } else if (kl.contains("text") || kl.contains("foreground"))
            && !semantic.contains_key("text")
        {
            semantic.insert("text".to_string(), val.clone());
        } else if kl.contains("accent") && !semantic.contains_key("accent") {
            semantic.insert("accent".to_string(), val.clone());
        }
    }

    // Also inspect `body` / `html` / `main` / `a` / `.cta` / `button` rules when semantic roles are missing.
    for cap in RE_CSS_RULE.captures_iter(css) {
        let selector = cap[1].trim().to_ascii_lowercase();
        let decls = &cap[2];
        let is_page = selector == "body"
            || selector == "html"
            || selector == ":root"
            || selector.split(',').any(|s| {
                let t = s.trim();
                t == "body" || t == "html"
            });
        if is_page {
            if !semantic.contains_key("text")
                && let Some(c) = find_decl(decls, "color")
            {
                semantic.insert("text".to_string(), resolve_var(&c, custom_props));
            }
            if !semantic.contains_key("background")
                && let Some(bg) =
                    find_decl(decls, "background-color").or_else(|| find_decl(decls, "background"))
            {
                let resolved = extract_color_token(&resolve_var(&bg, custom_props));
                if !resolved.is_empty() {
                    semantic.insert("background".to_string(), resolved);
                }
            }
        } else if (selector.contains("cta") || selector.contains("btn") || selector == "button")
            && !semantic.contains_key("primary")
            && let Some(bg) =
                find_decl(decls, "background-color").or_else(|| find_decl(decls, "background"))
        {
            let resolved = extract_color_token(&resolve_var(&bg, custom_props));
            if !resolved.is_empty() {
                semantic.insert("primary".to_string(), resolved);
            }
        } else if (selector == "a" || selector.starts_with("a:") || selector.contains("link"))
            && !semantic.contains_key("accent")
            && let Some(c) = find_decl(decls, "color")
        {
            semantic.insert("accent".to_string(), resolve_var(&c, custom_props));
        }
    }

    ColorTokens {
        semantic,
        custom_properties: custom_props.clone(),
        palette: palette_set.into_iter().collect(),
    }
}

fn extract_color_token(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with('#') || trimmed.starts_with("rgb") || trimmed.starts_with("hsl") {
        return trimmed
            .split_whitespace()
            .next()
            .unwrap_or(trimmed)
            .to_string();
    }
    RE_COLOR_TOKEN
        .find(trimmed)
        .map_or_else(|| trimmed.to_string(), |m| m.as_str().to_string())
}

fn extract_typography(css: &str, custom_props: &BTreeMap<String, String>) -> TypographySpec {
    let mut styles = Vec::new();

    let mut body_family = "sans-serif".to_string();
    let mut body_size = None;
    let mut body_weight = 400_u16;
    let mut body_lh = None;

    let mut h1_family = None;
    let mut h1_size = None;
    let mut h1_weight = 700_u16;
    let mut h1_lh = None;

    for cap in RE_CSS_RULE.captures_iter(css) {
        let sel = cap[1].trim().to_ascii_lowercase();
        let decls = &cap[2];
        let is_page = sel == "body"
            || sel == "html"
            || sel.split(',').any(|s| {
                let t = s.trim();
                t == "body" || t == "html"
            });
        if is_page {
            if let Some(sh) = find_decl(decls, "font") {
                let (fam, sz, wt, lh) = parse_font_shorthand(&resolve_var(&sh, custom_props));
                if let Some(f) = fam {
                    body_family = f;
                }
                if sz.is_some() {
                    body_size = sz;
                }
                if let Some(w) = wt {
                    body_weight = w;
                }
                if lh.is_some() {
                    body_lh = lh;
                }
            }
            if let Some(f) = find_decl(decls, "font-family") {
                body_family = primary_font_name(&resolve_var(&f, custom_props));
            }
            if let Some(s) = find_decl(decls, "font-size") {
                body_size = Some(resolve_var(&s, custom_props));
            }
            if let Some(w) = find_decl(decls, "font-weight")
                && let Ok(parsed) = w.trim().parse::<u16>()
            {
                body_weight = parsed;
            }
            if let Some(lh) = find_decl(decls, "line-height") {
                body_lh = Some(resolve_var(&lh, custom_props));
            }
        } else if sel == "h1" || sel.starts_with("h1,") || sel.contains("heading") {
            if let Some(sh) = find_decl(decls, "font") {
                let (fam, sz, wt, lh) = parse_font_shorthand(&resolve_var(&sh, custom_props));
                if fam.is_some() {
                    h1_family = fam;
                }
                if sz.is_some() {
                    h1_size = sz;
                }
                if let Some(w) = wt {
                    h1_weight = w;
                }
                if lh.is_some() {
                    h1_lh = lh;
                }
            }
            if let Some(f) = find_decl(decls, "font-family") {
                h1_family = Some(primary_font_name(&resolve_var(&f, custom_props)));
            }
            if let Some(s) = find_decl(decls, "font-size") {
                h1_size = Some(resolve_var(&s, custom_props));
            }
            if let Some(w) = find_decl(decls, "font-weight")
                && let Ok(parsed) = w.trim().parse::<u16>()
            {
                h1_weight = parsed;
            }
            if let Some(lh) = find_decl(decls, "line-height") {
                h1_lh = Some(resolve_var(&lh, custom_props));
            }
        }
    }

    if body_size.is_none() && body_family != "sans-serif" {
        body_size = Some("16px".to_string());
    }

    if let Some(size) = body_size {
        styles.push(TypographyStyle {
            family: body_family.clone(),
            size,
            weight: body_weight,
            line_height: body_lh,
            context: "body".to_string(),
        });
    }
    if let Some(size) = h1_size {
        styles.push(TypographyStyle {
            family: h1_family.unwrap_or(body_family),
            size,
            weight: h1_weight,
            line_height: h1_lh,
            context: "heading".to_string(),
        });
    }

    TypographySpec { styles }
}

fn extract_spacing(css: &str) -> SpacingSpec {
    let mut vals = BTreeSet::new();

    for cap in RE_SPACING_DECL.captures_iter(css) {
        for px_cap in RE_PX_VALUE.captures_iter(&cap[1]) {
            if let Ok(v) = px_cap[1].parse::<f64>() {
                let rounded = v.round() as u32;
                if rounded > 0 {
                    vals.insert(rounded);
                }
            }
        }
    }

    let common_px: Vec<u32> = vals.into_iter().collect();
    let scale_type = classify_spacing_scale(&common_px);

    SpacingSpec {
        common_px,
        scale_type,
    }
}

fn classify_spacing_scale(vals: &[u32]) -> SpacingScaleType {
    if vals.len() < 2 {
        return SpacingScaleType::Custom;
    }
    let diffs: Vec<u32> = vals.windows(2).map(|w| w[1] - w[0]).collect();
    if diffs.windows(2).all(|w| w[0] == w[1]) {
        return SpacingScaleType::Linear;
    }
    if vals.iter().all(|&v| v % 4 == 0) {
        return SpacingScaleType::Modular;
    }
    SpacingScaleType::Custom
}

fn extract_border_radii(css: &str) -> Vec<String> {
    let mut set = BTreeSet::new();
    for cap in RE_BORDER_RADIUS.captures_iter(css) {
        set.insert(cap[1].trim().to_string());
    }
    set.into_iter().collect()
}

#[allow(dead_code)]
fn extract_motion_dna(css: &str) -> MotionDna {
    extract_motion_dna_from_sources(css, "")
}

fn extract_motion_dna_from_sources(css: &str, html: &str) -> MotionDna {
    let transitions = RE_TRANSITION
        .captures_iter(css)
        .map(|c| c[1].trim().to_string())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let mut animations_set = BTreeSet::new();
    for c in RE_KEYFRAMES.captures_iter(css) {
        animations_set.insert(c[1].trim().to_string());
    }
    for c in RE_ANIMATION_DECL.captures_iter(css) {
        let val = c[1].trim();
        if !val.is_empty() && !val.eq_ignore_ascii_case("none") {
            animations_set.insert(val.to_string());
        }
    }
    let animations = animations_set.into_iter().collect();

    let easings = RE_EASING_FN
        .captures_iter(css)
        .map(|c| c[1].trim().to_string())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let scroll_timelines = RE_SCROLL_TIMELINE
        .captures_iter(css)
        .map(|c| c[1].trim().to_string())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let view_transitions = RE_VIEW_TRANSITION
        .captures_iter(css)
        .map(|c| c[1].trim().to_string())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let prefers_reduced_motion = css.to_ascii_lowercase().contains("prefers-reduced-motion");

    let haystack = format!("{css}\n{html}").to_ascii_lowercase();
    let library_markers: &[(&str, &[&str])] = &[
        ("gsap", &["gsap", "scrolltrigger"]),
        ("framer-motion", &["framer-motion", "data-framer-appear-id"]),
        ("lottie", &["lottie", "dotlottie"]),
        ("lenis", &["lenis"]),
        ("aos", &["data-aos", "aos.js", "aos.css"]),
        ("swiper", &["swiper"]),
        ("three", &["three.js", "three.min.js", "three.module"]),
        ("animejs", &["animejs", "anime.min.js"]),
        ("rive", &["rive-app", "@rive-app", "rive.wasm"]),
    ];
    let mut libraries = Vec::new();
    for (name, needles) in library_markers {
        if needles.iter().any(|n| haystack.contains(n)) {
            libraries.push((*name).to_string());
        }
    }

    let shadows = RE_BOX_SHADOW
        .captures_iter(css)
        .map(|c| c[1].trim().to_string())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    MotionDna {
        transitions,
        animations,
        easings,
        scroll_timelines,
        view_transitions,
        prefers_reduced_motion,
        libraries,
        shadows,
    }
}

fn find_decl(decls: &str, prop: &str) -> Option<String> {
    for part in decls.split(';') {
        if let Some((k, v)) = part.split_once(':')
            && k.trim().eq_ignore_ascii_case(prop)
        {
            return Some(v.trim().to_string());
        }
    }
    None
}

fn parse_font_shorthand(
    raw: &str,
) -> (Option<String>, Option<String>, Option<u16>, Option<String>) {
    if let Some(cap) = RE_FONT_SHORTHAND.captures(raw.trim()) {
        let weight = cap.get(1).and_then(|m| {
            let s = m.as_str();
            if s.eq_ignore_ascii_case("bold") {
                Some(700)
            } else {
                s.parse::<u16>().ok()
            }
        });
        let size = cap.get(2).map(|m| m.as_str().to_string());
        let line_height = cap.get(3).map(|m| m.as_str().to_string());
        let family = cap.get(4).map(|m| primary_font_name(m.as_str()));
        return (family, size, weight, line_height);
    }
    (None, None, None, None)
}

fn primary_font_name(raw: &str) -> String {
    raw.split(',')
        .next()
        .unwrap_or(raw)
        .trim()
        .trim_matches(|c| c == '\'' || c == '"')
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_core_tokens_cap_confidence_to_low() {
        let html = r#"<html><head><style>:root { --foo: 1; --bar: 2; } body { padding: 16px; }</style></head><body>Hi</body></html>"#;
        let spec = extract_static_design("https://example.com", html);
        assert!(spec.colors.semantic.is_empty());
        assert!(spec.typography.styles.is_empty());
        assert!(spec.border_radius.is_empty());
        assert_eq!(spec.confidence, ConfidenceTier::Low);
        assert!(spec.confidence_score <= 0.40);
        // DESIGN.md wraps every YAML block in triple-backtick fences.
        let fence_count = spec.design_md.matches("```yaml").count();
        assert_eq!(fence_count, 4);
        assert_eq!(spec.design_md.matches("```").count(), 8);
    }

    #[test]
    fn extract_motion_dna_detects_timelines_easings_and_libraries() {
        let html = r#"
        <html>
          <head>
            <style>
              .card {
                transition: transform 240ms cubic-bezier(0.22, 1, 0.36, 1);
                animation: fade-in 400ms linear(0, 0.5, 1) forwards;
                animation-timeline: scroll();
                view-transition-name: hero-card;
              }
              @media (prefers-reduced-motion: reduce) {
                .card { transition: none; }
              }
            </style>
            <script src="https://cdn.example.com/gsap.min.js"></script>
          </head>
          <body data-aos="fade-up" class="lenis">Hello</body>
        </html>
        "#;
        let spec = extract_static_design("https://motion.dev", html);
        let dna = &spec.motion_dna;
        assert!(!dna.animations.is_empty());
        assert!(dna.easings.iter().any(|e| e.contains("cubic-bezier")));
        assert!(dna.easings.iter().any(|e| e.contains("linear(")));
        assert!(!dna.scroll_timelines.is_empty());
        assert!(dna.view_transitions.iter().any(|v| v == "hero-card"));
        assert!(dna.prefers_reduced_motion);
        assert!(dna.libraries.contains(&"gsap".to_string()));
        assert!(dna.libraries.contains(&"aos".to_string()));
        assert!(dna.libraries.contains(&"lenis".to_string()));
        assert!(spec.design_md.contains("## Motion DNA"));
        assert!(spec.design_md.contains("prefersReducedMotion: true"));
    }
}

//! Curated open-source font discovery and typographic pairing suggestions.
//!
//! Zero API keys, zero network calls: the catalog is embedded directly from
//! `crates/bs-dev/data/fonts.json` covering Google Fonts, Fontshare, Bunny Fonts,
//! and Open Foundry.

pub mod extended;
pub mod grade;

use std::fmt;
use std::path::Path;
use std::sync::LazyLock;

use bs_core::overlay::{OverlayDiagnostic, OverlayEntry, load_overlay_dir, resolve_sources_dir};
use serde::{Deserialize, Serialize};

pub use crate::design::references::gwfh_font_url;
pub use extended::{
    DEFAULT_FONTSOURCE_CACHE_TTL, FONTSOURCE_METADATA_URL, FontsourceEntry, HygieneCheck,
    TypeScale, TypeScaleRatio, TypeScaleStep, TypographyHygieneReport, audit_typography_hygiene,
    fetch_fontsource_catalog, generate_type_scale, parse_fontsource_metadata,
    search_fontsource_entries,
};
pub use grade::{
    FontGradeFinding, FontPsychologyReport, TypographyGradeInput, TypographyGradeReport,
    font_psychology, grade_typography,
};

const FONTS_JSON: &str = include_str!("../../data/fonts.json");

static CATALOG: LazyLock<Vec<FontEntry>> =
    LazyLock::new(|| load_font_catalog_from_dir(resolve_sources_dir().as_deref()).0);

/// Loads the embedded font catalog merged with an optional `fonts.toml` / `fonts.json` overlay directory.
#[must_use]
#[optimize(size)]
pub fn load_font_catalog_from_dir(dir: Option<&Path>) -> (Vec<FontEntry>, Vec<OverlayDiagnostic>) {
    let defaults: Vec<FontEntry> = serde_json::from_str(FONTS_JSON)
        .expect("embedded crates/bs-dev/data/fonts.json must be valid");
    let Some(dir) = dir else {
        return (defaults, Vec::new());
    };
    let overlay = load_overlay_dir(dir, "fonts", "fonts", defaults);
    (overlay.items, overlay.diagnostics)
}

/// Broad typographic classification of a font family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FontCategory {
    SansSerif,
    Serif,
    Display,
    Mono,
    Handwriting,
}

impl FontCategory {
    /// Parse a category string loosely (e.g. `"sans"`, `"sans-serif"`, `"sans_serif"`, `"monospace"`).
    pub fn parse_loose(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "sans" | "sans-serif" | "grotesque" | "neo-grotesque" | "geometric" => {
                Some(Self::SansSerif)
            }
            "serif" | "slab" | "editorial" => Some(Self::Serif),
            "display" | "headline" | "poster" | "decorative" => Some(Self::Display),
            "mono" | "monospace" | "code" | "fixed" => Some(Self::Mono),
            "handwriting" | "hand" | "script" | "cursive" => Some(Self::Handwriting),
            _ => None,
        }
    }
}

impl fmt::Display for FontCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SansSerif => f.write_str("sans-serif"),
            Self::Serif => f.write_str("serif"),
            Self::Display => f.write_str("display"),
            Self::Mono => f.write_str("mono"),
            Self::Handwriting => f.write_str("handwriting"),
        }
    }
}

/// Distribution source / foundry hosting the font family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FontSource {
    GoogleFonts,
    Fontshare,
    BunnyFonts,
    OpenFoundry,
}

impl FontSource {
    /// Parse a source string loosely (e.g. `"google"`, `"google-fonts"`, `"fontshare"`, `"bunny"`).
    pub fn parse_loose(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "google" | "google-fonts" | "gf" => Some(Self::GoogleFonts),
            "fontshare" | "fs" | "itf" => Some(Self::Fontshare),
            "bunny" | "bunny-fonts" | "bf" => Some(Self::BunnyFonts),
            "open-foundry" | "openfoundry" | "of" => Some(Self::OpenFoundry),
            _ => None,
        }
    }
}

impl fmt::Display for FontSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GoogleFonts => f.write_str("google-fonts"),
            Self::Fontshare => f.write_str("fontshare"),
            Self::BunnyFonts => f.write_str("bunny-fonts"),
            Self::OpenFoundry => f.write_str("open-foundry"),
        }
    }
}

/// Single curated font entry in the embedded catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontEntry {
    pub family: String,
    pub slug: String,
    pub category: FontCategory,
    pub source: FontSource,
    #[serde(default)]
    pub weights: Vec<u16>,
    #[serde(default)]
    pub variable: bool,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub designer: String,
    #[serde(default)]
    pub styles: Vec<String>,
    #[serde(default)]
    pub pairings: Vec<String>,
    #[serde(default)]
    pub cdn_url: String,
    #[serde(default)]
    pub css_import: String,
    #[serde(default)]
    pub tailwind_snippet: String,
    #[serde(default)]
    pub description: String,
}

impl OverlayEntry for FontEntry {
    fn id(&self) -> &str {
        &self.slug
    }

    fn urls(&self) -> Vec<&str> {
        if self.cdn_url.is_empty() {
            Vec::new()
        } else {
            vec![self.cdn_url.as_str()]
        }
    }
}

/// Ready-to-use typographic pairing recommendation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontPairing {
    pub name: String,
    pub style: String,
    pub heading: FontEntry,
    pub body: FontEntry,
    pub mono: Option<FontEntry>,
    pub rationale: String,
    pub css_snippet: String,
    pub tailwind_snippet: String,
}

struct PairingPreset {
    name: &'static str,
    style: &'static str,
    keywords: &'static [&'static str],
    heading: &'static str,
    body: &'static str,
    mono: Option<&'static str>,
    rationale: &'static str,
}

const PAIRING_PRESETS: &[PairingPreset] = &[
    PairingPreset {
        name: "Modern SaaS",
        style: "saas",
        keywords: &["saas", "startup", "product", "clean", "modern", "ui"],
        heading: "Plus Jakarta Sans",
        body: "Inter",
        mono: Some("JetBrains Mono"),
        rationale: "Geometric warmth in headlines paired with high-legibility screen UI body copy and crisp ligature code blocks.",
    },
    PairingPreset {
        name: "Developer Precision",
        style: "developer",
        keywords: &[
            "developer",
            "dev",
            "docs",
            "cli",
            "tech",
            "dashboard",
            "minimal",
        ],
        heading: "Geist",
        body: "Inter",
        mono: Some("Geist Mono"),
        rationale: "Swiss-inspired neutrality built for dense developer interfaces, technical docs, and API explorers.",
    },
    PairingPreset {
        name: "Editorial Contrast",
        style: "editorial",
        keywords: &[
            "editorial",
            "magazine",
            "blog",
            "publishing",
            "story",
            "reading",
        ],
        heading: "Playfair Display",
        body: "Inter",
        mono: Some("IBM Plex Mono"),
        rationale: "High-contrast transitional serif headings create authority while neutral sans body text keeps long reads effortless.",
    },
    PairingPreset {
        name: "Warm Storytelling",
        style: "warm",
        keywords: &["warm", "soft", "friendly", "brand", "expressive", "essay"],
        heading: "Fraunces",
        body: "Figtree",
        mono: Some("JetBrains Mono"),
        rationale: "Optical-size soft serif display type anchored by an approachable geometric-humanist sans.",
    },
    PairingPreset {
        name: "Luxury Studio",
        style: "luxury",
        keywords: &[
            "luxury",
            "fashion",
            "studio",
            "elegant",
            "agency",
            "portfolio",
        ],
        heading: "Instrument Serif",
        body: "Instrument Sans",
        mono: None,
        rationale: "Condensed high-tension serif headlines harmonized with its native neo-grotesque companion.",
    },
    PairingPreset {
        name: "Fontshare Agency",
        style: "agency",
        keywords: &[
            "agency",
            "creative",
            "bold",
            "fontshare",
            "startup",
            "modern",
        ],
        heading: "Clash Display",
        body: "Satoshi",
        mono: Some("JetBrains Mono"),
        rationale: "Tight-aperture bold grotesque headlines balanced by clean, modernist neo-grotesque body text.",
    },
    PairingPreset {
        name: "Neo-Brutalist",
        style: "brutalist",
        keywords: &[
            "brutalist",
            "poster",
            "bold",
            "heavy",
            "experimental",
            "avant-garde",
        ],
        heading: "Space Grotesk",
        body: "Inter",
        mono: Some("Space Mono"),
        rationale: "Geometric eccentricity and fixed-width accents give brutalist grids sharp technical character.",
    },
    PairingPreset {
        name: "Enterprise System",
        style: "enterprise",
        keywords: &[
            "enterprise",
            "corporate",
            "fintech",
            "accessible",
            "docs",
            "data",
        ],
        heading: "IBM Plex Sans",
        body: "IBM Plex Sans",
        mono: Some("IBM Plex Mono"),
        rationale: "Cohesive IBM Plex superfamily delivering institutional trust, tabular clarity, and multilingual coverage.",
    },
    PairingPreset {
        name: "Academic & Longform",
        style: "academic",
        keywords: &[
            "academic",
            "research",
            "book",
            "literature",
            "classic",
            "reading",
        ],
        heading: "Source Serif 4",
        body: "Source Sans 3",
        mono: Some("Source Code Pro"),
        rationale: "Adobe's matched open-source trio excels in papers, documentation, and text-heavy monographs.",
    },
    PairingPreset {
        name: "GDPR Privacy Stack",
        style: "gdpr",
        keywords: &["gdpr", "privacy", "bunny", "europe", "clean"],
        heading: "Raleway",
        body: "Karla",
        mono: Some("Roboto Mono"),
        rationale: "Self-contained EU-friendly font pairing served directly from Bunny Fonts without Google tracking.",
    },
    PairingPreset {
        name: "Editorial Luxury (Fontshare)",
        style: "fashion",
        keywords: &["fashion", "luxury", "serif", "editorial", "fontshare"],
        heading: "Zodiak",
        body: "Switzer",
        mono: Some("IBM Plex Mono"),
        rationale: "Razor-sharp spiky editorial serif balanced against classic 1980s Swiss grotesque proportions.",
    },
    PairingPreset {
        name: "Retro Arcade",
        style: "retro",
        keywords: &["retro", "pixel", "gaming", "arcade", "playful", "8bit"],
        heading: "Silkscreen",
        body: "Space Grotesk",
        mono: Some("JetBrains Mono"),
        rationale: "Crisp bitmap display badges anchored by readable modern grotesque body typography.",
    },
];

/// Return the full embedded catalog of curated open-source fonts.
pub fn catalog() -> &'static [FontEntry] {
    CATALOG.as_slice()
}

/// Return the number of fonts in the embedded catalog.
pub fn font_count() -> usize {
    CATALOG.len()
}

/// Look up a single font by exact family name or slug (case-insensitive).
pub fn get_font(name_or_slug: &str) -> Option<&'static FontEntry> {
    let needle = name_or_slug.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return None;
    }
    let slug_needle = needle.replace(' ', "-");
    CATALOG.iter().find(|entry| {
        entry.family.to_ascii_lowercase() == needle
            || entry.slug.to_ascii_lowercase() == needle
            || entry.slug.to_ascii_lowercase() == slug_needle
    })
}

/// Search the embedded font catalog with optional query, category, and source filters.
///
/// Results are deterministically scored and truncated to `limit` (a `limit` of `0`
/// returns all matching entries).
pub fn search_fonts(
    query: Option<&str>,
    category: Option<FontCategory>,
    source: Option<FontSource>,
    limit: usize,
) -> Vec<&'static FontEntry> {
    let q = query
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    let mut scored: Vec<(u32, usize, &'static FontEntry)> = CATALOG
        .iter()
        .enumerate()
        .filter_map(|(idx, entry)| {
            if let Some(cat) = category
                && entry.category != cat
            {
                return None;
            }
            if let Some(src) = source
                && entry.source != src
            {
                return None;
            }

            let score = match &q {
                None => 1,
                Some(needle) => score_font_match(entry, needle),
            };

            if score == 0 {
                None
            } else {
                Some((score, idx, entry))
            }
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    let iter = scored.into_iter().map(|(_, _, entry)| entry);
    if limit == 0 {
        iter.collect()
    } else {
        iter.take(limit).collect()
    }
}

fn score_font_match(entry: &FontEntry, needle: &str) -> u32 {
    let family = entry.family.to_ascii_lowercase();
    let slug = entry.slug.to_ascii_lowercase();
    let designer = entry.designer.to_ascii_lowercase();
    let license = entry.license.to_ascii_lowercase();
    let desc = entry.description.to_ascii_lowercase();
    let cat = entry.category.to_string();
    let src = entry.source.to_string();

    if family == needle || slug == needle {
        return 100;
    }

    let mut score = 0u32;
    for token in needle.split_whitespace() {
        let mut matched = false;
        if family.starts_with(token) || slug.starts_with(token) {
            score += 40;
            matched = true;
        } else if family.contains(token) || slug.contains(token) {
            score += 25;
            matched = true;
        }
        if entry.styles.iter().any(|s| s.to_ascii_lowercase() == token) {
            score += 20;
            matched = true;
        } else if entry
            .styles
            .iter()
            .any(|s| s.to_ascii_lowercase().contains(token))
        {
            score += 10;
            matched = true;
        }
        if cat.contains(token) || src.contains(token) {
            score += 12;
            matched = true;
        }
        if designer.contains(token) {
            score += 8;
            matched = true;
        }
        if license.contains(token) {
            score += 6;
            matched = true;
        }
        if desc.contains(token) {
            score += 5;
            matched = true;
        }
        if !matched {
            return 0;
        }
    }
    score
}

/// Suggest cohesive font pairings for either a style keyword (e.g. `"saas"`, `"editorial"`,
/// `"developer"`, `"luxury"`, `"brutalist"`) or a specific font name (e.g. `"Inter"`, `"Playfair Display"`).
pub fn suggest_pairings(style_or_font: &str) -> Vec<FontPairing> {
    let needle = style_or_font.trim().to_ascii_lowercase();
    let mut results = Vec::new();

    // 1. If the input names a specific font in the catalog, build pairings from its curated list first.
    if let Some(anchor) = get_font(&needle) {
        let default_mono = get_font("JetBrains Mono").cloned();
        for partner_name in &anchor.pairings {
            if let Some(partner) = get_font(partner_name) {
                let (heading, body, mono) = match (anchor.category, partner.category) {
                    (FontCategory::Mono, _) => {
                        (partner.clone(), partner.clone(), Some(anchor.clone()))
                    }
                    (_, FontCategory::Mono) => {
                        (anchor.clone(), anchor.clone(), Some(partner.clone()))
                    }
                    (FontCategory::Display | FontCategory::Serif, FontCategory::SansSerif) => {
                        (anchor.clone(), partner.clone(), default_mono.clone())
                    }
                    (FontCategory::SansSerif, FontCategory::Display | FontCategory::Serif) => {
                        (partner.clone(), anchor.clone(), default_mono.clone())
                    }
                    _ => (anchor.clone(), partner.clone(), default_mono.clone()),
                };

                let style_label = anchor
                    .styles
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "balanced".to_string());
                let rationale = format!(
                    "Curated pairing combining {} ({}) with {} ({}).",
                    heading.family, heading.category, body.family, body.category
                );
                results.push(build_pairing(
                    format!("{} + {}", heading.family, body.family),
                    style_label,
                    heading,
                    body,
                    mono,
                    rationale,
                ));
            }
        }
    }

    // 2. Match curated style presets by style name, keywords, or referenced font names.
    for preset in PAIRING_PRESETS {
        let matches = needle.is_empty()
            || preset.style.eq_ignore_ascii_case(&needle)
            || preset.name.to_ascii_lowercase().contains(&needle)
            || preset
                .keywords
                .iter()
                .any(|kw| needle.contains(kw) || kw.contains(needle.as_str()))
            || preset.heading.to_ascii_lowercase().contains(&needle)
            || preset.body.to_ascii_lowercase().contains(&needle)
            || preset
                .mono
                .is_some_and(|m| m.to_ascii_lowercase().contains(&needle));

        if matches && let Some(pairing) = preset_to_pairing(preset) {
            let duplicate = results.iter().any(|p| {
                p.heading.slug == pairing.heading.slug && p.body.slug == pairing.body.slug
            });
            if !duplicate {
                results.push(pairing);
            }
        }
    }

    // 3. Fallback to top general-purpose presets if query had no direct match.
    if results.is_empty() {
        for preset in PAIRING_PRESETS.iter().take(3) {
            if let Some(pairing) = preset_to_pairing(preset) {
                results.push(pairing);
            }
        }
    }

    results
}

fn preset_to_pairing(preset: &PairingPreset) -> Option<FontPairing> {
    let heading = get_font(preset.heading)?.clone();
    let body = get_font(preset.body)?.clone();
    let mono = preset.mono.and_then(get_font).cloned();
    Some(build_pairing(
        preset.name.to_string(),
        preset.style.to_string(),
        heading,
        body,
        mono,
        preset.rationale.to_string(),
    ))
}

fn build_pairing(
    name: String,
    style: String,
    heading: FontEntry,
    body: FontEntry,
    mono: Option<FontEntry>,
    rationale: String,
) -> FontPairing {
    let mut imports = Vec::new();
    imports.push(heading.css_import.clone());
    if body.slug != heading.slug {
        imports.push(body.css_import.clone());
    }
    if let Some(ref m) = mono
        && m.slug != heading.slug
        && m.slug != body.slug
    {
        imports.push(m.css_import.clone());
    }
    let css_snippet = imports.join("\n");

    let mono_tw = mono
        .as_ref()
        .map(|m| {
            format!(
                ",\n  mono: ['{}', 'ui-monospace', 'SFMono-Regular', 'monospace']",
                m.family
            )
        })
        .unwrap_or_default();
    let tailwind_snippet = format!(
        "fontFamily: {{\n  display: ['{}', 'system-ui', 'sans-serif'],\n  sans: ['{}', 'ui-sans-serif', 'system-ui', 'sans-serif']{}\n}}",
        heading.family, body.family, mono_tw
    );

    FontPairing {
        name,
        style,
        heading,
        body,
        mono,
        rationale,
        css_snippet,
        tailwind_snippet,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_has_80_plus_unique_fonts() {
        let all = catalog();
        assert!(all.len() >= 80, "expected >= 80 fonts, got {}", all.len());

        let mut slugs = HashSet::new();
        for entry in all {
            assert!(!entry.family.is_empty());
            assert!(!entry.slug.is_empty());
            assert!(!entry.weights.is_empty());
            assert!(!entry.license.is_empty());
            assert!(!entry.cdn_url.is_empty());
            assert!(!entry.tailwind_snippet.is_empty());
            assert!(
                slugs.insert(entry.slug.as_str()),
                "duplicate font slug: {}",
                entry.slug
            );
        }
    }

    #[test]
    fn catalog_covers_all_sources_and_categories() {
        let all = catalog();
        for src in [
            FontSource::GoogleFonts,
            FontSource::Fontshare,
            FontSource::BunnyFonts,
            FontSource::OpenFoundry,
        ] {
            assert!(all.iter().any(|f| f.source == src), "missing source: {src}");
        }

        for cat in [
            FontCategory::SansSerif,
            FontCategory::Serif,
            FontCategory::Display,
            FontCategory::Mono,
            FontCategory::Handwriting,
        ] {
            assert!(
                all.iter().any(|f| f.category == cat),
                "missing category: {cat}"
            );
        }
    }

    #[test]
    fn search_filters_by_query_category_source_and_limit() {
        let exact = search_fonts(Some("Inter"), None, None, 5);
        assert_eq!(exact[0].family, "Inter");

        let monos = search_fonts(None, Some(FontCategory::Mono), None, 0);
        assert!(monos.len() >= 8);
        assert!(monos.iter().all(|f| f.category == FontCategory::Mono));

        let fontshare = search_fonts(None, None, Some(FontSource::Fontshare), 5);
        assert_eq!(fontshare.len(), 5);
        assert!(fontshare.iter().all(|f| f.source == FontSource::Fontshare));

        let bunny_mono = search_fonts(
            None,
            Some(FontCategory::Mono),
            Some(FontSource::BunnyFonts),
            10,
        );
        assert!(!bunny_mono.is_empty());
        assert!(
            bunny_mono
                .iter()
                .all(|f| f.category == FontCategory::Mono && f.source == FontSource::BunnyFonts)
        );
    }

    #[test]
    fn suggest_pairings_by_style_and_font() {
        let saas = suggest_pairings("saas");
        assert!(!saas.is_empty());
        assert!(saas[0].heading.family == "Plus Jakarta Sans");
        assert!(saas[0].tailwind_snippet.contains("fontFamily"));

        let by_font = suggest_pairings("Playfair Display");
        assert!(!by_font.is_empty());
        assert!(
            by_font
                .iter()
                .any(|p| p.heading.family == "Playfair Display")
        );

        let fallback = suggest_pairings("nonexistent-style-xyz");
        assert!(!fallback.is_empty());
    }

    #[test]
    fn fonts_overlay_merges_disables_and_handles_missing_dir() {
        let missing =
            std::env::temp_dir().join(format!("bs_dev_fonts_missing_{}", std::process::id()));
        let (defaults, diags) = load_font_catalog_from_dir(Some(&missing));
        assert!(diags.is_empty());
        let first_slug = defaults[0].slug.clone();

        let dir = std::env::temp_dir().join(format!("bs_dev_fonts_overlay_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let toml = format!(
            r#"
disable = ["{first_slug}"]

[[fonts]]
family = "Custom Sans"
slug = "custom-sans"
category = "sans-serif"
source = "google-fonts"
cdn_url = "https://fonts.googleapis.com/css2?family=Inter"

[[fonts]]
family = "Bad Font"
slug = "bad-font"
category = "sans-serif"
source = "google-fonts"
cdn_url = "http://localhost:8080/font.css"
"#
        );
        std::fs::write(dir.join("fonts.toml"), toml).unwrap();

        let (merged, diags) = load_font_catalog_from_dir(Some(&dir));
        let _ = std::fs::remove_dir_all(&dir);

        assert!(!merged.iter().any(|f| f.slug == first_slug));
        assert!(merged.iter().any(|f| f.slug == "custom-sans"));
        assert!(!merged.iter().any(|f| f.slug == "bad-font"));
        assert!(!diags.is_empty());
    }
}

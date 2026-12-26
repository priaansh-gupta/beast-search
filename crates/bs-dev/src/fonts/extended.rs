//! Extended font lookup (Fontsource metadata cache), modular type scale generation,
//! and typography hygiene auditing.

use std::path::PathBuf;
use std::time::Duration;

use bs_core::{
    BeastError, FileCache, Result,
    traits::{FetchRequest, Fetcher, HttpMethod},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::FontCategory;

/// Zero-key Fontsource metadata endpoint (`1,700+` Google Fonts).
pub const FONTSOURCE_METADATA_URL: &str = "https://api.fontsource.org/v1/fonts";

/// Default cache TTL for the Fontsource catalog (24 hours).
pub const DEFAULT_FONTSOURCE_CACHE_TTL: Duration = Duration::from_secs(24 * 3_600);

/// A single font family record from Fontsource `google-font-metadata`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontsourceEntry {
    pub id: String,
    pub family: String,
    pub category: String,
    pub weights: Vec<u16>,
    pub styles: Vec<String>,
    pub subsets: Vec<String>,
    pub variable: bool,
    pub def_subset: String,
    pub version: String,
    pub cdn_css_url: String,
}

/// Fetches the zero-key Fontsource catalog with persistent caching.
///
/// Falls back to an empty list only if explicitly unparseable; returns a cached
/// snapshot whenever fresh (or when `refresh` is false).
pub async fn fetch_fontsource_catalog(
    fetcher: &dyn Fetcher,
    cache_dir: Option<&str>,
    refresh: bool,
) -> Result<Vec<FontsourceEntry>> {
    let cache = match cache_dir {
        Some(dir) if !dir.trim().is_empty() => FileCache::with_dir(PathBuf::from(dir.trim())),
        _ => FileCache::new("fonts"),
    };
    let cache_key = "fontsource:v1:fonts";

    if !refresh
        && let Some(cached) =
            cache.get_with_ttl::<Vec<FontsourceEntry>>(cache_key, DEFAULT_FONTSOURCE_CACHE_TTL)
    {
        return Ok(cached);
    }

    let req = FetchRequest {
        url: FONTSOURCE_METADATA_URL.to_string(),
        method: HttpMethod::Get,
        allow_fallbacks: false,
        solve_challenges: false,
        max_bytes: 8 * 1024 * 1024,
        headers: vec![
            ("Accept".to_string(), "application/json".to_string()),
            ("User-Agent".to_string(), bs_core::USER_AGENT.to_string()),
        ],
        ..Default::default()
    };

    let resp = fetcher.fetch(req).await?;
    if resp.status >= 400 {
        return Err(BeastError::HttpStatus(resp.status));
    }

    let entries = parse_fontsource_metadata(&resp.body)?;
    cache.set(cache_key, &entries, DEFAULT_FONTSOURCE_CACHE_TTL);
    Ok(entries)
}

/// Parses raw JSON bytes from `https://api.fontsource.org/v1/fonts`.
pub fn parse_fontsource_metadata(bytes: &[u8]) -> Result<Vec<FontsourceEntry>> {
    let raw: Vec<Value> = serde_json::from_slice(bytes).map_err(|e| {
        BeastError::ExtractionFailed(format!("invalid fontsource metadata JSON: {e}"))
    })?;

    let mut out = Vec::with_capacity(raw.len());
    for item in raw {
        let Some(id) = item["id"].as_str().map(str::to_string) else {
            continue;
        };
        let family = item["family"].as_str().unwrap_or(&id).to_string();
        let category = item["category"]
            .as_str()
            .unwrap_or("sans-serif")
            .to_string();
        let weights = item["weights"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_u64)
                    .filter_map(|w| u16::try_from(w).ok())
                    .collect()
            })
            .unwrap_or_default();
        let styles = string_array(&item["styles"]);
        let subsets = string_array(&item["subsets"]);
        let variable = item["variable"].as_bool().unwrap_or(false);
        let def_subset = item["defSubset"].as_str().unwrap_or("latin").to_string();
        let version = item["version"].as_str().unwrap_or("").to_string();
        let cdn_css_url = format!("https://cdn.jsdelivr.net/npm/@fontsource/{id}/index.css");

        out.push(FontsourceEntry {
            id,
            family,
            category,
            weights,
            styles,
            subsets,
            variable,
            def_subset,
            version,
            cdn_css_url,
        });
    }
    Ok(out)
}

fn string_array(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Filters and ranks a loaded Fontsource catalog by optional query and category.
#[must_use]
pub fn search_fontsource_entries<'a>(
    entries: &'a [FontsourceEntry],
    query: Option<&str>,
    category: Option<FontCategory>,
    limit: usize,
) -> Vec<&'a FontsourceEntry> {
    let q = query
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    let mut scored: Vec<(u32, &'a FontsourceEntry)> = entries
        .iter()
        .filter_map(|entry| {
            if let Some(cat) = category {
                let parsed = FontCategory::parse_loose(&entry.category);
                if parsed != Some(cat) {
                    return None;
                }
            }
            let score = match &q {
                None => 1,
                Some(needle) => {
                    let fam = entry.family.to_ascii_lowercase();
                    let id = entry.id.to_ascii_lowercase();
                    if fam == *needle || id == *needle {
                        100
                    } else if fam.starts_with(needle) || id.starts_with(needle) {
                        60
                    } else if fam.contains(needle) || id.contains(needle) {
                        30
                    } else {
                        0
                    }
                }
            };
            if score > 0 {
                Some((score, entry))
            } else {
                None
            }
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.family.cmp(&b.1.family)));
    let max_items = if limit == 0 { 25 } else { limit };
    scored.into_iter().take(max_items).map(|(_, e)| e).collect()
}

/// Standard modular typographic scale ratios.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TypeScaleRatio {
    MinorSecond,
    MajorSecond,
    MinorThird,
    MajorThird,
    PerfectFourth,
    AugmentedFourth,
    PerfectFifth,
    GoldenRatio,
}

impl TypeScaleRatio {
    /// Numeric ratio multiplier.
    #[must_use]
    pub const fn value(self) -> f64 {
        match self {
            Self::MinorSecond => 1.067,
            Self::MajorSecond => 1.125,
            Self::MinorThird => 1.200,
            Self::MajorThird => 1.250,
            Self::PerfectFourth => 1.333,
            Self::AugmentedFourth => 1.414,
            Self::PerfectFifth => 1.500,
            Self::GoldenRatio => 1.618,
        }
    }

    /// Parses a ratio name or common alias.
    #[must_use]
    pub fn parse_loose(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "minor-second" | "1.067" => Some(Self::MinorSecond),
            "major-second" | "1.125" => Some(Self::MajorSecond),
            "minor-third" | "1.2" | "1.200" => Some(Self::MinorThird),
            "major-third" | "1.25" | "1.250" => Some(Self::MajorThird),
            "perfect-fourth" | "1.333" => Some(Self::PerfectFourth),
            "augmented-fourth" | "1.414" => Some(Self::AugmentedFourth),
            "perfect-fifth" | "1.5" | "1.500" => Some(Self::PerfectFifth),
            "golden-ratio" | "golden" | "1.618" => Some(Self::GoldenRatio),
            _ => None,
        }
    }
}

/// A single generated step on a modular type scale.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypeScaleStep {
    pub name: String,
    pub step: i32,
    pub px: f64,
    pub rem: f64,
    pub clamp_css: String,
    pub line_height: f64,
    pub letter_spacing_em: f64,
}

/// Generated modular type scale with responsive `clamp()` values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypeScale {
    pub base_px: f64,
    pub ratio: f64,
    pub min_viewport_px: f64,
    pub max_viewport_px: f64,
    pub steps: Vec<TypeScaleStep>,
}

/// Generates a modular type scale covering `xs` through `4xl` in `px`, `rem`, and fluid `clamp()`.
#[must_use]
pub fn generate_type_scale(
    base_px: f64,
    ratio: TypeScaleRatio,
    min_viewport_px: f64,
    max_viewport_px: f64,
) -> TypeScale {
    let base = if base_px.is_finite() && base_px > 0.0 {
        base_px
    } else {
        16.0
    };
    let min_vp = min_viewport_px.max(320.0);
    let max_vp = max_viewport_px.max(min_vp + 100.0);
    let r = ratio.value();

    let defs: &[(&str, i32)] = &[
        ("xs", -2),
        ("sm", -1),
        ("base", 0),
        ("lg", 1),
        ("xl", 2),
        ("2xl", 3),
        ("3xl", 4),
        ("4xl", 5),
    ];

    let steps = defs
        .iter()
        .map(|&(name, exp)| {
            let max_px = base * r.powi(exp);
            let min_ratio = 1.0 + (r - 1.0) * 0.6;
            let min_px = (base * min_ratio.powi(exp)).min(max_px);
            let min_rem = min_px / 16.0;
            let max_rem = max_px / 16.0;
            let slope_vw = ((max_px - min_px) / (max_vp - min_vp)) * 100.0;
            let intercept_rem = (min_px - (slope_vw / 100.0) * min_vp) / 16.0;
            let clamp_css = if (max_px - min_px).abs() < 0.25 {
                format!("{:.3}rem", max_rem)
            } else {
                format!(
                    "clamp({min_rem:.3}rem, {intercept_rem:.3}rem + {slope_vw:.3}vw, {max_rem:.3}rem)"
                )
            };

            let line_height = if exp >= 4 {
                1.1
            } else if exp >= 2 {
                1.2
            } else if exp == 1 {
                1.35
            } else {
                1.55
            };
            let letter_spacing_em = if exp >= 4 {
                -0.025
            } else if exp >= 2 {
                -0.015
            } else if exp < 0 {
                0.01
            } else {
                0.0
            };

            TypeScaleStep {
                name: name.to_string(),
                step: exp,
                px: (max_px * 100.0).round() / 100.0,
                rem: (max_rem * 1000.0).round() / 1000.0,
                clamp_css,
                line_height,
                letter_spacing_em,
            }
        })
        .collect();

    TypeScale {
        base_px: base,
        ratio: r,
        min_viewport_px: min_vp,
        max_viewport_px: max_vp,
        steps,
    }
}

/// Single typography hygiene check finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HygieneCheck {
    pub rule: String,
    pub passed: bool,
    pub message: String,
}

/// Report produced by [`audit_typography_hygiene`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypographyHygieneReport {
    pub score: u8,
    pub checks: Vec<HygieneCheck>,
}

/// Audits core typographic readability and performance hygiene rules.
#[must_use]
pub fn audit_typography_hygiene(
    body_px: f64,
    line_height: f64,
    measure_chars: usize,
    font_family_count: usize,
    uses_tabular_nums: bool,
) -> TypographyHygieneReport {
    let mut checks = Vec::new();

    let body_ok = body_px >= 14.0;
    checks.push(HygieneCheck {
        rule: "body-size".to_string(),
        passed: body_ok,
        message: if body_ok {
            format!("Body size ({body_px:.1}px) meets minimum readable threshold (>= 14px).")
        } else {
            format!("Body size ({body_px:.1}px) is small; target 16px for comfortable reading.")
        },
    });

    let lh_ok = (1.4..=1.8).contains(&line_height);
    checks.push(HygieneCheck {
        rule: "line-height".to_string(),
        passed: lh_ok,
        message: if lh_ok {
            format!("Line height ({line_height:.2}) is inside the optimal 1.4-1.8 range.")
        } else {
            format!(
                "Line height ({line_height:.2}) is outside 1.4-1.8; adjust for body legibility."
            )
        },
    });

    let measure_ok = (45..=75).contains(&measure_chars);
    checks.push(HygieneCheck {
        rule: "measure".to_string(),
        passed: measure_ok,
        message: if measure_ok {
            format!("Line measure ({measure_chars}ch) is optimal (45-75ch).")
        } else {
            format!("Line measure ({measure_chars}ch) drifts from 45-75ch; apply max-w-[65ch].")
        },
    });

    let families_ok = font_family_count <= 3;
    checks.push(HygieneCheck {
        rule: "family-budget".to_string(),
        passed: families_ok,
        message: if families_ok {
            format!("Using {font_family_count} font families keeps webfont payload lean (<= 3).")
        } else {
            format!("Using {font_family_count} font families adds layout shift/bandwidth risk; cap at 2-3.")
        },
    });

    checks.push(HygieneCheck {
        rule: "tabular-nums".to_string(),
        passed: uses_tabular_nums,
        message: if uses_tabular_nums {
            "Tabular numerals enabled for aligned tables and KPI metrics.".to_string()
        } else {
            "Enable font-variant-numeric: tabular-nums on data tables and counters.".to_string()
        },
    });

    let passed_count = checks.iter().filter(|c| c.passed).count();
    let score = ((passed_count * 100) / checks.len()) as u8;
    TypographyHygieneReport { score, checks }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_searches_fontsource_metadata() {
        let json = br#"[
            {"id":"inter","family":"Inter","category":"sans-serif","weights":[400,500,700],"styles":["normal"],"subsets":["latin"],"variable":true,"defSubset":"latin","version":"v13"},
            {"id":"jetbrains-mono","family":"JetBrains Mono","category":"monospace","weights":[400,700],"styles":["normal","italic"],"subsets":["latin"],"variable":true,"defSubset":"latin","version":"v18"}
        ]"#;
        let entries = parse_fontsource_metadata(json).unwrap();
        assert_eq!(entries.len(), 2);
        let monos = search_fontsource_entries(&entries, None, Some(FontCategory::Mono), 10);
        assert_eq!(monos.len(), 1);
        assert_eq!(monos[0].id, "jetbrains-mono");
        assert!(monos[0].cdn_css_url.contains("@fontsource/jetbrains-mono"));
    }

    #[test]
    fn generates_fluid_modular_type_scale() {
        let scale = generate_type_scale(16.0, TypeScaleRatio::MajorThird, 390.0, 1280.0);
        assert_eq!(scale.steps.len(), 8);
        let base = scale.steps.iter().find(|s| s.name == "base").unwrap();
        assert!((base.px - 16.0).abs() < 0.01);
        assert!((base.rem - 1.0).abs() < 0.001);
        let h1 = scale.steps.iter().find(|s| s.name == "4xl").unwrap();
        assert!(h1.px > 45.0);
        assert!(h1.clamp_css.starts_with("clamp("));
    }

    #[test]
    fn audits_typography_hygiene_rules() {
        let good = audit_typography_hygiene(16.0, 1.55, 65, 2, true);
        assert_eq!(good.score, 100);
        let poor = audit_typography_hygiene(11.0, 1.1, 110, 5, false);
        assert_eq!(poor.score, 0);
    }
}

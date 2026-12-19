#![forbid(unsafe_code)]
//! CLI command handlers for v0.1.9 commands: `books`, `ui`, `fonts`, `colors`, `apis`, and `free`.

use bs_core::error::{BeastError, Result};
use bs_dev::fonts::{FontCategory, FontSource};
use bs_dev::{
    ApiSearchRequest, FreeTierSearchRequest, HarmonyScheme, UiSearchRequest,
    catalog as font_catalog, contrast, convert, cro_prompt_pack, diff, get_palette, harmony,
    lightness, list_palettes, list_themes, lookup_theme, mix, search_apis, search_fonts,
    search_free_tiers, search_ui, suggest_pairings,
};
use bs_social::{BookQuery, BookSource, SocialService};
use serde::Serialize;

use crate::wire::build_services;

fn print_json_or_pretty<T: Serialize>(value: &T, as_json: bool, summary: &str) {
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(value).unwrap_or_default()
        );
    } else {
        println!("{summary}");
    }
}

fn social_err(err: impl std::fmt::Display) -> BeastError {
    BeastError::ExtractionFailed(err.to_string())
}

fn parse_book_source(raw: &str) -> Option<BookSource> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "openlibrary" | "ol" => Some(BookSource::OpenLibrary),
        "archive" | "internet_archive" | "ia" => Some(BookSource::InternetArchive),
        "doab" => Some(BookSource::Doab),
        "openstax" => Some(BookSource::OpenStax),
        "gutendex" | "gutenberg" => Some(BookSource::Gutendex),
        "google" | "google_books" | "googlebooks" => Some(BookSource::GoogleBooks),
        _ => None,
    }
}

/// Executes `bs books` (legal open-access BS Academia book search).
pub async fn run_books(
    query: String,
    sources: Vec<String>,
    limit: usize,
    open_access_only: bool,
    as_json: bool,
) -> Result<()> {
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let mut bq = BookQuery::new(query);
    if !sources.is_empty() {
        bq.sources = sources
            .iter()
            .filter_map(|s| parse_book_source(s))
            .collect();
    }
    bq.limit = limit.clamp(1, 50);
    bq.open_access_only = open_access_only;
    let res = social.books(bq).await.map_err(social_err)?;
    let lines: Vec<String> = res
        .items
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let authors = if b.authors.is_empty() {
                "Unknown".to_string()
            } else {
                b.authors.join(", ")
            };
            let year = b.year.map(|y| format!(" ({y})")).unwrap_or_default();
            format!(
                "{}. [{}] {} — {authors}{year} {}",
                i + 1,
                b.source,
                b.title,
                b.url
            )
        })
        .collect();
    if !as_json {
        for w in &res.warnings {
            eprintln!("warn [books] {w:?}");
        }
    }
    print_json_or_pretty(&res, as_json, &lines.join("\n"));
    Ok(())
}

/// Executes `bs ui`.
#[allow(clippy::too_many_arguments)]
pub fn run_ui(
    query: Option<String>,
    framework: Option<String>,
    category: Option<String>,
    style: Option<String>,
    theme: Option<String>,
    cro: bool,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    if cro {
        let domain = category.as_deref().or(query.as_deref());
        let pack = cro_prompt_pack(domain);
        let payload = serde_json::json!({
            "domain": domain,
            "prompt_pack": pack,
        });
        print_json_or_pretty(&payload, as_json, &pack);
        return Ok(());
    }
    if let Some(theme_name) = theme.as_deref() {
        if theme_name.eq_ignore_ascii_case("list") {
            let themes = list_themes(category.as_deref());
            let summary = themes
                .iter()
                .map(|t| {
                    format!(
                        "- {} [{} / {}]: bg={} accent={}",
                        t.id, t.group, t.mode, t.palette.bg, t.palette.accent
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            print_json_or_pretty(&themes, as_json, &summary);
            return Ok(());
        }
        if let Some(preset) = lookup_theme(theme_name) {
            let summary = format!(
                "# Theme: {} ({}, {})\nPalette: bg={} surface={} fg={} muted={} accent={} border={}\nTypography: heading={} body={} mono={}\nRadius: {} | Shadow: {} | Motion: {}\nRecommended: {}",
                preset.name,
                preset.group,
                preset.mode,
                preset.palette.bg,
                preset.palette.surface,
                preset.palette.fg,
                preset.palette.muted,
                preset.palette.accent,
                preset.palette.border,
                preset.typography.heading,
                preset.typography.body,
                preset.typography.mono,
                preset.radius,
                preset.shadow,
                preset.motion,
                preset.recommended_libraries.join(", ")
            );
            print_json_or_pretty(&preset, as_json, &summary);
            return Ok(());
        }
    }
    let req = UiSearchRequest {
        query,
        framework,
        category,
        style,
        kind: None,
        theme,
        limit: limit.clamp(1, 100),
    };
    let res = search_ui(&req);
    let summary = res
        .entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            format!(
                "{}. [{:?}] {} ({}) — {}",
                i + 1,
                e.kind,
                e.name,
                e.category,
                e.url
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    print_json_or_pretty(&res, as_json, &summary);
    Ok(())
}

/// Executes `bs fonts`.
pub fn run_fonts(
    query: Option<String>,
    category: Option<String>,
    source: Option<String>,
    pairing: Option<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    if let Some(style_or_font) = pairing.as_deref() {
        let pairs = suggest_pairings(style_or_font);
        let summary = pairs
            .iter()
            .enumerate()
            .map(|(i, p)| {
                format!(
                    "{}. {} — heading: {} + body: {} (mono: {}) [{}]",
                    i + 1,
                    p.style,
                    p.heading.family,
                    p.body.family,
                    p.mono.as_ref().map(|m| m.family.as_str()).unwrap_or("none"),
                    p.rationale
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&pairs, as_json, &summary);
        return Ok(());
    }
    let cat = category.as_deref().and_then(FontCategory::parse_loose);
    let src = source.as_deref().and_then(FontSource::parse_loose);
    let cap = limit.clamp(1, font_catalog().len().max(1));
    let fonts = search_fonts(query.as_deref(), cat, src, cap);
    let summary = fonts
        .iter()
        .enumerate()
        .map(|(i, f)| {
            format!(
                "{}. {} [{} / {}] weights={:?} {}",
                i + 1,
                f.family,
                f.category,
                f.source,
                f.weights,
                f.cdn_url
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    print_json_or_pretty(&fonts, as_json, &summary);
    Ok(())
}

/// Executes `bs colors`.
#[allow(clippy::too_many_arguments)]
pub fn run_colors(
    action: String,
    a: Option<String>,
    b: Option<String>,
    scheme: Option<String>,
    ratio: Option<f64>,
    as_json: bool,
) -> Result<()> {
    let act = action.trim().to_ascii_lowercase();
    match act.as_str() {
        "convert" => {
            let input = a.ok_or_else(|| BeastError::Config("bs colors convert <color>".into()))?;
            let res = convert(&input).map_err(|e| BeastError::Config(e.to_string()))?;
            let summary = format!(
                "{} | rgb({}, {}, {}) | hsl({:.1}, {:.1}%, {:.1}%) | oklch({:.3} {:.3} {:.1})",
                res.hex,
                res.rgb.r,
                res.rgb.g,
                res.rgb.b,
                res.hsl.h,
                res.hsl.s * 100.0,
                res.hsl.l * 100.0,
                res.oklch.l,
                res.oklch.c,
                res.oklch.h
            );
            print_json_or_pretty(&res, as_json, &summary);
            Ok(())
        }
        "contrast" => {
            let fg = a.ok_or_else(|| BeastError::Config("bs colors contrast <fg> <bg>".into()))?;
            let bg = b.ok_or_else(|| BeastError::Config("bs colors contrast <fg> <bg>".into()))?;
            let res = contrast(&fg, &bg).map_err(|e| BeastError::Config(e.to_string()))?;
            let summary = format!(
                "Ratio: {:.2}:1 | AA normal: {} | AA large: {} | AAA normal: {} | AAA large: {}",
                res.ratio, res.aa_normal, res.aa_large, res.aaa_normal, res.aaa_large
            );
            print_json_or_pretty(&res, as_json, &summary);
            Ok(())
        }
        "diff" => {
            let ca = a.ok_or_else(|| BeastError::Config("bs colors diff <c1> <c2>".into()))?;
            let cb = b.ok_or_else(|| BeastError::Config("bs colors diff <c1> <c2>".into()))?;
            let res = diff(&ca, &cb).map_err(|e| BeastError::Config(e.to_string()))?;
            let summary = format!(
                "OKLab Delta-E: {:.4} | CIE76 Delta-E: {:.2}",
                res.oklab_delta_e, res.cie76_delta_e
            );
            print_json_or_pretty(&res, as_json, &summary);
            Ok(())
        }
        "harmony" => {
            let base = a.ok_or_else(|| BeastError::Config("bs colors harmony <color> [--scheme complementary|analogous|triadic|split-complementary|tetradic|monochromatic]".into()))?;
            let raw_scheme = scheme.as_deref().unwrap_or("complementary");
            let parsed = HarmonyScheme::parse_loose(raw_scheme).ok_or_else(|| {
                BeastError::Config(format!("unknown harmony scheme '{raw_scheme}'"))
            })?;
            let res = harmony(&base, parsed).map_err(|e| BeastError::Config(e.to_string()))?;
            let hexes: Vec<&str> = res.colors.iter().map(|c| c.hex.as_str()).collect();
            let summary = format!("{} ({}): {}", res.base, res.scheme, hexes.join(", "));
            print_json_or_pretty(&res, as_json, &summary);
            Ok(())
        }
        "mix" => {
            let ca = a.ok_or_else(|| {
                BeastError::Config("bs colors mix <c1> <c2> [--ratio 0.5]".into())
            })?;
            let cb = b.ok_or_else(|| {
                BeastError::Config("bs colors mix <c1> <c2> [--ratio 0.5]".into())
            })?;
            let t = ratio.unwrap_or(0.5);
            let res = mix(&ca, &cb, t).map_err(|e| BeastError::Config(e.to_string()))?;
            let summary = format!(
                "{} + {} @ {:.2} -> {}",
                res.color_a, res.color_b, res.ratio, res.result.hex
            );
            print_json_or_pretty(&res, as_json, &summary);
            Ok(())
        }
        "lightness" | "scale" | "shades" => {
            let base = a.ok_or_else(|| BeastError::Config("bs colors lightness <color>".into()))?;
            let res = lightness(&base).map_err(|e| BeastError::Config(e.to_string()))?;
            let summary = res
                .steps
                .iter()
                .map(|s| format!("{}: {} ({})", s.step, s.hex, s.oklch_css))
                .collect::<Vec<_>>()
                .join("\n");
            print_json_or_pretty(&res, as_json, &summary);
            Ok(())
        }
        "palette" | "palettes" => {
            if let Some(id_or_name) = a.as_deref()
                && let Some(p) = get_palette(id_or_name)
            {
                let swatches = p
                    .colors
                    .iter()
                    .map(|c| format!("{}: {}", c.role, c.hex))
                    .collect::<Vec<_>>()
                    .join(", ");
                let summary = format!("{} [{}] — {}\n{}", p.name, p.mood, p.description, swatches);
                print_json_or_pretty(&p, as_json, &summary);
                return Ok(());
            }
            let list = list_palettes(a.as_deref());
            let summary = list
                .iter()
                .map(|p| {
                    let hexes = p
                        .colors
                        .iter()
                        .map(|c| c.hex.as_str())
                        .collect::<Vec<_>>()
                        .join(" ");
                    format!("- {} ({}) [{}]: {hexes}", p.id, p.name, p.mood)
                })
                .collect::<Vec<_>>()
                .join("\n");
            print_json_or_pretty(&list, as_json, &summary);
            Ok(())
        }
        other => Err(BeastError::Config(format!(
            "unknown colors action '{other}' (expected convert, contrast, diff, harmony, mix, lightness, palette)"
        ))),
    }
}

/// Executes `bs apis`.
pub fn run_apis(
    query: Option<String>,
    category: Option<String>,
    no_auth: bool,
    https_only: bool,
    cors: Option<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let req = ApiSearchRequest {
        query,
        category,
        auth: no_auth.then(|| "none".to_string()),
        https: https_only.then_some(true),
        cors,
        limit: limit.clamp(1, 125),
    };
    let res = search_apis(&req);
    let summary = res
        .apis
        .iter()
        .enumerate()
        .map(|(i, a)| {
            format!(
                "{}. [{}] {} (auth={}, cors={}, https={}) — {} {}",
                i + 1,
                a.category,
                a.name,
                a.auth,
                a.cors,
                a.https,
                a.description,
                a.url
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    print_json_or_pretty(&res, as_json, &summary);
    Ok(())
}

/// Executes `bs free`.
pub fn run_free(
    query: Option<String>,
    category: Option<String>,
    subcategory: Option<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let req = FreeTierSearchRequest {
        query,
        category,
        subcategory,
        limit: limit.clamp(1, 100),
    };
    let res = search_free_tiers(&req);
    let summary = res
        .items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            format!(
                "{}. [{}/{}] {} — {} ({}) {}",
                i + 1,
                item.category,
                item.subcategory,
                item.name,
                item.description,
                item.limits,
                item.url
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    print_json_or_pretty(&res, as_json, &summary);
    Ok(())
}

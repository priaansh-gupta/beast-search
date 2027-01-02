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

use crate::wire::{build_services, print_json_or_pretty};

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

fn parse_book_sources_checked(sources: &[String]) -> Result<Vec<BookSource>> {
    let mut parsed = Vec::with_capacity(sources.len());
    for s in sources {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            continue;
        }
        let src = parse_book_source(trimmed).ok_or_else(|| {
            BeastError::Config(crate::input_heal::format_invalid_value_hint(
                "--source",
                trimmed,
                &[
                    "openlibrary",
                    "ol",
                    "archive",
                    "ia",
                    "doab",
                    "openstax",
                    "gutendex",
                    "gutenberg",
                    "google",
                ],
                &[],
                "bs books",
                "bs books \"rust\" --source openlibrary",
            ))
        })?;
        parsed.push(src);
    }
    Ok(parsed)
}

fn validate_mix_ratio(ratio: f64) -> Result<f64> {
    if !ratio.is_finite() || !(0.0..=1.0).contains(&ratio) {
        return Err(BeastError::Config(format!(
            "invalid --ratio {ratio} for bs colors mix; expected a finite number in 0.0..=1.0"
        )));
    }
    Ok(ratio)
}

/// Executes `bs books` (legal open-access BS Academia book search).
#[allow(clippy::too_many_arguments)]
pub async fn run_books(
    query: String,
    sources: Vec<String>,
    limit: usize,
    open_access_only: bool,
    extract: bool,
    download: Option<std::path::PathBuf>,
    as_json: bool,
) -> Result<()> {
    let parsed_sources = parse_book_sources_checked(&sources)?;
    if limit == 0 {
        let res = bs_social::SocialSearchResponse::<bs_social::BookItem> {
            query,
            items: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
            demand: None,
        };
        print_json_or_pretty(&res, as_json, "");
        return Ok(());
    }
    let svc = build_services(false)?;
    let fetcher = svc.fetcher.clone();
    let social = SocialService::new(svc.fetcher);
    let mut bq = BookQuery::new(query);
    if !parsed_sources.is_empty() {
        bq.sources = parsed_sources;
    }
    bq.limit = limit.clamp(1, 50);
    bq.open_access_only = open_access_only;
    let res = social.books(bq).await.map_err(social_err)?;
    let mut lines: Vec<String> = res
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
    if (extract || download.is_some())
        && let Some(first) = res.items.iter().find(|b| b.open_access)
    {
        match crate::sources_cli::download_or_extract_oa_doc(
            fetcher.as_ref(),
            &first.url,
            &first.title,
            download.as_deref(),
            extract,
        )
        .await
        {
            Ok((saved, md)) => {
                if let Some(p) = saved {
                    lines.push(format!("saved: {}", p.display()));
                }
                if let Some(m) = md {
                    lines.push(format!("\n--- extracted markdown ---\n{m}"));
                }
            }
            Err(e) => eprintln!("warn [books:oa] {e}"),
        }
    }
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
    icons: bool,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    if icons {
        let q = query
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| BeastError::Config("bs ui --icons requires a search <query>".into()))?;
        let mut req = bs_dev::ui::icons::IconifySearchQuery::new(q);
        req.limit = limit.clamp(1, 999);
        if let Some(prefix_csv) = framework.as_deref().or(style.as_deref()) {
            req.prefixes = prefix_csv
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .collect();
        }
        let search_url = bs_dev::ui::icons::build_iconify_search_url(&req)
            .map_err(|e| BeastError::Config(e.to_string()))?;
        let payload = serde_json::json!({
            "query": req.query,
            "prefixes": req.prefixes,
            "limit": req.limit,
            "provider": "iconify",
            "search_url": search_url,
            "api_host": bs_dev::ui::icons::ICONIFY_API_HOST,
        });
        let summary = format!("Iconify search URL ({}): {search_url}", req.query);
        print_json_or_pretty(&payload, as_json, &summary);
        return Ok(());
    }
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
        let theme_ids: Vec<&str> = list_themes(None).iter().map(|t| t.id.as_str()).collect();
        return Err(BeastError::Config(
            crate::input_heal::format_invalid_value_hint(
                "--theme",
                theme_name,
                &theme_ids,
                &[],
                "bs ui",
                "bs ui --theme list",
            ),
        ));
    }
    let req = UiSearchRequest {
        query,
        framework,
        category,
        style,
        kind: None,
        theme,
        limit: if limit == 0 { 1 } else { limit.clamp(1, 100) },
    };
    let mut res = search_ui(&req);
    if limit == 0 {
        res.entries.clear();
        res.total_matches = 0;
    }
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

/// Builds a fluid modular typography scale using optional numeric overrides with sensible defaults.
pub fn build_type_scale_with_opts(
    base_px: Option<f64>,
    ratio: Option<bs_dev::fonts::TypeScaleRatio>,
    min_viewport_px: Option<f64>,
    max_viewport_px: Option<f64>,
) -> bs_dev::fonts::TypeScale {
    bs_dev::fonts::generate_type_scale(
        base_px.unwrap_or(16.0),
        ratio.unwrap_or(bs_dev::fonts::TypeScaleRatio::MajorThird),
        min_viewport_px.unwrap_or(390.0),
        max_viewport_px.unwrap_or(1440.0),
    )
}

/// Runs a typography hygiene audit using optional numeric overrides with sensible defaults.
pub fn audit_typography_hygiene_with_opts(
    body_px: Option<f64>,
    line_height: Option<f64>,
    measure_chars: Option<usize>,
    font_family_count: Option<usize>,
    uses_tabular_nums: Option<bool>,
) -> bs_dev::fonts::TypographyHygieneReport {
    bs_dev::fonts::audit_typography_hygiene(
        body_px.unwrap_or(16.0),
        line_height.unwrap_or(1.5),
        measure_chars.unwrap_or(65),
        font_family_count.unwrap_or(2),
        uses_tabular_nums.unwrap_or(true),
    )
}

/// Parses comma-separated font families (`heading[, body[, mono]]`) with sensible defaults.
#[must_use]
pub fn parse_font_families(raw: Option<&str>) -> (String, String, Option<String>) {
    let parts: Vec<String> = raw
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect();
    match parts.as_slice() {
        [] => ("Geist".to_string(), "Geist".to_string(), None),
        [only] => (only.clone(), only.clone(), None),
        [h, b] => (h.clone(), b.clone(), None),
        [h, b, m, ..] => (h.clone(), b.clone(), Some(m.clone())),
    }
}

/// Grades a typography configuration using optional overrides and sensible defaults.
#[must_use]
pub fn grade_typography_with_opts(
    query: Option<&str>,
    body_px: Option<f64>,
    line_height: Option<f64>,
    measure_chars: Option<usize>,
) -> bs_dev::fonts::grade::TypographyGradeReport {
    let (heading, body, mono) = parse_font_families(query);
    let bp = body_px.unwrap_or(16.0);
    let input = bs_dev::fonts::grade::TypographyGradeInput {
        heading_family: heading,
        body_family: body,
        mono_family: mono,
        heading_px: bp * 2.0,
        body_px: bp,
        scale_sizes_px: vec![bp, bp * 1.25, bp * 1.5625, bp * 1.953],
        weights_used: vec![400, 600, 700],
        line_height: line_height.unwrap_or(1.5),
        measure_chars: measure_chars.unwrap_or(65),
        fallback_stack: vec!["system-ui".to_string(), "sans-serif".to_string()],
        uses_tabular_nums: true,
    };
    bs_dev::fonts::grade::grade_typography(&input)
}

/// Parses color swatches from CLI arguments (comma- or whitespace-separated hex/color tokens).
#[must_use]
pub fn parse_palette_swatches(inputs: &[&str]) -> Vec<bs_dev::colors::grade::PaletteSwatch> {
    let mut swatches = Vec::new();
    let roles = [
        "background",
        "text",
        "primary",
        "secondary",
        "accent",
        "border",
    ];
    for raw in inputs {
        for tok in raw
            .split([',', ' ', '\t'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let idx = swatches.len();
            let role = roles.get(idx).copied().unwrap_or("accent");
            swatches.push(
                bs_dev::colors::grade::PaletteSwatch::new(format!("swatch-{idx}"), tok.to_string())
                    .with_role(role),
            );
        }
    }
    swatches
}

/// Executes `bs fonts`.
#[allow(clippy::too_many_arguments)]
pub async fn run_fonts(
    query: Option<String>,
    category: Option<String>,
    source: Option<String>,
    pairing: Option<String>,
    fontsource: bool,
    scale: bool,
    hygiene: bool,
    grade: bool,
    psychology: bool,
    base_px: Option<f64>,
    ratio: Option<String>,
    min_vp: Option<f64>,
    max_vp: Option<f64>,
    font_size: Option<f64>,
    line_height: Option<f64>,
    measure: Option<usize>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    if grade {
        let report = grade_typography_with_opts(query.as_deref(), font_size, line_height, measure);
        print_json_or_pretty(&report, as_json, &report.summary);
        return Ok(());
    }
    if psychology {
        let (heading, body, mono) = parse_font_families(query.as_deref());
        let report = bs_dev::fonts::grade::font_psychology(&heading, &body, mono.as_deref());
        let summary = format!(
            "Font psychology (heuristic): heading={} body={} fit={} — {}",
            report.heading_family, report.body_family, report.pairing_fit, report.fit_rationale
        );
        print_json_or_pretty(&report, as_json, &summary);
        return Ok(());
    }
    if scale {
        if let Some(bp) = base_px
            && (!bp.is_finite() || bp <= 0.0)
        {
            return Err(BeastError::Config(format!(
                "invalid --base-px '{bp}' for bs fonts (must be a positive finite number)"
            )));
        }
        let parsed_ratio = match ratio.as_deref() {
            Some(r) => Some(
                bs_dev::fonts::TypeScaleRatio::parse_loose(r).ok_or_else(|| {
                    BeastError::Config(crate::input_heal::format_invalid_value_hint(
                        "--ratio",
                        r,
                        &[
                            "minor-second",
                            "major-second",
                            "minor-third",
                            "major-third",
                            "perfect-fourth",
                            "augmented-fourth",
                            "perfect-fifth",
                            "golden-ratio",
                        ],
                        &[],
                        "bs fonts --scale",
                        "bs fonts --scale --ratio major-third",
                    ))
                })?,
            ),
            None => None,
        };
        let ts = build_type_scale_with_opts(base_px, parsed_ratio, min_vp, max_vp);
        let summary = ts
            .steps
            .iter()
            .map(|s| format!("- {}: {:.1}px ({}) {}", s.name, s.px, s.rem, s.clamp_css))
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&ts, as_json, &summary);
        return Ok(());
    }
    if hygiene {
        let report =
            audit_typography_hygiene_with_opts(font_size, line_height, measure, None, None);
        let summary = report
            .checks
            .iter()
            .map(|c| {
                format!(
                    "- [{}] {}: {}",
                    if c.passed { "PASS" } else { "WARN" },
                    c.rule,
                    c.message
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&report, as_json, &summary);
        return Ok(());
    }
    if fontsource {
        let cat = match category.as_deref() {
            Some(raw) => Some(FontCategory::parse_loose(raw).ok_or_else(|| {
                BeastError::Config(crate::input_heal::format_invalid_value_hint(
                    "--category",
                    raw,
                    &["sans", "serif", "mono", "display", "handwriting"],
                    &[],
                    "bs fonts",
                    "bs fonts --category sans",
                ))
            })?),
            None => None,
        };
        if limit == 0 {
            let empty: Vec<bs_dev::fonts::FontEntry> = Vec::new();
            print_json_or_pretty(&empty, as_json, "");
            return Ok(());
        }
        let svc = build_services(false)?;
        let entries =
            bs_dev::fonts::fetch_fontsource_catalog(svc.fetcher.as_ref(), None, false).await?;
        let hits = bs_dev::fonts::search_fontsource_entries(
            &entries,
            query.as_deref(),
            cat,
            limit.clamp(1, 100),
        );
        let summary = hits
            .iter()
            .enumerate()
            .map(|(i, f)| format!("{}. {} [{}]", i + 1, f.family, f.category))
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&hits, as_json, &summary);
        return Ok(());
    }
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
    let cat = match category.as_deref() {
        Some(raw) => Some(FontCategory::parse_loose(raw).ok_or_else(|| {
            BeastError::Config(format!(
                "invalid --category '{raw}' for bs fonts (expected sans, serif, mono, display, or handwriting)"
            ))
        })?),
        None => None,
    };
    let src = match source.as_deref() {
        Some(raw) => Some(FontSource::parse_loose(raw).ok_or_else(|| {
            BeastError::Config(crate::input_heal::format_invalid_value_hint(
                "--source",
                raw,
                &["google", "fontshare", "fontsource", "system"],
                &[],
                "bs fonts",
                "bs fonts --source google",
            ))
        })?),
        None => None,
    };
    if limit == 0 {
        let empty: Vec<bs_dev::fonts::FontEntry> = Vec::new();
        print_json_or_pretty(&empty, as_json, "");
        return Ok(());
    }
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
    from_image: Option<std::path::PathBuf>,
    shadcn: bool,
    combos: bool,
    as_json: bool,
) -> Result<()> {
    if let Some(img_path) = from_image {
        let palette = bs_dev::colors::extract_palette_from_file(&img_path, 6)
            .map_err(|e| BeastError::Config(e.to_string()))?;
        let summary = palette
            .swatches
            .iter()
            .map(|s| format!("- {} ({:.1}%)", s.hex, s.proportion * 100.0))
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&palette, as_json, &summary);
        return Ok(());
    }
    if shadcn {
        let primary = a.as_deref().unwrap_or(action.as_str());
        let theme = bs_dev::colors::emit_shadcn_theme("custom", primary, None, None)
            .map_err(|e| BeastError::Config(e.to_string()))?;
        print_json_or_pretty(&theme, as_json, &theme.css);
        return Ok(());
    }
    if combos {
        let base = a.as_deref().unwrap_or(action.as_str());
        let pairs = bs_dev::colors::accessible_palette_combinations(base)
            .map_err(|e| BeastError::Config(e.to_string()))?;
        let summary = pairs
            .iter()
            .map(|p| {
                format!(
                    "- {} on {} ({:.2}:1)",
                    p.foreground, p.background, p.wcag_ratio
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&pairs, as_json, &summary);
        return Ok(());
    }
    let act = action.trim().to_ascii_lowercase();
    match act.as_str() {
        "convert" => {
            let input = a.ok_or_else(|| BeastError::Config("bs colors convert <color>".into()))?;
            let res = convert(&input).map_err(|e| BeastError::Config(e.to_string()))?;
            let summary = format_color_conversion_summary(&res);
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
                BeastError::Config(crate::input_heal::format_invalid_value_hint(
                    "--scheme",
                    raw_scheme,
                    &[
                        "complementary",
                        "analogous",
                        "triadic",
                        "split-complementary",
                        "tetradic",
                        "monochromatic",
                    ],
                    &[],
                    "bs colors harmony",
                    "bs colors harmony \"#3b82f6\" --scheme triadic",
                ))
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
            let t = validate_mix_ratio(ratio.unwrap_or(0.5))?;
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
        "grade" => {
            let mut raw_parts: Vec<&str> = Vec::new();
            if let Some(ref x) = a {
                raw_parts.push(x.as_str());
            }
            if let Some(ref y) = b {
                raw_parts.push(y.as_str());
            }
            let swatches = parse_palette_swatches(&raw_parts);
            if swatches.is_empty() {
                return Err(BeastError::Config(
                    "bs colors grade <c1,c2,...> (or <fg> <bg>)".into(),
                ));
            }
            let mut report = bs_dev::colors::grade::grade_palette(&swatches);
            if report.fix_suggestions.is_empty()
                && swatches.len() >= 2
                && let Ok(fix) = bs_dev::colors::grade::suggest_oklch_wcag_fix(
                    &swatches[1].hex,
                    &swatches[0].hex,
                    4.5,
                )
            {
                report.fix_suggestions.push(fix);
            }
            print_json_or_pretty(&report, as_json, &report.summary);
            Ok(())
        }
        "psychology" => {
            let raw_colors = a.as_deref().ok_or_else(|| {
                BeastError::Config("bs colors psychology <c1,c2,...> [industry]".into())
            })?;
            let swatches = parse_palette_swatches(&[raw_colors]);
            if swatches.is_empty() {
                return Err(BeastError::Config(
                    "bs colors psychology requires at least one color".into(),
                ));
            }
            let industry = b
                .as_deref()
                .and_then(bs_dev::colors::grade::ColorIndustry::parse_loose);
            let report = bs_dev::colors::grade::color_psychology(&swatches, industry);
            let summary = format!(
                "Color psychology (heuristic): mood={} industry={}",
                report.dominant_mood,
                report
                    .industry
                    .map(|i| i.to_string())
                    .unwrap_or_else(|| "general".to_string())
            );
            print_json_or_pretty(&report, as_json, &summary);
            Ok(())
        }
        other => Err(BeastError::Config(
            crate::input_heal::format_invalid_value_hint(
                "colors action",
                other,
                &[
                    "convert",
                    "contrast",
                    "diff",
                    "harmony",
                    "mix",
                    "lightness",
                    "palette",
                    "grade",
                    "psychology",
                ],
                &[],
                "bs colors",
                "bs colors convert \"#3b82f6\"",
            ),
        )),
    }
}

/// Executes `bs apis`.
#[allow(clippy::too_many_arguments)]
pub async fn run_apis(
    query: Option<String>,
    category: Option<String>,
    no_auth: bool,
    https_only: bool,
    cors: Option<String>,
    check: bool,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let req = ApiSearchRequest {
        query,
        category,
        auth: no_auth.then(|| "none".to_string()),
        https: https_only.then_some(true),
        cors,
        limit: if limit == 0 { 1 } else { limit.clamp(1, 125) },
    };
    let mut res = search_apis(&req);
    if limit == 0 {
        res.apis.clear();
        res.total_matches = 0;
    }
    if check {
        let svc = build_services(false)?;
        let probes = bs_dev::apis::probe_api_entries(
            svc.fetcher.as_ref(),
            &res.apis,
            5_000,
            limit.clamp(1, 25),
        )
        .await;
        let summary = probes
            .iter()
            .map(|p| {
                let status = p
                    .status
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "ERR".into());
                format!("- [{status}] {} ({}ms)", p.url, p.latency_ms)
            })
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&probes, as_json, &summary);
        return Ok(());
    }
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
#[allow(clippy::too_many_arguments)]
pub fn run_free(
    query: Option<String>,
    category: Option<String>,
    subcategory: Option<String>,
    stack: bool,
    compare: bool,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    if stack {
        let use_case = query.as_deref().unwrap_or("saas");
        let rec = bs_dev::free::recommend_free_stack(use_case);
        let summary = rec
            .slots
            .iter()
            .map(|s| format!("- {}: {}", s.role, s.provider))
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&rec, as_json, &summary);
        return Ok(());
    }
    if compare {
        let raw = query.unwrap_or_default();
        let targets: Vec<&str> = raw
            .split([',', ' '])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        let rows = bs_dev::free::compare_free_tiers(&targets);
        let md = bs_dev::free::render_comparison_markdown(&rows);
        print_json_or_pretty(&rows, as_json, &md);
        return Ok(());
    }
    let req = FreeTierSearchRequest {
        query,
        category,
        subcategory,
        limit: if limit == 0 { 1 } else { limit.clamp(1, 100) },
    };
    let mut res = search_free_tiers(&req);
    if limit == 0 {
        res.items.clear();
        res.total_matches = 0;
    }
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

fn format_color_conversion_summary(res: &bs_dev::colors::ColorConversion) -> String {
    format!(
        "{} | rgb({}, {}, {}) | hsl({:.1}, {:.1}%, {:.1}%) | oklch({:.3} {:.3} {:.1})",
        res.hex,
        res.rgb.r,
        res.rgb.g,
        res.rgb.b,
        res.hsl.h,
        res.hsl.s,
        res.hsl.l,
        res.oklch.l,
        res.oklch.c,
        res.oklch.h
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_convert_summary_uses_unscaled_hsl_percentages() {
        let res = convert("#3b82f6").expect("valid hex color");
        assert!((0.0..=100.0).contains(&res.hsl.s));
        assert!((0.0..=100.0).contains(&res.hsl.l));
        let summary = format_color_conversion_summary(&res);
        assert!(
            summary.contains("hsl(217.2, 91.2%, 59.8%)"),
            "unexpected summary: {summary}"
        );
    }

    #[test]
    fn book_sources_rejects_unknown_value() {
        let err = parse_book_sources_checked(&["bogus".to_string()]).unwrap_err();
        assert!(matches!(err, BeastError::Config(_)));
        assert!(err.to_string().contains("openlibrary"));
    }

    #[tokio::test]
    async fn books_limit_zero_short_circuits() {
        run_books("rust".to_string(), vec![], 0, false, false, None, true)
            .await
            .expect("books limit 0 should return Ok");
    }

    #[test]
    fn ui_unknown_theme_returns_config_error() {
        let err = run_ui(
            None,
            None,
            None,
            None,
            Some("nonexistent-theme-xyz".to_string()),
            false,
            false,
            10,
            true,
        )
        .unwrap_err();
        assert!(matches!(err, BeastError::Config(_)));
        assert!(err.to_string().contains("nonexistent-theme-xyz"));
    }

    #[test]
    fn colors_grade_and_psychology_succeed_for_valid_palette() {
        run_colors(
            "grade".to_string(),
            Some("#ffffff,#111827,#2563eb".to_string()),
            None,
            None,
            None,
            None,
            false,
            false,
            true,
        )
        .expect("colors grade should succeed");

        run_colors(
            "psychology".to_string(),
            Some("#0f172a,#2563eb".to_string()),
            Some("fintech".to_string()),
            None,
            None,
            None,
            false,
            false,
            true,
        )
        .expect("colors psychology should succeed");
    }

    #[tokio::test]
    async fn fonts_grade_and_psychology_succeed_with_defaults() {
        run_fonts(
            Some("Newsreader, Geist, JetBrains Mono".to_string()),
            None,
            None,
            None,
            false,
            false,
            false,
            true,
            false,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            10,
            true,
        )
        .await
        .expect("fonts grade should succeed");

        run_fonts(
            Some("Newsreader, Geist".to_string()),
            None,
            None,
            None,
            false,
            false,
            false,
            false,
            true,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            10,
            true,
        )
        .await
        .expect("fonts psychology should succeed");
    }

    #[test]
    fn colors_mix_ratio_rejects_non_finite_and_out_of_range() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.1, 1.1] {
            let err = validate_mix_ratio(bad).unwrap_err();
            assert!(matches!(err, BeastError::Config(_)), "ratio={bad}");
        }
        assert_eq!(validate_mix_ratio(0.0).unwrap(), 0.0);
        assert_eq!(validate_mix_ratio(0.5).unwrap(), 0.5);
        assert_eq!(validate_mix_ratio(1.0).unwrap(), 1.0);
    }

    #[test]
    fn fonts_opts_helpers_use_sensible_defaults() {
        let ts = build_type_scale_with_opts(None, None, None, None);
        assert!(!ts.steps.is_empty());
        let report = audit_typography_hygiene_with_opts(None, None, None, None, None);
        assert!(!report.checks.is_empty());
    }
}

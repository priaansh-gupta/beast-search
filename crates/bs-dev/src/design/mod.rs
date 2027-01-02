//! Two-tier `DESIGN.md` fusion extractor (`bs design <url>`).
//!
//! Combines static CSS / `:root` token extraction with an optional `--cdp-url`
//! rendered `getComputedStyle` tier, producing DTCG-compatible tokens, typography
//! scale, spacing scale, qualitative motion DNA, and `DESIGN.md` output.

pub mod cdp;
pub mod css;
pub mod grade;
pub mod references;
pub mod synth;
pub mod toolkit;

use std::collections::BTreeMap;

use bs_core::{
    BeastError, Result,
    traits::{FetchRequest, Fetcher, HttpMethod},
};
use serde::{Deserialize, Serialize};

pub use css::extract_static_design;
pub use grade::{DarkModeParityReport, DesignGradeReport, grade_design};
pub use references::{
    CURATED_DESIGN_REFERENCES, DesignReference, curated_design_references, gwfh_font_url,
    jlcsearch_url, lookup_design_reference, mdn_bcd_url, shadcn_component_url,
};
pub use synth::synthesize_design_md;
pub use toolkit::{
    BreakpointEntry, DesignLintFinding, DesignLintReport, DesignLintSeverity, UxPattern,
    export_css_vars, export_dtcg_json, export_tailwind_v4_theme, lint_design_md,
    lookup_ux_patterns, merge_design_specs, responsive_breakpoints,
};

/// Confidence tier for extracted design tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConfidenceTier {
    /// High confidence (explicit `:root` custom properties + semantic rules).
    High,
    /// Medium confidence (inferred from element rules or single-pass CSS).
    Medium,
    /// Low confidence (sparse/fallback heuristics).
    Low,
}

/// Spacing scale classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpacingScaleType {
    /// Constant step increments (e.g. 4px/8px grid).
    Linear,
    /// Multiplicative/ratio progression.
    Modular,
    /// Irregular/custom spacing values.
    Custom,
}

/// Request parameters for `bs design`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignRequest {
    /// Target page URL.
    pub url: String,
    /// Optional raw HTML (bypasses network fetch when provided).
    pub html_override: Option<String>,
    /// Optional Chrome DevTools Protocol HTTP endpoint (e.g. `http://127.0.0.1:9222`).
    pub cdp_url: Option<String>,
    /// Viewport width in pixels (default: 1920).
    pub viewport_width: u32,
    /// Viewport height in pixels (default: 1080).
    pub viewport_height: u32,
}

impl DesignRequest {
    /// Creates a default design extraction request for a URL.
    #[must_use]
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            html_override: None,
            cdp_url: None,
            viewport_width: 1920,
            viewport_height: 1080,
        }
    }
}

/// Extracted color palette with semantic roles and raw CSS variables.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColorTokens {
    /// Semantic color roles (`primary`, `background`, `text`, `accent`, etc.).
    pub semantic: BTreeMap<String, String>,
    /// Raw `:root` custom properties (`--var-name -> value`).
    pub custom_properties: BTreeMap<String, String>,
    /// All distinct hex colors observed.
    pub palette: Vec<String>,
}

/// Single typography style entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypographyStyle {
    /// Primary font family.
    pub family: String,
    /// Font size (e.g. `"16px"`).
    pub size: String,
    /// Numeric font weight (e.g. `400`, `700`).
    pub weight: u16,
    /// Line height when specified (e.g. `"1.5"`).
    #[serde(rename = "lineHeight", skip_serializing_if = "Option::is_none")]
    pub line_height: Option<String>,
    /// Usage context (`"body"`, `"heading"`, `"code"`).
    pub context: String,
}

/// Extracted typography system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypographySpec {
    /// Extracted typography styles by context.
    pub styles: Vec<TypographyStyle>,
}

/// Extracted spacing system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpacingSpec {
    /// Most common pixel values sorted ascending.
    pub common_px: Vec<u32>,
    /// Detected spacing scale progression type.
    pub scale_type: SpacingScaleType,
}

/// Qualitative style & motion DNA.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MotionDna {
    /// Transition durations/easings observed.
    #[serde(default)]
    pub transitions: Vec<String>,
    /// Keyframe animation names and `animation:` declarations observed.
    #[serde(default)]
    pub animations: Vec<String>,
    /// Custom timing functions observed (`cubic-bezier(...)`, `linear(...)`).
    #[serde(default)]
    pub easings: Vec<String>,
    /// Scroll-linked timeline rules observed (`scroll-timeline`, `animation-timeline`).
    #[serde(default)]
    pub scroll_timelines: Vec<String>,
    /// View transition identifiers observed (`view-transition-name`).
    #[serde(default)]
    pub view_transitions: Vec<String>,
    /// Whether `@media (prefers-reduced-motion ...)` was detected.
    #[serde(default)]
    pub prefers_reduced_motion: bool,
    /// Animation/motion library markers detected in CSS or HTML.
    #[serde(default)]
    pub libraries: Vec<String>,
    /// Box-shadow tokens observed.
    #[serde(default)]
    pub shadows: Vec<String>,
}

/// Complete fused design specification + `DESIGN.md` document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesignSpec {
    /// Source URL.
    pub url: String,
    /// Extraction confidence tier (`high`, `medium`, `low`).
    pub confidence: ConfidenceTier,
    /// Numeric confidence score in `[0.0, 1.0]`.
    pub confidence_score: f32,
    /// Whether the rendered CDP `getComputedStyle` tier contributed tokens.
    pub cdp_used: bool,
    /// Extracted colors.
    pub colors: ColorTokens,
    /// Extracted typography styles.
    pub typography: TypographySpec,
    /// Extracted spacing scale.
    pub spacing: SpacingSpec,
    /// Extracted border-radius tokens.
    pub border_radius: Vec<String>,
    /// Qualitative motion & elevation DNA.
    pub motion_dna: MotionDna,
    /// Synthesized `DESIGN.md` with YAML frontmatter, interleaved YAML blocks, and DTCG references.
    pub design_md: String,
}

/// Runs the two-tier design extraction pipeline (`static CSS` + optional `--cdp-url` fusion).
pub async fn extract_design(fetcher: &dyn Fetcher, req: &DesignRequest) -> Result<DesignSpec> {
    let html = match &req.html_override {
        Some(raw) => raw.clone(),
        None => {
            let fetch_req = FetchRequest {
                url: req.url.clone(),
                method: HttpMethod::Get,
                ..Default::default()
            };
            let resp = fetcher.fetch(fetch_req).await?;
            if resp.status >= 400 {
                return Err(BeastError::HttpStatus(resp.status));
            }
            String::from_utf8_lossy(&resp.body).into_owned()
        }
    };

    let sheet_urls = css::discover_same_origin_stylesheets(&req.url, &html);
    let mut external_sheets = Vec::new();
    for sheet_url in sheet_urls.into_iter().take(3) {
        let sheet_req = FetchRequest {
            url: sheet_url,
            method: HttpMethod::Get,
            ..Default::default()
        };
        if let Ok(resp) = fetcher.fetch(sheet_req).await
            && resp.status < 400
        {
            external_sheets.push(String::from_utf8_lossy(&resp.body).into_owned());
        }
    }

    let url = req.url.clone();
    let mut spec = tokio::task::spawn_blocking(move || {
        css::extract_static_design_with_sheets(&url, &html, &external_sheets)
    })
    .await
    .map_err(|e| BeastError::ExtractionFailed(format!("design extraction panicked: {e}")))?;

    if let Some(cdp_url) = req.cdp_url.as_deref()
        && let Ok(Some(cdp_overlay)) =
            cdp::query_cdp_computed_styles(fetcher, cdp_url, &req.url).await
    {
        cdp::merge_cdp_overlay(&mut spec, &cdp_overlay);
        spec.cdp_used = true;
        spec.confidence = ConfidenceTier::High;
        spec.confidence_score = (spec.confidence_score + 0.15).min(1.0);
    }

    spec.design_md = synth::synthesize_design_md(&spec);
    Ok(spec)
}

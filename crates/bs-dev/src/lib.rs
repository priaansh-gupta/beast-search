#![forbid(unsafe_code)]
//! Developer ecosystem, design-system extraction, and SEO/GEO/AEO auditing for Beast Search.

pub mod apis;
pub mod audit;
pub mod colors;
pub mod dataset;
pub mod design;
pub mod docs;
pub mod fonts;
pub mod free;
pub mod git;
pub mod pkg;
pub mod service;
pub mod skill_search;
pub mod ui;

pub use apis::{
    ApiCatalog, ApiEntry, ApiSearchRequest, ApiSearchResult, fetch_apis_guru_list,
    list_api_categories, load_api_catalog, search_apis,
};
pub use audit::{
    AeoReport, AimdPacer, AuditIssue, AuditReport, AuditRequest, BotAccessStatus, CroAuditFinding,
    CroAuditReport, CroFrameworkEntry, GeoEndpointStatus, GeoEndpointsReport, RULE_CATALOG,
    RobotsAudit, RobotsRules, RuleCategory, RuleDef, SchemaOrgReport, Severity, cro_checklist,
    evaluate_cro,
};
pub use colors::{
    ColorConversion, ColorDiffReport, ColorError, ColorMixReport, ColorPalette, ContrastReport,
    HarmonyReport, HarmonyScheme, Hsl, OkLab, OkLch, PaletteColor, Rgb, ShadeScale, ShadeStep,
    contrast, convert, diff, get_palette, harmony, hsl_to_rgb, lightness, list_palettes, mix,
    oklab_to_oklch, oklab_to_rgb, oklch_to_oklab, oklch_to_rgb, palette_count, parse_color,
    relative_luminance, rgb_to_hex, rgb_to_hsl, rgb_to_oklab, rgb_to_oklch,
};
pub use dataset::{
    DataGovRateState, DatasetEntry, DatasetSearchRequest, DatasetSearchResult, DatasetSource,
    search_datasets,
};
pub use design::{
    ColorTokens, ConfidenceTier, DesignRequest, DesignSpec, MotionDna, SpacingScaleType,
    SpacingSpec, TypographySpec, TypographyStyle,
};
pub use docs::{
    DocChunk, DocEcosystem, DocFormat, DocSource, DocsRequest, DocsResult, LlmsEntry, LlmsIndex,
    lookup_docs,
};
pub use fonts::{
    FontCategory, FontEntry, FontPairing, FontSource, catalog, font_count, get_font, search_fonts,
    suggest_pairings,
};
pub use free::{
    FreeTierCatalog, FreeTierCategory, FreeTierItem, FreeTierSearchRequest, FreeTierSearchResult,
    list_free_tier_categories, load_free_tier_catalog, search_free_tiers,
};
pub use git::{
    AwesomeEntry, AwesomeResult, DiagramEdge, DiagramNode, EcosystemKind, EcosystemPackage,
    EcosystemSearchRequest, EcosystemSearchResult, IngestLimits, IngestedFile, ModuleDoc,
    RepoDiagram, RepoDiagramRequest, RepoDigest, RepoIngestRequest, RepoWiki, RepoWikiRequest,
};
pub use pkg::{
    ManifestDep, ManifestScanResult, PkgAdvisory, PkgEcosystem, PkgInfo, check_advisories,
    lookup_package, scan_manifest,
};
pub use service::DevService;
pub use ui::{
    CroFramework, ThemePalette, ThemePreset, ThemeTypography, UiCatalog, UiCatalogEntry,
    UiEntryKind, UiLibrary, UiSearchRequest, UiSearchResult, cro_prompt_pack, list_cro_frameworks,
    list_themes, list_ui_categories, load_ui_catalog, lookup_cro_framework, lookup_theme,
    search_ui,
};

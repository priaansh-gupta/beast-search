//! Open-source UI libraries, components, theme presets, and CRO/psychology frameworks (`bs ui`).

pub mod icons;

use std::collections::{BTreeSet, HashSet};
use std::path::Path;
use std::sync::OnceLock;

use bs_core::overlay::{OverlayDiagnostic, OverlayEntry, load_overlay_dir, resolve_sources_dir};
use serde::{Deserialize, Serialize};

pub use crate::design::references::{
    DesignReference, curated_design_references, lookup_design_reference, shadcn_component_url,
};
pub use icons::{
    COMMONS_API_BASE, COMMONS_API_HOST, CommonsAttribution, ICONIFY_API_BASE, ICONIFY_API_HOST,
    IconError, IconifySearchQuery, build_commons_search_url, build_iconify_search_url,
    build_iconify_svg_url, format_commons_attribution, validate_commons_url, validate_iconify_url,
};

const UI_CATALOG_JSON: &str = include_str!("../../data/ui_catalog.json");

static UI_CATALOG: OnceLock<UiCatalog> = OnceLock::new();

/// Kind of entry in the searchable UI catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiEntryKind {
    /// Top-level UI/icon/motion/chart/template/retro library.
    Library,
    /// Specific component or pattern derived from a real library.
    Component,
}

/// Complete embedded UI catalog backing `bs ui`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiCatalog {
    /// Schema/data version.
    pub version: String,
    /// Curated open-source UI libraries.
    pub libraries: Vec<UiLibrary>,
    /// Expanded, sorted searchable entries (libraries + derived components).
    pub entries: Vec<UiCatalogEntry>,
    /// Named style/theme direction presets.
    pub themes: Vec<ThemePreset>,
    /// Conversion rate optimization and psychology expert frameworks.
    pub cro_frameworks: Vec<CroFramework>,
}

/// A real open-source UI, icon, motion, chart, template, or retro component library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiLibrary {
    /// Stable slug identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Canonical repository or documentation URL.
    pub url: String,
    /// Category slug (e.g. `copy-paste-registry`, `headless-primitives`, `icons`).
    #[serde(default)]
    pub category: String,
    /// Supported frameworks or runtimes.
    #[serde(default)]
    pub frameworks: Vec<String>,
    /// Style/aesthetic tags.
    #[serde(default)]
    pub styles: Vec<String>,
    /// License identifier.
    #[serde(default)]
    pub license: String,
    /// Concise summary.
    #[serde(default)]
    pub description: String,
    /// Notable components or patterns provided by the library.
    #[serde(default)]
    pub components: Vec<String>,
}

impl OverlayEntry for UiLibrary {
    fn id(&self) -> &str {
        &self.id
    }

    fn urls(&self) -> Vec<&str> {
        vec![self.url.as_str()]
    }
}

/// Flat searchable entry combining libraries and derived component entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiCatalogEntry {
    /// Unique sorted identifier (`lib:<slug>` or `comp:<lib>:<comp>`).
    pub id: String,
    /// Entry kind (`library` or `component`).
    pub kind: UiEntryKind,
    /// Display name.
    pub name: String,
    /// Parent library slug.
    pub library_id: String,
    /// Canonical parent library URL.
    pub url: String,
    /// Category slug.
    pub category: String,
    /// Supported frameworks.
    pub frameworks: Vec<String>,
    /// Style tags.
    pub styles: Vec<String>,
    /// Short summary.
    pub summary: String,
}

/// Color tokens for a named theme preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemePalette {
    /// Page background color.
    pub bg: String,
    /// Elevated surface/card color.
    pub surface: String,
    /// Primary foreground/text color.
    pub fg: String,
    /// Muted secondary text color.
    pub muted: String,
    /// Primary accent color.
    pub accent: String,
    /// Foreground color on top of `accent`.
    pub accent_fg: String,
    /// Default border color.
    pub border: String,
}

/// Typography tokens for a named theme preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeTypography {
    /// Heading font family.
    pub heading: String,
    /// Body text font family.
    pub body: String,
    /// Monospace font family.
    pub mono: String,
}

/// Concrete style direction preset (`bs ui --theme <name>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemePreset {
    /// Stable slug identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Aesthetic group (`retro`, `paper`, `brutalist`, `scifi-dark`, `clean-modern`).
    pub group: String,
    /// Color polarity (`light` or `dark`).
    pub mode: String,
    /// Concrete color tokens.
    pub palette: ThemePalette,
    /// Typography pairings.
    pub typography: ThemeTypography,
    /// Border radius token.
    pub radius: String,
    /// Box shadow token.
    pub shadow: String,
    /// Motion/transition direction.
    pub motion: String,
    /// Suggested library slugs from `UiCatalog::libraries`.
    pub recommended_libraries: Vec<String>,
}

/// A conversion rate optimization (CRO) or behavioral psychology expert framework.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CroFramework {
    /// Stable slug identifier.
    pub id: String,
    /// Expert name.
    pub expert: String,
    /// Framework or book title.
    pub framework: String,
    /// Domain (`copywriting`, `persuasion`, `ux-behavior`, `cro-positioning`).
    pub domain: String,
    /// Concise core principle.
    pub core_principle: String,
    /// Actionable audit checklist items.
    pub checklist: Vec<String>,
    /// Prompt-pack guidance sentence.
    pub prompt_hint: String,
    /// Heuristic keywords used by offline HTML CRO audits.
    pub signals: Vec<String>,
}

/// Search and filter parameters for `bs ui`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiSearchRequest {
    /// Free-text query matched against name, summary, tags, and frameworks.
    pub query: Option<String>,
    /// Optional framework filter (e.g. `react`, `vue`, `svelte`, `css`).
    pub framework: Option<String>,
    /// Optional category slug filter.
    pub category: Option<String>,
    /// Optional style tag filter.
    pub style: Option<String>,
    /// Optional kind filter (`library` or `component`).
    pub kind: Option<UiEntryKind>,
    /// Optional theme preset slug or name lookup.
    pub theme: Option<String>,
    /// Maximum number of entries to return (default 25 when 0).
    pub limit: usize,
}

impl UiSearchRequest {
    /// Creates a new search request for a free-text query.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: Some(query.into()),
            limit: 25,
            ..Default::default()
        }
    }
}

/// Filtered result set returned by [`search_ui`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiSearchResult {
    /// Total matching entries before `limit` truncation.
    pub total_matches: usize,
    /// Returned catalog entries (capped at `limit`).
    pub entries: Vec<UiCatalogEntry>,
    /// Optional resolved theme preset when `req.theme` was requested.
    pub theme: Option<ThemePreset>,
}

/// Loads the embedded [`UiCatalog`] merged with an optional `ui.toml` / `ui.json` overlay directory.
///
/// Missing directories yield zero diagnostics. Malformed entries or SSRF-rejected URLs emit
/// warnings and are skipped without aborting.
#[must_use]
#[optimize(size)]
pub fn load_ui_catalog_from_dir(dir: Option<&Path>) -> (UiCatalog, Vec<OverlayDiagnostic>) {
    let mut catalog: UiCatalog =
        serde_json::from_str(UI_CATALOG_JSON).expect("embedded ui_catalog.json must be valid JSON");

    let Some(dir) = dir else {
        return (catalog, Vec::new());
    };

    let overlay = load_overlay_dir(dir, "ui", "libraries", catalog.libraries);
    let disabled: HashSet<&str> = overlay.disabled_ids.iter().map(String::as_str).collect();
    let changed = !overlay.disabled_ids.is_empty()
        || !overlay.diagnostics.is_empty()
        || overlay.items.len()
            != catalog
                .entries
                .iter()
                .filter(|e| e.kind == UiEntryKind::Library)
                .count();

    if !overlay.disabled_ids.is_empty() || changed {
        let existing_lib_ids: HashSet<String> = catalog
            .entries
            .iter()
            .filter(|e| e.kind == UiEntryKind::Library)
            .map(|e| e.library_id.clone())
            .collect();

        let mut entries: Vec<UiCatalogEntry> = catalog
            .entries
            .into_iter()
            .filter(|e| !disabled.contains(e.library_id.as_str()))
            .collect();

        for lib in &overlay.items {
            if !existing_lib_ids.contains(&lib.id) {
                entries.push(UiCatalogEntry {
                    id: format!("lib:{}", lib.id),
                    kind: UiEntryKind::Library,
                    name: lib.name.clone(),
                    library_id: lib.id.clone(),
                    url: lib.url.clone(),
                    category: lib.category.clone(),
                    frameworks: lib.frameworks.clone(),
                    styles: lib.styles.clone(),
                    summary: lib.description.clone(),
                });
                for comp in &lib.components {
                    let comp_slug = comp.trim().to_ascii_lowercase().replace(' ', "-");
                    entries.push(UiCatalogEntry {
                        id: format!("comp:{}:{comp_slug}", lib.id),
                        kind: UiEntryKind::Component,
                        name: comp.clone(),
                        library_id: lib.id.clone(),
                        url: lib.url.clone(),
                        category: lib.category.clone(),
                        frameworks: lib.frameworks.clone(),
                        styles: lib.styles.clone(),
                        summary: format!("{comp} from {}", lib.name),
                    });
                }
            }
        }
        entries.sort_by(|a, b| a.id.cmp(&b.id));
        catalog.entries = entries;
    }

    catalog.libraries = overlay.items;
    (catalog, overlay.diagnostics)
}

/// Lazily loads and returns the embedded [`UiCatalog`] merged with `ui.toml` / `ui.json` overlays.
#[must_use]
pub fn load_ui_catalog() -> &'static UiCatalog {
    UI_CATALOG.get_or_init(|| load_ui_catalog_from_dir(resolve_sources_dir().as_deref()).0)
}

/// Searches and filters the embedded UI catalog entries and optional theme preset.
#[must_use]
pub fn search_ui(req: &UiSearchRequest) -> UiSearchResult {
    let catalog = load_ui_catalog();
    let q = req
        .query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let fw = req
        .framework
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let cat = req
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let style = req
        .style
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    let tokens: Vec<String> = q
        .as_deref()
        .map(|s| s.split_whitespace().map(str::to_string).collect())
        .unwrap_or_default();

    let mut matched: Vec<UiCatalogEntry> = catalog
        .entries
        .iter()
        .filter(|entry| {
            if let Some(kind) = req.kind
                && entry.kind != kind
            {
                return false;
            }
            if let Some(ref c) = cat
                && !entry.category.to_ascii_lowercase().contains(c)
            {
                return false;
            }
            if let Some(ref f) = fw
                && !entry
                    .frameworks
                    .iter()
                    .any(|item| item.to_ascii_lowercase().contains(f))
            {
                return false;
            }
            if let Some(ref st) = style
                && !entry
                    .styles
                    .iter()
                    .any(|item| item.to_ascii_lowercase().contains(st))
            {
                return false;
            }
            if !tokens.is_empty() {
                let haystack = format!(
                    "{} {} {} {} {} {}",
                    entry.name,
                    entry.summary,
                    entry.category,
                    entry.library_id,
                    entry.frameworks.join(" "),
                    entry.styles.join(" ")
                )
                .to_ascii_lowercase();
                if !tokens.iter().all(|tok| haystack.contains(tok.as_str())) {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect();

    let total_matches = matched.len();
    let limit = if req.limit == 0 { 25 } else { req.limit };
    matched.truncate(limit);

    let theme = req.theme.as_deref().and_then(lookup_theme).cloned();

    UiSearchResult {
        total_matches,
        entries: matched,
        theme,
    }
}

/// Looks up a single theme preset by slug ID or case-insensitive display name.
#[must_use]
pub fn lookup_theme(id_or_name: &str) -> Option<&'static ThemePreset> {
    let needle = id_or_name.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return None;
    }
    let catalog = load_ui_catalog();
    catalog
        .themes
        .iter()
        .find(|t| t.id.eq_ignore_ascii_case(&needle) || t.name.eq_ignore_ascii_case(&needle))
        .or_else(|| {
            catalog.themes.iter().find(|t| {
                t.id.to_ascii_lowercase().contains(&needle)
                    || t.name.to_ascii_lowercase().contains(&needle)
            })
        })
}

/// Lists all theme presets, optionally filtered by aesthetic group.
#[must_use]
pub fn list_themes(group: Option<&str>) -> Vec<&'static ThemePreset> {
    let catalog = load_ui_catalog();
    let filter = group
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    catalog
        .themes
        .iter()
        .filter(|t| {
            filter
                .as_deref()
                .is_none_or(|g| t.group.to_ascii_lowercase().contains(g))
        })
        .collect()
}

/// Lists all CRO & psychology expert frameworks, optionally filtered by domain.
#[must_use]
pub fn list_cro_frameworks(domain: Option<&str>) -> Vec<&'static CroFramework> {
    let catalog = load_ui_catalog();
    let filter = domain
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    catalog
        .cro_frameworks
        .iter()
        .filter(|f| {
            filter
                .as_deref()
                .is_none_or(|d| f.domain.to_ascii_lowercase().contains(d))
        })
        .collect()
}

/// Looks up a single CRO/psychology framework by slug ID or expert name.
#[must_use]
pub fn lookup_cro_framework(id_or_expert: &str) -> Option<&'static CroFramework> {
    let needle = id_or_expert.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return None;
    }
    let catalog = load_ui_catalog();
    catalog
        .cro_frameworks
        .iter()
        .find(|f| f.id.eq_ignore_ascii_case(&needle) || f.expert.eq_ignore_ascii_case(&needle))
        .or_else(|| {
            catalog.cro_frameworks.iter().find(|f| {
                f.id.to_ascii_lowercase().contains(&needle)
                    || f.expert.to_ascii_lowercase().contains(&needle)
                    || f.framework.to_ascii_lowercase().contains(&needle)
            })
        })
}

/// Formats a reusable prompt pack summarizing selected CRO frameworks (or all if `None`).
#[must_use]
pub fn cro_prompt_pack(domain: Option<&str>) -> String {
    let frameworks = list_cro_frameworks(domain);
    let mut out = String::from("# Conversion & Psychology Prompt Pack\n\n");
    for fw in frameworks {
        out.push_str(&format!(
            "## {} — {} ({})\n{}\n",
            fw.expert, fw.framework, fw.domain, fw.prompt_hint
        ));
        for check in &fw.checklist {
            out.push_str(&format!("- {check}\n"));
        }
        out.push('\n');
    }
    out
}

/// Returns all distinct sorted UI library category slugs.
#[must_use]
pub fn list_ui_categories() -> Vec<String> {
    load_ui_catalog()
        .libraries
        .iter()
        .map(|l| l.category.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_meets_minimum_counts() {
        let cat = load_ui_catalog();
        assert!(
            cat.libraries.len() >= 156,
            "libraries={}",
            cat.libraries.len()
        );
        assert!(cat.entries.len() >= 500, "entries={}", cat.entries.len());
        assert_eq!(cat.themes.len(), 50, "themes={}", cat.themes.len());
        assert!(
            cat.cro_frameworks.len() >= 20,
            "cro_frameworks={}",
            cat.cro_frameworks.len()
        );
    }

    #[test]
    fn search_filters_by_framework_and_query() {
        let req = UiSearchRequest {
            query: Some("dialog".to_string()),
            framework: Some("react".to_string()),
            kind: Some(UiEntryKind::Component),
            limit: 10,
            ..Default::default()
        };
        let res = search_ui(&req);
        assert!(res.total_matches >= 1);
        assert!(res.entries.len() <= 10);
        assert!(res.entries.iter().all(|e| e.kind == UiEntryKind::Component));
    }

    #[test]
    fn theme_lookup_resolves_concrete_tokens() {
        let theme = lookup_theme("neubrutalism").expect("neubrutalism preset must exist");
        assert_eq!(theme.group, "brutalist");
        assert!(!theme.palette.accent.is_empty());
        assert!(!theme.typography.heading.is_empty());

        let retro = list_themes(Some("retro"));
        assert_eq!(retro.len(), 16);
    }

    #[test]
    fn cro_lookup_and_prompt_pack_work() {
        let cialdini = lookup_cro_framework("cialdini").expect("Cialdini must exist");
        assert_eq!(cialdini.expert, "Robert Cialdini");
        assert!(!cialdini.checklist.is_empty());

        let pack = cro_prompt_pack(Some("copywriting"));
        assert!(pack.contains("Eugene Schwartz"));
        assert!(pack.contains("Alex Hormozi"));
    }

    #[test]
    fn entries_are_sorted_and_have_valid_https_urls() {
        let cat = load_ui_catalog();
        for pair in cat.entries.windows(2) {
            assert!(pair[0].id <= pair[1].id, "entries must be sorted by id");
        }
        assert!(cat.libraries.iter().all(|l| l.url.starts_with("https://")));
    }

    #[test]
    fn ui_overlay_merges_disables_and_handles_missing_or_bad_entries() {
        let base_missing =
            std::env::temp_dir().join(format!("bs_dev_ui_missing_{}", std::process::id()));
        let (default_cat, default_diags) = load_ui_catalog_from_dir(Some(&base_missing));
        assert!(default_diags.is_empty());
        let first_id = default_cat.libraries[0].id.clone();

        let dir = std::env::temp_dir().join(format!("bs_dev_ui_overlay_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let toml = format!(
            r#"
disable = ["{first_id}"]

[[libraries]]
id = "custom-ui"
name = "Custom UI"
url = "https://example.org/custom-ui"
category = "copy-paste-registry"
frameworks = ["react"]
components = ["Modal"]

[[libraries]]
id = "ssrf-ui"
name = "Bad UI"
url = "http://127.0.0.1/secret"
"#
        );
        std::fs::write(dir.join("ui.toml"), toml).unwrap();

        let (merged, diags) = load_ui_catalog_from_dir(Some(&dir));
        let _ = std::fs::remove_dir_all(&dir);

        assert!(!merged.libraries.iter().any(|l| l.id == first_id));
        assert!(merged.libraries.iter().any(|l| l.id == "custom-ui"));
        assert!(!merged.libraries.iter().any(|l| l.id == "ssrf-ui"));
        assert!(merged.entries.iter().any(|e| e.id == "lib:custom-ui"));
        assert!(
            merged
                .entries
                .iter()
                .any(|e| e.id == "comp:custom-ui:modal")
        );
        assert!(!merged.entries.iter().any(|e| e.library_id == first_id));
        assert!(!diags.is_empty(), "expected SSRF warning for ssrf-ui");
    }
}

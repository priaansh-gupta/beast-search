#![forbid(unsafe_code)]
//! Compact zero-key metadata and URL builders for UI, typography, color, web compat,
//! and electronics component design references (`shadcn`, `gwfh`, `Open Props`, `MDN BCD`, `JLCSearch`).

use serde::Serialize;

/// Compact zero-key reference source for design/UI/font/token workflows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DesignReference {
    /// Stable lowercase slug identifier.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// Domain category (`ui`, `fonts`, `colors`, `compat`, `hardware`).
    pub category: &'static str,
    /// Official homepage URL.
    pub url: &'static str,
    /// Optional zero-key JSON API or registry endpoint URL.
    pub api_url: Option<&'static str>,
    /// True when no API key is required.
    pub zero_key: bool,
    /// Concise description.
    pub summary: &'static str,
    /// Searchable tags.
    pub tags: &'static [&'static str],
}

/// Curated compact zero-key design/UI/font/color/compat references.
pub const CURATED_DESIGN_REFERENCES: &[DesignReference] = &[
    DesignReference {
        id: "shadcn",
        name: "shadcn/ui",
        category: "ui",
        url: "https://ui.shadcn.com/",
        api_url: Some("https://ui.shadcn.com/r/index.json"),
        zero_key: true,
        summary: "Copy-paste accessible React/Tailwind component registry with JSON manifests.",
        tags: &["ui", "react", "tailwind", "components", "registry"],
    },
    DesignReference {
        id: "gwfh",
        name: "Google Webfonts Helper (gwfh)",
        category: "fonts",
        url: "https://gwfh.mranftl.com/fonts",
        api_url: Some("https://gwfh.mranftl.com/api/fonts"),
        zero_key: true,
        summary: "Self-hosted Google Fonts WOFF2/CSS generator with zero-key JSON API.",
        tags: &["fonts", "woff2", "self-host", "gdpr", "google-fonts"],
    },
    DesignReference {
        id: "open-props",
        name: "Open Props",
        category: "colors",
        url: "https://open-props.style/",
        api_url: None,
        zero_key: true,
        summary: "Sub-atomic CSS custom properties for colors, gradients, easing, spacing, and typography.",
        tags: &["css", "tokens", "colors", "design-system", "open-props"],
    },
    DesignReference {
        id: "mdn-bcd",
        name: "MDN Browser Compat Data (BCD)",
        category: "compat",
        url: "https://github.com/mdn/browser-compat-data",
        api_url: Some("https://raw.githubusercontent.com/mdn/browser-compat-data/main/"),
        zero_key: true,
        summary: "Machine-readable browser compatibility JSON backing MDN Web Docs.",
        tags: &["compat", "mdn", "css", "html", "javascript", "bcd"],
    },
    DesignReference {
        id: "jlcsearch",
        name: "JLCSearch",
        category: "hardware",
        url: "https://jlcsearch.tscircuit.com/",
        api_url: Some("https://jlcsearch.tscircuit.com/api/search"),
        zero_key: true,
        summary: "Zero-key JSON search API for JLCPCB/LCSC electronic components and footprints.",
        tags: &["hardware", "pcb", "electronics", "components", "jlc"],
    },
];

/// Returns all curated compact design references.
#[must_use]
#[optimize(size)]
pub const fn curated_design_references() -> &'static [DesignReference] {
    CURATED_DESIGN_REFERENCES
}

/// Looks up a design reference by exact ID or case-insensitive name substring.
#[must_use]
#[optimize(size)]
pub fn lookup_design_reference(id_or_name: &str) -> Option<&'static DesignReference> {
    let needle = id_or_name.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return None;
    }
    CURATED_DESIGN_REFERENCES
        .iter()
        .find(|r| r.id.eq_ignore_ascii_case(&needle) || r.name.eq_ignore_ascii_case(&needle))
        .or_else(|| {
            CURATED_DESIGN_REFERENCES
                .iter()
                .find(|r| r.id.contains(&needle) || r.name.to_ascii_lowercase().contains(&needle))
        })
}

/// Builds the `shadcn/ui` documentation URL for a component slug.
#[must_use]
pub fn shadcn_component_url(component: &str) -> String {
    let slug = component.trim().to_ascii_lowercase().replace(' ', "-");
    if slug.is_empty() {
        "https://ui.shadcn.com/docs/components".to_string()
    } else {
        format!("https://ui.shadcn.com/docs/components/{slug}")
    }
}

/// Builds the zero-key Google Webfonts Helper (`gwfh`) JSON metadata URL for a font family slug.
#[must_use]
pub fn gwfh_font_url(family_slug: &str) -> String {
    let slug = family_slug.trim().to_ascii_lowercase().replace(' ', "-");
    if slug.is_empty() {
        "https://gwfh.mranftl.com/api/fonts".to_string()
    } else {
        format!("https://gwfh.mranftl.com/api/fonts/{slug}")
    }
}

/// Builds the raw GitHub URL for an MDN Browser Compat Data feature path (e.g. `css/properties/gap`).
#[must_use]
pub fn mdn_bcd_url(feature_path: &str) -> String {
    let clean = feature_path
        .trim()
        .trim_matches('/')
        .trim_end_matches(".json")
        .replace('.', "/");
    if clean.is_empty() {
        "https://github.com/mdn/browser-compat-data".to_string()
    } else {
        format!("https://raw.githubusercontent.com/mdn/browser-compat-data/main/{clean}.json")
    }
}

/// Builds a zero-key JLCSearch query URL for a component category and search term.
#[must_use]
pub fn jlcsearch_url(category: &str, query: &str) -> String {
    let cat = category.trim().to_ascii_lowercase();
    let q: String = url::form_urlencoded::byte_serialize(query.trim().as_bytes()).collect();
    if cat.is_empty() {
        format!("https://jlcsearch.tscircuit.com/api/search?q={q}")
    } else {
        format!("https://jlcsearch.tscircuit.com/{cat}/list.json?search={q}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_all_five_zero_key_references() {
        for id in ["shadcn", "gwfh", "open-props", "mdn-bcd", "jlcsearch"] {
            let entry = lookup_design_reference(id).expect("reference must exist");
            assert!(entry.zero_key);
            assert!(entry.url.starts_with("https://"));
        }
    }

    #[test]
    fn builds_valid_reference_urls() {
        assert_eq!(
            shadcn_component_url("Alert Dialog"),
            "https://ui.shadcn.com/docs/components/alert-dialog"
        );
        assert_eq!(
            gwfh_font_url("Plus Jakarta Sans"),
            "https://gwfh.mranftl.com/api/fonts/plus-jakarta-sans"
        );
        assert_eq!(
            mdn_bcd_url("css.properties.gap"),
            "https://raw.githubusercontent.com/mdn/browser-compat-data/main/css/properties/gap.json"
        );
        assert_eq!(
            jlcsearch_url("resistors", "10k 0402"),
            "https://jlcsearch.tscircuit.com/resistors/list.json?search=10k+0402"
        );
    }
}

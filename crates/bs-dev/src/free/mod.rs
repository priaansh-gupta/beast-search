//! Curated free tiers and credit programs (`bs free`).

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const FREE_TIERS_JSON: &str = include_str!("../../data/free_tiers.json");

static FREE_CATALOG: OnceLock<FreeTierCatalog> = OnceLock::new();

/// Embedded free-tier directory backing `bs free`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeTierCatalog {
    /// Data version.
    pub version: String,
    /// Available top-level categories (`dev`, `students`, `startups`, `opensource`, `designers`).
    pub categories: Vec<String>,
    /// Curated free-tier programs.
    pub items: Vec<FreeTierItem>,
}

/// Top-level free-tier category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FreeTierCategory {
    /// Free tiers for developers.
    Dev,
    /// Student packs, IDEs, and education credits.
    Students,
    /// Startup cloud and tooling credit programs.
    Startups,
    /// Free hosting, CI, monitoring, docs, and security for open source.
    Opensource,
    /// Free design, typography, media, and creator tools.
    Designers,
}

impl FreeTierCategory {
    /// Returns the canonical lowercase category slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dev => "dev",
            Self::Students => "students",
            Self::Startups => "startups",
            Self::Opensource => "opensource",
            Self::Designers => "designers",
        }
    }
}

/// A single free tier or credit program entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeTierItem {
    /// Stable identifier (`<category>:<slug>`).
    pub id: String,
    /// Program or product name.
    pub name: String,
    /// Top-level category slug.
    pub category: String,
    /// Functional subcategory (e.g. `hosting`, `database`, `cloud`, `ui-design`).
    pub subcategory: String,
    /// Short description.
    pub description: String,
    /// Official program or pricing URL.
    pub url: String,
    /// Key free limits or credit amount.
    pub limits: String,
    /// Eligibility criteria.
    pub eligibility: String,
}

/// Search and filter parameters for `bs free`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeTierSearchRequest {
    /// Free-text query matched against name, description, subcategory, and limits.
    pub query: Option<String>,
    /// Optional category filter (`dev`, `students`, `startups`, `opensource`, `designers`).
    pub category: Option<String>,
    /// Optional subcategory filter.
    pub subcategory: Option<String>,
    /// Maximum results to return (default 50 when 0).
    pub limit: usize,
}

impl FreeTierSearchRequest {
    /// Creates a search request filtered by an optional query.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: Some(query.into()),
            limit: 50,
            ..Default::default()
        }
    }
}

/// Result set returned by [`search_free_tiers`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeTierSearchResult {
    /// Total matching items before truncation.
    pub total_matches: usize,
    /// Returned free-tier entries.
    pub items: Vec<FreeTierItem>,
}

/// Lazily loads and returns the embedded [`FreeTierCatalog`].
#[must_use]
pub fn load_free_tier_catalog() -> &'static FreeTierCatalog {
    FREE_CATALOG.get_or_init(|| {
        serde_json::from_str(FREE_TIERS_JSON).expect("embedded free_tiers.json must be valid JSON")
    })
}

/// Searches and filters the embedded free-tier catalog.
#[must_use]
pub fn search_free_tiers(req: &FreeTierSearchRequest) -> FreeTierSearchResult {
    let catalog = load_free_tier_catalog();
    let tokens: Vec<String> = req
        .query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.to_ascii_lowercase()
                .split_whitespace()
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let cat = req
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let sub = req
        .subcategory
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    let mut matched: Vec<FreeTierItem> = catalog
        .items
        .iter()
        .filter(|item| {
            if let Some(ref c) = cat
                && !item.category.eq_ignore_ascii_case(c)
            {
                return false;
            }
            if let Some(ref s) = sub
                && !item.subcategory.to_ascii_lowercase().contains(s)
            {
                return false;
            }
            if !tokens.is_empty() {
                let hay = format!(
                    "{} {} {} {} {}",
                    item.name, item.category, item.subcategory, item.description, item.limits
                )
                .to_ascii_lowercase();
                if !tokens.iter().all(|tok| hay.contains(tok.as_str())) {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect();

    let total_matches = matched.len();
    let limit = if req.limit == 0 { 50 } else { req.limit };
    matched.truncate(limit);

    FreeTierSearchResult {
        total_matches,
        items: matched,
    }
}

/// Returns the 5 supported top-level free-tier category slugs.
#[must_use]
pub fn list_free_tier_categories() -> Vec<String> {
    load_free_tier_catalog().categories.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_all_five_categories() {
        let cats = list_free_tier_categories();
        assert_eq!(
            cats,
            vec!["dev", "students", "startups", "opensource", "designers"]
        );
        for cat in &cats {
            let res = search_free_tiers(&FreeTierSearchRequest {
                category: Some(cat.clone()),
                limit: 50,
                ..Default::default()
            });
            assert!(
                res.total_matches >= 10,
                "category {cat} too small: {}",
                res.total_matches
            );
        }
    }

    #[test]
    fn query_finds_github_student_pack() {
        let res = search_free_tiers(&FreeTierSearchRequest {
            query: Some("student pack".to_string()),
            category: Some("students".to_string()),
            limit: 10,
            ..Default::default()
        });
        assert!(res.items.iter().any(|i| i.name.contains("GitHub Student")));
    }
}

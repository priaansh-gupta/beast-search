#![forbid(unsafe_code)]
//! Search query validation and plain-text output formatting.

use bs_core::{
    BeastError, Result,
    traits::{SearchInfobox, SearchResult},
};

/// Default maximum number of search hits returned when unspecified.
pub const DEFAULT_LIMIT: usize = 8;

/// Hard upper bound on search hits returned per query.
pub const MAX_LIMIT: usize = 20;

/// Maximum Unicode character length of a formatted snippet or answer before `"…"`.
pub const MAX_SNIPPET: usize = 500;

/// Sorted table of all 249 officially assigned ISO 3166-1 alpha-2 country codes.
const ISO_3166_ALPHA2: &[&str] = &[
    "AD", "AE", "AF", "AG", "AI", "AL", "AM", "AO", "AQ", "AR", "AS", "AT", "AU", "AW", "AX", "AZ",
    "BA", "BB", "BD", "BE", "BF", "BG", "BH", "BI", "BJ", "BL", "BM", "BN", "BO", "BQ", "BR", "BS",
    "BT", "BV", "BW", "BY", "BZ", "CA", "CC", "CD", "CF", "CG", "CH", "CI", "CK", "CL", "CM", "CN",
    "CO", "CR", "CU", "CV", "CW", "CX", "CY", "CZ", "DE", "DJ", "DK", "DM", "DO", "DZ", "EC", "EE",
    "EG", "EH", "ER", "ES", "ET", "FI", "FJ", "FK", "FM", "FO", "FR", "GA", "GB", "GD", "GE", "GF",
    "GG", "GH", "GI", "GL", "GM", "GN", "GP", "GQ", "GR", "GS", "GT", "GU", "GW", "GY", "HK", "HM",
    "HN", "HR", "HT", "HU", "ID", "IE", "IL", "IM", "IN", "IO", "IQ", "IR", "IS", "IT", "JE", "JM",
    "JO", "JP", "KE", "KG", "KH", "KI", "KM", "KN", "KP", "KR", "KW", "KY", "KZ", "LA", "LB", "LC",
    "LI", "LK", "LR", "LS", "LT", "LU", "LV", "LY", "MA", "MC", "MD", "ME", "MF", "MG", "MH", "MK",
    "ML", "MM", "MN", "MO", "MP", "MQ", "MR", "MS", "MT", "MU", "MV", "MW", "MX", "MY", "MZ", "NA",
    "NC", "NE", "NF", "NG", "NI", "NL", "NO", "NP", "NR", "NU", "NZ", "OM", "PA", "PE", "PF", "PG",
    "PH", "PK", "PL", "PM", "PN", "PR", "PS", "PT", "PW", "PY", "QA", "RE", "RO", "RS", "RU", "RW",
    "SA", "SB", "SC", "SD", "SE", "SG", "SH", "SI", "SJ", "SK", "SL", "SM", "SN", "SO", "SR", "SS",
    "ST", "SV", "SX", "SY", "SZ", "TC", "TD", "TF", "TG", "TH", "TJ", "TK", "TL", "TM", "TN", "TO",
    "TR", "TT", "TV", "TW", "TZ", "UA", "UG", "UM", "US", "UY", "UZ", "VA", "VC", "VE", "VG", "VI",
    "VN", "VU", "WF", "WS", "YE", "YT", "ZA", "ZM", "ZW",
];

/// Validates and normalizes an ISO 3166-1 alpha-2 country code (e.g. `"us"` → `"US"`).
///
/// # Errors
///
/// Returns [`BeastError::Config`] if `code` is empty, not two ASCII letters, or
/// not a recognized ISO 3166-1 alpha-2 code.
///
/// # Examples
///
/// ```
/// use bs_search::normalize_country_code;
///
/// assert_eq!(normalize_country_code(" in ").unwrap(), "IN");
/// assert!(normalize_country_code("ZZ").is_err());
/// ```
pub fn normalize_country_code(code: &str) -> Result<String> {
    let upper = code.trim().to_ascii_uppercase();
    if upper.len() != 2 || !upper.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(BeastError::Config(format!(
            "invalid ISO-3166 country code '{code}': expected a 2-letter code like US, GB, IN"
        )));
    }
    if ISO_3166_ALPHA2.binary_search(&upper.as_str()).is_err() {
        return Err(BeastError::Config(format!(
            "unknown ISO-3166 country code '{upper}'"
        )));
    }
    Ok(upper)
}

/// Optional structured search parameters supporting region and domain filters
/// without breaking existing [`crate::MetaSearchConfig`] literals or [`bs_core::SearchProvider`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchQuery {
    /// Raw or validated search query text.
    pub query: String,
    /// Maximum hits to return (clamped to `1..=MAX_LIMIT` on execution).
    pub limit: usize,
    /// Optional normalized ISO 3166-1 alpha-2 country code (`--country`).
    pub country: Option<String>,
    /// Optional positive domain/path-prefix rules (`include_domains`).
    pub include_domains: Vec<String>,
    /// Optional negative domain/path-prefix rules (`exclude_domains`).
    pub exclude_domains: Vec<String>,
}

impl Default for SearchQuery {
    fn default() -> Self {
        Self {
            query: String::new(),
            limit: DEFAULT_LIMIT,
            country: None,
            include_domains: Vec::new(),
            exclude_domains: Vec::new(),
        }
    }
}

impl SearchQuery {
    /// Constructs a new [`SearchQuery`] with [`DEFAULT_LIMIT`] and no filters.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            ..Self::default()
        }
    }

    /// Validates and attaches an ISO 3166-1 alpha-2 `--country` filter.
    ///
    /// # Errors
    ///
    /// Returns [`BeastError::Config`] if `code` is invalid.
    pub fn with_country(mut self, code: &str) -> Result<Self> {
        self.country = Some(normalize_country_code(code)?);
        Ok(self)
    }
}

/// Validates and normalizes a raw search query.
///
/// Trims surrounding whitespace, rejects empty queries with
/// [`BeastError::SearchEmptyQuery`], and rejects `"!!"` bang shortcuts with
/// [`BeastError::SearchBangUnsupported`].
///
/// # Errors
///
/// Returns [`BeastError::SearchEmptyQuery`] or [`BeastError::SearchBangUnsupported`].
///
/// # Examples
///
/// ```
/// use bs_search::validate_query;
///
/// assert_eq!(validate_query("  rust lang  ").unwrap(), "rust lang");
/// assert!(validate_query("   ").is_err());
/// assert!(validate_query("!! rust").is_err());
/// ```
pub fn validate_query(query: &str) -> Result<String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(BeastError::SearchEmptyQuery);
    }
    if trimmed.contains("!!") {
        return Err(BeastError::SearchBangUnsupported);
    }
    Ok(trimmed.to_string())
}

/// Collapses whitespace runs and truncates to [`MAX_SNIPPET`] characters with `"…"`.
///
/// # Examples
///
/// ```
/// use bs_search::clean_snippet;
///
/// assert_eq!(clean_snippet("  hello \n  world  "), "hello world");
/// ```
#[must_use]
pub fn clean_snippet(text: &str) -> String {
    let mut collapsed = String::new();
    for word in text.split_whitespace() {
        if !collapsed.is_empty() {
            collapsed.push(' ');
        }
        collapsed.push_str(word);
    }

    if let Some((cutoff_byte, _)) = collapsed.char_indices().nth(MAX_SNIPPET) {
        let mut out = String::with_capacity(cutoff_byte + '…'.len_utf8());
        out.push_str(&collapsed[..cutoff_byte]);
        out.push('…');
        out
    } else {
        collapsed
    }
}

/// Formats a [`SearchResult`] into compact plain-text presentation.
///
/// Clamps `limit` to `1..=MAX_LIMIT`, emits `answers`, `infoboxes`, and numbered
/// `1. Title\n   URL\n   Snippet` blocks separated by `\n\n`, or falls back to
/// `"No results found"` (with failed engine diagnostics when present).
///
/// # Examples
///
/// ```
/// use bs_core::traits::{SearchHit, SearchResult};
/// use bs_search::format_search_result;
///
/// let res = SearchResult {
///     query: "rust".to_string(),
///     hits: vec![SearchHit {
///         title: "Rust".to_string(),
///         url: "https://www.rust-lang.org/".to_string(),
///         snippet: "Systems programming.".to_string(),
///         engine: "duckduckgo".to_string(),
///         score: 1.0,
///     }],
///     ..SearchResult::default()
/// };
/// let text = format_search_result(&res, 8);
/// assert!(text.starts_with("1. Rust\n   https://www.rust-lang.org/"));
/// ```
#[must_use]
pub fn format_search_result(res: &SearchResult, limit: usize) -> String {
    let clamped_limit = limit.clamp(1, MAX_LIMIT);
    let mut blocks: Vec<String> = Vec::new();

    for answer in &res.answers {
        let cleaned = clean_snippet(answer);
        if !cleaned.is_empty() {
            blocks.push(cleaned);
        }
    }

    for box_item in &res.infoboxes {
        if let Some(formatted) = format_infobox(box_item) {
            blocks.push(formatted);
        }
    }

    let valid_hits = res.hits.iter().filter(|h| !h.url.is_empty());
    for (idx, hit) in valid_hits.take(clamped_limit).enumerate() {
        let rank = idx + 1;
        let title = clean_snippet(&hit.title);
        let display_title = if title.is_empty() {
            hit.url.as_str()
        } else {
            title.as_str()
        };
        let snippet = clean_snippet(&hit.snippet);
        let mut entry = format!("{rank}. {display_title}\n   {}", hit.url);
        if !snippet.is_empty() {
            entry.push_str("\n   ");
            entry.push_str(&snippet);
        }
        blocks.push(entry);
    }

    if !blocks.is_empty() {
        return blocks.join("\n\n");
    }

    if res.unresponsive_engines.is_empty() {
        "No results found".to_string()
    } else {
        let failures: Vec<String> = res
            .unresponsive_engines
            .iter()
            .filter(|(engine, reason)| !engine.is_empty() || !reason.is_empty())
            .map(|(engine, reason)| {
                if engine.is_empty() {
                    reason.clone()
                } else if reason.is_empty() {
                    engine.clone()
                } else {
                    format!("{engine}: {reason}")
                }
            })
            .collect();
        if failures.is_empty() {
            "No results found".to_string()
        } else {
            format!(
                "No results found. Engines that failed: {}",
                failures.join("; ")
            )
        }
    }
}

fn format_infobox(box_item: &SearchInfobox) -> Option<String> {
    let content = clean_snippet(&box_item.content);
    if content.is_empty() {
        return None;
    }
    let title = clean_snippet(&box_item.title);
    if title.is_empty() {
        Some(content)
    } else {
        Some(format!("{title}: {content}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_3166_table_is_sorted_and_unique() {
        for pair in ISO_3166_ALPHA2.windows(2) {
            assert!(
                pair[0] < pair[1],
                "ISO table out of order or duplicate: {} >= {}",
                pair[0],
                pair[1]
            );
        }
    }

    #[test]
    fn normalize_country_code_accepts_valid_and_rejects_invalid() {
        assert_eq!(normalize_country_code("us").unwrap(), "US");
        assert_eq!(normalize_country_code("  gb ").unwrap(), "GB");
        assert_eq!(normalize_country_code("De").unwrap(), "DE");
        assert_eq!(normalize_country_code("IN").unwrap(), "IN");
        assert_eq!(normalize_country_code("JP").unwrap(), "JP");

        assert!(normalize_country_code("").is_err());
        assert!(normalize_country_code("USA").is_err());
        assert!(normalize_country_code("U").is_err());
        assert!(normalize_country_code("ZZ").is_err());
        assert!(normalize_country_code("1A").is_err());
    }

    #[test]
    fn search_query_with_country_normalizes_value() {
        let q = SearchQuery::new("rust async")
            .with_country("fr")
            .expect("valid country");
        assert_eq!(q.query, "rust async");
        assert_eq!(q.limit, DEFAULT_LIMIT);
        assert_eq!(q.country.as_deref(), Some("FR"));
        assert!(SearchQuery::new("rust").with_country("XX").is_err());
    }
}

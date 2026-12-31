#![forbid(unsafe_code)]
//! Search query validation and plain-text output formatting.

use bs_core::{
    BeastError, Result,
    traits::{SearchInfobox, SearchResult},
};
use serde::{Deserialize, Serialize};

/// Default maximum number of search hits returned when unspecified.
pub const DEFAULT_LIMIT: usize = 8;

/// Hard upper bound on search hits returned per query.
pub const MAX_LIMIT: usize = 20;

/// Maximum Unicode character length of a formatted snippet or answer before `"…"`.
pub const MAX_SNIPPET: usize = 500;

/// Maximum Unicode character length of a compact [`SummaryCard`] summary.
pub const MAX_SUMMARY_CARD_CHARS: usize = 240;

/// Compact top-entity summary card header derived from a [`SearchResult`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryCard {
    /// Primary entity or title surfaced at the top of the search result.
    pub entity: String,
    /// Concise single-paragraph summary capped at [`MAX_SUMMARY_CARD_CHARS`].
    pub summary: String,
    /// Source URL backing the summary, when available.
    pub source_url: Option<String>,
    /// Number of valid hits (with non-empty URLs) in the result set.
    pub top_hits: usize,
    /// Deduplicated engine names contributing to the result set.
    pub engines: Vec<String>,
}

impl SummaryCard {
    /// Formats this card as a compact header line suitable for prepending to search output.
    #[must_use]
    pub fn to_header_line(&self) -> String {
        let mut line = if self.summary.is_empty() {
            format!("Summary: {}", self.entity)
        } else {
            format!("Summary: {} — {}", self.entity, self.summary)
        };
        if let Some(ref url) = self.source_url {
            line.push_str(" (");
            line.push_str(url);
            line.push(')');
        }
        line
    }
}

/// Builds a compact top-entity [`SummaryCard`] from a [`SearchResult`].
///
/// Prefers the first non-empty infobox, falls back to the first non-empty direct
/// answer, and finally falls back to the top valid search hit. Returns `None` when
/// no infobox, answer, or valid hit exists.
#[must_use]
pub fn build_summary_card(res: &SearchResult) -> Option<SummaryCard> {
    let valid_hits: Vec<_> = res.hits.iter().filter(|h| !h.url.is_empty()).collect();
    let mut engines = Vec::new();
    for hit in &valid_hits {
        let eng = hit.engine.trim();
        if !eng.is_empty() && !engines.iter().any(|e: &String| e == eng) {
            engines.push(eng.to_string());
        }
    }

    if let Some(info) = res.infoboxes.iter().find(|b| !b.content.trim().is_empty()) {
        let entity = {
            let t = clean_snippet(&info.title);
            if t.is_empty() {
                clean_snippet(&res.query)
            } else {
                t
            }
        };
        let summary = truncate_chars(&clean_snippet(&info.content), MAX_SUMMARY_CARD_CHARS);
        let source_url = valid_hits.first().map(|h| h.url.clone());
        return Some(SummaryCard {
            entity,
            summary,
            source_url,
            top_hits: valid_hits.len(),
            engines,
        });
    }

    if let Some(answer) = res.answers.iter().find(|a| !a.trim().is_empty()) {
        let entity = clean_snippet(&res.query);
        let summary = truncate_chars(&clean_snippet(answer), MAX_SUMMARY_CARD_CHARS);
        let source_url = valid_hits.first().map(|h| h.url.clone());
        return Some(SummaryCard {
            entity,
            summary,
            source_url,
            top_hits: valid_hits.len(),
            engines,
        });
    }

    let top = valid_hits.first()?;
    let entity = {
        let t = clean_snippet(&top.title);
        if t.is_empty() {
            clean_snippet(&res.query)
        } else {
            t
        }
    };
    let summary = truncate_chars(&clean_snippet(&top.snippet), MAX_SUMMARY_CARD_CHARS);
    Some(SummaryCard {
        entity,
        summary,
        source_url: Some(top.url.clone()),
        top_hits: valid_hits.len(),
        engines,
    })
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if let Some((cutoff_byte, _)) = text.char_indices().nth(max_chars) {
        let mut out = String::with_capacity(cutoff_byte + '…'.len_utf8());
        out.push_str(&text[..cutoff_byte]);
        out.push('…');
        out
    } else {
        text.to_string()
    }
}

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

/// Collapses whitespace runs, strips JATS/medRxiv inline markup, and truncates to [`MAX_SNIPPET`] characters with `"…"`.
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
    let stripped = strip_jats_and_entities(text);
    let mut collapsed = String::new();
    for word in stripped.split_whitespace() {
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

fn is_block_tag(raw_name: &str) -> bool {
    let lower = raw_name.trim_start_matches('/').to_ascii_lowercase();
    let local = lower
        .rsplit_once(':')
        .map_or(lower.as_str(), |(_, name)| name);
    matches!(
        local,
        "p" | "br"
            | "div"
            | "section"
            | "sec"
            | "abstract"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "title"
            | "li"
            | "ul"
            | "ol"
            | "tr"
            | "td"
            | "th"
            | "blockquote"
            | "pre"
            | "header"
            | "footer"
            | "article"
            | "aside"
            | "main"
            | "nav"
            | "table"
            | "thead"
            | "tbody"
            | "tfoot"
            | "caption"
    )
}

fn decode_named_entity(name: &str) -> Option<&'static str> {
    match name {
        "beta" => Some("β"),
        "alpha" => Some("α"),
        "gamma" => Some("γ"),
        "delta" => Some("δ"),
        "mu" => Some("μ"),
        "plusmn" => Some("±"),
        "times" => Some("×"),
        "ndash" => Some("–"),
        "mdash" => Some("—"),
        "ge" => Some("≥"),
        "le" => Some("≤"),
        "amp" => Some("&"),
        "lt" => Some("<"),
        "gt" => Some(">"),
        "quot" => Some("\""),
        "apos" => Some("'"),
        "nbsp" => Some(" "),
        _ => None,
    }
}

fn decode_numeric_entity(body: &str) -> Option<char> {
    let digits = body.strip_prefix('#')?;
    let code = if let Some(hex) = digits
        .strip_prefix('x')
        .or_else(|| digits.strip_prefix('X'))
    {
        u32::from_str_radix(hex, 16).ok()?
    } else {
        digits.parse::<u32>().ok()?
    };
    char::from_u32(code)
}

fn decode_entities_single_pass(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // Bracketed entity form such as [&ge;], [&beta;], [&#8217;], [&#x3B2;]
        if bytes[i] == b'['
            && i + 3 < bytes.len()
            && bytes[i + 1] == b'&'
            && let Some(rel_semi) = input[i + 2..].find(';')
        {
            let semi_idx = i + 2 + rel_semi;
            if rel_semi <= 16 && semi_idx + 1 < bytes.len() && bytes[semi_idx + 1] == b']' {
                let entity = &input[i + 2..semi_idx];
                if let Some(decoded) = decode_named_entity(entity) {
                    out.push_str(decoded);
                    i = semi_idx + 2;
                    continue;
                }
                if let Some(ch) = decode_numeric_entity(entity) {
                    out.push(ch);
                    i = semi_idx + 2;
                    continue;
                }
            }
        }
        // Standard entity form such as &beta;, &#8217;, &#x3B2;
        if bytes[i] == b'&'
            && let Some(rel_semi) = input[i + 1..].find(';')
        {
            let semi_idx = i + 1 + rel_semi;
            if rel_semi <= 16 {
                let entity = &input[i + 1..semi_idx];
                if let Some(decoded) = decode_named_entity(entity) {
                    out.push_str(decoded);
                    i = semi_idx + 1;
                    continue;
                }
                if let Some(ch) = decode_numeric_entity(entity) {
                    out.push(ch);
                    i = semi_idx + 1;
                    continue;
                }
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

fn strip_jats_and_entities(text: &str) -> String {
    let mut no_tags = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<'
            && i + 1 < bytes.len()
            && (bytes[i + 1].is_ascii_alphabetic() || bytes[i + 1] == b'/')
            && let Some(rel_end) = text[i..].find('>')
        {
            let inner = &text[i + 1..i + rel_end];
            let tag_name = inner
                .split(|c: char| c.is_ascii_whitespace() || c == '/')
                .find(|s| !s.is_empty())
                .unwrap_or("");
            if is_block_tag(tag_name) {
                no_tags.push(' ');
            }
            i += rel_end + 1;
            continue;
        }
        if let Some(ch) = text[i..].chars().next() {
            no_tags.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    let cleaned_markers = no_tags
        .replace("O_ST_ABS", " ")
        .replace("C_ST_ABS", " ")
        .replace("O_ST_SEC", " ")
        .replace("C_ST_SEC", " ");
    decode_entities_single_pass(&cleaned_markers)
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

    #[test]
    fn build_summary_card_prefers_infobox_then_answer_then_hit() {
        use bs_core::traits::SearchHit;

        let empty = SearchResult::default();
        assert!(build_summary_card(&empty).is_none());

        let with_hit = SearchResult {
            query: "rust".to_string(),
            hits: vec![
                SearchHit {
                    title: "Rust Language".to_string(),
                    url: "https://www.rust-lang.org/".to_string(),
                    snippet: "A language empowering everyone.".to_string(),
                    engine: "duckduckgo".to_string(),
                    score: 0.9,
                },
                SearchHit {
                    title: "Rust Book".to_string(),
                    url: "https://doc.rust-lang.org/book/".to_string(),
                    snippet: "The Rust Programming Language book.".to_string(),
                    engine: "bing".to_string(),
                    score: 0.8,
                },
            ],
            ..SearchResult::default()
        };
        let card = build_summary_card(&with_hit).expect("hit card");
        assert_eq!(card.entity, "Rust Language");
        assert_eq!(card.top_hits, 2);
        assert_eq!(card.engines, vec!["duckduckgo", "bing"]);
        assert!(card.to_header_line().contains("https://www.rust-lang.org/"));

        let mut with_infobox = with_hit;
        with_infobox.infoboxes.push(SearchInfobox {
            title: "Rust (programming language)".to_string(),
            content: "Rust is a general-purpose systems programming language.".to_string(),
        });
        let info_card = build_summary_card(&with_infobox).expect("infobox card");
        assert_eq!(info_card.entity, "Rust (programming language)");
        assert_eq!(
            info_card.source_url.as_deref(),
            Some("https://www.rust-lang.org/")
        );
    }

    #[test]
    fn clean_snippet_strips_jats_and_medrxiv_markup() {
        let raw = "  O_ST_ABS <jats:p>Patients aged [&ge;] 18 in <sc>Cohort A</sc> (n < 5) &amp; control.</jats:p> C_ST_ABS  ";
        let cleaned = clean_snippet(raw);
        assert_eq!(cleaned, "Patients aged ≥ 18 in Cohort A (n < 5) & control.");
        assert!(!cleaned.contains("<sc>"));
        assert!(!cleaned.contains("</sc>"));
        assert!(!cleaned.contains("[&ge;]"));
        assert!(!cleaned.contains("O_ST_ABS"));
        assert!(!cleaned.contains("C_ST_ABS"));
    }

    #[test]
    fn clean_snippet_separates_block_tags_and_decodes_greek_and_numeric_entities() {
        assert_eq!(
            clean_snippet("<h4>Abstract</h4><p>Text</p>"),
            "Abstract Text"
        );
        assert_eq!(
            clean_snippet("<div>Line 1<br/>Line 2</div>"),
            "Line 1 Line 2"
        );
        assert_eq!(clean_snippet("<h3>Title</h3><li>Item</li>"), "Title Item");
        assert_eq!(clean_snippet("<i>PAX6</i>"), "PAX6");
        assert_eq!(
            clean_snippet("TGF-&beta; [&alpha;] &gamma; &delta; &mu;"),
            "TGF-β α γ δ μ"
        );
        assert_eq!(clean_snippet("don&#8217;t stop"), "don\u{2019}t stop");
        assert_eq!(clean_snippet("TGF-&#x3B2;"), "TGF-β");
        assert_eq!(
            clean_snippet("1 &plusmn; 2 &times; 3 &ndash; 4 &mdash; 5"),
            "1 ± 2 × 3 – 4 — 5"
        );
    }
}

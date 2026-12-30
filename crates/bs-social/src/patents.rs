#![forbid(unsafe_code)]
//! Zero-API-key Google Patents search (`bs patents`).
//!
//! Uses Google Patents' public XHR JSON endpoint (`patents.google.com/xhr/query`)
//! with a domain-validated `site:patents.google.com` search dork fallback.

use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::{Fetcher, ImpersonateProfile};
use bs_extract::Selector;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::reddit_fallback::unwrap_ddg_redirect;
use crate::types::{PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse};
use crate::util::{
    api_get, elapsed_ms, encode_param, error_to_diagnostic, fetch_json, public_html_get,
    strip_html_tags, truncate_chars, url_matches_domain,
};

/// Query parameters for `bs patents`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatentQuery {
    /// Search keywords, assignee, inventor, or patent number.
    pub query: String,
    /// Maximum patents to return.
    #[serde(default = "default_limit")]
    pub limit: usize,
}

const fn default_limit() -> usize {
    15
}

impl PatentQuery {
    /// Creates a new zero-key patent search query.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            limit: 15,
        }
    }
}

/// Normalized patent record returned by `bs patents`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatentItem {
    /// Publication number / patent ID (e.g., `"US11234567B2"`).
    pub patent_id: String,
    /// Patent title.
    pub title: String,
    /// Primary assignee / applicant if available.
    pub assignee: Option<String>,
    /// Listed inventors.
    pub inventors: Vec<String>,
    /// Filing date (`YYYY-MM-DD`) if available.
    pub filing_date: Option<String>,
    /// Publication date (`YYYY-MM-DD`) if available.
    pub pub_date: Option<String>,
    /// Abstract or snippet text.
    pub abstract_text: String,
    /// Canonical Google Patents URL.
    pub url: String,
    /// Originating source (`"google_patents"` or `"google_patents_dork"`).
    pub source: String,
}

/// Builds the Google Patents XHR JSON search URL for `query`.
#[must_use]
pub fn build_google_patents_xhr_url(query: &str, limit: usize) -> String {
    let inner = format!("q={}&num={}", encode_param(query), limit.clamp(1, 50));
    format!(
        "https://patents.google.com/xhr/query?url={}&exp=",
        encode_param(&inner)
    )
}

/// Searches Google Patents zero-key with a domain-validated search dork fallback.
pub async fn search_patents(
    fetcher: Arc<dyn Fetcher>,
    query: PatentQuery,
) -> SocialResult<SocialSearchResponse<PatentItem>> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    if query.limit == 0 {
        return Ok(SocialSearchResponse {
            query: trimmed.to_string(),
            items: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
            demand: None,
        });
    }
    let started = Instant::now();
    let limit = query.limit.clamp(1, 50);
    let mut warnings = Vec::new();

    // Primary: Google Patents public XHR JSON endpoint.
    let xhr_url = build_google_patents_xhr_url(trimmed, limit);
    let mut req = api_get(xhr_url);
    req.impersonate = ImpersonateProfile::Chrome;
    req.stealthy_headers = true;
    match fetch_json::<Value>(&*fetcher, req, "google_patents").await {
        Ok(val) => {
            let items = parse_google_patents_xhr(&val, limit);
            if !items.is_empty() {
                return Ok(SocialSearchResponse {
                    query: trimmed.to_string(),
                    items,
                    warnings,
                    elapsed_ms: elapsed_ms(started),
                    demand: None,
                });
            }
            warnings.push(PlatformDiagnostic::SourceError {
                platform: "patents".to_string(),
                detail:
                    "Google Patents XHR returned 0 results; trying site:patents.google.com dork"
                        .to_string(),
            });
        }
        Err(err) => {
            warnings.push(error_to_diagnostic("patents", err));
        }
    }

    // Fallback: domain-validated `site:patents.google.com` search dork.
    let dork = format!("site:patents.google.com/patent {trimmed}");
    let dork_url = format!(
        "https://html.duckduckgo.com/html/?q={}",
        encode_param(&dork)
    );
    if let Ok(resp) = fetcher.fetch(public_html_get(&dork_url)).await
        && resp.status < 400
    {
        let items = parse_patents_dork(&resp.body, &dork_url, resp.charset.as_deref(), limit);
        if !items.is_empty() {
            warnings.push(PlatformDiagnostic::SourceError {
                platform: "patents".to_string(),
                detail: "served via site:patents.google.com dork fallback".to_string(),
            });
            return Ok(SocialSearchResponse {
                query: trimmed.to_string(),
                items,
                warnings,
                elapsed_ms: elapsed_ms(started),
                demand: None,
            });
        }
    }

    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items: Vec::new(),
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

/// Parses Google Patents `/xhr/query` JSON payload into normalized [`PatentItem`]s.
#[must_use]
pub fn parse_google_patents_xhr(val: &Value, limit: usize) -> Vec<PatentItem> {
    let mut out = Vec::new();
    let Some(clusters) = val.pointer("/results/cluster").and_then(Value::as_array) else {
        return out;
    };
    for cluster in clusters {
        let Some(results) = cluster.get("result").and_then(Value::as_array) else {
            continue;
        };
        for row in results {
            if out.len() >= limit {
                return out;
            }
            let Some(p) = row.get("patent") else {
                continue;
            };
            let patent_id = p
                .get("publication_number")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or_default()
                .to_string();
            let raw_title = p.get("title").and_then(Value::as_str).unwrap_or_default();
            let title = strip_html_tags(raw_title);
            if patent_id.is_empty() && title.is_empty() {
                continue;
            }
            let assignee = p
                .get("assignee")
                .and_then(Value::as_str)
                .map(strip_html_tags)
                .filter(|s| !s.is_empty());
            let inventors = parse_inventors(p.get("inventor"));
            let filing_date = non_empty_str(p.get("filing_date"));
            let pub_date = non_empty_str(p.get("publication_date"));
            let abstract_text = truncate_chars(
                &strip_html_tags(p.get("snippet").and_then(Value::as_str).unwrap_or("")),
                800,
            );
            let url = if !patent_id.is_empty() {
                format!("https://patents.google.com/patent/{patent_id}/en")
            } else {
                row.get("id")
                    .and_then(Value::as_str)
                    .map(|id| format!("https://patents.google.com/{id}"))
                    .unwrap_or_default()
            };
            out.push(PatentItem {
                patent_id,
                title,
                assignee,
                inventors,
                filing_date,
                pub_date,
                abstract_text,
                url,
                source: "google_patents".to_string(),
            });
        }
    }
    out
}

fn parse_inventors(val: Option<&Value>) -> Vec<String> {
    let Some(v) = val else {
        return Vec::new();
    };
    match v {
        Value::String(s) => s
            .split(',')
            .map(strip_html_tags)
            .filter(|n| !n.is_empty())
            .collect(),
        Value::Array(arr) => arr
            .iter()
            .filter_map(Value::as_str)
            .map(strip_html_tags)
            .filter(|n| !n.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

fn non_empty_str(val: Option<&Value>) -> Option<String> {
    val.and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn parse_patents_dork(
    body: &[u8],
    base_url: &str,
    charset: Option<&str>,
    limit: usize,
) -> Vec<PatentItem> {
    let sel = Selector::parse_bytes(body, base_url, charset);
    let Ok(links) = sel.css("a.result__a") else {
        return Vec::new();
    };
    let snippets: Vec<String> = sel
        .css(".result__snippet")
        .map(|els| els.into_iter().map(|e| e.text()).collect())
        .unwrap_or_default();

    links
        .into_iter()
        .enumerate()
        .filter_map(|(idx, el)| {
            let href = unwrap_ddg_redirect(el.attr("href")?);
            if !url_matches_domain(&href, &["patents.google.com"]) {
                return None;
            }
            let title = el.text();
            if title.is_empty() {
                return None;
            }
            let patent_id = extract_patent_id(&href).unwrap_or_default();
            let abstract_text = snippets
                .get(idx)
                .map(|s| truncate_chars(s, 800))
                .unwrap_or_default();
            Some(PatentItem {
                patent_id,
                title,
                assignee: None,
                inventors: Vec::new(),
                filing_date: None,
                pub_date: None,
                abstract_text,
                url: href,
                source: "google_patents_dork".to_string(),
            })
        })
        .take(limit)
        .collect()
}

/// Normalizes a patent publication identifier (e.g. `"US 11,234,567 B2"` -> `"US11234567B2"`).
///
/// Requires at least 4 ASCII alphanumeric characters starting with a 2-letter country/office code.
#[must_use]
pub fn normalize_patent_id(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '/' | ',' | '.'))
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let bytes = cleaned.as_bytes();
    if bytes.len() < 4 || !bytes[0].is_ascii_alphabetic() || !bytes[1].is_ascii_alphabetic() {
        return None;
    }
    bytes
        .iter()
        .all(u8::is_ascii_alphanumeric)
        .then_some(cleaned)
}

fn extract_patent_id(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    let mut segs = parsed.path_segments()?;
    while let Some(seg) = segs.next() {
        if seg.eq_ignore_ascii_case("patent") {
            return segs.next().filter(|s| !s.is_empty()).map(str::to_string);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[tokio::test]
    async fn google_patents_xhr_parses_results() {
        let xhr = r#"{"results":{"cluster":[{"result":[
          {"patent":{"publication_number":"US11234567B2","title":"Neural <b>Search</b> Engine","assignee":"Beast Labs","inventor":"Alice Smith, Bob Jones","filing_date":"2022-01-10","publication_date":"2024-05-01","snippet":"Fast zero-key ranking"}}
        ]}]}}"#;
        let mock = Arc::new(MockFetcher::new().with_json("patents.google.com/xhr/query", xhr));
        let res = search_patents(mock.clone(), PatentQuery::new("neural search"))
            .await
            .expect("patents");
        mock.assert_no_fallbacks();
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].patent_id, "US11234567B2");
        assert_eq!(res.items[0].title, "Neural Search Engine");
        assert_eq!(res.items[0].assignee.as_deref(), Some("Beast Labs"));
        assert_eq!(res.items[0].inventors, vec!["Alice Smith", "Bob Jones"]);
        assert_eq!(
            res.items[0].url,
            "https://patents.google.com/patent/US11234567B2/en"
        );
    }

    #[tokio::test]
    async fn google_patents_falls_back_to_domain_validated_dork() {
        let dork_html = r#"<html><body>
          <div class="result"><a class="result__a" href="https://spam.example.com/patent/FAKE">Spam</a><div class="result__snippet">bad</div></div>
          <div class="result"><a class="result__a" href="https://patents.google.com/patent/WO2025000001A1/en">Voice Agent Patent</a><div class="result__snippet">Audio routing</div></div>
        </body></html>"#;
        let mock = Arc::new(
            MockFetcher::new()
                .with_status("patents.google.com/xhr/query", 503, "text/plain", "down")
                .with_html("html.duckduckgo.com", dork_html),
        );
        let res = search_patents(mock.clone(), PatentQuery::new("voice agent"))
            .await
            .expect("dork fallback");
        mock.assert_no_fallbacks();
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].patent_id, "WO2025000001A1");
        assert_eq!(res.items[0].source, "google_patents_dork");
    }

    #[test]
    fn google_patents_xhr_decodes_html_entities_in_title_and_snippet() {
        let xhr = serde_json::json!({
            "results": {
                "cluster": [{
                    "result": [{
                        "patent": {
                            "publication_number": "US2026000001A1",
                            "title": "Self&ndash;healing &ldquo;neural&rdquo; cache&hellip;",
                            "snippet": "Handles&nbsp;zero&#39;s &mdash; fast &#x2019;lookup&#x2019;."
                        }
                    }]
                }]
            }
        });
        let items = parse_google_patents_xhr(&xhr, 5);
        assert_eq!(items.len(), 1);
        assert_eq!(
            items[0].title,
            "Self\u{2013}healing \u{201C}neural\u{201D} cache\u{2026}"
        );
        assert_eq!(
            items[0].abstract_text,
            "Handles zero's \u{2014} fast \u{2019}lookup\u{2019}."
        );
    }

    #[test]
    fn normalize_patent_id_cleans_separators_and_validates_office_code() {
        assert_eq!(
            normalize_patent_id("us 11,234,567 b2").as_deref(),
            Some("US11234567B2")
        );
        assert_eq!(
            normalize_patent_id("wo-2025/000001-a1").as_deref(),
            Some("WO2025000001A1")
        );
        assert_eq!(normalize_patent_id("12345"), None);
        assert_eq!(normalize_patent_id("US"), None);
    }
}

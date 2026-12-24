#![forbid(unsafe_code)]
//! Numbered `[1]..[N]` citation table, conflict detection, and staleness analysis.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::decompose::tokenize_significant;
use crate::types::{
    CitationEntry, CompressedPassage, ConflictFinding, ConflictKind, ResearchDocument,
};

static RE_NUMERIC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(\d+(?:\.\d+)?)\s*(%|ms|us|ns|s|sec|mb|gb|tb|kb|x|rps|qps|ghz|mhz)\b")
        .expect("numeric regex compiles")
});

static RE_YEAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(20[12]\d)\b").expect("year regex compiles"));

static RE_ISO_DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(20[12]\d-\d{2}-\d{2})\b").expect("iso date regex compiles"));

/// Extracts the best publication year and date string from document text/URL.
#[must_use]
pub fn extract_publication_date(text: &str) -> (Option<u16>, Option<String>) {
    if let Some(m) = RE_ISO_DATE.find(text) {
        let s = m.as_str().to_string();
        let yr = s.get(0..4).and_then(|y| y.parse::<u16>().ok());
        return (yr, Some(s));
    }
    if let Some(m) = RE_YEAR.find(text) {
        let s = m.as_str().to_string();
        let yr = s.parse::<u16>().ok();
        return (yr, Some(s));
    }
    (None, None)
}

/// Builds deterministic 1-based [`CitationEntry`] items and collects stale indices.
#[must_use]
pub fn build_citations(
    docs: &[ResearchDocument],
    reference_year: u16,
    stale_after_years: u16,
) -> (Vec<CitationEntry>, Vec<usize>) {
    build_citations_with_time_filter(docs, reference_year, stale_after_years, false)
}

/// Builds deterministic 1-based [`CitationEntry`] items, flagging stale entries and
/// tagging undated sources (`undated = true`) when a time filter is active.
#[must_use]
pub fn build_citations_with_time_filter(
    docs: &[ResearchDocument],
    reference_year: u16,
    stale_after_years: u16,
    time_filter_active: bool,
) -> (Vec<CitationEntry>, Vec<usize>) {
    let cutoff = reference_year.saturating_sub(stale_after_years);
    let mut citations = Vec::with_capacity(docs.len());
    let mut stale = Vec::new();

    for (idx, doc) in docs.iter().enumerate() {
        let index = idx + 1;
        let (fallback_year, fallback_date) = if doc.published_year.is_none() {
            extract_publication_date(&format!("{} {} {}", doc.url, doc.title, doc.snippet))
        } else {
            (None, None)
        };
        let year = doc.published_year.or(fallback_year);
        let date = doc.published_date.clone().or(fallback_date);
        let is_stale = year.is_some_and(|y| y < cutoff);
        let undated = time_filter_active && year.is_none() && date.is_none();
        if is_stale {
            stale.push(index);
        }
        citations.push(CitationEntry {
            index,
            url: doc.url.clone(),
            domain: doc.domain.clone(),
            title: doc.title.clone(),
            source_kind: doc.source_kind,
            engine: doc.engine.clone(),
            published_date: date,
            published_year: year,
            stale: is_stale,
            undated,
            rrf_score: doc.rrf_score,
            snippet: doc.snippet.clone(),
        });
    }

    (citations, stale)
}

#[derive(Debug, Clone)]
struct NumericClaim {
    citation: usize,
    value: f64,
    unit: String,
    excerpt: String,
    topic_tokens: HashSet<String>,
}

#[derive(Debug, Clone)]
struct DateClaim {
    citation: usize,
    year: u16,
    excerpt: String,
    topic_tokens: HashSet<String>,
}

/// Detects disagreeing numeric metrics and disagreeing years across different sources.
#[must_use]
pub fn detect_conflicts(passages: &[CompressedPassage]) -> Vec<ConflictFinding> {
    let mut numeric_claims = Vec::new();
    let mut date_claims = Vec::new();

    for p in passages {
        for sentence in split_sentences(&p.text) {
            let trimmed = sentence.trim();
            if trimmed.len() < 12 {
                continue;
            }
            let tokens: HashSet<String> = tokenize_significant(trimmed).into_iter().collect();
            if tokens.len() < 2 {
                continue;
            }
            for cap in RE_NUMERIC.captures_iter(trimmed) {
                if let (Some(num_m), Some(unit_m)) = (cap.get(1), cap.get(2))
                    && let Ok(val) = num_m.as_str().parse::<f64>()
                {
                    numeric_claims.push(NumericClaim {
                        citation: p.citation_index,
                        value: val,
                        unit: normalize_unit(unit_m.as_str()),
                        excerpt: truncate_excerpt(trimmed, 120),
                        topic_tokens: tokens.clone(),
                    });
                }
            }
            for cap in RE_YEAR.captures_iter(trimmed) {
                if let Some(ym) = cap.get(1)
                    && let Ok(yr) = ym.as_str().parse::<u16>()
                {
                    date_claims.push(DateClaim {
                        citation: p.citation_index,
                        year: yr,
                        excerpt: truncate_excerpt(trimmed, 120),
                        topic_tokens: tokens.clone(),
                    });
                }
            }
        }
    }

    let mut findings = Vec::new();
    let mut seen_pairs: HashSet<(usize, usize, String)> = HashSet::new();

    for i in 0..numeric_claims.len() {
        for j in (i + 1)..numeric_claims.len() {
            let a = &numeric_claims[i];
            let b = &numeric_claims[j];
            if a.citation == b.citation || a.unit != b.unit {
                continue;
            }
            let diff = (a.value - b.value).abs();
            let base = a.value.abs().max(b.value.abs()).max(1e-9);
            if diff / base < 0.15 {
                continue;
            }
            let shared: Vec<&String> = a.topic_tokens.intersection(&b.topic_tokens).collect();
            if shared.len() < 2 {
                continue;
            }
            let key = (
                a.citation.min(b.citation),
                a.citation.max(b.citation),
                a.unit.clone(),
            );
            if seen_pairs.insert(key) {
                let topic = shared
                    .iter()
                    .take(4)
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                findings.push(ConflictFinding {
                    kind: ConflictKind::Numeric,
                    topic,
                    claim_a: a.excerpt.clone(),
                    citation_a: a.citation,
                    claim_b: b.excerpt.clone(),
                    citation_b: b.citation,
                    detail: format!(
                        "[{}] reports {}{}, whereas [{}] reports {}{}",
                        a.citation, a.value, a.unit, b.citation, b.value, b.unit
                    ),
                });
            }
        }
    }

    for i in 0..date_claims.len() {
        for j in (i + 1)..date_claims.len() {
            let a = &date_claims[i];
            let b = &date_claims[j];
            if a.citation == b.citation || a.year == b.year {
                continue;
            }
            let shared: Vec<&String> = a.topic_tokens.intersection(&b.topic_tokens).collect();
            if shared.len() < 3 {
                continue;
            }
            let key = (
                a.citation.min(b.citation),
                a.citation.max(b.citation),
                "year".to_string(),
            );
            if seen_pairs.insert(key) {
                let topic = shared
                    .iter()
                    .take(4)
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                findings.push(ConflictFinding {
                    kind: ConflictKind::Date,
                    topic,
                    claim_a: a.excerpt.clone(),
                    citation_a: a.citation,
                    claim_b: b.excerpt.clone(),
                    citation_b: b.citation,
                    detail: format!(
                        "[{}] cites year {}, whereas [{}] cites year {}",
                        a.citation, a.year, b.citation, b.year
                    ),
                });
            }
        }
    }

    findings
}

fn normalize_unit(unit: &str) -> String {
    match unit.to_ascii_lowercase().as_str() {
        "sec" => "s".to_string(),
        other => other.to_string(),
    }
}

fn split_sentences(text: &str) -> Vec<&str> {
    text.split(['\n', '.'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

fn truncate_excerpt(s: &str, max_chars: usize) -> String {
    let prefix = bs_core::compact::truncate_chars(s, max_chars);
    if prefix.len() < s.len() {
        format!("{prefix}...")
    } else {
        prefix.to_string()
    }
}

/// Verification state of a citation record in the provenance ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    /// Not yet cross-checked against a primary source or repo.
    #[default]
    Unverified,
    /// Metadata or claim matched the linked source.
    Verified,
    /// Source conflicted with the recorded claim.
    Mismatch,
    /// Identifier or URL could not be resolved.
    NotFound,
}

impl VerificationStatus {
    /// Short stable label for Markdown tables and exports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unverified => "unverified",
            Self::Verified => "verified",
            Self::Mismatch => "mismatch",
            Self::NotFound => "not_found",
        }
    }
}

/// Citation record extended with backwards-compatible provenance ledger metadata.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ProvenanceRecord {
    /// Base numbered citation entry.
    pub entry: CitationEntry,
    /// Originating scholarly or web API (e.g. `biorxiv`, `medrxiv`, `crossref`).
    #[serde(default)]
    pub source_api: Option<String>,
    /// ISO-8601 retrieval timestamp.
    #[serde(default)]
    pub retrieved_at: Option<String>,
    /// Content hash (e.g. SHA-256 hex digest) for reproducibility.
    #[serde(default)]
    pub content_hash: Option<String>,
    /// Digital Object Identifier if available.
    #[serde(default)]
    pub doi: Option<String>,
    /// arXiv identifier if available.
    #[serde(default)]
    pub arxiv_id: Option<String>,
    /// License label or URI if available.
    #[serde(default)]
    pub license: Option<String>,
    /// Verification status against primary sources.
    #[serde(default)]
    pub verification_status: VerificationStatus,
}

impl ProvenanceRecord {
    /// Wraps a base [`CitationEntry`] with default empty provenance fields.
    #[must_use]
    pub fn from_citation(entry: CitationEntry) -> Self {
        let source_api = if entry.engine.is_empty() {
            None
        } else {
            Some(entry.engine.clone())
        };
        Self {
            entry,
            source_api,
            retrieved_at: None,
            content_hash: None,
            doi: None,
            arxiv_id: None,
            license: None,
            verification_status: VerificationStatus::Unverified,
        }
    }
}

fn bibtex_key(rec: &ProvenanceRecord) -> String {
    let domain_slug: String = rec
        .entry
        .domain
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(12)
        .collect();
    let yr = rec
        .entry
        .published_year
        .map(|y| y.to_string())
        .unwrap_or_else(|| "nd".to_string());
    format!(
        "{}{}{}",
        if domain_slug.is_empty() {
            "ref"
        } else {
            &domain_slug
        },
        yr,
        rec.entry.index
    )
}

fn escape_bibtex(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('{', "\\{")
        .replace('}', "\\}")
}

/// Exports provenance citation records as pure-Rust BibTeX (`@misc` / `@article`).
#[must_use]
pub fn export_bibtex(records: &[ProvenanceRecord]) -> String {
    let mut out = String::new();
    for rec in records {
        let entry_type = if rec.doi.is_some() || rec.arxiv_id.is_some() {
            "article"
        } else {
            "misc"
        };
        out.push('@');
        out.push_str(entry_type);
        out.push('{');
        out.push_str(&bibtex_key(rec));
        out.push_str(",\n");
        out.push_str(&format!(
            "  title = {{{}}},\n",
            escape_bibtex(&rec.entry.title)
        ));
        if let Some(year) = rec.entry.published_year {
            out.push_str(&format!("  year = {{{year}}},\n"));
        }
        if let Some(doi) = &rec.doi {
            out.push_str(&format!("  doi = {{{}}},\n", escape_bibtex(doi)));
        }
        if let Some(arxiv) = &rec.arxiv_id {
            out.push_str(&format!("  eprint = {{{}}},\n", escape_bibtex(arxiv)));
            out.push_str("  archivePrefix = {arXiv},\n");
        }
        out.push_str(&format!("  url = {{{}}},\n", escape_bibtex(&rec.entry.url)));
        if let Some(api) = &rec.source_api {
            out.push_str(&format!(
                "  note = {{source_api={}; verification={}}},\n",
                escape_bibtex(api),
                rec.verification_status.as_str()
            ));
        }
        out.push_str("}\n\n");
    }
    out
}

/// Exports provenance citation records as pure-Rust RIS format.
#[must_use]
pub fn export_ris(records: &[ProvenanceRecord]) -> String {
    let mut out = String::new();
    for rec in records {
        let ty = if rec.doi.is_some() || rec.arxiv_id.is_some() {
            "JOUR"
        } else {
            "ELEC"
        };
        out.push_str(&format!("TY  - {ty}\n"));
        out.push_str(&format!("TI  - {}\n", rec.entry.title));
        if let Some(year) = rec.entry.published_year {
            out.push_str(&format!("PY  - {year}\n"));
        }
        if let Some(doi) = &rec.doi {
            out.push_str(&format!("DO  - {doi}\n"));
        }
        out.push_str(&format!("UR  - {}\n", rec.entry.url));
        if let Some(api) = &rec.source_api {
            out.push_str(&format!("DB  - {api}\n"));
        }
        out.push_str(&format!(
            "N1  - verification={}; license={}\n",
            rec.verification_status.as_str(),
            rec.license.as_deref().unwrap_or("unknown")
        ));
        out.push_str("ER  - \n\n");
    }
    out
}

/// Renders a structured Markdown literature comparison matrix across citation records.
#[must_use]
pub fn render_comparison_matrix(records: &[ProvenanceRecord]) -> String {
    let mut out = String::new();
    out.push_str("| # | Title | Year | Source API | DOI / arXiv | License | Status |\n");
    out.push_str("|---|---|---|---|---|---|---|\n");
    for rec in records {
        let year = rec
            .entry
            .published_year
            .map(|y| y.to_string())
            .unwrap_or_else(|| "n/d".to_string());
        let api = rec
            .source_api
            .as_deref()
            .unwrap_or(rec.entry.engine.as_str());
        let id = rec
            .doi
            .as_deref()
            .or(rec.arxiv_id.as_deref())
            .unwrap_or("-");
        let license = rec.license.as_deref().unwrap_or("-");
        let title = rec.entry.title.replace('|', "\\|");
        out.push_str(&format!(
            "| [{}] | [{}]({}) | {} | {} | {} | {} | {} |\n",
            rec.entry.index,
            title,
            rec.entry.url,
            year,
            api,
            id,
            license,
            rec.verification_status.as_str()
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::render_dossier_markdown;
    use crate::types::{ResearchAngle, SourceKind};

    fn mk_passage(citation: usize, text: &str) -> CompressedPassage {
        CompressedPassage {
            citation_index: citation,
            source_url: format!("https://s{citation}.example/doc"),
            domain: format!("s{citation}.example"),
            heading: Some("Metrics".to_string()),
            heading_path: Vec::new(),
            breadcrumb: None,
            text: text.to_string(),
            bm25_score: 1.0,
            token_estimate: 10,
            source_kind: SourceKind::Web,
        }
    }

    #[test]
    fn detects_numeric_and_date_conflicts() {
        let p1 = mk_passage(
            1,
            "Gateway p99 latency measured 12ms under load. Protocol release happened in 2023 for enterprise clusters.",
        );
        let p2 = mk_passage(
            2,
            "Gateway p99 latency measured 48ms under load. Protocol release happened in 2025 for enterprise clusters.",
        );
        let conflicts = detect_conflicts(&[p1, p2]);
        assert!(conflicts.iter().any(|c| c.kind == ConflictKind::Numeric));
        assert!(conflicts.iter().any(|c| c.kind == ConflictKind::Date));
    }

    #[test]
    fn builds_numbered_citations_and_flags_staleness() {
        let docs = vec![
            ResearchDocument {
                url: "https://fresh.example/2026".to_string(),
                domain: "fresh.example".to_string(),
                title: "Fresh Report".to_string(),
                snippet: "Published 2026".to_string(),
                body: String::new(),
                source_kind: SourceKind::Web,
                engine: "ddg".to_string(),
                published_year: Some(2026),
                published_date: Some("2026-01-10".to_string()),
                rrf_score: 0.9,
                depth: 1,
                origin_angle: ResearchAngle::Recency,
                outbound_links: Vec::new(),
            },
            ResearchDocument {
                url: "https://old.example/2021".to_string(),
                domain: "old.example".to_string(),
                title: "Old Report".to_string(),
                snippet: "Legacy benchmark from 2021".to_string(),
                body: String::new(),
                source_kind: SourceKind::Academic,
                engine: "arxiv".to_string(),
                published_year: Some(2021),
                published_date: Some("2021".to_string()),
                rrf_score: 0.5,
                depth: 1,
                origin_angle: ResearchAngle::Papers,
                outbound_links: Vec::new(),
            },
        ];
        let (cites, stale) = build_citations(&docs, 2026, 2);
        assert_eq!(cites[0].index, 1);
        assert!(!cites[0].stale);
        assert_eq!(cites[1].index, 2);
        assert!(cites[1].stale);
        assert_eq!(stale, vec![2]);

        let md = render_dossier_markdown("gateway", &cites, &[], &[], &stale, 0, 8000);
        assert!(md.contains("| [1] | [Fresh Report]"));
        assert!(md.contains("Staleness Flags"));
        assert!(md.contains("[2]"));
    }

    #[test]
    fn tags_undated_sources_when_time_filter_is_active() {
        let docs = vec![ResearchDocument {
            url: "https://nodate.example/guide".to_string(),
            domain: "nodate.example".to_string(),
            title: "Timeless Guide".to_string(),
            snippet: "Reference architecture overview without a publication date.".to_string(),
            body: String::new(),
            source_kind: SourceKind::Web,
            engine: "ddg".to_string(),
            published_year: None,
            published_date: None,
            rrf_score: 0.5,
            depth: 1,
            origin_angle: ResearchAngle::Overview,
            outbound_links: Vec::new(),
        }];
        let (no_filter, _) = build_citations_with_time_filter(&docs, 2026, 2, false);
        assert!(!no_filter[0].undated);

        let (filtered, _) = build_citations_with_time_filter(&docs, 2026, 2, true);
        assert!(filtered[0].undated);
        let md = render_dossier_markdown("guide", &filtered, &[], &[], &[], 0, 8000);
        assert!(md.contains("[undated]"));
    }

    #[test]
    fn exports_bibtex_ris_and_comparison_matrix() {
        let entry = CitationEntry {
            index: 1,
            url: "https://doi.org/10.1101/2026.01.01.123456".to_string(),
            domain: "doi.org".to_string(),
            title: "Sparse Retrieval {BM25}".to_string(),
            source_kind: SourceKind::Academic,
            engine: "biorxiv".to_string(),
            published_date: Some("2026-01-05".to_string()),
            published_year: Some(2026),
            stale: false,
            undated: false,
            rrf_score: 0.95,
            snippet: "Evaluates BM25 variants.".to_string(),
        };
        let mut rec = ProvenanceRecord::from_citation(entry);
        rec.doi = Some("10.1101/2026.01.01.123456".to_string());
        rec.license = Some("cc_by_40".to_string());
        rec.verification_status = VerificationStatus::Verified;

        let bib = export_bibtex(std::slice::from_ref(&rec));
        assert!(bib.contains("@article{doiorg20261,"));
        assert!(bib.contains(r"title = {Sparse Retrieval \{BM25\}},"));
        assert!(bib.contains("doi = {10.1101/2026.01.01.123456},"));

        let ris = export_ris(std::slice::from_ref(&rec));
        assert!(ris.contains("TY  - JOUR"));
        assert!(ris.contains("DO  - 10.1101/2026.01.01.123456"));
        assert!(ris.contains("DB  - biorxiv"));
        assert!(ris.contains("ER  - "));

        let matrix = render_comparison_matrix(std::slice::from_ref(&rec));
        assert!(
            matrix.contains("| # | Title | Year | Source API | DOI / arXiv | License | Status |")
        );
        assert!(matrix.contains("| [1] | [Sparse Retrieval {BM25}]"));
        assert!(matrix.contains("| biorxiv | 10.1101/2026.01.01.123456 | cc_by_40 | verified |"));
    }

    #[test]
    fn provenance_record_defaults_missing_fields_on_deserialize() {
        let legacy_json = r#"{
            "entry": {
                "index": 1,
                "url": "https://example.org/p",
                "domain": "example.org",
                "title": "Legacy",
                "source_kind": "academic",
                "engine": "arxiv",
                "published_date": "2025",
                "published_year": 2025,
                "stale": false,
                "rrf_score": 0.5,
                "snippet": "s"
            }
        }"#;
        let rec: ProvenanceRecord = serde_json::from_str(legacy_json).expect("deserialize legacy");
        assert!(rec.doi.is_none());
        assert!(rec.arxiv_id.is_none());
        assert!(rec.content_hash.is_none());
        assert_eq!(rec.verification_status, VerificationStatus::Unverified);
    }
}

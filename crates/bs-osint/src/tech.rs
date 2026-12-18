#![forbid(unsafe_code)]
//! Wappalyzer-compatible technology stack fingerprinting (zero browser required).

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};

use bs_core::{FetchRequest, FetchResponse, Fetcher};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};

use crate::error::{OsintError, Result};

const BUILTIN_TECH_JSON: &str = include_str!("../data/tech_fingerprints.json");

/// Raw declarative technology rule compatible with Wappalyzer-style patterns.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TechRule {
    /// Technology display name (e.g., `Next.js`).
    pub name: String,
    /// Category labels (e.g., `["Web frameworks"]`).
    #[serde(default)]
    pub categories: Vec<String>,
    /// Header name (case-insensitive) -> pattern string.
    #[serde(default)]
    pub headers: HashMap<String, String>,
    /// Meta `name`/`property` (case-insensitive) -> pattern string.
    #[serde(default)]
    pub meta: HashMap<String, String>,
    /// Patterns matched against the raw HTML body.
    #[serde(default)]
    pub html: Vec<String>,
    /// Patterns matched against extracted `<script src="...">` URLs.
    #[serde(default)]
    pub scripts: Vec<String>,
}

/// A compiled pattern with optional Wappalyzer `\;version:\1` and `\;confidence:N` directives.
#[derive(Debug, Clone)]
struct CompiledPattern {
    regex: Regex,
    version_template: Option<String>,
    confidence: u8,
}

impl CompiledPattern {
    fn parse(raw: &str) -> Result<Self> {
        let mut parts = raw.split("\\;");
        let pattern = parts.next().unwrap_or_default();
        let mut version_template = None;
        let mut confidence = 100u8;

        for directive in parts {
            if let Some(v) = directive.strip_prefix("version:") {
                version_template = Some(v.to_owned());
            } else if let Some(c) = directive.strip_prefix("confidence:")
                && let Ok(parsed) = c.trim().parse::<u8>()
            {
                confidence = parsed.min(100);
            }
        }

        let regex = RegexBuilder::new(pattern)
            .case_insensitive(true)
            .build()
            .map_err(|e| OsintError::InvalidRegex {
                pattern: raw.to_owned(),
                message: e.to_string(),
            })?;

        Ok(Self {
            regex,
            version_template,
            confidence,
        })
    }

    fn match_version(&self, haystack: &str) -> Option<(Option<String>, u8)> {
        let caps = self.regex.captures(haystack)?;
        let version = self.version_template.as_ref().and_then(|tmpl| {
            let mut out = tmpl.clone();
            for i in 1..caps.len() {
                let replacement = caps.get(i).map(|m| m.as_str()).unwrap_or_default();
                out = out.replace(&format!("\\{i}"), replacement);
            }
            let trimmed = out.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            }
        });
        Some((version, self.confidence))
    }
}

#[derive(Debug, Clone)]
struct CompiledTechRule {
    name: String,
    categories: Vec<String>,
    headers: Vec<(String, CompiledPattern)>,
    meta: Vec<(String, CompiledPattern)>,
    html: Vec<CompiledPattern>,
    scripts: Vec<CompiledPattern>,
}

/// Detected technology with optional version, confidence, and evidence sources.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TechDetection {
    /// Technology name.
    pub name: String,
    /// Category tags.
    pub categories: Vec<String>,
    /// Extracted version string, if matched.
    pub version: Option<String>,
    /// Confidence score (`0..=100`).
    pub confidence: u8,
    /// Signal channels that triggered the match (e.g., `header:server`, `meta:generator`, `script`).
    pub matched_via: Vec<String>,
}

/// Complete fingerprint report for a target URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TechReport {
    /// Final URL inspected.
    pub url: String,
    /// HTTP status code observed.
    pub status: u16,
    /// Detected technologies sorted by name.
    pub technologies: Vec<TechDetection>,
}

/// Engine compiling and evaluating declarative Wappalyzer-compatible rules.
#[derive(Debug, Clone)]
pub struct TechFingerprinter {
    rules: Arc<Vec<CompiledTechRule>>,
}

impl TechFingerprinter {
    /// Loads and compiles the built-in `data/tech_fingerprints.json` rule set.
    pub fn builtin() -> Result<Self> {
        Self::from_json(BUILTIN_TECH_JSON)
    }

    /// Loads and compiles a custom JSON array of [`TechRule`] entries.
    pub fn from_json(json: &str) -> Result<Self> {
        let raw_rules: Vec<TechRule> = serde_json::from_str(json)?;
        let mut compiled = Vec::with_capacity(raw_rules.len());
        for rule in raw_rules {
            let headers = rule
                .headers
                .into_iter()
                .map(|(k, v)| Ok((k.to_ascii_lowercase(), CompiledPattern::parse(&v)?)))
                .collect::<Result<Vec<_>>>()?;
            let meta = rule
                .meta
                .into_iter()
                .map(|(k, v)| Ok((k.to_ascii_lowercase(), CompiledPattern::parse(&v)?)))
                .collect::<Result<Vec<_>>>()?;
            let html = rule
                .html
                .into_iter()
                .map(|v| CompiledPattern::parse(&v))
                .collect::<Result<Vec<_>>>()?;
            let scripts = rule
                .scripts
                .into_iter()
                .map(|v| CompiledPattern::parse(&v))
                .collect::<Result<Vec<_>>>()?;
            compiled.push(CompiledTechRule {
                name: rule.name,
                categories: rule.categories,
                headers,
                meta,
                html,
                scripts,
            });
        }
        Ok(Self {
            rules: Arc::new(compiled),
        })
    }

    /// Returns the number of compiled technology rules.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rules.len()
    }

    /// Returns `true` if no rules are loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// Fingerprints raw HTTP headers and HTML body without making any network requests.
    #[must_use]
    pub fn fingerprint(&self, headers: &[(String, String)], html: &str) -> Vec<TechDetection> {
        let norm_headers: Vec<(String, &str)> = headers
            .iter()
            .map(|(k, v)| (k.to_ascii_lowercase(), v.as_str()))
            .collect();
        let meta_tags = extract_meta_tags(html);
        let script_srcs = extract_script_srcs(html);

        let mut results: BTreeMap<String, TechDetection> = BTreeMap::new();
        for rule in self.rules.iter() {
            let mut matched_via = Vec::new();
            let mut best_version: Option<String> = None;
            let mut best_confidence = 0u8;

            for (h_name, pat) in &rule.headers {
                for (name, val) in &norm_headers {
                    if name == h_name
                        && let Some((ver, conf)) = pat.match_version(val)
                    {
                        record_hit(
                            &mut matched_via,
                            &mut best_version,
                            &mut best_confidence,
                            format!("header:{h_name}"),
                            ver,
                            conf,
                        );
                    }
                }
            }

            for (m_name, pat) in &rule.meta {
                for (name, val) in &meta_tags {
                    if name == m_name
                        && let Some((ver, conf)) = pat.match_version(val)
                    {
                        record_hit(
                            &mut matched_via,
                            &mut best_version,
                            &mut best_confidence,
                            format!("meta:{m_name}"),
                            ver,
                            conf,
                        );
                    }
                }
            }

            for pat in &rule.html {
                if let Some((ver, conf)) = pat.match_version(html) {
                    record_hit(
                        &mut matched_via,
                        &mut best_version,
                        &mut best_confidence,
                        "html".to_owned(),
                        ver,
                        conf,
                    );
                }
            }

            for pat in &rule.scripts {
                for src in &script_srcs {
                    if let Some((ver, conf)) = pat.match_version(src) {
                        record_hit(
                            &mut matched_via,
                            &mut best_version,
                            &mut best_confidence,
                            "script".to_owned(),
                            ver,
                            conf,
                        );
                    }
                }
            }

            if !matched_via.is_empty() {
                results.insert(
                    rule.name.clone(),
                    TechDetection {
                        name: rule.name.clone(),
                        categories: rule.categories.clone(),
                        version: best_version,
                        confidence: best_confidence,
                        matched_via,
                    },
                );
            }
        }
        results.into_values().collect()
    }

    /// Fingerprints a fetched [`FetchResponse`].
    #[must_use]
    pub fn fingerprint_response(&self, resp: &FetchResponse) -> TechReport {
        let html = String::from_utf8_lossy(&resp.body);
        TechReport {
            url: resp.url.clone(),
            status: resp.status,
            technologies: self.fingerprint(&resp.headers, &html),
        }
    }

    /// Fetches `url` and fingerprints its HTTP headers, meta tags, HTML, and scripts.
    pub async fn scan_url<F: Fetcher>(&self, fetcher: &F, url: &str) -> Result<TechReport> {
        let mut req = FetchRequest::get(url);
        req.allow_fallbacks = false;
        req.solve_challenges = false;
        req.max_bytes = 2 * 1024 * 1024;
        let resp = fetcher.fetch(req).await?;
        Ok(self.fingerprint_response(&resp))
    }
}

fn record_hit(
    matched_via: &mut Vec<String>,
    best_version: &mut Option<String>,
    best_confidence: &mut u8,
    signal: String,
    version: Option<String>,
    confidence: u8,
) {
    if !matched_via.contains(&signal) {
        matched_via.push(signal);
    }
    if best_version.is_none() && version.is_some() {
        *best_version = version;
    }
    if confidence > *best_confidence {
        *best_confidence = confidence;
    }
}

fn extract_meta_tags(html: &str) -> Vec<(String, String)> {
    static META_TAG_RE: OnceLock<Regex> = OnceLock::new();
    static ATTR_RE: OnceLock<Regex> = OnceLock::new();

    let tag_re = META_TAG_RE.get_or_init(|| {
        RegexBuilder::new(r"<meta\s+[^>]*>")
            .case_insensitive(true)
            .build()
            .expect("valid meta tag regex")
    });
    let attr_re = ATTR_RE.get_or_init(|| {
        RegexBuilder::new(
            r#"(name|property|http-equiv|content)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))"#,
        )
        .case_insensitive(true)
        .build()
        .expect("valid attr regex")
    });

    let mut tags = Vec::new();
    for m in tag_re.find_iter(html) {
        let mut key = None;
        let mut content = None;
        for cap in attr_re.captures_iter(m.as_str()) {
            let attr = cap[1].to_ascii_lowercase();
            let val = cap
                .get(2)
                .or_else(|| cap.get(3))
                .or_else(|| cap.get(4))
                .map(|x| x.as_str().to_owned())
                .unwrap_or_default();
            if attr == "content" {
                content = Some(val);
            } else if key.is_none() {
                key = Some(val.to_ascii_lowercase());
            }
        }
        if let (Some(k), Some(c)) = (key, content) {
            tags.push((k, c));
        }
    }
    tags
}

fn extract_script_srcs(html: &str) -> Vec<String> {
    static SCRIPT_SRC_RE: OnceLock<Regex> = OnceLock::new();
    let re = SCRIPT_SRC_RE.get_or_init(|| {
        RegexBuilder::new(r#"<script\b[^>]*\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))"#)
            .case_insensitive(true)
            .build()
            .expect("valid script src regex")
    });
    re.captures_iter(html)
        .filter_map(|cap| {
            cap.get(1)
                .or_else(|| cap.get(2))
                .or_else(|| cap.get(3))
                .map(|m| m.as_str().to_owned())
        })
        .collect()
}

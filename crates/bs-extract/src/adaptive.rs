//! Adaptive element signature storage and multi-signal similarity relocation.
//!
//! Captures rich element signatures (tag, attributes, text, DOM path, parent
//! DOM path, parent metadata, siblings, children) and computes multi-signal
//! similarity percentages (`0.0..=100.0`) to relocate elements across site
//! redesigns. Optional persistent storage is backed by `redb` under the
//! `adaptive` Cargo feature.

use std::collections::BTreeMap;

use ego_tree::NodeRef;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::parser::{DomNode, ElementData};

#[cfg(feature = "adaptive")]
use std::path::Path;

#[cfg(feature = "adaptive")]
use bs_core::error::{BeastError, Result};

/// Structural and textual fingerprint of a DOM element for adaptive relocation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElementSignature {
    /// Element tag name (lowercase).
    pub tag: String,
    /// Trimmed non-empty element attributes.
    pub attributes: BTreeMap<String, String>,
    /// Trimmed direct text content, if non-empty.
    pub text: Option<String>,
    /// Tag path from the document root down to this element.
    pub path: Vec<String>,
    /// Direct parent tag name, if any.
    pub parent_name: Option<String>,
    /// Direct parent attributes.
    pub parent_attribs: BTreeMap<String, String>,
    /// Trimmed direct text content of the parent, if non-empty.
    pub parent_text: Option<String>,
    /// Tag names of sibling elements (excluding self).
    pub siblings: Vec<String>,
    /// Tag names of direct child elements.
    pub children: Vec<String>,
}

impl ElementSignature {
    /// Builds an [`ElementSignature`] from a DOM node if it is an element.
    #[must_use]
    pub fn from_node(node: NodeRef<'_, DomNode>) -> Option<Self> {
        let el = node.value().as_element()?;
        let attributes = clean_attrs(el);
        let text = direct_trimmed_text(node);

        let mut path = Vec::new();
        let mut cur = Some(node);
        while let Some(n) = cur {
            if let Some(e) = n.value().as_element() {
                path.push(e.tag().to_owned());
            }
            cur = n.parent();
        }
        path.reverse();

        let (parent_name, parent_attribs, parent_text, siblings) =
            if let Some(parent) = node.parent() {
                if let Some(pel) = parent.value().as_element() {
                    let sibs = parent
                        .children()
                        .filter(|c| c.id() != node.id())
                        .filter_map(|c| c.value().as_element().map(|e| e.tag().to_owned()))
                        .collect();
                    (
                        Some(pel.tag().to_owned()),
                        clean_attrs(pel),
                        direct_trimmed_text(parent),
                        sibs,
                    )
                } else {
                    (None, BTreeMap::new(), None, Vec::new())
                }
            } else {
                (None, BTreeMap::new(), None, Vec::new())
            };

        let children = node
            .children()
            .filter_map(|c| c.value().as_element().map(|e| e.tag().to_owned()))
            .collect();

        Some(Self {
            tag: el.tag().to_owned(),
            attributes,
            text,
            path,
            parent_name,
            parent_attribs,
            parent_text,
            siblings,
            children,
        })
    }
}

fn clean_attrs(el: &ElementData) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for (k, v) in el.attrs_iter() {
        let trimmed = v.trim();
        if !trimmed.is_empty() {
            map.insert(k.local.to_string(), trimmed.to_owned());
        }
    }
    map
}

fn direct_trimmed_text(node: NodeRef<'_, DomNode>) -> Option<String> {
    let mut raw = String::new();
    for child in node.children() {
        if let Some(t) = child.value().as_text() {
            raw.push_str(t);
        }
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

/// Computes a structural similarity percentage (`0.0..=100.0`) between
/// an `original` signature and a `candidate` signature.
///
/// # Examples
///
/// ```
/// use bs_extract::adaptive::{ElementSignature, similarity_score};
/// use bs_extract::parser::Document;
///
/// let doc = Document::parse_str(r#"<html><body><div class="card"><p id="price">$19</p></div></body></html>"#, "https://example.com/");
/// let node = doc.tree.nodes().find(|n| n.value().as_element().is_some_and(|e| e.tag() == "p")).unwrap();
/// let sig = ElementSignature::from_node(node).unwrap();
/// assert_eq!(similarity_score(&sig, &sig), 100.0);
/// ```
#[must_use]
pub fn similarity_score(original: &ElementSignature, candidate: &ElementSignature) -> f64 {
    let mut score = 0.0_f64;
    let mut checks = 0usize;

    score += if original.tag == candidate.tag {
        1.0
    } else {
        0.0
    };
    checks += 1;

    if let Some(orig_text) = original.text.as_deref() {
        score += str_ratio(orig_text, candidate.text.as_deref().unwrap_or(""));
        checks += 1;
    }

    score += dict_diff(&original.attributes, &candidate.attributes);
    checks += 1;

    for key in ["class", "id", "href", "src"] {
        if let Some(orig_val) = original.attributes.get(key) {
            let cand_val = candidate
                .attributes
                .get(key)
                .map(String::as_str)
                .unwrap_or("");
            score += str_ratio(orig_val, cand_val);
            checks += 1;
        }
    }

    score += slice_ratio(&original.path, &candidate.path);
    checks += 1;

    if let Some(orig_parent) = original.parent_name.as_deref()
        && let Some(cand_parent) = candidate.parent_name.as_deref()
    {
        score += str_ratio(orig_parent, cand_parent);
        checks += 1;

        score += dict_diff(&original.parent_attribs, &candidate.parent_attribs);
        checks += 1;

        if let Some(orig_pt) = original.parent_text.as_deref() {
            score += str_ratio(orig_pt, candidate.parent_text.as_deref().unwrap_or(""));
            checks += 1;
        }
    }

    if !original.siblings.is_empty() {
        score += slice_ratio(&original.siblings, &candidate.siblings);
        checks += 1;
    }

    let pct = (score / checks as f64) * 100.0;
    (pct * 100.0).round() / 100.0
}

fn dict_diff(a: &BTreeMap<String, String>, b: &BTreeMap<String, String>) -> f64 {
    let keys_a: Vec<&str> = a.keys().map(String::as_str).collect();
    let keys_b: Vec<&str> = b.keys().map(String::as_str).collect();
    let vals_a: Vec<&str> = a.values().map(String::as_str).collect();
    let vals_b: Vec<&str> = b.values().map(String::as_str).collect();
    slice_str_ratio(&keys_a, &keys_b) * 0.5 + slice_str_ratio(&vals_a, &vals_b) * 0.5
}

/// Computes `2 * LCS / (len_a + len_b)` similarity ratio for two strings.
#[must_use]
pub fn str_ratio(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let ac: Vec<char> = a.chars().take(512).collect();
    let bc: Vec<char> = b.chars().take(512).collect();
    lcs_ratio(&ac, &bc)
}

fn slice_ratio(a: &[String], b: &[String]) -> f64 {
    if a == b {
        return 1.0;
    }
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    lcs_ratio(a, b)
}

fn slice_str_ratio(a: &[&str], b: &[&str]) -> f64 {
    if a == b {
        return 1.0;
    }
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    lcs_ratio(a, b)
}

fn lcs_ratio<T: PartialEq>(a: &[T], b: &[T]) -> f64 {
    let n = a.len();
    let m = b.len();
    let mut prev = vec![0usize; m + 1];
    let mut curr = vec![0usize; m + 1];

    for item_a in a {
        for (j, item_b) in b.iter().enumerate() {
            curr[j + 1] = if item_a == item_b {
                prev[j] + 1
            } else {
                prev[j + 1].max(curr[j])
            };
        }
        std::mem::swap(&mut prev, &mut curr);
        curr.fill(0);
    }

    let lcs = prev[m];
    (2.0 * lcs as f64) / ((n + m) as f64)
}

/// Extracts the normalized domain key (`"default"` when URL has no host).
#[must_use]
pub fn domain_key(url: &str) -> String {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return "default".to_owned();
    }
    if let Ok(parsed) = Url::parse(trimmed)
        && let Some(host) = parsed.host_str()
    {
        return host.to_ascii_lowercase();
    }
    let with_scheme = format!("https://{trimmed}");
    if let Ok(parsed) = Url::parse(&with_scheme)
        && let Some(host) = parsed.host_str()
    {
        return host.to_ascii_lowercase();
    }
    "default".to_owned()
}

/// Embedded `redb` key-value storage for adaptive element signatures.
#[cfg(feature = "adaptive")]
pub struct RedbAdaptiveStore {
    db: redb::Database,
}

#[cfg(feature = "adaptive")]
const ADAPTIVE_TABLE: redb::TableDefinition<'static, (&'static str, &'static str), &'static str> =
    redb::TableDefinition::new("adaptive_elements");

#[cfg(feature = "adaptive")]
impl std::fmt::Debug for RedbAdaptiveStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RedbAdaptiveStore").finish_non_exhaustive()
    }
}

#[cfg(feature = "adaptive")]
impl RedbAdaptiveStore {
    /// Opens or creates a `redb` database file at `path` and ensures the signature table exists.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let db = redb::Database::create(path.as_ref())
            .map_err(|e| BeastError::ExtractionFailed(format!("adaptive db open failed: {e}")))?;
        let tx = db.begin_write().map_err(|e| {
            BeastError::ExtractionFailed(format!("adaptive db write init failed: {e}"))
        })?;
        {
            let _ = tx.open_table(ADAPTIVE_TABLE).map_err(|e| {
                BeastError::ExtractionFailed(format!("adaptive table init failed: {e}"))
            })?;
        }
        tx.commit()
            .map_err(|e| BeastError::ExtractionFailed(format!("adaptive db commit failed: {e}")))?;
        Ok(Self { db })
    }

    /// Saves `sig` under `(domain_key(url), identifier)`.
    pub fn save(&self, url: &str, identifier: &str, sig: &ElementSignature) -> Result<()> {
        let domain = domain_key(url);
        let payload = serde_json::to_string(sig).map_err(|e| {
            BeastError::ExtractionFailed(format!("serialize signature failed: {e}"))
        })?;
        let tx = self
            .db
            .begin_write()
            .map_err(|e| BeastError::ExtractionFailed(format!("adaptive db write failed: {e}")))?;
        {
            let mut table = tx.open_table(ADAPTIVE_TABLE).map_err(|e| {
                BeastError::ExtractionFailed(format!("adaptive table open failed: {e}"))
            })?;
            table
                .insert((domain.as_str(), identifier), payload.as_str())
                .map_err(|e| {
                    BeastError::ExtractionFailed(format!("adaptive insert failed: {e}"))
                })?;
        }
        tx.commit()
            .map_err(|e| BeastError::ExtractionFailed(format!("adaptive commit failed: {e}")))?;
        Ok(())
    }

    /// Retrieves the saved [`ElementSignature`] for `(domain_key(url), identifier)`.
    pub fn retrieve(&self, url: &str, identifier: &str) -> Result<Option<ElementSignature>> {
        let domain = domain_key(url);
        let tx = self
            .db
            .begin_read()
            .map_err(|e| BeastError::ExtractionFailed(format!("adaptive db read failed: {e}")))?;
        let table = tx.open_table(ADAPTIVE_TABLE).map_err(|e| {
            BeastError::ExtractionFailed(format!("adaptive table open failed: {e}"))
        })?;
        let Some(guard) = table
            .get((domain.as_str(), identifier))
            .map_err(|e| BeastError::ExtractionFailed(format!("adaptive get failed: {e}")))?
        else {
            return Ok(None);
        };
        let sig: ElementSignature = serde_json::from_str(guard.value()).map_err(|e| {
            BeastError::ExtractionFailed(format!("deserialize signature failed: {e}"))
        })?;
        Ok(Some(sig))
    }

    /// Deletes a saved signature for `(domain_key(url), identifier)`, returning `true` if present.
    pub fn delete(&self, url: &str, identifier: &str) -> Result<bool> {
        let domain = domain_key(url);
        let tx = self
            .db
            .begin_write()
            .map_err(|e| BeastError::ExtractionFailed(format!("adaptive db write failed: {e}")))?;
        let existed = {
            let mut table = tx.open_table(ADAPTIVE_TABLE).map_err(|e| {
                BeastError::ExtractionFailed(format!("adaptive table open failed: {e}"))
            })?;
            let removed = table.remove((domain.as_str(), identifier)).map_err(|e| {
                BeastError::ExtractionFailed(format!("adaptive remove failed: {e}"))
            })?;
            removed.is_some()
        };
        tx.commit()
            .map_err(|e| BeastError::ExtractionFailed(format!("adaptive commit failed: {e}")))?;
        Ok(existed)
    }
}

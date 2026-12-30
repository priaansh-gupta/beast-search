#![forbid(unsafe_code)]
//! Bounded, DTD-free streaming XML/RSS parser backed by `quick-xml 0.42`.
//!
//! Security invariants enforced on every parse:
//! - Hard payload size cap (`max_bytes`, default [`MAX_XML_BYTES`] = 8 MiB)
//! - Hard element nesting depth cap ([`MAX_XML_DEPTH`] = 16) to defeat depth bombs
//! - Hard item count cap (`max_items`, default [`MAX_XML_ITEMS`] = 5,000)
//! - Rejects `Event::DocType` (`<!DOCTYPE ...>` / XXE / Billion Laughs)
//! - Rejects non-standard `Event::GeneralRef` entities (allows only predefined XML
//!   entities `amp`, `lt`, `gt`, `quot`, `apos` and valid numeric character refs)

use std::collections::BTreeMap;

use quick_xml::Reader;
use quick_xml::events::{BytesRef, Event};

use crate::types::{JobError, JobResult};

/// Default maximum XML payload size accepted (8 MiB).
pub const MAX_XML_BYTES: usize = 8 * 1024 * 1024;
/// Maximum XML element nesting depth allowed (rejects depth bombs > 16).
pub const MAX_XML_DEPTH: usize = 16;
/// Default maximum number of item/job entries emitted.
pub const MAX_XML_ITEMS: usize = 5_000;

fn xml_err(source: &str, message: impl Into<String>) -> JobError {
    JobError::Parse {
        source_name: source.to_string(),
        message: message.into(),
    }
}

/// Resolves a `quick-xml` general reference (`&name;` or `&#NNN;` / `&#xHHH;`).
///
/// Permits only the 5 standard predefined XML entities and valid Unicode numeric
/// character references; rejects custom entity names to prevent entity expansion.
fn resolve_safe_general_ref(eref: &BytesRef<'_>, source: &str) -> JobResult<String> {
    if eref.is_char_ref() {
        return match eref.resolve_char_ref() {
            Ok(Some(ch)) => Ok(ch.to_string()),
            Ok(None) => Err(xml_err(
                source,
                "XML payload contains invalid character reference",
            )),
            Err(e) => Err(xml_err(
                source,
                format!("invalid XML character reference: {e}"),
            )),
        };
    }
    let name: &str = eref;
    match name {
        "amp" => Ok("&".to_string()),
        "lt" => Ok("<".to_string()),
        "gt" => Ok(">".to_string()),
        "quot" => Ok("\"".to_string()),
        "apos" => Ok("'".to_string()),
        other => Err(xml_err(
            source,
            format!("XML payload rejected: non-standard entity reference '&{other};'"),
        )),
    }
}

fn tag_matches(tag: &str, candidates: &[&str]) -> bool {
    candidates.iter().any(|c| tag.eq_ignore_ascii_case(c))
}

fn flush_field(fields: &mut BTreeMap<String, String>, tag: &str, buf: &mut String) {
    let trimmed = buf.trim();
    if !trimmed.is_empty() && !fields.contains_key(tag) {
        fields.insert(tag.to_string(), trimmed.to_string());
    }
    buf.clear();
}

/// Parses repeating XML elements matching `item_tag` into ordered tag->value maps.
pub fn parse_xml_items(
    xml: &str,
    item_tag: &str,
    max_bytes: usize,
    max_items: usize,
    source: &str,
) -> JobResult<Vec<BTreeMap<String, String>>> {
    parse_xml_items_any(xml, &[item_tag], max_bytes, max_items, source)
}

/// Parses repeating XML elements matching any tag in `item_tags` into tag->value maps.
///
/// The first non-empty occurrence of each child tag name within an item is kept.
/// Stops emitting new items once `max_items` is reached, while still validating
/// security invariants across the remainder of the document.
pub fn parse_xml_items_any(
    xml: &str,
    item_tags: &[&str],
    max_bytes: usize,
    max_items: usize,
    source: &str,
) -> JobResult<Vec<BTreeMap<String, String>>> {
    if xml.len() > max_bytes {
        return Err(xml_err(
            source,
            format!(
                "XML payload exceeds limit ({} > {} bytes)",
                xml.len(),
                max_bytes
            ),
        ));
    }

    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut items: Vec<BTreeMap<String, String>> = Vec::new();
    let mut stack: Vec<String> = Vec::with_capacity(MAX_XML_DEPTH);
    let mut item_depth: Option<usize> = None;
    let mut current_fields: BTreeMap<String, String> = BTreeMap::new();
    let mut text_buf = String::new();

    loop {
        let event = reader
            .read_event()
            .map_err(|e| xml_err(source, format!("XML parse error: {e}")))?;

        match event {
            Event::Eof => break,
            Event::DocType(_) => {
                return Err(xml_err(
                    source,
                    "XML payload rejected: DOCTYPE declarations are disallowed",
                ));
            }
            Event::GeneralRef(eref) => {
                let resolved = resolve_safe_general_ref(&eref, source)?;
                if item_depth.is_some() && stack.len() > item_depth.unwrap_or(0) {
                    text_buf.push_str(&resolved);
                }
            }
            Event::Start(e) => {
                let qname = e.name();
                let name: &str = qname.as_ref();
                let new_depth = stack.len() + 1;
                if new_depth > MAX_XML_DEPTH {
                    return Err(xml_err(
                        source,
                        format!("XML payload rejected: nesting depth exceeds {MAX_XML_DEPTH}"),
                    ));
                }
                if let Some(id) = item_depth
                    && stack.len() > id
                    && let Some(parent) = stack.last()
                {
                    flush_field(&mut current_fields, parent, &mut text_buf);
                }
                stack.push(name.to_string());
                if item_depth.is_none() && tag_matches(name, item_tags) {
                    item_depth = Some(new_depth);
                    current_fields.clear();
                    text_buf.clear();
                } else {
                    text_buf.clear();
                }
            }
            Event::Empty(e) => {
                let new_depth = stack.len() + 1;
                if new_depth > MAX_XML_DEPTH {
                    return Err(xml_err(
                        source,
                        format!("XML payload rejected: nesting depth exceeds {MAX_XML_DEPTH}"),
                    ));
                }
                let _ = e.name().as_ref();
            }
            Event::End(_) => {
                let closed = stack.pop();
                if let (Some(id), Some(name)) = (item_depth, closed) {
                    let closed_depth = stack.len() + 1;
                    if closed_depth == id {
                        if items.len() < max_items && !current_fields.is_empty() {
                            items.push(std::mem::take(&mut current_fields));
                        } else {
                            current_fields.clear();
                        }
                        item_depth = None;
                        text_buf.clear();
                    } else if closed_depth > id {
                        flush_field(&mut current_fields, &name, &mut text_buf);
                    }
                }
            }
            Event::Text(e) => {
                if let Some(id) = item_depth
                    && stack.len() > id
                {
                    let s: &str = &e;
                    text_buf.push_str(s);
                }
            }
            Event::CData(e) => {
                if let Some(id) = item_depth
                    && stack.len() > id
                {
                    let s: &str = &e;
                    text_buf.push_str(s);
                }
            }
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) => {}
        }
    }

    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_xml_with_cdata_and_standard_entities() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
        <rss version="2.0"><channel>
          <item>
            <title>R&amp;D Engineer &mdash; &#8220;Core&#8221;</title>
            <link>https://example.com/jobs/1</link>
            <description><![CDATA[<p>Build fast Rust systems.</p>]]></description>
          </item>
        </channel></rss>"#;
        // `&mdash;` is a non-standard XML entity and must be rejected.
        let err = parse_xml_items(xml, "item", MAX_XML_BYTES, MAX_XML_ITEMS, "test")
            .expect_err("non-standard entity must fail");
        assert!(err.to_string().contains("mdash"));

        let clean = r#"<?xml version="1.0" encoding="UTF-8"?>
        <rss version="2.0"><channel>
          <item>
            <title>R&amp;D Engineer &#8212; &quot;Core&quot;</title>
            <link>https://example.com/jobs/1</link>
            <description><![CDATA[<p>Build fast Rust systems.</p>]]></description>
          </item>
        </channel></rss>"#;
        let items = parse_xml_items(clean, "item", MAX_XML_BYTES, MAX_XML_ITEMS, "test")
            .expect("valid xml");
        assert_eq!(items.len(), 1);
        assert_eq!(
            items[0].get("title").map(String::as_str),
            Some("R&D Engineer \u{2014} \"Core\"")
        );
        assert_eq!(
            items[0].get("link").map(String::as_str),
            Some("https://example.com/jobs/1")
        );
        assert_eq!(
            items[0].get("description").map(String::as_str),
            Some("<p>Build fast Rust systems.</p>")
        );
    }

    #[test]
    fn rejects_doctype_and_custom_entities() {
        let dtd =
            r#"<!DOCTYPE foo [<!ENTITY xxe "boom">]><source><job><title>A</title></job></source>"#;
        let err = parse_xml_items(dtd, "job", MAX_XML_BYTES, MAX_XML_ITEMS, "test")
            .expect_err("doctype must be rejected");
        assert!(err.to_string().contains("DOCTYPE"));

        let custom_ent = r#"<source><job><title>&xxe;</title></job></source>"#;
        let err = parse_xml_items(custom_ent, "job", MAX_XML_BYTES, MAX_XML_ITEMS, "test")
            .expect_err("custom entity must be rejected");
        assert!(err.to_string().contains("xxe"));
    }

    #[test]
    fn rejects_depth_bomb_over_16() {
        let mut xml = String::new();
        for i in 0..17 {
            xml.push_str(&format!("<n{i}>"));
        }
        xml.push_str("boom");
        for i in (0..17).rev() {
            xml.push_str(&format!("</n{i}>"));
        }
        let err = parse_xml_items(&xml, "job", MAX_XML_BYTES, MAX_XML_ITEMS, "test")
            .expect_err("depth 17 must be rejected");
        assert!(err.to_string().contains("nesting depth"));
    }

    #[test]
    fn allows_exact_depth_16() {
        let mut xml = String::new();
        for i in 0..16 {
            xml.push_str(&format!("<n{i}>"));
        }
        xml.push_str("ok");
        for i in (0..16).rev() {
            xml.push_str(&format!("</n{i}>"));
        }
        let items = parse_xml_items(&xml, "n0", MAX_XML_BYTES, MAX_XML_ITEMS, "test")
            .expect("depth 16 should pass");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].get("n15").map(String::as_str), Some("ok"));
    }

    #[test]
    fn rejects_oversized_payload_and_caps_items() {
        let err = parse_xml_items("<a/>", "a", 2, MAX_XML_ITEMS, "test")
            .expect_err("oversized must fail");
        assert!(err.to_string().contains("exceeds limit"));

        let xml = "<s ><job><title>1</title></job><job><title>2</title></job><job><title>3</title></job></s>";
        let items = parse_xml_items(xml, "job", MAX_XML_BYTES, 2, "test").expect("parse");
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn preserves_first_occurrence_for_nested_same_name_tags() {
        let xml = r#"<workzag-jobs><position>
            <id>99</id>
            <name>Senior Rust Engineer</name>
            <office>Berlin</office>
            <jobDescriptions>
                <jobDescription>
                    <name>About</name>
                    <value>Great team</value>
                </jobDescription>
            </jobDescriptions>
        </position></workzag-jobs>"#;
        let items = parse_xml_items(xml, "position", MAX_XML_BYTES, MAX_XML_ITEMS, "personio")
            .expect("personio xml");
        assert_eq!(items.len(), 1);
        assert_eq!(
            items[0].get("name").map(String::as_str),
            Some("Senior Rust Engineer")
        );
        assert_eq!(
            items[0].get("value").map(String::as_str),
            Some("Great team")
        );
    }
}

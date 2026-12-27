#![forbid(unsafe_code)]
//! Wiby independent zero-key JSON web search adapter.

use bs_core::traits::SearchHit;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;

use crate::{engines::EngineOutput, format::clean_snippet};

/// Builds the Wiby JSON search API URL for `query`.
#[must_use]
pub fn wiby_search_url(query: &str) -> String {
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!("https://wiby.me/json/?q={encoded}")
}

#[derive(Debug, Deserialize)]
struct WibyItem {
    #[serde(rename = "URL", default)]
    url: String,
    #[serde(rename = "Title", default)]
    title: String,
    #[serde(rename = "Snippet", default)]
    snippet: String,
    #[serde(rename = "Description", default)]
    description: String,
}

fn decode_basic_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        let Some(semi_idx) = after_amp.find(';') else {
            out.push('&');
            rest = after_amp;
            continue;
        };
        let entity = &after_amp[..semi_idx];
        let decoded_char = if let Some(hex) = entity
            .strip_prefix("#x")
            .or_else(|| entity.strip_prefix("#X"))
        {
            u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
        } else if let Some(dec) = entity.strip_prefix('#') {
            dec.parse::<u32>().ok().and_then(char::from_u32)
        } else {
            match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                "mdash" => Some('\u{2014}'),
                "ndash" => Some('\u{2013}'),
                "hellip" => Some('\u{2026}'),
                "rsquo" => Some('\u{2019}'),
                "lsquo" => Some('\u{2018}'),
                "rdquo" => Some('\u{201D}'),
                "ldquo" => Some('\u{201C}'),
                _ => None,
            }
        };
        if let Some(ch) = decoded_char {
            out.push(ch);
            rest = &after_amp[semi_idx + 1..];
        } else {
            out.push('&');
            rest = after_amp;
        }
    }
    out.push_str(rest);
    out
}

/// Parses a Wiby JSON array response into [`EngineOutput`].
#[must_use]
pub fn parse_wiby_json(body: &[u8]) -> EngineOutput {
    let mut out = EngineOutput::default();
    let Ok(items) = serde_json::from_slice::<Vec<WibyItem>>(body) else {
        return out;
    };

    for item in items {
        let url = item.url.trim().to_string();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            continue;
        }
        let raw_title = decode_basic_entities(&item.title);
        let raw_snippet = if !item.description.trim().is_empty() {
            decode_basic_entities(&item.description)
        } else {
            decode_basic_entities(&item.snippet)
        };
        let title = clean_snippet(&raw_title);
        let snippet = clean_snippet(&raw_snippet);
        out.hits.push(SearchHit {
            title,
            url,
            snippet,
            engine: "wiby".to_string(),
            score: 0.0,
        });
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_parses_wiby_json() {
        assert_eq!(
            wiby_search_url("linux kernel"),
            "https://wiby.me/json/?q=linux%20kernel"
        );
        let json = br#"[
            {"URL":"https://www.kernel.org/","Title":"The Linux Kernel Archives","Snippet":"It&#39;s &#34;Linux&#34; &amp; friends.","Description":""},
            {"URL":"javascript:void(0)","Title":"Skip","Snippet":"","Description":""}
        ]"#;
        let out = parse_wiby_json(json);
        assert_eq!(out.hits.len(), 1);
        assert_eq!(out.hits[0].engine, "wiby");
        assert_eq!(out.hits[0].url, "https://www.kernel.org/");
        assert_eq!(out.hits[0].snippet, "It's \"Linux\" & friends.");
    }

    #[test]
    fn decodes_extended_named_and_numeric_entities() {
        let input = "A&nbsp;B &mdash; C &ndash; D&hellip; &lsquo;hi&rsquo; &ldquo;yo&rdquo; &#65; &#x42; &#X43; &amp;lt; &unknown; &unterminated";
        assert_eq!(
            decode_basic_entities(input),
            "A B \u{2014} C \u{2013} D\u{2026} \u{2018}hi\u{2019} \u{201C}yo\u{201D} A B C &lt; &unknown; &unterminated"
        );
    }
}

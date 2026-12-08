//! Static HTML tag/attribute atom mappings, void/rawtext rules, and entity decoding.

use ego_tree::NodeId;
use html5ever::{LocalName, local_name};
use memchr::{memchr, memchr2};

pub(crate) fn raw_text_mode(name: &LocalName) -> Option<bool> {
    match &**name {
        "script" | "style" | "iframe" | "noembed" | "noframes" | "noscript" | "xmp" => Some(false),
        "title" | "textarea" => Some(true),
        _ => None,
    }
}

pub(crate) fn auto_close_previous(stack: &mut Vec<(NodeId, LocalName)>, incoming: &LocalName) {
    if stack.len() <= 1 {
        return;
    }
    let top = &stack.last().expect("non-empty").1;
    let should_pop = match &**incoming {
        "p" => &**top == "p",
        "li" => &**top == "li",
        "dt" | "dd" => &**top == "dt" || &**top == "dd",
        "td" | "th" => &**top == "td" || &**top == "th",
        "tr" => matches!(&**top, "tr" | "td" | "th"),
        "option" => &**top == "option",
        _ => false,
    };
    if should_pop {
        stack.pop();
        if &**incoming == "tr" && stack.len() > 1 && stack.last().is_some_and(|(_, n)| &**n == "tr")
        {
            stack.pop();
        }
    }
}

#[inline]
pub(crate) fn is_tag_name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b':' || b == b'_'
}

pub(crate) fn is_void_local(name: &LocalName) -> bool {
    matches!(
        &**name,
        "area"
            | "base"
            | "basefont"
            | "bgsound"
            | "br"
            | "col"
            | "embed"
            | "frame"
            | "hr"
            | "img"
            | "input"
            | "keygen"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

#[inline]
pub(crate) fn to_local_tag(raw: &str) -> LocalName {
    match raw {
        "div" => local_name!("div"),
        "span" => local_name!("span"),
        "p" => local_name!("p"),
        "a" => local_name!("a"),
        "li" => local_name!("li"),
        "ul" => local_name!("ul"),
        "ol" => local_name!("ol"),
        "td" => local_name!("td"),
        "th" => local_name!("th"),
        "tr" => local_name!("tr"),
        "h1" => local_name!("h1"),
        "h2" => local_name!("h2"),
        "h3" => local_name!("h3"),
        "h4" => local_name!("h4"),
        "h5" => local_name!("h5"),
        "h6" => local_name!("h6"),
        "br" => local_name!("br"),
        "hr" => local_name!("hr"),
        "img" => local_name!("img"),
        "html" => local_name!("html"),
        "head" => local_name!("head"),
        "body" => local_name!("body"),
        "main" => local_name!("main"),
        "article" => local_name!("article"),
        "section" => local_name!("section"),
        "template" => local_name!("template"),
        "script" => local_name!("script"),
        "style" => local_name!("style"),
        "title" => local_name!("title"),
        "pre" => local_name!("pre"),
        "code" => local_name!("code"),
        "nav" => local_name!("nav"),
        "footer" => local_name!("footer"),
        "header" => local_name!("header"),
        "table" => local_name!("table"),
        "form" => local_name!("form"),
        "input" => local_name!("input"),
        "button" => local_name!("button"),
        "label" => local_name!("label"),
        "meta" => local_name!("meta"),
        "link" => local_name!("link"),
        other => LocalName::from(other.to_ascii_lowercase()),
    }
}

#[inline]
pub(crate) fn to_local_attr(raw: &str) -> LocalName {
    match raw {
        "class" => local_name!("class"),
        "id" => local_name!("id"),
        "href" => local_name!("href"),
        "src" => local_name!("src"),
        "type" => local_name!("type"),
        "name" => local_name!("name"),
        "value" => local_name!("value"),
        "role" => local_name!("role"),
        "hidden" => local_name!("hidden"),
        "aria-hidden" => local_name!("aria-hidden"),
        "content" => local_name!("content"),
        "charset" => local_name!("charset"),
        other => LocalName::from(other.to_ascii_lowercase()),
    }
}

/// Decodes common HTML numeric (`&#123;`, `&#x1F;`) and named entities.
pub(crate) fn decode_entities(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;

    while i < bytes.len() {
        let Some(rel_amp) = memchr(b'&', &bytes[i..]) else {
            out.push_str(&input[i..]);
            break;
        };
        let amp = i + rel_amp;
        out.push_str(&input[i..amp]);

        if let Some(rel_end) = memchr2(b';', b'&', &bytes[amp + 1..])
            && bytes[amp + 1 + rel_end] == b';'
            && rel_end > 0
            && rel_end <= 16
        {
            let entity = &input[amp + 1..amp + 1 + rel_end];
            if let Some(ch) = decode_single_entity(entity) {
                out.push(ch);
                i = amp + 2 + rel_end;
                continue;
            }
        }
        out.push('&');
        i = amp + 1;
    }

    out
}

fn decode_single_entity(entity: &str) -> Option<char> {
    if let Some(hex) = entity
        .strip_prefix("#x")
        .or_else(|| entity.strip_prefix("#X"))
    {
        let code = u32::from_str_radix(hex, 16).ok()?;
        return char::from_u32(code).filter(|&c| c != '\0');
    }
    if let Some(dec) = entity.strip_prefix('#') {
        let code = dec.parse::<u32>().ok()?;
        return char::from_u32(code).filter(|&c| c != '\0');
    }
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some('\u{00A0}'),
        "ndash" => Some('\u{2013}'),
        "mdash" => Some('\u{2014}'),
        "lsquo" => Some('\u{2018}'),
        "rsquo" => Some('\u{2019}'),
        "ldquo" => Some('\u{201C}'),
        "rdquo" => Some('\u{201D}'),
        "hellip" => Some('\u{2026}'),
        "copy" => Some('\u{00A9}'),
        "reg" => Some('\u{00AE}'),
        "trade" => Some('\u{2122}'),
        "euro" => Some('\u{20AC}'),
        _ => None,
    }
}

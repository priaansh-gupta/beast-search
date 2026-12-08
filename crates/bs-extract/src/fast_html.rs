//! Fast single-pass `memchr`-accelerated HTML5 tokenizer and tree builder.
//!
//! Avoids per-element `StrTendril` and `Vec<Attribute>` allocations while
//! handling rawtext (`<script>`, `<style>`), RCDATA (`<title>`, `<textarea>`),
//! comments (`<!--$-->`, `<!--/$-->`), void tags, HTML5 implicit closing,
//! numeric/named HTML entities, and post-`</html>` sibling roots in `O(n)` time.

use ego_tree::{NodeId, Tree};
use html5ever::{LocalName, QualName, local_name, ns};
use memchr::{memchr, memmem};

use crate::html_atoms::{
    auto_close_previous, decode_entities, is_tag_name_byte, is_void_local, raw_text_mode,
    to_local_attr, to_local_tag,
};
use crate::parser::{AttrVal, DomNode, ElementData};

/// Parses an already-decoded UTF-8 HTML string into an `ego_tree::Tree<DomNode>` in `O(n)`.
pub(crate) fn parse_html_fast(html: &str) -> Tree<DomNode> {
    let bytes = html.as_bytes();
    let est_nodes = (bytes.len() / 22).clamp(16, 65_536);
    let mut tree = Tree::with_capacity(DomNode::Document, est_nodes);
    let root_id = tree.root().id();

    let mut stack: Vec<(NodeId, LocalName)> = Vec::with_capacity(64);
    stack.push((root_id, local_name!("")));

    let mut pos = 0usize;
    while pos < bytes.len() {
        let Some(rel_lt) = memchr(b'<', &bytes[pos..]) else {
            append_text(&mut tree, stack_top(&stack, root_id), &html[pos..], true);
            break;
        };

        let lt = pos + rel_lt;
        if lt > pos {
            append_text(&mut tree, stack_top(&stack, root_id), &html[pos..lt], true);
        }

        let after_lt = lt + 1;
        if after_lt >= bytes.len() {
            append_text(&mut tree, stack_top(&stack, root_id), "<", false);
            break;
        }

        match bytes[after_lt] {
            b'!' => {
                pos = handle_bang(&mut tree, &stack, root_id, html, bytes, after_lt);
            }
            b'?' => {
                pos =
                    memchr(b'>', &bytes[after_lt..]).map_or(bytes.len(), |rel| after_lt + rel + 1);
            }
            b'/' => {
                pos = handle_end_tag(&mut stack, html, bytes, after_lt + 1);
            }
            b if b.is_ascii_alphabetic() => {
                pos = handle_start_tag(&mut tree, &mut stack, root_id, html, bytes, after_lt);
            }
            _ => {
                append_text(&mut tree, stack_top(&stack, root_id), "<", false);
                pos = after_lt;
            }
        }
    }

    tree
}

#[inline]
fn stack_top(stack: &[(NodeId, LocalName)], fallback: NodeId) -> NodeId {
    stack.last().map_or(fallback, |x| x.0)
}

fn handle_bang(
    tree: &mut Tree<DomNode>,
    stack: &[(NodeId, LocalName)],
    root_id: NodeId,
    html: &str,
    bytes: &[u8],
    after_lt: usize,
) -> usize {
    let rest = &bytes[after_lt..];
    if rest.starts_with(b"!--") {
        let cstart = after_lt + 3;
        if bytes[cstart..].starts_with(b">") {
            append_comment(tree, stack_top(stack, root_id), "");
            return cstart + 1;
        }
        if bytes[cstart..].starts_with(b"->") {
            append_comment(tree, stack_top(stack, root_id), "");
            return cstart + 2;
        }
        if let Some(rel_end) = memmem::find(&bytes[cstart..], b"-->") {
            let cend = cstart + rel_end;
            append_comment(tree, stack_top(stack, root_id), &html[cstart..cend]);
            return cend + 3;
        }
        append_comment(tree, stack_top(stack, root_id), &html[cstart..]);
        return bytes.len();
    }

    if rest.starts_with(b"![CDATA[") {
        let cstart = after_lt + 8;
        if let Some(rel_end) = memmem::find(&bytes[cstart..], b"]]>") {
            let cend = cstart + rel_end;
            append_text(tree, stack_top(stack, root_id), &html[cstart..cend], false);
            return cend + 3;
        }
        append_text(tree, stack_top(stack, root_id), &html[cstart..], false);
        return bytes.len();
    }

    let end = memchr(b'>', rest).map_or(bytes.len(), |r| after_lt + r + 1);
    if rest.len() >= 8 && rest[1..8].eq_ignore_ascii_case(b"doctype") {
        tree.root_mut().append(DomNode::Doctype);
    }
    end
}

fn handle_end_tag(
    stack: &mut Vec<(NodeId, LocalName)>,
    html: &str,
    bytes: &[u8],
    name_start: usize,
) -> usize {
    if name_start >= bytes.len() {
        return bytes.len();
    }
    if !bytes[name_start].is_ascii_alphabetic() {
        return memchr(b'>', &bytes[name_start..]).map_or(bytes.len(), |r| name_start + r + 1);
    }
    let mut name_end = name_start + 1;
    while name_end < bytes.len() && is_tag_name_byte(bytes[name_end]) {
        name_end += 1;
    }
    let local = to_local_tag(&html[name_start..name_end]);
    let after = memchr(b'>', &bytes[name_end..]).map_or(bytes.len(), |r| name_end + r + 1);

    if stack.len() > 1 {
        if stack.last().is_some_and(|(_, top)| *top == local) {
            stack.pop();
        } else {
            let min_idx = stack.len().saturating_sub(32).max(1);
            if let Some(pos) = stack[min_idx..].iter().rposition(|(_, n)| *n == local) {
                stack.truncate(min_idx + pos);
            }
        }
    }
    after
}

fn handle_start_tag(
    tree: &mut Tree<DomNode>,
    stack: &mut Vec<(NodeId, LocalName)>,
    root_id: NodeId,
    html: &str,
    bytes: &[u8],
    name_start: usize,
) -> usize {
    let mut name_end = name_start + 1;
    while name_end < bytes.len() && is_tag_name_byte(bytes[name_end]) {
        name_end += 1;
    }
    let local = to_local_tag(&html[name_start..name_end]);
    let (el, self_closing, next_pos) = parse_element_attrs(local.clone(), html, bytes, name_end);

    auto_close_previous(stack, &local);
    let parent_id = stack_top(stack, root_id);
    let node_id = tree
        .get_mut(parent_id)
        .expect("parent exists")
        .append(DomNode::Element(el))
        .id();

    if self_closing || is_void_local(&local) {
        return next_pos;
    }

    if let Some(decode_entities_in_raw) = raw_text_mode(&local) {
        if let Some((raw_end, after_close)) = find_raw_end_tag(bytes, next_pos, &local) {
            if raw_end > next_pos {
                append_text(
                    tree,
                    node_id,
                    &html[next_pos..raw_end],
                    decode_entities_in_raw,
                );
            }
            return after_close;
        }
        if next_pos < bytes.len() {
            append_text(tree, node_id, &html[next_pos..], decode_entities_in_raw);
        }
        return bytes.len();
    }

    if &*local == "plaintext" {
        if next_pos < bytes.len() {
            append_text(tree, node_id, &html[next_pos..], false);
        }
        return bytes.len();
    }

    stack.push((node_id, local));
    next_pos
}

fn parse_element_attrs(
    local: LocalName,
    html: &str,
    bytes: &[u8],
    mut i: usize,
) -> (ElementData, bool, usize) {
    let mut el = ElementData::with_local(local);
    let mut self_closing = false;

    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'>' {
            i += 1;
            break;
        }
        if bytes[i] == b'/' {
            self_closing = true;
            i += 1;
            if i < bytes.len() && bytes[i] == b'>' {
                i += 1;
                break;
            }
            continue;
        }
        self_closing = false;

        let attr_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'>'
            && bytes[i] != b'/'
        {
            i += 1;
        }
        if i == attr_start {
            i += 1;
            continue;
        }
        let attr_name = &html[attr_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }

        let val = if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= bytes.len() {
                AttrVal::empty()
            } else if bytes[i] == b'"' || bytes[i] == b'\'' {
                let quote = bytes[i];
                i += 1;
                let vstart = i;
                if let Some(rel_q) = memchr(quote, &bytes[vstart..]) {
                    let vend = vstart + rel_q;
                    i = vend + 1;
                    make_attr_val(&html[vstart..vend])
                } else {
                    i = bytes.len();
                    make_attr_val(&html[vstart..])
                }
            } else {
                let vstart = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += 1;
                }
                make_attr_val(&html[vstart..i])
            }
        } else {
            AttrVal::empty()
        };

        let attr_local = to_local_attr(attr_name);
        el.push_attr_if_missing(QualName::new(None, ns!(), attr_local), val);
    }

    (el, self_closing, i)
}

#[inline]
fn make_attr_val(raw: &str) -> AttrVal {
    if memchr(b'&', raw.as_bytes()).is_none() {
        AttrVal::from_str(raw)
    } else {
        AttrVal::from_str(&decode_entities(raw))
    }
}

fn append_text(tree: &mut Tree<DomNode>, parent_id: NodeId, raw: &str, decode: bool) {
    if raw.is_empty() {
        return;
    }
    let decoded = if decode && memchr(b'&', raw.as_bytes()).is_some() {
        Some(decode_entities(raw))
    } else {
        None
    };
    let text = decoded.as_deref().unwrap_or(raw);
    let mut parent = tree.get_mut(parent_id).expect("parent exists");
    let merged = parent
        .last_child()
        .is_some_and(|mut last| match last.value() {
            DomNode::Text(existing) => {
                existing.push_str(text);
                true
            }
            _ => false,
        });
    if !merged {
        parent.append(DomNode::Text(text.to_owned()));
    }
}

fn append_comment(tree: &mut Tree<DomNode>, parent_id: NodeId, text: &str) {
    tree.get_mut(parent_id)
        .expect("parent exists")
        .append(DomNode::Comment(text.to_owned()));
}

fn find_raw_end_tag(bytes: &[u8], mut i: usize, tag: &LocalName) -> Option<(usize, usize)> {
    let tag_bytes = tag.as_bytes();
    while i < bytes.len() {
        let rel = memmem::find(&bytes[i..], b"</")?;
        let lt = i + rel;
        let name_start = lt + 2;
        let name_end = name_start + tag_bytes.len();
        if name_end <= bytes.len()
            && bytes[name_start..name_end].eq_ignore_ascii_case(tag_bytes)
            && (name_end == bytes.len()
                || bytes[name_end].is_ascii_whitespace()
                || bytes[name_end] == b'>'
                || bytes[name_end] == b'/')
            && let Some(rel_gt) = memchr(b'>', &bytes[name_end..])
        {
            return Some((lt, name_end + rel_gt + 1));
        }
        i = name_start;
    }
    None
}

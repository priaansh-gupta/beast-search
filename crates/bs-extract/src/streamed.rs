//! React streaming SSR hydration (`$RC` / `$RS`) for parsed HTML trees.
//!
//! Resolves React Flight/Fizz streaming placeholders by moving out-of-order
//! content segments into their target boundary markers (`<!--$-->`, `<!--$?-->`,
//! `<!--$!-->` up to the depth-matched `<!--/$-->`) or `$RS` placeholder nodes.

use std::collections::HashMap;
use std::sync::OnceLock;

use ego_tree::{NodeId, Tree};
use regex::Regex;

use crate::parser::{Document, DomNode, collect_descendant_text};

static STREAMED_RE: OnceLock<Regex> = OnceLock::new();

fn streamed_regex() -> &'static Regex {
    STREAMED_RE.get_or_init(|| {
        Regex::new(r#"\$(RC|RS)\("([^"]+)","([^"]+)"\)"#).expect("valid streamed SSR regex")
    })
}

/// Resolves React `$RC(boundary, content)` and `$RS(segment, placeholder)` calls
/// across all roots in `doc`, mutating the DOM tree in-place.
///
/// # Examples
///
/// ```
/// use bs_extract::parser::Document;
/// use bs_extract::streamed::place_streamed;
///
/// let html = r#"<html><body><main><!--$?--><template id="B:0"></template><p>Loading</p><!--/$--></main><div hidden id="S:0"><p>Ready</p></div><script>$RC("B:0","S:0")</script></body></html>"#;
/// let mut doc = Document::parse_str(html, "https://example.com/");
/// place_streamed(&mut doc);
/// ```
pub fn place_streamed(doc: &mut Document) {
    let mut id_map: HashMap<String, NodeId> = HashMap::new();
    let mut scripts: Vec<NodeId> = Vec::new();

    for node in doc.tree.nodes() {
        if let Some(el) = node.value().as_element() {
            if let Some(id) = el.id() {
                id_map.insert(id.to_owned(), node.id());
            }
            if el.tag() == "script" {
                scripts.push(node.id());
            }
        }
    }

    if scripts.is_empty() || id_map.is_empty() {
        return;
    }

    let re = streamed_regex();
    let mut calls: Vec<(bool, String, String)> = Vec::new();
    let mut script_buf = String::new();

    for script_id in scripts {
        let Some(script_node) = doc.tree.get(script_id) else {
            continue;
        };
        script_buf.clear();
        collect_descendant_text(script_node, &mut script_buf);
        if !script_buf.contains("$R") {
            continue;
        }
        for cap in re.captures_iter(&script_buf) {
            let is_rs = &cap[1] == "RS";
            calls.push((is_rs, cap[2].to_owned(), cap[3].to_owned()));
        }
    }

    for (is_rs, first, second) in calls {
        let (Some(&moved), Some(&there)) = (if is_rs {
            (id_map.get(&first), id_map.get(&second))
        } else {
            (id_map.get(&second), id_map.get(&first))
        }) else {
            continue;
        };

        if moved == there
            || !has_parent(&doc.tree, moved)
            || !has_parent(&doc.tree, there)
            || is_ancestor(&doc.tree, moved, there)
        {
            continue;
        }

        if is_rs {
            move_into_place(&mut doc.tree, moved, there);
            if let Some(mut node) = doc.tree.get_mut(there) {
                node.detach();
            }
            continue;
        }

        let Some((loading, end)) = find_rc_boundary(&doc.tree, there) else {
            continue;
        };
        for node_id in loading {
            if let Some(mut node) = doc.tree.get_mut(node_id) {
                node.detach();
            }
        }
        move_into_place(&mut doc.tree, moved, end);
    }
}

fn has_parent(tree: &Tree<DomNode>, id: NodeId) -> bool {
    tree.get(id).is_some_and(|n| n.parent().is_some())
}

fn is_ancestor(tree: &Tree<DomNode>, candidate: NodeId, target: NodeId) -> bool {
    let Some(mut cur) = tree.get(target) else {
        return false;
    };
    while let Some(parent) = cur.parent() {
        if parent.id() == candidate {
            return true;
        }
        cur = parent;
    }
    false
}

fn find_rc_boundary(tree: &Tree<DomNode>, there: NodeId) -> Option<(Vec<NodeId>, NodeId)> {
    let start = tree.get(there)?;
    let mut loading = vec![there];
    let mut depth: isize = 0;

    for sibling in start.next_siblings() {
        if let Some(comment) = sibling.value().as_comment() {
            if comment == "/$" && depth == 0 {
                return Some((loading, sibling.id()));
            }
            match comment {
                "$" | "$?" | "$!" => depth += 1,
                "/$" => depth -= 1,
                _ => {}
            }
        }
        loading.push(sibling.id());
    }
    None
}

fn move_into_place(tree: &mut Tree<DomNode>, source: NodeId, anchor: NodeId) {
    let children: Vec<NodeId> = tree
        .get(source)
        .map(|n| n.children().map(|c| c.id()).collect())
        .unwrap_or_default();

    for child_id in children {
        if let Some(mut child) = tree.get_mut(child_id) {
            child.detach();
        }
        if let Some(mut anchor_mut) = tree.get_mut(anchor) {
            anchor_mut.insert_id_before(child_id);
        }
    }

    if let Some(mut src_mut) = tree.get_mut(source) {
        src_mut.detach();
    }
}

//! Module and import dependency graph extraction -> Mermaid (`--diagram`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::RepoDigest;

/// A node in the repository architecture diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagramNode {
    /// Sanitized Mermaid node identifier.
    pub id: String,
    /// Human-readable module or file path label.
    pub label: String,
    /// Estimated token size of the module.
    pub tokens: usize,
}

/// A directed dependency edge between two modules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagramEdge {
    /// Source node ID.
    pub from: String,
    /// Target node ID.
    pub to: String,
}

/// Mermaid architecture diagram output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoDiagram {
    /// Output format (`"mermaid"`).
    pub format: String,
    /// Rendered Mermaid `flowchart TD` source.
    pub mermaid: String,
    /// Extracted module nodes.
    pub nodes: Vec<DiagramNode>,
    /// Extracted dependency edges.
    pub edges: Vec<DiagramEdge>,
}

/// Builds a Mermaid dependency graph from an ingested [`RepoDigest`].
#[must_use]
pub fn build_mermaid_diagram(digest: &RepoDigest) -> RepoDiagram {
    let mut path_to_id: BTreeMap<String, String> = BTreeMap::new();
    let mut nodes: Vec<DiagramNode> = Vec::new();
    let mut module_index: BTreeMap<String, String> = BTreeMap::new();

    for (idx, file) in digest.files.iter().enumerate() {
        let id = format!("n{idx}");
        path_to_id.insert(file.path.clone(), id.clone());
        nodes.push(DiagramNode {
            id: id.clone(),
            label: file.path.clone(),
            tokens: file.estimated_tokens,
        });

        let stem = module_stem(&file.path);
        module_index.insert(stem, id);
    }

    let mut edge_set: BTreeSet<(String, String)> = BTreeSet::new();
    for file in &digest.files {
        let Some(from_id) = path_to_id.get(&file.path) else {
            continue;
        };
        let imports = extract_imports(&file.path, &file.content);
        for imp in imports {
            if let Some(to_id) = resolve_import(&file.path, &imp, &module_index)
                && from_id != &to_id
            {
                edge_set.insert((from_id.clone(), to_id));
            }
        }
    }

    let edges: Vec<DiagramEdge> = edge_set
        .into_iter()
        .map(|(from, to)| DiagramEdge { from, to })
        .collect();

    let mut lines = Vec::with_capacity(nodes.len() + edges.len() + 2);
    lines.push("flowchart TD".to_string());
    for node in &nodes {
        let safe_label = node.label.replace('"', "'");
        lines.push(format!("    {}[\"{}\"]", node.id, safe_label));
    }
    for edge in &edges {
        lines.push(format!("    {} --> {}", edge.from, edge.to));
    }

    RepoDiagram {
        format: "mermaid".to_string(),
        mermaid: lines.join("\n"),
        nodes,
        edges,
    }
}

fn module_stem(path: &str) -> String {
    let no_ext = path
        .rsplit_once('.')
        .map_or(path, |(prefix, _)| prefix)
        .trim_end_matches("/mod")
        .trim_end_matches("/index");
    no_ext.to_string()
}

fn extract_imports(path: &str, content: &str) -> Vec<String> {
    let mut out = Vec::new();
    let ext = path.rsplit('.').next().unwrap_or("");
    for raw_line in content.lines() {
        let line = raw_line.trim();
        match ext {
            "rs" => {
                if let Some(rest) = line.strip_prefix("mod ") {
                    let name = rest.trim_end_matches(';').trim();
                    if !name.is_empty() && !name.contains(' ') {
                        out.push(name.to_string());
                    }
                } else if let Some(rest) = line.strip_prefix("use crate::") {
                    let target = rest.split("::").next().unwrap_or("").trim_end_matches(';');
                    if !target.is_empty() {
                        out.push(format!("src/{target}"));
                    }
                }
            }
            "ts" | "tsx" | "js" | "jsx" | "mjs" => {
                if let Some(idx) = line.find("from ") {
                    let quoted = line[idx + 5..].trim().trim_end_matches(';');
                    let clean = quoted.trim_matches(|c| c == '\'' || c == '"');
                    if !clean.is_empty() {
                        out.push(clean.to_string());
                    }
                }
            }
            "py" => {
                if let Some(rest) = line.strip_prefix("from ") {
                    let mod_name = rest.split_whitespace().next().unwrap_or("");
                    if !mod_name.is_empty() {
                        out.push(mod_name.replace('.', "/"));
                    }
                } else if let Some(rest) = line.strip_prefix("import ") {
                    let mod_name = rest.split([' ', ',']).next().unwrap_or("").trim();
                    if !mod_name.is_empty() {
                        out.push(mod_name.replace('.', "/"));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn resolve_import(
    from_path: &str,
    import: &str,
    module_index: &BTreeMap<String, String>,
) -> Option<String> {
    if let Some(id) = module_index.get(import) {
        return Some(id.clone());
    }
    let parent = from_path.rsplit_once('/').map_or("", |(p, _)| p);
    let candidate = if import.starts_with("./") || import.starts_with("../") {
        normalize_rel_join(parent, import)
    } else if parent.is_empty() {
        import.to_string()
    } else {
        format!("{parent}/{import}")
    };
    module_index.get(&candidate).cloned().or_else(|| {
        module_index
            .iter()
            .find(|(stem, _)| stem.ends_with(&format!("/{import}")) || *stem == import)
            .map(|(_, id)| id.clone())
    })
}

fn normalize_rel_join(base: &str, rel: &str) -> String {
    let mut parts: Vec<&str> = base.split('/').filter(|s| !s.is_empty()).collect();
    for seg in rel.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

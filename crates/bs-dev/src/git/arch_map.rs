//! 4-layer Personalized PageRank symbol map with binary-search token budgeting
//! (`bs git --arch --budget-tokens <N>`).
//!
//! Layers:
//! - Layer 1 (Manifest, ~10-15%): repo metadata, language counts, entry points.
//! - Layer 2 (Compressed Mermaid `flowchart LR`, ~15-20%): top module dependency graph.
//! - Layer 3 (PageRank symbol multigraph, ~60-70%): 25 power iterations (`alpha = 0.85`)
//!   over `(import, def, ref)` edges, skeletonized via binary search to fit budget.
//! - Layer 4 (Hotspots & hard tail shedding, ~5%): highest-centrality hub files and
//!   strict token-cap enforcement.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{RepoDigest, estimate_tokens, skeletonize_source};

/// Personalized PageRank damping factor.
pub const DEFAULT_PAGERANK_ALPHA: f64 = 0.85;
/// Power-iteration count (20-30 iterations recommended).
pub const DEFAULT_PAGERANK_ITERS: usize = 25;

/// A single repository file ranked by Personalized PageRank centrality.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RankedNode {
    pub path: String,
    pub score: f64,
    pub fan_in: usize,
    pub fan_out: usize,
    pub symbol_defs: usize,
}

/// Hotspot summary entry for Layer 4.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchHotspot {
    pub path: String,
    pub score: f64,
    pub reason: String,
}

/// Per-layer token allocation telemetry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchLayerStats {
    pub manifest_tokens: usize,
    pub diagram_tokens: usize,
    pub symbols_tokens: usize,
    pub hotspots_tokens: usize,
    pub total_tokens: usize,
    pub budget_tokens: usize,
    pub included_files: usize,
    pub total_files: usize,
    pub tail_shed: bool,
}

/// Complete 4-layer architecture map produced by [`build_arch_map`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchMapReport {
    pub repository: String,
    pub manifest_layer: String,
    pub diagram_mermaid: String,
    pub symbols_layer: String,
    pub hotspots: Vec<ArchHotspot>,
    pub ranked_nodes: Vec<RankedNode>,
    pub stats: ArchLayerStats,
    pub rendered_markdown: String,
}

/// Builds the 4-layer Personalized PageRank architecture map constrained to `budget_tokens`.
#[must_use]
pub fn build_arch_map(digest: &RepoDigest, budget_tokens: usize) -> ArchMapReport {
    let budget = budget_tokens.max(120);
    let n = digest.files.len();

    // Build multigraph adjacency over `(import, def, ref)` weighted edges.
    let mut path_to_idx = BTreeMap::new();
    let mut stem_to_idx = BTreeMap::new();
    let mut def_to_idx: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut symbol_counts = vec![0usize; n];

    for (idx, file) in digest.files.iter().enumerate() {
        path_to_idx.insert(file.path.as_str(), idx);
        stem_to_idx.insert(module_stem(&file.path), idx);
        let defs = extract_symbol_defs(&file.content);
        symbol_counts[idx] = defs.len();
        for d in defs {
            def_to_idx.entry(d).or_default().push(idx);
        }
    }

    // Weighted edges: import = 3.0, symbol ref = 1.0, def self-signal via personalization.
    let mut adj: Vec<BTreeMap<usize, f64>> = vec![BTreeMap::new(); n];
    let mut fan_in = vec![0usize; n];
    let mut fan_out = vec![0usize; n];
    let mut binary_edges: BTreeSet<(usize, usize)> = BTreeSet::new();

    for (from, file) in digest.files.iter().enumerate() {
        // Import edges (weight 3.0).
        for imp in extract_imports_simple(&file.path, &file.content) {
            if let Some(to) = resolve_import_idx(&file.path, &imp, &stem_to_idx)
                && to != from
            {
                *adj[from].entry(to).or_insert(0.0) += 3.0;
                binary_edges.insert((from, to));
            }
        }
        // Symbol reference edges (weight 1.0).
        for ident in extract_symbol_refs(&file.content) {
            if let Some(targets) = def_to_idx.get(&ident) {
                for &to in targets {
                    if to != from {
                        *adj[from].entry(to).or_insert(0.0) += 1.0;
                        binary_edges.insert((from, to));
                    }
                }
            }
        }
    }

    for &(u, v) in &binary_edges {
        fan_out[u] += 1;
        fan_in[v] += 1;
    }

    // Personalization favors entry points, library roots, and definition-dense modules.
    let personal: Vec<f64> = digest
        .files
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let lower = f.path.to_ascii_lowercase();
            let entry_boost = if lower.ends_with("lib.rs")
                || lower.ends_with("main.rs")
                || lower.ends_with("mod.rs")
                || lower.ends_with("index.ts")
                || lower.ends_with("main.go")
                || lower.ends_with("__init__.py")
            {
                2.5
            } else if super::anatomy::is_priority_doc(&f.path) {
                2.0
            } else {
                1.0
            };
            entry_boost + (symbol_counts[i] as f64) * 0.15
        })
        .collect();

    let scores = compute_pagerank(
        &adj,
        &personal,
        DEFAULT_PAGERANK_ALPHA,
        DEFAULT_PAGERANK_ITERS,
    );

    let mut ranked_order: Vec<usize> = (0..n).collect();
    ranked_order.sort_by(|&a, &b| {
        scores[b]
            .partial_cmp(&scores[a])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| digest.files[a].path.cmp(&digest.files[b].path))
    });

    let ranked_nodes: Vec<RankedNode> = ranked_order
        .iter()
        .map(|&i| RankedNode {
            path: digest.files[i].path.clone(),
            score: (scores[i] * 10_000.0).round() / 10_000.0,
            fan_in: fan_in[i],
            fan_out: fan_out[i],
            symbol_defs: symbol_counts[i],
        })
        .collect();

    // Token budgets per layer: 12% manifest, 18% diagram, 65% symbols, 5% hotspots.
    let manifest_cap = ((budget as f64) * 0.12).round() as usize;
    let diagram_cap = ((budget as f64) * 0.18).round() as usize;
    let symbols_cap = ((budget as f64) * 0.65).round() as usize;
    let hotspots_cap = budget
        .saturating_sub(manifest_cap + diagram_cap + symbols_cap)
        .max(20);

    // Layer 1: Manifest.
    let manifest_layer = build_manifest_layer(digest, manifest_cap);

    // Layer 2: Compressed Mermaid flowchart LR.
    let diagram_mermaid =
        build_compressed_mermaid_lr(digest, &ranked_order, &binary_edges, diagram_cap);

    // Layer 3: Binary search top-k skeletonized files fitting within `symbols_cap`.
    let skeletons: Vec<(String, String)> = ranked_order
        .iter()
        .map(|&i| {
            let f = &digest.files[i];
            let skel = skeletonize_source(&f.path, &f.content);
            (f.path.clone(), skel)
        })
        .collect();

    let (symbols_layer, included_files) = fit_symbols_binary_search(&skeletons, symbols_cap);

    // Layer 4: Hotspots.
    let hotspots: Vec<ArchHotspot> = ranked_nodes
        .iter()
        .take(5)
        .map(|node| {
            let reason = if node.fan_in >= 3 {
                format!(
                    "high fan-in hub ({} incoming, {} outgoing)",
                    node.fan_in, node.fan_out
                )
            } else if node.symbol_defs >= 5 {
                format!("definition-dense module ({} defs)", node.symbol_defs)
            } else {
                format!("PageRank centrality {:.4}", node.score)
            };
            ArchHotspot {
                path: node.path.clone(),
                score: node.score,
                reason,
            }
        })
        .collect();

    let mut hotspots_md = String::from("## Layer 4: Hotspots\n");
    for h in &hotspots {
        let line = format!("- `{}` ({:.4}) — {}\n", h.path, h.score, h.reason);
        if estimate_tokens(&hotspots_md) + estimate_tokens(&line) <= hotspots_cap {
            hotspots_md.push_str(&line);
        }
    }

    let mut rendered_markdown = format!(
        "{manifest_layer}\n\n## Layer 2: Architecture Diagram\n```mermaid\n{diagram_mermaid}\n```\n\n## Layer 3: Ranked Symbol Skeletons ({included_files}/{n} files)\n{symbols_layer}\n\n{hotspots_md}"
    );

    // Hard token-cap tail shedding.
    let mut tail_shed = false;
    let max_chars = budget.saturating_mul(4);
    if estimate_tokens(&rendered_markdown) > budget && rendered_markdown.len() > max_chars {
        let cut = floor_char_boundary(&rendered_markdown, max_chars.saturating_sub(24));
        rendered_markdown.truncate(cut);
        rendered_markdown.push_str("\n\n...[truncated]");
        tail_shed = true;
    }

    let stats = ArchLayerStats {
        manifest_tokens: estimate_tokens(&manifest_layer),
        diagram_tokens: estimate_tokens(&diagram_mermaid),
        symbols_tokens: estimate_tokens(&symbols_layer),
        hotspots_tokens: estimate_tokens(&hotspots_md),
        total_tokens: estimate_tokens(&rendered_markdown),
        budget_tokens: budget,
        included_files,
        total_files: n,
        tail_shed,
    };

    ArchMapReport {
        repository: digest.repository.clone(),
        manifest_layer,
        diagram_mermaid,
        symbols_layer,
        hotspots,
        ranked_nodes,
        stats,
        rendered_markdown,
    }
}

/// Computes Personalized PageRank over a directed weighted adjacency list.
#[must_use]
pub fn compute_pagerank(
    adj: &[BTreeMap<usize, f64>],
    personalization: &[f64],
    alpha: f64,
    iterations: usize,
) -> Vec<f64> {
    let n = adj.len();
    if n == 0 {
        return Vec::new();
    }

    let p_sum: f64 = personalization.iter().copied().filter(|&v| v > 0.0).sum();
    let p: Vec<f64> = if p_sum > 0.0 {
        personalization
            .iter()
            .map(|&v| v.max(0.0) / p_sum)
            .collect()
    } else {
        vec![1.0 / n as f64; n]
    };

    let out_weights: Vec<f64> = adj.iter().map(|m| m.values().sum()).collect();
    let mut rank = p.clone();
    let mut next = vec![0.0; n];

    for _ in 0..iterations.max(1) {
        let mut dangling = 0.0;
        for (i, &w) in out_weights.iter().enumerate() {
            if w <= 0.0 {
                dangling += rank[i];
            }
        }
        for i in 0..n {
            next[i] = (1.0 - alpha + alpha * dangling) * p[i];
        }
        for (u, edges) in adj.iter().enumerate() {
            let w_sum = out_weights[u];
            if w_sum <= 0.0 {
                continue;
            }
            let share = alpha * rank[u] / w_sum;
            for (&v, &w) in edges {
                next[v] += share * w;
            }
        }
        std::mem::swap(&mut rank, &mut next);
    }
    rank
}

fn fit_symbols_binary_search(skeletons: &[(String, String)], cap: usize) -> (String, usize) {
    if skeletons.is_empty() || cap == 0 {
        return (String::new(), 0);
    }
    let render = |k: usize| -> String {
        let mut out = String::new();
        for (path, skel) in skeletons.iter().take(k) {
            out.push_str(&format!("### `{path}`\n```\n{skel}\n```\n"));
        }
        out
    };

    let mut lo = 0usize;
    let mut hi = skeletons.len();
    let mut best_k = 0usize;
    let mut best_str = String::new();

    while lo <= hi {
        let mid = (lo + hi) / 2;
        if mid == 0 {
            lo = 1;
            continue;
        }
        let candidate = render(mid);
        if estimate_tokens(&candidate) <= cap {
            best_k = mid;
            best_str = candidate;
            lo = mid + 1;
        } else {
            if mid == 0 {
                break;
            }
            hi = mid - 1;
        }
    }

    if best_k == 0 && !skeletons.is_empty() {
        let first = render(1);
        let limit = cap.saturating_mul(4).min(first.len());
        let cut = floor_char_boundary(&first, limit);
        return (format!("{}\n...", &first[..cut]), 1);
    }
    (best_str, best_k)
}

fn build_manifest_layer(digest: &RepoDigest, cap: usize) -> String {
    let mut exts: BTreeMap<&str, usize> = BTreeMap::new();
    for f in &digest.files {
        let ext = f.path.rsplit('.').next().unwrap_or("other");
        *exts.entry(ext).or_insert(0) += 1;
    }
    let mut ext_vec: Vec<(&str, usize)> = exts.into_iter().collect();
    ext_vec.sort_by_key(|a| std::cmp::Reverse(a.1));
    let langs = ext_vec
        .iter()
        .take(6)
        .map(|(e, c)| format!("{e}({c})"))
        .collect::<Vec<_>>()
        .join(", ");

    let mut text = format!(
        "# Architecture Map: `{}`\n\n## Layer 1: Manifest\n- Files: {} | Total tokens: {} | Truncated: {}\n- Languages: {langs}",
        digest.repository, digest.files_analyzed, digest.estimated_tokens, digest.truncated
    );
    let max_chars = cap.saturating_mul(4).max(80);
    if text.len() > max_chars {
        let cut = floor_char_boundary(&text, max_chars);
        text.truncate(cut);
    }
    text
}

fn build_compressed_mermaid_lr(
    digest: &RepoDigest,
    ranked_order: &[usize],
    edges: &BTreeSet<(usize, usize)>,
    cap: usize,
) -> String {
    let top_nodes: BTreeSet<usize> = ranked_order.iter().copied().take(12).collect();
    let mut lines = vec!["flowchart LR".to_string()];
    for &idx in ranked_order.iter().take(12) {
        let label = digest.files[idx].path.replace('"', "'");
        let line = format!("    n{idx}[\"{label}\"]");
        if estimate_tokens(&lines.join("\n")) + estimate_tokens(&line) > cap {
            break;
        }
        lines.push(line);
    }
    for &(u, v) in edges {
        if top_nodes.contains(&u) && top_nodes.contains(&v) {
            let line = format!("    n{u} --> n{v}");
            if estimate_tokens(&lines.join("\n")) + estimate_tokens(&line) > cap {
                break;
            }
            lines.push(line);
        }
    }
    lines.join("\n")
}

fn module_stem(path: &str) -> String {
    path.rsplit_once('.')
        .map_or(path, |(prefix, _)| prefix)
        .trim_end_matches("/mod")
        .trim_end_matches("/index")
        .to_string()
}

fn extract_imports_simple(path: &str, content: &str) -> Vec<String> {
    let mut out = Vec::new();
    let ext = path.rsplit('.').next().unwrap_or("");
    for raw in content.lines() {
        let line = raw.trim();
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
            "ts" | "tsx" | "js" | "jsx" => {
                if let Some(idx) = line.find("from ") {
                    let clean = line[idx + 5..]
                        .trim()
                        .trim_end_matches(';')
                        .trim_matches(|c| c == '\'' || c == '"');
                    if !clean.is_empty() {
                        out.push(clean.to_string());
                    }
                }
            }
            "py" => {
                if let Some(rest) = line.strip_prefix("from ") {
                    let m = rest.split_whitespace().next().unwrap_or("");
                    if !m.is_empty() {
                        out.push(m.replace('.', "/"));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn resolve_import_idx(
    from_path: &str,
    import: &str,
    stem_to_idx: &BTreeMap<String, usize>,
) -> Option<usize> {
    if let Some(&idx) = stem_to_idx.get(import) {
        return Some(idx);
    }
    let parent = from_path.rsplit_once('/').map_or("", |(p, _)| p);
    let cand = if parent.is_empty() {
        import.to_string()
    } else {
        format!("{parent}/{}", import.trim_start_matches("./"))
    };
    stem_to_idx.get(&cand).copied().or_else(|| {
        stem_to_idx
            .iter()
            .find(|(stem, _)| stem.ends_with(&format!("/{import}")) || *stem == import)
            .map(|(_, &idx)| idx)
    })
}

fn extract_symbol_defs(content: &str) -> Vec<String> {
    let mut defs = Vec::new();
    for raw in content.lines() {
        let t = raw.trim();
        for kw in [
            "pub fn ",
            "fn ",
            "pub struct ",
            "struct ",
            "pub enum ",
            "enum ",
            "export function ",
            "function ",
            "export class ",
            "class ",
            "def ",
            "func ",
        ] {
            if let Some(rest) = t.strip_prefix(kw) {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if name.len() >= 3 {
                    defs.push(name);
                }
                break;
            }
        }
    }
    defs
}

fn extract_symbol_refs(content: &str) -> BTreeSet<String> {
    content
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter(|tok| tok.len() >= 4 && tok.chars().next().is_some_and(|c| c.is_ascii_alphabetic()))
        .take(200)
        .map(ToString::to_string)
        .collect()
}

fn floor_char_boundary(s: &str, max_bytes: usize) -> usize {
    if max_bytes >= s.len() {
        return s.len();
    }
    let mut idx = max_bytes;
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::IngestedFile;

    #[test]
    fn pagerank_scores_hub_highest_and_respects_budget() {
        let files = vec![
            IngestedFile {
                path: "src/lib.rs".into(),
                content: "mod core;\nmod api;\npub fn boot() { core_init(); }\n".into(),
                lines: 3,
                bytes: 50,
                estimated_tokens: 15,
            },
            IngestedFile {
                path: "src/core.rs".into(),
                content: "pub fn core_init() {\n    let x = 1;\n    let y = 2;\n}\n".into(),
                lines: 4,
                bytes: 60,
                estimated_tokens: 18,
            },
            IngestedFile {
                path: "src/api.rs".into(),
                content: "use crate::core;\npub fn handle() { core_init(); }\n".into(),
                lines: 2,
                bytes: 50,
                estimated_tokens: 15,
            },
        ];
        let digest = RepoDigest {
            repository: "demo/app".into(),
            branch: None,
            commit: None,
            subpath: None,
            files_analyzed: 3,
            total_bytes: 160,
            estimated_tokens: 48,
            truncated: false,
            summary: String::new(),
            tree: String::new(),
            content: String::new(),
            files,
        };

        let report = build_arch_map(&digest, 600);
        assert_eq!(report.ranked_nodes.len(), 3);
        assert_eq!(report.ranked_nodes[0].path, "src/core.rs");
        assert!(report.diagram_mermaid.starts_with("flowchart LR"));
        assert!(report.stats.total_tokens <= 600);
        assert!(report.rendered_markdown.contains("## Layer 4: Hotspots"));
    }
}

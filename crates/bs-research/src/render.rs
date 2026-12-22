#![forbid(unsafe_code)]
//! Markdown dossier renderer with numbered `[1]..[N]` inline citations.

use crate::types::{CitationEntry, CompressedPassage, ConflictFinding};

/// Renders the final Markdown dossier with numbered inline `[1]..[N]` citations,
/// conflict alerts, staleness flags, and source table.
#[must_use]
pub fn render_dossier_markdown(
    query: &str,
    citations: &[CitationEntry],
    passages: &[CompressedPassage],
    conflicts: &[ConflictFinding],
    stale_indices: &[usize],
    tokens_used: usize,
    token_budget: usize,
) -> String {
    let mut out = String::new();
    out.push_str(&format!("# Research Dossier: {query}\n\n"));
    out.push_str(&format!(
        "Sources: {} | Passages: {} | Token budget: {}/{}\n\n",
        citations.len(),
        passages.len(),
        tokens_used,
        token_budget
    ));

    out.push_str("## Key Findings\n\n");
    for p in passages {
        if let Some(h) = &p.heading {
            out.push_str(&format!(
                "- **{h}** [{}]: {}\n",
                p.citation_index,
                single_line(&p.text, 420)
            ));
        } else {
            out.push_str(&format!(
                "- [{}] {}\n",
                p.citation_index,
                single_line(&p.text, 420)
            ));
        }
    }

    if !conflicts.is_empty() {
        out.push_str("\n## Detected Conflicts\n\n");
        for c in conflicts {
            out.push_str(&format!(
                "- {:?} ({}): {} ([{}] vs [{}])\n",
                c.kind, c.topic, c.detail, c.citation_a, c.citation_b
            ));
        }
    }

    if !stale_indices.is_empty() {
        let labels = stale_indices
            .iter()
            .map(|i| format!("[{i}]"))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!(
            "\n## Staleness Flags\n\n- Older sources flagged stale: {labels}\n"
        ));
    }

    out.push_str("\n## Sources\n\n");
    out.push_str("| # | Source | Domain | Year | Kind | Stale |\n");
    out.push_str("|---|---|---|---|---|---|\n");
    for c in citations {
        let yr = if c.undated {
            "[undated]".to_string()
        } else {
            c.published_year
                .map_or_else(|| "—".to_string(), |y| y.to_string())
        };
        let stale_flag = if c.stale { "yes" } else { "no" };
        let title = c.title.replace('|', "\\|");
        out.push_str(&format!(
            "| [{}] | [{}]({}) | {} | {} | {} | {} |\n",
            c.index,
            title,
            c.url,
            c.domain,
            yr,
            c.source_kind.as_str(),
            stale_flag
        ));
    }

    out
}

fn single_line(s: &str, max_chars: usize) -> String {
    let collapsed = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars: Vec<char> = collapsed.chars().collect();
    if chars.len() <= max_chars {
        collapsed
    } else {
        let mut out: String = chars[..max_chars].iter().collect();
        out.push_str("...");
        out
    }
}

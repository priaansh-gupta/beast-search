//! Repository wiki module map and `llms.txt` synthesis (`--wiki`).

use serde::{Deserialize, Serialize};

use super::{RepoDiagram, RepoDigest, format_token_count};

/// Documentation summary for a single module/file in the repository wiki.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModuleDoc {
    /// Repository-relative file path.
    pub path: String,
    /// Line count.
    pub lines: usize,
    /// Estimated tokens.
    pub estimated_tokens: usize,
    /// Extracted leading doc comment or first meaningful symbol signature.
    pub summary: String,
}

/// Generated repository wiki + `llms.txt` bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoWiki {
    /// Repository identifier.
    pub repository: String,
    /// Structured per-file module documentation.
    pub modules: Vec<ModuleDoc>,
    /// Generated `llms.txt` specification text.
    pub llms_txt: String,
    /// Generated Markdown wiki overview including Mermaid diagram.
    pub markdown: String,
}

/// Synthesizes a module map, Markdown wiki, and `llms.txt` from a [`RepoDigest`] and [`RepoDiagram`].
#[must_use]
pub fn build_repo_wiki(digest: &RepoDigest, diagram: &RepoDiagram) -> RepoWiki {
    let modules: Vec<ModuleDoc> = digest
        .files
        .iter()
        .map(|f| ModuleDoc {
            path: f.path.clone(),
            lines: f.lines,
            estimated_tokens: f.estimated_tokens,
            summary: extract_leading_summary(&f.content),
        })
        .collect();

    let mut llms_lines = vec![
        format!("# {}", digest.repository),
        String::new(),
        format!(
            "> Repository digest: {} files, ~{} tokens.",
            digest.files_analyzed,
            format_token_count(digest.estimated_tokens)
        ),
        String::new(),
        "## Modules".to_string(),
    ];
    for m in &modules {
        if m.summary.is_empty() {
            llms_lines.push(format!("- `{}` ({} lines)", m.path, m.lines));
        } else {
            llms_lines.push(format!("- `{}`: {}", m.path, m.summary));
        }
    }
    let llms_txt = llms_lines.join("\n");

    let mut md_lines = vec![
        format!("# {} Architecture Wiki", digest.repository),
        String::new(),
        "## Summary".to_string(),
        String::new(),
        "```text".to_string(),
        digest.summary.clone(),
        "```".to_string(),
        String::new(),
        "## Dependency Graph".to_string(),
        String::new(),
        "```mermaid".to_string(),
        diagram.mermaid.clone(),
        "```".to_string(),
        String::new(),
        "## Module Map".to_string(),
        String::new(),
    ];
    for m in &modules {
        md_lines.push(format!(
            "- **{}** ({} lines, ~{} tokens){}",
            m.path,
            m.lines,
            m.estimated_tokens,
            if m.summary.is_empty() {
                String::new()
            } else {
                format!(": {}", m.summary)
            }
        ));
    }

    RepoWiki {
        repository: digest.repository.clone(),
        modules,
        llms_txt,
        markdown: md_lines.join("\n"),
    }
}

fn extract_leading_summary(content: &str) -> String {
    for line in content.lines().take(12) {
        let trimmed = line.trim();
        for prefix in ["//!", "///", "//", "#", "/*"] {
            if let Some(rest) = trimmed.strip_prefix(prefix) {
                let clean = rest.trim().trim_end_matches("*/").trim();
                if !clean.is_empty() {
                    return clean.to_string();
                }
            }
        }
    }
    String::new()
}

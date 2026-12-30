//! Reverse-engineering rebuild prompt synthesis (`--reverse` / `gitreverse`).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::diagram::build_mermaid_diagram;
use super::forges::{GitForge, parse_forge_repo};
use super::{RepoDigest, format_token_count};

/// Ready-to-paste rebuild prompt synthesized from an ingested [`RepoDigest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoReversePrompt {
    /// Repository identifier (`owner/repo` or local directory name).
    pub repository: String,
    /// Structured Markdown prompt ready to paste into an AI coding assistant.
    pub prompt: String,
    /// Detected languages, manifests, and frameworks.
    pub stack: Vec<String>,
    /// Key folder and entrypoint highlights.
    pub layout_highlights: Vec<String>,
    /// Feature summary bullets extracted from README or top modules.
    pub key_features: Vec<String>,
    /// Core module data flow lines derived from import edges or entrypoints.
    pub data_flow: Vec<String>,
    /// Optional `https://gitreverse.com/<owner>/<repo>` link for GitHub repositories.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gitreverse_url: Option<String>,
}

/// Returns `https://gitreverse.com/<owner>/<repo>` when `target` resolves to a GitHub repository.
#[must_use]
pub fn gitreverse_url_for_repo(target: &str) -> Option<String> {
    let repo = parse_forge_repo(target)?;
    if repo.forge == GitForge::Github {
        Some(format!(
            "https://gitreverse.com/{}/{}",
            repo.owner, repo.name
        ))
    } else {
        None
    }
}

/// Builds a clean, ready-to-paste rebuild prompt from an already-ingested [`RepoDigest`].
///
/// Works offline with zero API keys by combining the digest summary, directory tree,
/// README highlights, detected stack manifests, and module dependency edges.
#[must_use]
pub fn build_reverse_prompt(digest: &RepoDigest) -> RepoReversePrompt {
    let gitreverse_url = gitreverse_url_for_repo(&digest.repository);
    let stack = detect_stack(digest);
    let layout_highlights = extract_layout_highlights(digest);
    let (overview, key_features) = extract_readme_and_features(digest);
    let data_flow = extract_data_flow(digest);

    let mut sections: Vec<String> = Vec::new();
    sections.push(format!("# Rebuild Prompt: {}", digest.repository));
    sections.push(String::new());
    sections.push(
        "Build a clean, well-typed, tested application that matches the behavior and architecture below."
            .to_string(),
    );

    sections.push(String::new());
    sections.push("## What the App Does".to_string());
    if !overview.is_empty() {
        sections.push(overview);
    } else {
        sections.push(format!(
            "Project `{}` ({} files analyzed, ~{} tokens).",
            digest.repository,
            digest.files_analyzed,
            format_token_count(digest.estimated_tokens)
        ));
    }

    sections.push(String::new());
    sections.push("## Tech Stack".to_string());
    if stack.is_empty() {
        sections.push(
            "- Not detected from manifests; match the repository file extensions.".to_string(),
        );
    } else {
        for item in &stack {
            sections.push(format!("- {item}"));
        }
    }

    sections.push(String::new());
    sections.push("## Folder Layout".to_string());
    if !layout_highlights.is_empty() {
        for item in &layout_highlights {
            sections.push(format!("- {item}"));
        }
    }
    if !digest.tree.trim().is_empty() {
        sections.push(String::new());
        sections.push("```text".to_string());
        for line in digest.tree.lines().take(60) {
            sections.push(line.to_string());
        }
        sections.push("```".to_string());
    }

    sections.push(String::new());
    sections.push("## Key Features".to_string());
    if key_features.is_empty() {
        sections.push(
            "- Mirror the core modules and public APIs found in the layout above.".to_string(),
        );
    } else {
        for feat in &key_features {
            sections.push(format!("- {feat}"));
        }
    }

    sections.push(String::new());
    sections.push("## Core Data Flow".to_string());
    if data_flow.is_empty() {
        sections.push(
            "- Follow the entrypoint modules and pass typed inputs through core domain modules."
                .to_string(),
        );
    } else {
        for step in &data_flow {
            sections.push(format!("- {step}"));
        }
    }

    sections.push(String::new());
    sections.push("## Implementation Checklist".to_string());
    sections
        .push("- Set up the project structure and manifests matching the tech stack.".to_string());
    sections.push(
        "- Implement core modules with explicit error handling and clear boundaries.".to_string(),
    );
    sections.push("- Add unit tests covering the main workflows and edge cases.".to_string());

    if let Some(url) = &gitreverse_url {
        sections.push(String::new());
        sections.push(format!("Reference: {url}"));
    }

    RepoReversePrompt {
        repository: digest.repository.clone(),
        prompt: sections.join("\n"),
        stack,
        layout_highlights,
        key_features,
        data_flow,
        gitreverse_url,
    }
}

fn detect_stack(digest: &RepoDigest) -> Vec<String> {
    let mut stack = BTreeSet::new();
    for file in &digest.files {
        let lower = file.path.to_ascii_lowercase();
        let file_name = lower.rsplit('/').next().unwrap_or(lower.as_str());
        match file_name {
            "cargo.toml" => {
                stack.insert("Rust (Cargo)".to_string());
            }
            "package.json" => {
                stack.insert("JavaScript/TypeScript (Node.js / npm)".to_string());
            }
            "tsconfig.json" => {
                stack.insert("TypeScript".to_string());
            }
            "pyproject.toml" | "requirements.txt" | "setup.py" => {
                stack.insert("Python".to_string());
            }
            "go.mod" => {
                stack.insert("Go".to_string());
            }
            "gemfile" => {
                stack.insert("Ruby".to_string());
            }
            "pom.xml" | "build.gradle" | "build.gradle.kts" => {
                stack.insert("Java/Kotlin (JVM)".to_string());
            }
            "composer.json" => {
                stack.insert("PHP".to_string());
            }
            "deno.json" | "deno.jsonc" => {
                stack.insert("Deno".to_string());
            }
            "dockerfile" | "docker-compose.yml" | "docker-compose.yaml" => {
                stack.insert("Docker".to_string());
            }
            _ => {}
        }

        if let Some(ext) = file_name.rsplit_once('.').map(|(_, e)| e) {
            match ext {
                "rs" => {
                    stack.insert("Rust".to_string());
                }
                "ts" | "tsx" => {
                    stack.insert("TypeScript".to_string());
                }
                "js" | "jsx" | "mjs" | "cjs" => {
                    stack.insert("JavaScript".to_string());
                }
                "py" => {
                    stack.insert("Python".to_string());
                }
                "go" => {
                    stack.insert("Go".to_string());
                }
                "svelte" => {
                    stack.insert("Svelte".to_string());
                }
                "vue" => {
                    stack.insert("Vue".to_string());
                }
                "sql" => {
                    stack.insert("SQL".to_string());
                }
                _ => {}
            }
        }
    }
    stack.into_iter().collect()
}

fn extract_layout_highlights(digest: &RepoDigest) -> Vec<String> {
    let mut dirs = BTreeSet::new();
    let mut entrypoints = Vec::new();
    for file in &digest.files {
        if let Some((top, _)) = file.path.split_once('/') {
            dirs.insert(top.to_string());
        }
        let lower = file.path.to_ascii_lowercase();
        let name = lower.rsplit('/').next().unwrap_or(lower.as_str());
        if matches!(
            name,
            "main.rs"
                | "lib.rs"
                | "index.ts"
                | "index.tsx"
                | "index.js"
                | "app.tsx"
                | "app.ts"
                | "app.py"
                | "main.py"
                | "main.go"
                | "server.ts"
                | "server.js"
        ) && entrypoints.len() < 8
        {
            entrypoints.push(file.path.clone());
        }
    }

    let mut out = Vec::new();
    if !dirs.is_empty() {
        let dir_list: Vec<String> = dirs.into_iter().take(12).map(|d| format!("{d}/")).collect();
        out.push(format!("Top-level directories: {}", dir_list.join(", ")));
    }
    if !entrypoints.is_empty() {
        out.push(format!("Entrypoints: {}", entrypoints.join(", ")));
    }
    out
}

fn extract_readme_and_features(digest: &RepoDigest) -> (String, Vec<String>) {
    let readme = digest.files.iter().find(|f| {
        let name = f.path.rsplit('/').next().unwrap_or(&f.path);
        matches!(
            name.to_ascii_lowercase().as_str(),
            "readme.md" | "readme.markdown" | "readme.rst" | "readme"
        )
    });

    let mut overview_lines = Vec::new();
    let mut features = Vec::new();

    if let Some(file) = readme {
        for raw in file.content.lines() {
            let line = raw.trim();
            if line.is_empty()
                || line.starts_with("![")
                || line.starts_with("[![")
                || line.starts_with("```")
            {
                continue;
            }
            if let Some(bullet) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
                let clean = bullet.trim();
                if !clean.is_empty() && features.len() < 10 {
                    features.push(clean.to_string());
                }
                continue;
            }
            if line.starts_with('#') {
                continue;
            }
            if overview_lines.len() < 3 {
                overview_lines.push(line.to_string());
            }
        }
    }

    if features.is_empty() {
        for file in digest.files.iter().take(8) {
            if let Some(summary) = first_doc_line(&file.content) {
                features.push(format!("`{}`: {summary}", file.path));
            }
        }
    }

    (overview_lines.join(" "), features)
}

fn extract_data_flow(digest: &RepoDigest) -> Vec<String> {
    let diagram = build_mermaid_diagram(digest);
    if !diagram.edges.is_empty() {
        let id_to_label: std::collections::BTreeMap<&str, &str> = diagram
            .nodes
            .iter()
            .map(|n| (n.id.as_str(), n.label.as_str()))
            .collect();
        let mut steps = Vec::new();
        for edge in diagram.edges.iter().take(12) {
            if let (Some(from), Some(to)) = (
                id_to_label.get(edge.from.as_str()),
                id_to_label.get(edge.to.as_str()),
            ) {
                steps.push(format!("`{from}` -> `{to}`"));
            }
        }
        return steps;
    }

    digest
        .files
        .iter()
        .take(5)
        .map(|f| format!("`{}` ({} lines)", f.path, f.lines))
        .collect()
}

fn first_doc_line(content: &str) -> Option<String> {
    for raw in content.lines().take(10) {
        let trimmed = raw.trim();
        for prefix in ["//!", "///", "//", "#"] {
            if let Some(rest) = trimmed.strip_prefix(prefix) {
                let clean = rest.trim();
                if !clean.is_empty() {
                    return Some(clean.to_string());
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::IngestedFile;

    fn sample_digest(repository: &str) -> RepoDigest {
        let files = vec![
            IngestedFile {
                path: "README.md".to_string(),
                content: "# Demo App\n\nFast CLI for inspecting logs.\n\n- Filter JSON log streams\n- Export CSV summaries\n".to_string(),
                lines: 6,
                bytes: 95,
                estimated_tokens: 24,
            },
            IngestedFile {
                path: "Cargo.toml".to_string(),
                content: "[package]\nname = \"demo\"\n".to_string(),
                lines: 2,
                bytes: 23,
                estimated_tokens: 6,
            },
            IngestedFile {
                path: "src/main.rs".to_string(),
                content: "//! CLI entrypoint\nmod parser;\nfn main() {}\n".to_string(),
                lines: 3,
                bytes: 44,
                estimated_tokens: 11,
            },
            IngestedFile {
                path: "src/parser.rs".to_string(),
                content: "//! Parses JSON log lines\npub fn parse() {}\n".to_string(),
                lines: 2,
                bytes: 44,
                estimated_tokens: 11,
            },
        ];
        RepoDigest {
            repository: repository.to_string(),
            branch: Some("main".to_string()),
            commit: None,
            subpath: None,
            files_analyzed: files.len(),
            total_bytes: 206,
            estimated_tokens: 52,
            truncated: false,
            summary: "Repository: demo (4 files)".to_string(),
            tree: "README.md\nCargo.toml\nsrc/\n  main.rs\n  parser.rs".to_string(),
            content: String::new(),
            files,
        }
    }

    #[test]
    fn builds_reverse_prompt_with_gitreverse_url_for_github() {
        let digest = sample_digest("octocat/demo-app");
        let report = build_reverse_prompt(&digest);

        assert_eq!(
            report.gitreverse_url.as_deref(),
            Some("https://gitreverse.com/octocat/demo-app")
        );
        assert!(report.stack.iter().any(|s| s.contains("Rust")));
        assert!(
            report
                .key_features
                .contains(&"Filter JSON log streams".to_string())
        );
        assert!(
            report
                .data_flow
                .iter()
                .any(|step| step.contains("src/main.rs") && step.contains("src/parser.rs"))
        );
        assert!(report.prompt.contains("## What the App Does"));
        assert!(report.prompt.contains("## Tech Stack"));
        assert!(report.prompt.contains("## Folder Layout"));
        assert!(report.prompt.contains("## Key Features"));
        assert!(report.prompt.contains("## Core Data Flow"));
        assert!(
            report
                .prompt
                .contains("https://gitreverse.com/octocat/demo-app")
        );
    }

    #[test]
    fn omits_gitreverse_url_for_local_directory() {
        let digest = sample_digest("my-local-repo");
        let report = build_reverse_prompt(&digest);
        assert!(report.gitreverse_url.is_none());
        assert!(!report.prompt.contains("gitreverse.com"));
        assert!(report.prompt.contains("Fast CLI for inspecting logs."));
    }

    #[test]
    fn ignores_non_github_forges_for_gitreverse_url() {
        assert_eq!(
            gitreverse_url_for_repo("https://github.com/BurntSushi/ripgrep").as_deref(),
            Some("https://gitreverse.com/BurntSushi/ripgrep")
        );
        assert_eq!(
            gitreverse_url_for_repo("https://gitlab.com/group/project"),
            None
        );
    }
}

//! `--sessions` AI coding session discovery and search across local
//! Claude Code, Claude Desktop, Codex, Cursor, Antigravity, Pi, Prime Agent,
//! Google AI Studio, and Gemini CLI session logs.

use crate::error::Result;
use crate::fuzzy::FuzzyMatcher;
use crate::security::is_sensitive_path;
use ignore::{WalkBuilder, WalkState};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};

/// Maximum session log file size read into memory (8 MiB).
const MAX_SESSION_FILE_BYTES: usize = 8 * 1024 * 1024;

/// Maximum session log files collected in a single discovery pass.
const MAX_SESSION_FILES: usize = 20_000;

/// Maximum directory traversal depth under each session root.
const MAX_SESSION_DEPTH: usize = 12;

/// Maximum non-fatal traversal warnings retained.
const MAX_SESSION_WARNINGS: usize = 500;

/// Supported local AI coding session providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SessionProvider {
    /// Claude Code (`~/.claude/projects`).
    Claude,
    /// Claude Desktop local agent.
    ClaudeDesktop,
    /// OpenAI Codex (`~/.codex/sessions`).
    Codex,
    /// Cursor IDE.
    Cursor,
    /// Antigravity (`~/.gemini/antigravity/brain`).
    Antigravity,
    /// Pi coding agent.
    Pi,
    /// Prime Agent.
    PrimeAgent,
    /// Google AI Studio.
    #[serde(rename = "aistudio")]
    AiStudio,
    /// Gemini CLI.
    GeminiCli,
}

impl SessionProvider {
    /// Canonical provider ID string.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::ClaudeDesktop => "claude-desktop",
            Self::Codex => "codex",
            Self::Cursor => "cursor",
            Self::Antigravity => "antigravity",
            Self::Pi => "pi",
            Self::PrimeAgent => "prime-agent",
            Self::AiStudio => "aistudio",
            Self::GeminiCli => "gemini-cli",
        }
    }

    /// Human-readable display name.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::ClaudeDesktop => "Claude Desktop local agent",
            Self::Codex => "Codex",
            Self::Cursor => "Cursor",
            Self::Antigravity => "Antigravity",
            Self::Pi => "Pi coding agent",
            Self::PrimeAgent => "Prime Agent",
            Self::AiStudio => "Google AI Studio",
            Self::GeminiCli => "Gemini CLI",
        }
    }

    /// Whether the provider supports native CLI session resume.
    #[must_use]
    pub const fn supports_native_resume(self) -> bool {
        matches!(
            self,
            Self::Claude | Self::Codex | Self::Pi | Self::PrimeAgent
        )
    }

    /// Normalize provider names and aliases (for example `claude_desktop` -> `claude-desktop`,
    /// `ai-studio` -> `aistudio`, `gemini_cli` -> `gemini-cli`).
    #[must_use]
    pub fn from_str_normalized(raw: &str) -> Option<Self> {
        let normalized = raw.trim().to_ascii_lowercase().replace('_', "-");
        match normalized.as_str() {
            "claude" | "claude-code" => Some(Self::Claude),
            "claude-desktop" => Some(Self::ClaudeDesktop),
            "codex" => Some(Self::Codex),
            "cursor" => Some(Self::Cursor),
            "antigravity" => Some(Self::Antigravity),
            "pi" | "pi-agent" => Some(Self::Pi),
            "prime-agent" | "prime" => Some(Self::PrimeAgent),
            "aistudio" | "ai-studio" | "google-ai-studio" => Some(Self::AiStudio),
            "gemini-cli" | "gemini" => Some(Self::GeminiCli),
            _ => None,
        }
    }

    /// Infer the provider from a session file or root path.
    #[must_use]
    pub fn infer_from_path(path: &Path) -> Option<Self> {
        let lower = path.to_string_lossy().to_ascii_lowercase();
        if lower.contains("antigravity") {
            Some(Self::Antigravity)
        } else if lower.contains("claude-desktop") || lower.contains("local-agent-mode-sessions") {
            Some(Self::ClaudeDesktop)
        } else if lower.contains(".claude") || lower.contains("claude") {
            Some(Self::Claude)
        } else if lower.contains(".codex") || lower.contains("codex") {
            Some(Self::Codex)
        } else if lower.contains(".cursor") || lower.contains("cursor") {
            Some(Self::Cursor)
        } else if lower.contains("prime-agent") || lower.contains(".prime") {
            Some(Self::PrimeAgent)
        } else if lower.contains("aistudio") || lower.contains("ai-studio") {
            Some(Self::AiStudio)
        } else if lower.contains("gemini-cli")
            || lower.contains(".gemini/tmp")
            || lower.contains(r".gemini\tmp")
        {
            Some(Self::GeminiCli)
        } else if lower.contains(".pi") || lower.contains("pi-agent") {
            Some(Self::Pi)
        } else {
            None
        }
    }

    /// All 9 supported providers in canonical order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[
            Self::Claude,
            Self::ClaudeDesktop,
            Self::Codex,
            Self::Cursor,
            Self::Antigravity,
            Self::Pi,
            Self::PrimeAgent,
            Self::AiStudio,
            Self::GeminiCli,
        ]
    }
}

/// Traversal policy for AI session log discovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionWalkPolicy {
    /// Include hidden directories such as `.claude`, `.codex`, `.gemini`.
    pub include_hidden: bool,
    /// Ignore `.gitignore` rules inside session directories.
    pub respect_gitignore: bool,
    /// Missing session roots produce empty results instead of fatal errors.
    pub missing_root_is_empty_not_error: bool,
    /// Sort discovered session paths deterministically.
    pub deterministic_path_sort: bool,
}

impl Default for SessionWalkPolicy {
    fn default() -> Self {
        Self {
            include_hidden: true,
            respect_gitignore: false,
            missing_root_is_empty_not_error: true,
            deterministic_path_sort: true,
        }
    }
}

/// Non-fatal warning stage during session discovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarningStage {
    /// Inspecting a configured session root.
    InspectRoot,
    /// Reading file metadata.
    ReadMetadata,
    /// Traversing a subdirectory.
    Traverse,
}

/// Non-fatal warning emitted while discovering or reading session logs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionWarning {
    /// Pipeline stage where the warning occurred.
    pub stage: WarningStage,
    /// Path associated with the warning.
    pub path: PathBuf,
    /// Human-readable diagnostic message.
    pub message: String,
}

/// A configured session root paired with an optional explicit provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRoot {
    /// Directory or file root to scan.
    pub path: PathBuf,
    /// Optional explicit provider override; inferred from path if `None`.
    pub provider: Option<SessionProvider>,
}

/// Discovered session log file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredSessionFile {
    /// Detected or configured provider.
    pub provider: Option<SessionProvider>,
    /// Full path to the session log file.
    pub path: PathBuf,
}

/// Configuration for `--sessions` search.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSearchConfig {
    /// Explicit session roots to scan. When `None`, uses [`default_session_roots()`].
    pub roots: Option<Vec<SessionRoot>>,
    /// Optional provider filter.
    pub providers: Option<Vec<SessionProvider>>,
    /// Traversal policy.
    pub walk_policy: SessionWalkPolicy,
    /// Maximum number of search results to return.
    pub limit: usize,
}

impl Default for SessionSearchConfig {
    fn default() -> Self {
        Self {
            roots: None,
            providers: None,
            walk_policy: SessionWalkPolicy::default(),
            limit: 25,
        }
    }
}

/// Single AI session search match.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionSearchResult {
    /// Canonical provider ID (for example `"claude"`, `"antigravity"`).
    pub provider_id: String,
    /// Human-readable provider display name.
    pub display_name: String,
    /// Whether native CLI resume is supported.
    pub supports_native_resume: bool,
    /// Derived session identifier (file stem or parent conversation folder).
    pub session_id: String,
    /// Path to the session log file.
    pub path: PathBuf,
    /// Relevance score.
    pub score: u32,
    /// Matching snippet from the session transcript.
    pub snippet: String,
}

/// Full `--sessions` search report including non-fatal warnings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionSearchReport {
    /// Matched sessions sorted by descending score then path.
    pub results: Vec<SessionSearchResult>,
    /// Non-fatal warnings encountered during discovery.
    pub warnings: Vec<SessionWarning>,
}

/// Return the default local AI session roots for the current user's home directory.
#[must_use]
pub fn default_session_roots() -> Vec<SessionRoot> {
    let Some(home) = user_home_dir() else {
        return Vec::new();
    };

    let mut roots = vec![
        SessionRoot {
            path: home.join(".claude").join("projects"),
            provider: Some(SessionProvider::Claude),
        },
        SessionRoot {
            path: home.join(".codex").join("sessions"),
            provider: Some(SessionProvider::Codex),
        },
        SessionRoot {
            path: home.join(".cursor"),
            provider: Some(SessionProvider::Cursor),
        },
        SessionRoot {
            path: home.join(".gemini").join("antigravity").join("brain"),
            provider: Some(SessionProvider::Antigravity),
        },
        SessionRoot {
            path: home.join(".pi").join("agent").join("sessions"),
            provider: Some(SessionProvider::Pi),
        },
        SessionRoot {
            path: home.join(".prime").join("sessions"),
            provider: Some(SessionProvider::PrimeAgent),
        },
        SessionRoot {
            path: home.join(".aistudio"),
            provider: Some(SessionProvider::AiStudio),
        },
        SessionRoot {
            path: home.join(".gemini").join("tmp"),
            provider: Some(SessionProvider::GeminiCli),
        },
    ];

    if let Some(app_data) = app_data_dir(&home) {
        roots.push(SessionRoot {
            path: app_data.join("Claude").join("local-agent-mode-sessions"),
            provider: Some(SessionProvider::ClaudeDesktop),
        });
        roots.push(SessionRoot {
            path: app_data
                .join("Cursor")
                .join("User")
                .join("workspaceStorage"),
            provider: Some(SessionProvider::Cursor),
        });
    }

    roots
}

/// Discover session files under `roots` according to `policy`.
///
/// Missing roots produce empty results and zero fatal errors when
/// `policy.missing_root_is_empty_not_error` is `true`.
#[must_use]
pub fn discover_session_files(
    roots: &[SessionRoot],
    policy: &SessionWalkPolicy,
) -> (Vec<DiscoveredSessionFile>, Vec<SessionWarning>) {
    let mut discovered = Vec::new();
    let mut warnings = Vec::new();

    for root in roots {
        if is_sensitive_path(&root.path) {
            continue;
        }

        match std::fs::metadata(&root.path) {
            Ok(meta) => {
                if meta.is_file() {
                    if is_session_log_file(&root.path) {
                        discovered.push(DiscoveredSessionFile {
                            provider: root
                                .provider
                                .or_else(|| SessionProvider::infer_from_path(&root.path)),
                            path: root.path.clone(),
                        });
                    }
                    continue;
                }
            }
            Err(err) => {
                if err.kind() == std::io::ErrorKind::NotFound
                    && policy.missing_root_is_empty_not_error
                {
                    continue;
                }
                warnings.push(SessionWarning {
                    stage: WarningStage::InspectRoot,
                    path: root.path.clone(),
                    message: err.to_string(),
                });
                continue;
            }
        }

        let (file_tx, file_rx) = mpsc::channel::<PathBuf>();
        let (warn_tx, warn_rx) = mpsc::channel::<SessionWarning>();
        let file_count = Arc::new(AtomicUsize::new(discovered.len()));
        let warn_count = Arc::new(AtomicUsize::new(warnings.len()));

        let mut builder = WalkBuilder::new(&root.path);
        builder
            .hidden(!policy.include_hidden)
            .follow_links(false)
            .max_depth(Some(MAX_SESSION_DEPTH))
            .git_ignore(policy.respect_gitignore)
            .git_global(policy.respect_gitignore)
            .git_exclude(policy.respect_gitignore)
            .ignore(policy.respect_gitignore)
            .parents(policy.respect_gitignore)
            .filter_entry(|entry| !is_sensitive_path(entry.path()));

        builder.build_parallel().run(|| {
            let f_tx = file_tx.clone();
            let w_tx = warn_tx.clone();
            let file_count = Arc::clone(&file_count);
            let warn_count = Arc::clone(&warn_count);
            Box::new(move |entry_res| {
                if file_count.load(Ordering::Relaxed) >= MAX_SESSION_FILES {
                    return WalkState::Quit;
                }
                match entry_res {
                    Ok(entry) => {
                        let path = entry.path();
                        if is_sensitive_path(path) {
                            return WalkState::Skip;
                        }
                        if entry.file_type().is_some_and(|ft| ft.is_file())
                            && is_session_log_file(path)
                        {
                            if file_count.fetch_add(1, Ordering::Relaxed) >= MAX_SESSION_FILES {
                                return WalkState::Quit;
                            }
                            let _ = f_tx.send(path.to_path_buf());
                        }
                        WalkState::Continue
                    }
                    Err(err) => {
                        if warn_count.fetch_add(1, Ordering::Relaxed) < MAX_SESSION_WARNINGS {
                            let _ = w_tx.send(SessionWarning {
                                stage: WarningStage::Traverse,
                                path: root.path.clone(),
                                message: err.to_string(),
                            });
                        }
                        WalkState::Continue
                    }
                }
            })
        });

        drop(file_tx);
        drop(warn_tx);

        for path in file_rx {
            let provider = root
                .provider
                .or_else(|| SessionProvider::infer_from_path(&path));
            discovered.push(DiscoveredSessionFile { provider, path });
        }
        warnings.extend(warn_rx);
    }

    if policy.deterministic_path_sort {
        discovered.sort_by(|a, b| a.path.cmp(&b.path));
        discovered.dedup_by(|a, b| a.path == b.path);
    }

    (discovered, warnings)
}

/// Search discovered AI coding sessions for `query`.
///
/// An empty query lists recent/discovered sessions deterministically without erroring.
pub fn search_sessions(query: &str, config: &SessionSearchConfig) -> Result<SessionSearchReport> {
    let roots = config.roots.clone().unwrap_or_else(default_session_roots);
    let (files, mut warnings) = discover_session_files(&roots, &config.walk_policy);

    let trimmed = query.trim();
    let query_lower = trimmed.to_lowercase();
    let mut fuzzy = FuzzyMatcher::new();
    let mut results = Vec::new();

    for entry in files {
        let Some(provider) = entry.provider else {
            continue;
        };
        if let Some(allowed) = &config.providers
            && !allowed.contains(&provider)
        {
            continue;
        }

        let content = match read_bounded_utf8(&entry.path, MAX_SESSION_FILE_BYTES) {
            Ok(Some(text)) => text,
            Ok(None) => {
                if warnings.len() < MAX_SESSION_WARNINGS {
                    warnings.push(SessionWarning {
                        stage: WarningStage::ReadMetadata,
                        path: entry.path.clone(),
                        message: format!(
                            "skipped session file exceeding {MAX_SESSION_FILE_BYTES} byte cap"
                        ),
                    });
                }
                continue;
            }
            Err(err) => {
                if warnings.len() < MAX_SESSION_WARNINGS {
                    warnings.push(SessionWarning {
                        stage: WarningStage::ReadMetadata,
                        path: entry.path.clone(),
                        message: err.to_string(),
                    });
                }
                continue;
            }
        };

        let extracted = extract_session_text(&content);
        let path_str = entry.path.to_string_lossy();

        let score = if trimmed.is_empty() {
            Some(1)
        } else {
            let mut best_score = fuzzy.score_text(trimmed, &path_str);
            for line in extracted.lines() {
                let line_lower = line.to_lowercase();
                if line_lower.contains(&query_lower) {
                    best_score = Some(best_score.unwrap_or(0).max(1_000));
                    break;
                }
                if let Some(s) = fuzzy.score_text(trimmed, line) {
                    best_score = Some(best_score.unwrap_or(0).max(s));
                }
            }
            best_score
        };

        let Some(score) = score else {
            continue;
        };

        let snippet = find_session_snippet(&extracted, &query_lower);
        let session_id = derive_session_id(&entry.path);

        results.push(SessionSearchResult {
            provider_id: provider.id().to_string(),
            display_name: provider.display_name().to_string(),
            supports_native_resume: provider.supports_native_resume(),
            session_id,
            path: entry.path,
            score,
            snippet,
        });
    }

    results.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.path.cmp(&b.path)));
    results.truncate(config.limit);

    Ok(SessionSearchReport { results, warnings })
}

fn is_session_log_file(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("jsonl" | "json" | "md" | "txt")
    )
}

fn derive_session_id(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if stem == "transcript" {
        // e.g., `.gemini/antigravity/brain/conv-001/.system_generated/logs/transcript.jsonl`
        for ancestor in path.ancestors() {
            if let Some(name) = ancestor.file_name().and_then(|n| n.to_str())
                && name != "logs"
                && name != ".system_generated"
                && name != "transcript.jsonl"
            {
                return name.to_string();
            }
        }
    }
    stem
}

fn extract_session_text(raw: &str) -> String {
    let mut out = String::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('{')
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed)
        {
            collect_json_strings(&val, &mut out);
            out.push('\n');
            continue;
        }
        out.push_str(trimmed);
        out.push('\n');
    }
    out
}

fn collect_json_strings(val: &serde_json::Value, out: &mut String) {
    match val {
        serde_json::Value::String(s) => {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push(' ');
            }
            out.push_str(s);
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                collect_json_strings(item, out);
            }
        }
        serde_json::Value::Object(map) => {
            for key in [
                "content", "text", "message", "prompt", "response", "parts", "title",
            ] {
                if let Some(v) = map.get(key) {
                    collect_json_strings(v, out);
                }
            }
        }
        _ => {}
    }
}

fn read_bounded_utf8(path: &Path, max_bytes: usize) -> std::io::Result<Option<String>> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > max_bytes as u64 {
        return Ok(None);
    }
    let file = std::fs::File::open(path)?;
    let mut bytes = Vec::new();
    let cap = (max_bytes as u64).saturating_add(1);
    file.take(cap).read_to_end(&mut bytes)?;
    if bytes.len() > max_bytes {
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

fn find_session_snippet(extracted: &str, query_lower: &str) -> String {
    if !query_lower.is_empty() {
        for line in extracted.lines() {
            if line.to_lowercase().contains(query_lower) {
                return line.chars().take(200).collect();
            }
        }
    }
    extracted
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .chars()
        .take(200)
        .collect()
}

fn user_home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn app_data_dir(home: &Path) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| Some(home.join("AppData").join("Roaming")))
    }
    #[cfg(target_os = "macos")]
    {
        Some(home.join("Library").join("Application Support"))
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| Some(home.join(".config")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn parity_provider_aliases_and_metadata_match_fixture() {
        assert_eq!(
            SessionProvider::from_str_normalized("claude_desktop"),
            Some(SessionProvider::ClaudeDesktop)
        );
        assert_eq!(
            SessionProvider::from_str_normalized("ai-studio"),
            Some(SessionProvider::AiStudio)
        );
        assert_eq!(
            SessionProvider::from_str_normalized("gemini_cli"),
            Some(SessionProvider::GeminiCli)
        );

        assert_eq!(SessionProvider::Claude.id(), "claude");
        assert_eq!(SessionProvider::Claude.display_name(), "Claude Code");
        assert!(SessionProvider::Claude.supports_native_resume());

        assert_eq!(SessionProvider::Antigravity.id(), "antigravity");
        assert_eq!(SessionProvider::Antigravity.display_name(), "Antigravity");
        assert!(!SessionProvider::Antigravity.supports_native_resume());

        assert_eq!(SessionProvider::all().len(), 9);
    }

    #[test]
    fn parity_missing_roots_return_empty_with_zero_fatal_errors() {
        let missing = SessionRoot {
            path: PathBuf::from("/definitely/nonexistent/beast_search_sessions_root_12345"),
            provider: Some(SessionProvider::Claude),
        };
        let config = SessionSearchConfig {
            roots: Some(vec![missing]),
            ..Default::default()
        };
        let report = search_sessions("rust migration", &config).unwrap();
        assert!(report.results.is_empty());
        assert!(report.warnings.is_empty());
    }

    #[test]
    fn parity_discovers_and_searches_mock_claude_codex_and_antigravity_sessions() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        let claude_file = root.join(".claude/projects/demo/session-001.jsonl");
        let codex_file = root.join(".codex/sessions/2026/12/rollout-001.jsonl");
        let agy_file =
            root.join(".gemini/antigravity/brain/conv-001/.system_generated/logs/transcript.jsonl");

        std::fs::create_dir_all(claude_file.parent().unwrap()).unwrap();
        std::fs::create_dir_all(codex_file.parent().unwrap()).unwrap();
        std::fs::create_dir_all(agy_file.parent().unwrap()).unwrap();

        std::fs::write(
            &claude_file,
            r#"{"role":"user","content":"Plan the rust migration for bs-local"}"#,
        )
        .unwrap();
        std::fs::write(
            &codex_file,
            r#"{"role":"assistant","text":"Completed rust migration benchmarks"}"#,
        )
        .unwrap();
        std::fs::write(
            &agy_file,
            r#"{"message":"Antigravity transcript: rust migration verified"}"#,
        )
        .unwrap();

        let config = SessionSearchConfig {
            roots: Some(vec![SessionRoot {
                path: root.to_path_buf(),
                provider: None,
            }]),
            walk_policy: SessionWalkPolicy::default(),
            providers: None,
            limit: 10,
        };

        let report = search_sessions("rust migration", &config).unwrap();
        assert_eq!(report.results.len(), 3);
        assert!(report.warnings.is_empty());

        let provider_ids: Vec<&str> = report
            .results
            .iter()
            .map(|r| r.provider_id.as_str())
            .collect();
        assert!(provider_ids.contains(&"claude"));
        assert!(provider_ids.contains(&"codex"));
        assert!(provider_ids.contains(&"antigravity"));
    }
}

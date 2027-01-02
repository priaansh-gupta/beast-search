#![forbid(unsafe_code)]
//! Auto-registration of `bs mcp` in local MCP client config files.

use std::fmt;
use std::path::{Path, PathBuf};

use bs_core::error::{BeastError, Result};
pub(crate) use bs_core::fs_atomic::{atomic_write_utf8, atomic_write_with_backup};
use serde_json::{Map, Value, json};

use crate::cli::McpModeArg;

const EMBEDDED_PLUGIN_JSON: &str = include_str!("../../../plugin.json");
const EMBEDDED_RULES_MD: &str = include_str!("../../../rules/beast-search.md");
const EMBEDDED_HOOKS_JSON: &str = include_str!("../../../hooks/hooks.json");
const EMBEDDED_SKILL_FILES: &[(&str, &str)] = &[
    (
        "SKILL.md",
        include_str!("../../../skills/beast-search/SKILL.md"),
    ),
    (
        "references/academia-security.md",
        include_str!("../../../skills/beast-search/references/academia-security.md"),
    ),
    (
        "references/auth-safety.md",
        include_str!("../../../skills/beast-search/references/auth-safety.md"),
    ),
    (
        "references/business-life.md",
        include_str!("../../../skills/beast-search/references/business-life.md"),
    ),
    (
        "references/dev-design-audit.md",
        include_str!("../../../skills/beast-search/references/dev-design-audit.md"),
    ),
    (
        "references/local-analytics.md",
        include_str!("../../../skills/beast-search/references/local-analytics.md"),
    ),
    (
        "references/research-web.md",
        include_str!("../../../skills/beast-search/references/research-web.md"),
    ),
    (
        "references/social-media-news.md",
        include_str!("../../../skills/beast-search/references/social-media-news.md"),
    ),
];

/// Start marker wrapping the managed VS Code Copilot instruction block.
pub(crate) const COPILOT_MARKER_START: &str = "<!-- beast-search:start -->";
/// End marker wrapping the managed VS Code Copilot instruction block.
pub(crate) const COPILOT_MARKER_END: &str = "<!-- beast-search:end -->";

/// Supported MCP/plugin host applications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpClient {
    /// Antigravity full plugin bundle (`~/.gemini/config/plugins/beast-search/`).
    Antigravity,
    /// Claude Desktop / Claude (`~/.claude.json`, `mcpServers`).
    Claude,
    /// Claude Code (`~/.claude/settings.json`, `mcpServers`).
    ClaudeCode,
    /// Claude Desktop (`claude_desktop_config.json`, `mcpServers`).
    ClaudeDesktop,
    /// Cursor IDE (`~/.cursor/mcp.json`, `mcpServers`).
    Cursor,
    /// OpenAI Codex CLI (`~/.codex/config.toml`).
    Codex,
    /// Google Gemini CLI (`~/.gemini/settings.json`, `mcpServers`).
    Gemini,
    /// VS Code Copilot (`servers`).
    Vscode,
    /// Windsurf IDE (`~/.codeium/windsurf/mcp_config.json`, `mcpServers`).
    Windsurf,
    /// Cline VS Code extension (`cline_mcp_settings.json`, `mcpServers`).
    Cline,
    /// Zed Editor (`settings.json`, `context_servers`).
    Zed,
    /// OpenCode CLI (`~/.config/opencode/opencode.json`, `mcp`).
    Opencode,
}

impl McpClient {
    /// All supported MCP/plugin clients in canonical display order.
    pub const ALL: [Self; 12] = [
        Self::Antigravity,
        Self::Claude,
        Self::ClaudeCode,
        Self::ClaudeDesktop,
        Self::Cursor,
        Self::Codex,
        Self::Gemini,
        Self::Vscode,
        Self::Windsurf,
        Self::Cline,
        Self::Zed,
        Self::Opencode,
    ];

    /// The coding IDEs/clients presented in the interactive `bs install` wizard.
    pub const INTERACTIVE_CLIENTS: [Self; 12] = Self::ALL;
}

impl fmt::Display for McpClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Antigravity => f.write_str("antigravity"),
            Self::Claude => f.write_str("claude"),
            Self::ClaudeCode => f.write_str("claude-code"),
            Self::ClaudeDesktop => f.write_str("claude-desktop"),
            Self::Cursor => f.write_str("cursor"),
            Self::Codex => f.write_str("codex"),
            Self::Gemini => f.write_str("gemini"),
            Self::Vscode => f.write_str("vscode"),
            Self::Windsurf => f.write_str("windsurf"),
            Self::Cline => f.write_str("cline"),
            Self::Zed => f.write_str("zed"),
            Self::Opencode => f.write_str("opencode"),
        }
    }
}

/// Outcome for one client configuration target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallReport {
    /// Target client name.
    pub client: McpClient,
    /// Config file or plugin directory targeted.
    pub path: PathBuf,
    /// `true` when the file was written (`false` on `--dry-run`).
    pub written: bool,
}

/// Resolves the preferred direct native `bs.exe` / `bs` binary path for MCP host configs.
///
/// Strips Windows verbatim prefixes (`\\?\`) and avoids `.cmd` / `.bat` / `.ps1` shims
/// whenever a direct native binary exists nearby or in `~/.cache/beast-search/v<version>/`.
pub fn resolve_native_binary_path() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    Ok(normalize_native_binary_path(
        &exe,
        resolve_home_dir().as_deref(),
    ))
}

/// Deterministic helper for [`resolve_native_binary_path`] supporting temp-dir testing.
#[must_use]
pub fn normalize_native_binary_path(exe: &Path, home: Option<&Path>) -> PathBuf {
    let cleaned = strip_windows_verbatim_prefix(exe);
    let is_shim = cleaned
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| {
            e.eq_ignore_ascii_case("cmd")
                || e.eq_ignore_ascii_case("bat")
                || e.eq_ignore_ascii_case("ps1")
        });
    if !is_shim {
        return cleaned;
    }

    let bin_name = if cfg!(windows) { "bs.exe" } else { "bs" };
    if let Some(parent) = cleaned.parent() {
        let sibling = parent.join(bin_name);
        if sibling.is_file() {
            return strip_windows_verbatim_prefix(&sibling);
        }
    }
    if let Some(home_dir) = home {
        let cached = home_dir
            .join(".cache")
            .join("beast-search")
            .join(format!("v{}", env!("CARGO_PKG_VERSION")))
            .join(bin_name);
        if cached.is_file() {
            return strip_windows_verbatim_prefix(&cached);
        }
    }
    cleaned
}

fn strip_outer_quotes(raw: &str) -> &str {
    let bytes = raw.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''))
    {
        &raw[1..raw.len() - 1]
    } else {
        raw
    }
}

fn strip_windows_verbatim_prefix(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    let unquoted = strip_outer_quotes(s.trim());
    if let Some(rest) = unquoted.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = unquoted.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        PathBuf::from(unquoted)
    }
}

/// Registers `bs mcp` for `target` (or all detected clients when `None`).
///
/// Optional `home_override` and `appdata_override` allow deterministic unit testing
/// inside temporary directories.
///
/// # Examples
///
/// ```
/// use bs_cli::install_mcp::{McpClient, install_mcp_configs};
/// use bs_cli::cli::McpModeArg;
///
/// let tmp = tempfile::tempdir().unwrap();
/// let reports = install_mcp_configs(
///     Some(McpClient::Cursor),
///     std::path::Path::new("/usr/local/bin/bs"),
///     McpModeArg::Lean,
///     false,
///     Some(tmp.path()),
///     Some(tmp.path()),
/// ).unwrap();
/// assert_eq!(reports.len(), 1);
/// assert!(reports[0].written);
/// assert!(reports[0].path.exists());
/// ```
pub fn install_mcp_configs(
    target: Option<McpClient>,
    binary_path: &Path,
    mode: McpModeArg,
    dry_run: bool,
    home_override: Option<&Path>,
    appdata_override: Option<&Path>,
) -> Result<Vec<InstallReport>> {
    let home = home_override
        .map(PathBuf::from)
        .or_else(resolve_home_dir)
        .ok_or_else(|| BeastError::Config("could not determine user home directory".to_string()))?;
    let appdata = appdata_override
        .map(PathBuf::from)
        .or_else(resolve_appdata_dir)
        .unwrap_or_else(|| home.clone());

    let clients: Vec<McpClient> = match target {
        Some(c) => vec![c],
        None => detect_clients(&home, &appdata),
    };

    install_mcp_configs_for_clients(
        &clients,
        binary_path,
        mode,
        &[],
        dry_run,
        Some(&home),
        Some(&appdata),
    )
}

/// Registers `bs mcp` for an explicit list of `clients` with optional custom `tools`.
pub fn install_mcp_configs_for_clients(
    clients: &[McpClient],
    binary_path: &Path,
    mode: McpModeArg,
    tools: &[String],
    dry_run: bool,
    home_override: Option<&Path>,
    appdata_override: Option<&Path>,
) -> Result<Vec<InstallReport>> {
    let home = home_override
        .map(PathBuf::from)
        .or_else(resolve_home_dir)
        .ok_or_else(|| BeastError::Config("could not determine user home directory".to_string()))?;
    let appdata = appdata_override
        .map(PathBuf::from)
        .or_else(resolve_appdata_dir)
        .unwrap_or_else(|| home.clone());

    let clean_bin = normalize_native_binary_path(binary_path, Some(&home));
    if mode != McpModeArg::Lean || !tools.is_empty() {
        eprintln!(
            "warning: --mode/--tools are deprecated in v0.5.0; registering unified `bs_run` (`bs mcp`)."
        );
    }
    let args: Vec<&str> = vec!["mcp"];

    let mut reports = Vec::with_capacity(clients.len());
    for &client in clients {
        let path = client_config_path(client, &home, &appdata);
        if !dry_run {
            match client {
                McpClient::Antigravity => write_antigravity_plugin(&path, &clean_bin, &args)?,
                McpClient::ClaudeCode => {
                    write_json_config(&path, "mcpServers", &clean_bin, &args)?;
                    write_claude_code_hooks(&path, &clean_bin)?;
                }
                McpClient::Codex => {
                    write_codex_toml(&path, &clean_bin, &args)?;
                    write_codex_hooks(&path, &clean_bin)?;
                }
                McpClient::Cursor => {
                    write_json_config(&path, "mcpServers", &clean_bin, &args)?;
                    let cursor_hooks_path = home.join(".cursor").join("hooks.json");
                    write_cursor_hooks(&cursor_hooks_path, &clean_bin)?;
                }
                McpClient::Gemini => {
                    write_json_config(&path, "mcpServers", &clean_bin, &args)?;
                    write_gemini_before_tool_hook(&path, &clean_bin)?;
                }
                McpClient::Vscode => {
                    write_json_config(&path, "servers", &clean_bin, &args)?;
                    let copilot_path = copilot_instructions_path(&home);
                    upsert_copilot_instructions(&copilot_path)?;
                }
                McpClient::Zed => write_json_config(&path, "context_servers", &clean_bin, &args)?,
                McpClient::Opencode => {
                    write_opencode_json(&path, &clean_bin, &args)?;
                    write_opencode_hooks(&path, &clean_bin)?;
                }
                _ => write_json_config(&path, "mcpServers", &clean_bin, &args)?,
            }
        }
        reports.push(InstallReport {
            client,
            path,
            written: !dry_run,
        });
    }
    Ok(reports)
}

/// Inspects all supported interactive clients, returning `(client, config_path, is_detected)`.
///
/// Uses strict installation checks so empty parent directories (or `~` itself) never cause
/// false-positive detections.
pub fn inspect_interactive_clients(
    home_override: Option<&Path>,
    appdata_override: Option<&Path>,
) -> Result<Vec<(McpClient, PathBuf, bool)>> {
    let home = home_override
        .map(PathBuf::from)
        .or_else(resolve_home_dir)
        .ok_or_else(|| BeastError::Config("could not determine user home directory".to_string()))?;
    let appdata = appdata_override
        .map(PathBuf::from)
        .or_else(resolve_appdata_dir)
        .unwrap_or_else(|| home.clone());

    Ok(McpClient::INTERACTIVE_CLIENTS
        .into_iter()
        .map(|client| {
            let path = client_config_path(client, &home, &appdata);
            let detected = is_client_installed(client, &home, &appdata);
            (client, path, detected)
        })
        .collect())
}

fn detect_clients(home: &Path, appdata: &Path) -> Vec<McpClient> {
    McpClient::ALL
        .into_iter()
        .filter(|&c| is_client_installed(c, home, appdata))
        .collect()
}

/// Tightened per-client installation probe avoiding empty-parent and `~` false positives.
#[must_use]
pub fn is_client_installed(client: McpClient, home: &Path, appdata: &Path) -> bool {
    let cfg_path = client_config_path(client, home, appdata);
    match client {
        McpClient::Antigravity => {
            cfg_path.join("plugin.json").is_file()
                || cfg_path.join("mcp_config.json").is_file()
                || is_non_empty_dir(&home.join(".gemini").join("config").join("plugins"))
                || is_non_empty_dir(&home.join(".gemini").join("antigravity"))
                || home
                    .join(".gemini")
                    .join("config")
                    .join("mcp_config.json")
                    .is_file()
        }
        McpClient::Claude => cfg_path.is_file(),
        McpClient::ClaudeCode => {
            cfg_path.is_file() || cfg_path.parent().is_some_and(is_non_empty_dir)
        }
        McpClient::ClaudeDesktop => {
            cfg_path.is_file() || cfg_path.parent().is_some_and(is_non_empty_dir)
        }
        McpClient::Cursor => cfg_path.is_file() || cfg_path.parent().is_some_and(is_non_empty_dir),
        McpClient::Codex => cfg_path.is_file() || cfg_path.parent().is_some_and(is_non_empty_dir),
        McpClient::Gemini => {
            let gemini_dir = home.join(".gemini");
            cfg_path.is_file()
                || gemini_dir.join("GEMINI.md").is_file()
                || gemini_dir.join("oauth_creds.json").is_file()
                || gemini_dir.join("google_accounts.json").is_file()
        }
        McpClient::Vscode => {
            cfg_path.is_file()
                || cfg_path
                    .parent()
                    .is_some_and(|user_dir| user_dir.join("settings.json").is_file())
        }
        McpClient::Windsurf => {
            cfg_path.is_file() || cfg_path.parent().is_some_and(is_non_empty_dir)
        }
        McpClient::Cline => {
            cfg_path.is_file()
                || cfg_path
                    .parent()
                    .and_then(Path::parent)
                    .is_some_and(is_non_empty_dir)
        }
        McpClient::Zed => cfg_path.is_file() || cfg_path.parent().is_some_and(is_non_empty_dir),
        McpClient::Opencode => {
            cfg_path.is_file() || cfg_path.parent().is_some_and(is_non_empty_dir)
        }
    }
}

fn is_non_empty_dir(path: &Path) -> bool {
    path.is_dir()
        && std::fs::read_dir(path)
            .ok()
            .is_some_and(|mut it| it.next().is_some())
}

pub(crate) fn json_top_key(client: McpClient) -> Option<&'static str> {
    match client {
        McpClient::Vscode => Some("servers"),
        McpClient::Zed => Some("context_servers"),
        McpClient::Opencode => Some("mcp"),
        McpClient::Codex => None,
        McpClient::Antigravity => Some("mcpServers"),
        _ => Some("mcpServers"),
    }
}

pub(crate) fn client_config_path(client: McpClient, home: &Path, appdata: &Path) -> PathBuf {
    match client {
        McpClient::Antigravity => home
            .join(".gemini")
            .join("config")
            .join("plugins")
            .join("beast-search"),
        McpClient::Claude => home.join(".claude.json"),
        McpClient::ClaudeCode => home.join(".claude").join("settings.json"),
        McpClient::ClaudeDesktop => {
            if cfg!(windows) {
                appdata.join("Claude").join("claude_desktop_config.json")
            } else if cfg!(target_os = "macos") {
                home.join("Library")
                    .join("Application Support")
                    .join("Claude")
                    .join("claude_desktop_config.json")
            } else {
                home.join(".config")
                    .join("Claude")
                    .join("claude_desktop_config.json")
            }
        }
        McpClient::Cursor => home.join(".cursor").join("mcp.json"),
        McpClient::Codex => home.join(".codex").join("config.toml"),
        McpClient::Gemini => home.join(".gemini").join("settings.json"),
        McpClient::Vscode => {
            if cfg!(windows) {
                appdata.join("Code").join("User").join("mcp.json")
            } else if cfg!(target_os = "macos") {
                home.join("Library")
                    .join("Application Support")
                    .join("Code")
                    .join("User")
                    .join("mcp.json")
            } else {
                home.join(".config")
                    .join("Code")
                    .join("User")
                    .join("mcp.json")
            }
        }
        McpClient::Windsurf => home
            .join(".codeium")
            .join("windsurf")
            .join("mcp_config.json"),
        McpClient::Cline => {
            let user_dir = if cfg!(windows) {
                appdata.join("Code").join("User")
            } else if cfg!(target_os = "macos") {
                home.join("Library")
                    .join("Application Support")
                    .join("Code")
                    .join("User")
            } else {
                home.join(".config").join("Code").join("User")
            };
            user_dir
                .join("globalStorage")
                .join("saoudrizwan.claude-dev")
                .join("settings")
                .join("cline_mcp_settings.json")
        }
        McpClient::Zed => {
            if cfg!(windows) {
                appdata.join("Zed").join("settings.json")
            } else {
                home.join(".config").join("zed").join("settings.json")
            }
        }
        McpClient::Opencode => home.join(".config").join("opencode").join("opencode.json"),
    }
}

/// Returns `true` when interactive terminal prompts are safe to run.
///
/// Always returns `false` when `--yes` / `--non-interactive` is passed or when either
/// `stdin` or `stdout` is not a TTY (CI, pipes, or agent invocations).
#[must_use]
pub fn should_run_interactive(yes_flag: bool, non_interactive_flag: bool) -> bool {
    use std::io::IsTerminal;
    !yes_flag
        && !non_interactive_flag
        && std::io::stdin().is_terminal()
        && std::io::stdout().is_terminal()
}

/// Returns a copy-paste JSON `mcpServers` config snippet for CLI-only / manual setups.
#[must_use]
pub fn cli_only_snippet(binary_path: &Path, _mode: McpModeArg, _tools: &[String]) -> String {
    let clean_bin = normalize_native_binary_path(binary_path, resolve_home_dir().as_deref());
    let args: Vec<&str> = vec!["mcp"];
    let snippet = json!({
        "mcpServers": {
            "beast-search": {
                "command": clean_bin.to_string_lossy(),
                "args": args
            }
        }
    });
    serde_json::to_string_pretty(&snippet).unwrap_or_default()
}

/// Friendly CLI-only guidance shown when zero supported IDEs are auto-detected.
#[must_use]
pub fn format_zero_ide_guidance(binary_path: &Path, mode: McpModeArg, tools: &[String]) -> String {
    let snippet = cli_only_snippet(binary_path, mode, tools);
    format!(
        "No supported IDEs auto-detected — CLI-only mode works out of the box [0 MB].\n\
         Why ON: you can still run `bs search`, `bs fetch`, `bs docs`, `bs research` directly.\n\
         To wire MCP manually, paste this snippet into your client's MCP config:\n\n\
         {snippet}\n\n\
         Helpful jumps: `bs status` | `bs config` | `bs install-mcp --client <name>` | `bs uninstall`"
    )
}

/// Builds a concise `"What I'll change"` preview before writing client configs.
pub fn summarize_install_changes(
    clients: &[McpClient],
    binary_path: &Path,
    mode: McpModeArg,
    home_override: Option<&Path>,
    appdata_override: Option<&Path>,
) -> Result<Vec<String>> {
    let home = home_override
        .map(PathBuf::from)
        .or_else(resolve_home_dir)
        .ok_or_else(|| BeastError::Config("could not determine user home directory".to_string()))?;
    let appdata = appdata_override
        .map(PathBuf::from)
        .or_else(resolve_appdata_dir)
        .unwrap_or_else(|| home.clone());
    let mode_tag = match mode {
        McpModeArg::Lean | McpModeArg::Discover | McpModeArg::Full | McpModeArg::Custom => {
            "bs_run [1 tool, 53 read-only actions, fewest tokens, 0 MB]"
        }
    };
    let clean_bin = normalize_native_binary_path(binary_path, Some(&home));
    let mut lines = Vec::with_capacity(clients.len() + 1);
    lines.push(format!("Binary: {}", clean_bin.display()));
    for &client in clients {
        let path = client_config_path(client, &home, &appdata);
        let action = if path.exists() {
            "update (+ .bak)"
        } else {
            "create"
        };
        lines.push(format!(
            "{action}: {client} -> {} ({mode_tag})",
            path.display()
        ));
    }
    Ok(lines)
}

/// Returns progressive-disclosure mode items for the guided installer (<= 4 rows).
#[must_use]
pub fn guided_install_mode_items(_default_mode: McpModeArg) -> Vec<crate::tui::SelectItem> {
    use crate::tui::SelectItem;
    vec![SelectItem::new(
        "bs_run",
        "Unified bs_run (default)",
        "Why ON: 1 tool exposes all 53 read-only actions on demand. Why OFF: none — replaces legacy lean/discover/full/custom modes. [fewest tokens] [0 MB]",
        true,
    )]
}

pub(crate) fn read_json_object_strict(path: &Path) -> Result<Value> {
    let raw = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(json!({})),
        // Never treat EACCES / EBUSY / lock errors as "missing file".
        Err(err) => return Err(err.into()),
    };
    let stripped = raw.trim_start_matches('\u{FEFF}');
    if stripped.trim().is_empty() {
        return Ok(json!({}));
    }
    let val: Value = serde_json::from_str(stripped)
        .map_err(|e| BeastError::Config(format!("invalid JSON in {}: {e}", path.display())))?;
    if !val.is_object() {
        return Err(BeastError::Config(format!(
            "{} must contain a JSON object",
            path.display()
        )));
    }
    Ok(val)
}

fn write_json_config(path: &Path, top_key: &str, binary_path: &Path, args: &[&str]) -> Result<()> {
    let mut root = read_json_object_strict(path)?;
    let obj = root.as_object_mut().ok_or_else(|| {
        BeastError::Config(format!("{} must contain a JSON object", path.display()))
    })?;
    let servers = obj
        .entry(top_key.to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    let servers_obj = servers.as_object_mut().ok_or_else(|| {
        BeastError::Config(format!("{top_key} in {} must be an object", path.display()))
    })?;

    servers_obj.insert(
        "beast-search".to_string(),
        json!({
            "command": binary_path.to_string_lossy(),
            "args": args
        }),
    );

    let formatted = serde_json::to_string_pretty(&root)
        .map_err(|e| BeastError::Config(format!("failed to serialize {}: {e}", path.display())))?;
    atomic_write_with_backup(path, &format!("{formatted}\n"))
}

fn format_hook_command(binary_path: &Path, sub_args: &str) -> String {
    let bin = binary_path.to_string_lossy();
    if bin.contains(' ') {
        format!("\"{bin}\" {sub_args}")
    } else {
        format!("{bin} {sub_args}")
    }
}

fn write_cursor_hooks(path: &Path, binary_path: &Path) -> Result<()> {
    let mut root = read_json_object_strict(path)?;
    let obj = root.as_object_mut().ok_or_else(|| {
        BeastError::Config(format!("{} must contain a JSON object", path.display()))
    })?;
    obj.entry("version".to_string()).or_insert_with(|| json!(1));

    let hooks = obj
        .entry("hooks".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    let hooks_obj = hooks.as_object_mut().ok_or_else(|| {
        BeastError::Config(format!("hooks in {} must be an object", path.display()))
    })?;

    let command = format_hook_command(binary_path, "hook pre-tool-use --ide cursor");
    let entry = json!({ "command": command });

    for event_key in ["beforeShellExecution", "beforeMCPExecution"] {
        let arr_val = hooks_obj
            .entry(event_key.to_string())
            .or_insert_with(|| Value::Array(Vec::new()));
        let arr = arr_val.as_array_mut().ok_or_else(|| {
            BeastError::Config(format!(
                "hooks.{event_key} in {} must be an array",
                path.display()
            ))
        })?;
        let existing_idx = arr.iter().position(|item| {
            item.get("command")
                .and_then(Value::as_str)
                .is_some_and(|c| c.contains("hook pre-tool-use --ide cursor"))
        });
        if let Some(idx) = existing_idx {
            arr[idx] = entry.clone();
        } else {
            arr.push(entry.clone());
        }
    }

    let formatted = serde_json::to_string_pretty(&root)
        .map_err(|e| BeastError::Config(format!("failed to serialize {}: {e}", path.display())))?;
    atomic_write_with_backup(path, &format!("{formatted}\n"))
}

fn write_gemini_before_tool_hook(path: &Path, binary_path: &Path) -> Result<()> {
    let mut root = read_json_object_strict(path)?;
    let obj = root.as_object_mut().ok_or_else(|| {
        BeastError::Config(format!("{} must contain a JSON object", path.display()))
    })?;

    let hooks = obj
        .entry("hooks".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    let hooks_obj = hooks.as_object_mut().ok_or_else(|| {
        BeastError::Config(format!("hooks in {} must be an object", path.display()))
    })?;

    let before_tool_val = hooks_obj
        .entry("BeforeTool".to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    let arr = before_tool_val.as_array_mut().ok_or_else(|| {
        BeastError::Config(format!(
            "hooks.BeforeTool in {} must be an array",
            path.display()
        ))
    })?;

    let command = format_hook_command(binary_path, "hook pre-tool-use --ide gemini");
    let entry = json!({
        "matcher": "google_web_search|web_fetch|run_shell_command|.*",
        "hooks": [
            {
                "name": "beast-search-pre-tool-use",
                "type": "command",
                "command": command,
                "timeout": 5000
            }
        ]
    });

    let existing_idx = arr.iter().position(|item| {
        item.get("hooks")
            .and_then(Value::as_array)
            .is_some_and(|inner| {
                inner.iter().any(|h| {
                    h.get("name").and_then(Value::as_str) == Some("beast-search-pre-tool-use")
                        || h.get("command")
                            .and_then(Value::as_str)
                            .is_some_and(|c| c.contains("hook pre-tool-use --ide gemini"))
                })
            })
    });
    if let Some(idx) = existing_idx {
        arr[idx] = entry;
    } else {
        arr.push(entry);
    }

    let formatted = serde_json::to_string_pretty(&root)
        .map_err(|e| BeastError::Config(format!("failed to serialize {}: {e}", path.display())))?;
    atomic_write_with_backup(path, &format!("{formatted}\n"))
}

fn write_claude_code_hooks(path: &Path, binary_path: &Path) -> Result<()> {
    let mut root = read_json_object_strict(path)?;
    let obj = root.as_object_mut().ok_or_else(|| {
        BeastError::Config(format!("{} must contain a JSON object", path.display()))
    })?;
    let hooks = obj
        .entry("hooks".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    let hooks_obj = hooks.as_object_mut().ok_or_else(|| {
        BeastError::Config(format!("hooks in {} must be an object", path.display()))
    })?;
    let pre_tool_val = hooks_obj
        .entry("PreToolUse".to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    let arr = pre_tool_val.as_array_mut().ok_or_else(|| {
        BeastError::Config(format!(
            "hooks.PreToolUse in {} must be an array",
            path.display()
        ))
    })?;

    let command = format_hook_command(binary_path, "hook pre-tool-use --ide claude-code");
    let entry = json!({
        "matcher": "WebSearch|WebFetch|.*",
        "hooks": [
            {
                "type": "command",
                "command": command,
                "timeout": 5
            }
        ]
    });
    let existing_idx = arr.iter().position(|item| {
        item.get("hooks")
            .and_then(Value::as_array)
            .is_some_and(|inner| {
                inner.iter().any(|h| {
                    h.get("command")
                        .and_then(Value::as_str)
                        .is_some_and(|c| c.contains("hook pre-tool-use --ide claude-code"))
                })
            })
    });
    if let Some(idx) = existing_idx {
        arr[idx] = entry;
    } else {
        arr.push(entry);
    }

    let formatted = serde_json::to_string_pretty(&root)
        .map_err(|e| BeastError::Config(format!("failed to serialize {}: {e}", path.display())))?;
    atomic_write_with_backup(path, &format!("{formatted}\n"))
}

fn write_opencode_hooks(path: &Path, binary_path: &Path) -> Result<()> {
    let mut root = read_json_object_strict(path)?;
    let obj = root.as_object_mut().ok_or_else(|| {
        BeastError::Config(format!("{} must contain a JSON object", path.display()))
    })?;
    let hooks = obj
        .entry("hooks".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    let hooks_obj = hooks.as_object_mut().ok_or_else(|| {
        BeastError::Config(format!("hooks in {} must be an object", path.display()))
    })?;
    let pre_tool_val = hooks_obj
        .entry("PreToolUse".to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    let arr = pre_tool_val.as_array_mut().ok_or_else(|| {
        BeastError::Config(format!(
            "hooks.PreToolUse in {} must be an array",
            path.display()
        ))
    })?;

    let command = format_hook_command(binary_path, "hook pre-tool-use --ide opencode");
    let entry = json!({
        "type": "command",
        "command": command
    });
    let existing_idx = arr.iter().position(|item| {
        item.get("command")
            .and_then(Value::as_str)
            .is_some_and(|c| c.contains("hook pre-tool-use --ide opencode"))
    });
    if let Some(idx) = existing_idx {
        arr[idx] = entry;
    } else {
        arr.push(entry);
    }

    let formatted = serde_json::to_string_pretty(&root)
        .map_err(|e| BeastError::Config(format!("failed to serialize {}: {e}", path.display())))?;
    atomic_write_with_backup(path, &format!("{formatted}\n"))
}

fn write_codex_hooks(path: &Path, binary_path: &Path) -> Result<()> {
    let existing = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(err) => return Err(err.into()),
    };
    let existing = existing.trim_start_matches('\u{FEFF}');
    let section_header = "[hooks.beast-search]";
    let command = format_hook_command(binary_path, "hook pre-tool-use --ide codex");
    let cmd_escaped = escape_toml_basic_string(&command);
    let new_block = format!("{section_header}\npre_tool_use = \"{cmd_escaped}\"\n");

    let updated = if let Some((start, end)) = find_toml_section_range(existing, section_header) {
        let after = &existing[end..];
        let sep = if after.is_empty() { "" } else { "\n" };
        format!("{}{}{sep}{after}", &existing[..start], new_block)
    } else if existing.trim().is_empty() {
        new_block
    } else {
        format!("{}\n\n{new_block}", existing.trim_end())
    };
    atomic_write_with_backup(path, &updated)
}

fn write_opencode_json(path: &Path, binary_path: &Path, args: &[&str]) -> Result<()> {
    let mut root = read_json_object_strict(path)?;
    let obj = root.as_object_mut().ok_or_else(|| {
        BeastError::Config(format!("{} must contain a JSON object", path.display()))
    })?;
    let mcp = obj
        .entry("mcp".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    let mcp_obj = mcp.as_object_mut().ok_or_else(|| {
        BeastError::Config(format!("mcp in {} must be an object", path.display()))
    })?;

    let mut command = vec![binary_path.to_string_lossy().into_owned()];
    command.extend(args.iter().map(|a| (*a).to_string()));
    mcp_obj.insert(
        "beast-search".to_string(),
        json!({
            "type": "local",
            "command": command,
            "enabled": true
        }),
    );

    let formatted = serde_json::to_string_pretty(&root)
        .map_err(|e| BeastError::Config(format!("failed to serialize {}: {e}", path.display())))?;
    atomic_write_with_backup(path, &format!("{formatted}\n"))
}

fn strip_toml_inline_comment(line: &str) -> &str {
    line.split('#').next().unwrap_or(line).trim()
}

fn update_multiline_toml_state(line: &str, in_multiline: &mut Option<&'static str>) {
    let mut rest = line;
    while !rest.is_empty() {
        if let Some(delim) = *in_multiline {
            if let Some(idx) = rest.find(delim) {
                *in_multiline = None;
                rest = &rest[idx + 3..];
            } else {
                break;
            }
        } else {
            let basic = rest.find("\"\"\"");
            let literal = rest.find("'''");
            let hash = rest.find('#');
            let next_delim = match (basic, literal) {
                (Some(a), Some(b)) if a <= b => Some((a, "\"\"\"")),
                (Some(_), Some(b)) => Some((b, "'''")),
                (Some(a), None) => Some((a, "\"\"\"")),
                (None, Some(b)) => Some((b, "'''")),
                (None, None) => None,
            };
            match (next_delim, hash) {
                (Some((pos, delim)), Some(h)) if pos < h => {
                    *in_multiline = Some(delim);
                    rest = &rest[pos + 3..];
                }
                (Some((pos, delim)), None) => {
                    *in_multiline = Some(delim);
                    rest = &rest[pos + 3..];
                }
                _ => break,
            }
        }
    }
}

/// Finds the byte range `(start, end)` of an exact TOML table header line (e.g. `[mcp_servers.beast-search]`).
pub(crate) fn find_toml_section_range(
    content: &str,
    section_header: &str,
) -> Option<(usize, usize)> {
    let mut offset = 0usize;
    let mut in_multiline: Option<&'static str> = None;
    for chunk in content.split_inclusive('\n') {
        let line = chunk.trim_end_matches(['\r', '\n']);
        if in_multiline.is_none() && strip_toml_inline_comment(line) == section_header {
            let start = offset;
            let rest_start = offset + chunk.len();
            let mut end = rest_start;
            let mut inner_multiline: Option<&'static str> = None;
            for next_chunk in content[rest_start..].split_inclusive('\n') {
                let next_line = next_chunk.trim_end_matches(['\r', '\n']);
                if inner_multiline.is_none() {
                    let trimmed = next_line.trim_start();
                    if trimmed.starts_with('[') {
                        break;
                    }
                }
                update_multiline_toml_state(next_line, &mut inner_multiline);
                end += next_chunk.len();
            }
            return Some((start, end));
        }
        update_multiline_toml_state(line, &mut in_multiline);
        offset += chunk.len();
    }
    None
}

fn escape_toml_basic_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let code = u32::from(c);
                out.push_str(&format!("\\u{code:04x}"));
            }
            c => out.push(c),
        }
    }
    out
}

fn write_codex_toml(path: &Path, binary_path: &Path, args: &[&str]) -> Result<()> {
    let existing = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        // Never treat permission/lock errors as missing file.
        Err(err) => return Err(err.into()),
    };
    let existing = existing.trim_start_matches('\u{FEFF}');

    let section_header = "[mcp_servers.beast-search]";
    let cmd_escaped = escape_toml_basic_string(&binary_path.to_string_lossy());
    let args_toml = args
        .iter()
        .map(|a| format!("\"{}\"", escape_toml_basic_string(a)))
        .collect::<Vec<_>>()
        .join(", ");
    let new_block =
        format!("{section_header}\ncommand = \"{cmd_escaped}\"\nargs = [{args_toml}]\n");

    let updated = if let Some((start, end)) = find_toml_section_range(existing, section_header) {
        let after = &existing[end..];
        let sep = if after.is_empty() { "" } else { "\n" };
        format!("{}{}{sep}{after}", &existing[..start], new_block)
    } else if existing.trim().is_empty() {
        new_block
    } else {
        format!("{}\n\n{new_block}", existing.trim_end())
    };

    atomic_write_with_backup(path, &updated)
}

pub(crate) fn copilot_instructions_path(home: &Path) -> PathBuf {
    home.join(".github").join("copilot-instructions.md")
}

/// Returns `true` when `path` contains a managed `beast-search` Copilot instruction block.
#[must_use]
pub(crate) fn has_copilot_instructions_block(path: &Path) -> bool {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return false;
    };
    let clean = raw.trim_start_matches('\u{FEFF}');
    find_copilot_marker_range(clean).is_some()
}

fn find_copilot_marker_range(content: &str) -> Option<(usize, usize)> {
    let start = content.find(COPILOT_MARKER_START)?;
    let search_after = start + COPILOT_MARKER_START.len();
    let rel_end = content[search_after..].find(COPILOT_MARKER_END)?;
    let end = search_after + rel_end + COPILOT_MARKER_END.len();
    Some((start, end))
}

fn render_copilot_marker_block() -> String {
    format!(
        "{COPILOT_MARKER_START}\n{}\n{COPILOT_MARKER_END}",
        EMBEDDED_RULES_MD.trim()
    )
}

/// Idempotently inserts or updates the managed `beast-search` marker block in
/// a `.github/copilot-instructions.md` file. Returns `true` when the file changed.
pub fn upsert_copilot_instructions(path: &Path) -> Result<bool> {
    let existing = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(err) => return Err(err.into()),
    };
    let clean = existing.trim_start_matches('\u{FEFF}');
    let block = render_copilot_marker_block();

    let updated = if let Some((start, end)) = find_copilot_marker_range(clean) {
        format!("{}{block}{}", &clean[..start], &clean[end..])
    } else if clean.contains(COPILOT_MARKER_START) {
        return Err(BeastError::Config(format!(
            "unclosed {COPILOT_MARKER_START} marker in {}",
            path.display()
        )));
    } else if clean.trim().is_empty() {
        format!("{block}\n")
    } else {
        format!("{}\n\n{block}\n", clean.trim_end_matches(['\r', '\n']))
    };

    if updated == clean && !existing.is_empty() {
        return Ok(false);
    }
    if existing.is_empty() {
        atomic_write_utf8(path, &updated)?;
    } else {
        atomic_write_with_backup(path, &updated)?;
    }
    Ok(true)
}

/// Idempotently removes the managed `beast-search` marker block from a
/// `.github/copilot-instructions.md` file. Deletes the file only if it becomes empty.
/// Returns `true` when the marker block was removed.
pub fn remove_copilot_instructions_block(path: &Path) -> Result<bool> {
    let existing = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(err) => return Err(err.into()),
    };
    let clean = existing.trim_start_matches('\u{FEFF}');
    let Some((start, end)) = find_copilot_marker_range(clean) else {
        return Ok(false);
    };

    let before = clean[..start].trim_end_matches(['\r', '\n']);
    let after = clean[end..].trim_start_matches(['\r', '\n']);
    let updated = match (before.is_empty(), after.is_empty()) {
        (true, true) => String::new(),
        (true, false) => format!("{}\n", after.trim_end_matches(['\r', '\n'])),
        (false, true) => format!("{before}\n"),
        (false, false) => format!("{before}\n\n{}\n", after.trim_end_matches(['\r', '\n'])),
    };

    if updated.is_empty() {
        std::fs::remove_file(path)?;
    } else {
        atomic_write_utf8(path, &updated)?;
    }
    Ok(true)
}

fn is_recognized_beast_plugin_dir(plugin_dir: &Path) -> bool {
    let ends_with_slug = plugin_dir
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n == "beast-search");
    if !ends_with_slug {
        return false;
    }
    plugin_dir.join("plugin.json").is_file()
        || plugin_dir.join("mcp_config.json").is_file()
        || plugin_dir.join("hooks").join("hooks.json").is_file()
        || plugin_dir.join("rules").join("beast-search.md").is_file()
        || plugin_dir.join("hooks.json").is_file()
        || plugin_dir.join("rules").join("AGENTS.md").is_file()
}

fn prune_legacy_antigravity_files(plugin_dir: &Path) -> Result<()> {
    if !is_recognized_beast_plugin_dir(plugin_dir) {
        return Ok(());
    }
    for legacy in [
        plugin_dir.join("hooks.json"),
        plugin_dir.join("rules").join("AGENTS.md"),
    ] {
        if legacy.exists() {
            let _ = std::fs::remove_file(&legacy);
        }
    }
    let skills_dir = plugin_dir.join("skills");
    if skills_dir.is_dir() {
        for entry in std::fs::read_dir(&skills_dir)? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            if file_type.is_symlink() || !file_type.is_dir() {
                continue;
            }
            if entry.file_name() != "beast-search" {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
    Ok(())
}

fn write_antigravity_plugin(plugin_dir: &Path, binary_path: &Path, args: &[&str]) -> Result<()> {
    if let Ok(meta) = std::fs::symlink_metadata(plugin_dir)
        && meta.file_type().is_symlink()
    {
        return Err(BeastError::Config(format!(
            "refusing to modify symlinked plugin directory: {}",
            plugin_dir.display()
        )));
    }
    let was_recognized = is_recognized_beast_plugin_dir(plugin_dir);
    std::fs::create_dir_all(plugin_dir.join("rules"))?;
    std::fs::create_dir_all(plugin_dir.join("hooks"))?;
    if was_recognized {
        prune_legacy_antigravity_files(plugin_dir)?;
    }

    atomic_write_utf8(&plugin_dir.join("plugin.json"), EMBEDDED_PLUGIN_JSON)?;
    atomic_write_utf8(
        &plugin_dir.join("rules").join("beast-search.md"),
        EMBEDDED_RULES_MD,
    )?;
    atomic_write_utf8(
        &plugin_dir.join("hooks").join("hooks.json"),
        EMBEDDED_HOOKS_JSON,
    )?;
    let skill_root = plugin_dir.join("skills").join("beast-search");
    for (rel_path, content) in EMBEDDED_SKILL_FILES {
        atomic_write_utf8(&skill_root.join(rel_path), content)?;
    }
    write_json_config(
        &plugin_dir.join("mcp_config.json"),
        "mcpServers",
        binary_path,
        args,
    )?;

    // Copy sources/ and assets/bs-logo.png when invoked from a repository checkout.
    if let Ok(cwd) = std::env::current_dir()
        && is_beast_search_repo_root(&cwd)
    {
        let src_sources = cwd.join("sources");
        if src_sources.is_dir() {
            copy_dir_recursive(&src_sources, &plugin_dir.join("sources"))?;
        }
        let src_logo = cwd.join("assets").join("bs-logo.png");
        if src_logo.is_file() {
            let dst_assets = plugin_dir.join("assets");
            std::fs::create_dir_all(&dst_assets)?;
            let _ = std::fs::copy(src_logo, dst_assets.join("bs-logo.png"));
        }
    }
    Ok(())
}

fn is_beast_search_repo_root(dir: &Path) -> bool {
    dir.join("plugin.json").is_file() && dir.join("Cargo.toml").is_file()
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let dst_path = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_recursive(&entry.path(), &dst_path)?;
        } else if file_type.is_file() {
            std::fs::copy(entry.path(), dst_path)?;
        }
    }
    Ok(())
}

pub(crate) fn resolve_home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

pub(crate) fn resolve_appdata_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_only_snippet_and_zero_ide_guidance_are_well_formed() {
        let bin = Path::new("/usr/local/bin/bs");
        let snippet = cli_only_snippet(bin, McpModeArg::Lean, &[]);
        let parsed: Value = serde_json::from_str(&snippet).unwrap();
        assert_eq!(parsed["mcpServers"]["beast-search"]["args"], json!(["mcp"]));

        let guidance = format_zero_ide_guidance(bin, McpModeArg::Discover, &[]);
        assert!(guidance.contains("CLI-only mode"));
        assert!(guidance.contains("bs status"));
        assert!(!guidance.contains("bs doctor"));
        assert!(guidance.contains("mcpServers"));
    }

    #[test]
    fn summarize_install_changes_and_backup_write() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join(".cursor").join("mcp.json");
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(&target, "{\"mcpServers\":{}}\n").unwrap();

        let summary = summarize_install_changes(
            &[McpClient::Cursor],
            Path::new("/usr/local/bin/bs"),
            McpModeArg::Lean,
            Some(tmp.path()),
            Some(tmp.path()),
        )
        .unwrap();
        assert!(summary.iter().any(|l| l.contains("update (+ .bak)")));
        assert!(summary.iter().any(|l| l.contains("fewest tokens")));

        atomic_write_with_backup(&target, "{\"mcpServers\":{\"ok\":true}}\n").unwrap();
        let bak = target.with_file_name("mcp.json.bak");
        assert!(bak.is_file());
        assert_eq!(
            std::fs::read_to_string(&bak).unwrap(),
            "{\"mcpServers\":{}}\n"
        );
    }

    #[test]
    fn non_interactive_flags_disable_prompts() {
        assert!(!should_run_interactive(true, false));
        assert!(!should_run_interactive(false, true));
    }

    #[test]
    fn guided_mode_items_stay_compact_with_impact_tags() {
        let items = guided_install_mode_items(McpModeArg::Lean);
        assert!(items.len() <= 5);
        for item in items {
            assert!(item.description.contains("Why ON:"));
            assert!(item.description.contains("Why OFF:"));
            assert!(item.description.contains("[0 MB]"));
        }
    }

    #[test]
    fn antigravity_plugin_writes_rules_hooks_and_sources() {
        let tmp = tempfile::tempdir().unwrap();
        let plugin_dir = tmp.path().join("beast-search");
        write_antigravity_plugin(
            &plugin_dir,
            Path::new(r"C:\Users\Jane Doe\bin\bs.exe"),
            &["mcp"],
        )
        .unwrap();

        assert!(plugin_dir.join("plugin.json").is_file());
        assert!(plugin_dir.join("rules").join("beast-search.md").is_file());
        assert!(plugin_dir.join("hooks").join("hooks.json").is_file());
        assert!(!plugin_dir.join("rules").join("AGENTS.md").exists());
        assert!(!plugin_dir.join("hooks.json").exists());

        let mcp_raw = std::fs::read_to_string(plugin_dir.join("mcp_config.json")).unwrap();
        let parsed: Value = serde_json::from_str(&mcp_raw).unwrap();
        assert_eq!(
            parsed["mcpServers"]["beast-search"]["command"],
            json!(r"C:\Users\Jane Doe\bin\bs.exe")
        );
        assert_eq!(parsed["mcpServers"]["beast-search"]["args"], json!(["mcp"]));

        if Path::new("sources").is_dir() {
            assert!(plugin_dir.join("sources").is_dir());
        }
    }

    #[test]
    fn binary_paths_with_spaces_and_quotes_are_normalized() {
        let tmp = tempfile::tempdir().unwrap();
        let quoted_verbatim = Path::new(r#""\\?\C:\Users\Jane Doe\bin\bs.exe""#);
        let normalized = normalize_native_binary_path(quoted_verbatim, None);
        assert_eq!(normalized, PathBuf::from(r"C:\Users\Jane Doe\bin\bs.exe"));

        let clients = [
            McpClient::Cursor,
            McpClient::Codex,
            McpClient::Opencode,
            McpClient::Zed,
        ];
        install_mcp_configs_for_clients(
            &clients,
            quoted_verbatim,
            McpModeArg::Lean,
            &[],
            false,
            Some(tmp.path()),
            Some(tmp.path()),
        )
        .unwrap();

        let cursor_json: Value = serde_json::from_str(
            &std::fs::read_to_string(client_config_path(
                McpClient::Cursor,
                tmp.path(),
                tmp.path(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            cursor_json["mcpServers"]["beast-search"]["command"],
            json!(r"C:\Users\Jane Doe\bin\bs.exe")
        );
        assert_eq!(
            cursor_json["mcpServers"]["beast-search"]["args"],
            json!(["mcp"])
        );

        let codex_toml =
            std::fs::read_to_string(client_config_path(McpClient::Codex, tmp.path(), tmp.path()))
                .unwrap();
        assert!(codex_toml.contains(r#"command = "C:\\Users\\Jane Doe\\bin\\bs.exe""#));
        assert!(codex_toml.contains(r#"args = ["mcp"]"#));

        let opencode_json: Value = serde_json::from_str(
            &std::fs::read_to_string(client_config_path(
                McpClient::Opencode,
                tmp.path(),
                tmp.path(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            opencode_json["mcp"]["beast-search"]["command"],
            json!([r"C:\Users\Jane Doe\bin\bs.exe", "mcp"])
        );
    }

    #[test]
    fn copilot_marker_block_is_idempotent_and_preserves_user_content() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join(".github").join("copilot-instructions.md");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "# Repo Rules\nKeep edits minimal.\n").unwrap();

        assert!(upsert_copilot_instructions(&file).unwrap());
        let after_first = std::fs::read_to_string(&file).unwrap();
        assert!(after_first.contains("# Repo Rules\nKeep edits minimal."));
        assert!(after_first.contains(COPILOT_MARKER_START));
        assert!(after_first.contains(COPILOT_MARKER_END));
        assert!(has_copilot_instructions_block(&file));

        // Second upsert is a no-op.
        assert!(!upsert_copilot_instructions(&file).unwrap());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), after_first);

        // Removing marker block restores user content cleanly.
        assert!(remove_copilot_instructions_block(&file).unwrap());
        let after_remove = std::fs::read_to_string(&file).unwrap();
        assert_eq!(after_remove, "# Repo Rules\nKeep edits minimal.\n");
        assert!(!has_copilot_instructions_block(&file));

        // Second removal is a no-op.
        assert!(!remove_copilot_instructions_block(&file).unwrap());
    }

    #[test]
    fn copilot_marker_block_only_file_is_removed_on_cleanup() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join(".github").join("copilot-instructions.md");
        assert!(upsert_copilot_instructions(&file).unwrap());
        assert!(file.is_file());
        assert!(remove_copilot_instructions_block(&file).unwrap());
        assert!(!file.exists());
        assert!(file.parent().unwrap().is_dir());
    }

    #[test]
    fn antigravity_plugin_embeds_skills_and_prunes_legacy_files() {
        let tmp = tempfile::tempdir().unwrap();
        let plugin_dir = tmp.path().join("beast-search");
        // Seed legacy v0.4.x files and an old per-command skill folder.
        std::fs::create_dir_all(plugin_dir.join("rules")).unwrap();
        std::fs::create_dir_all(plugin_dir.join("skills").join("bs-search")).unwrap();
        std::fs::write(plugin_dir.join("hooks.json"), "{}").unwrap();
        std::fs::write(plugin_dir.join("rules").join("AGENTS.md"), "legacy").unwrap();
        std::fs::write(
            plugin_dir.join("skills").join("bs-search").join("SKILL.md"),
            "legacy skill",
        )
        .unwrap();

        write_antigravity_plugin(&plugin_dir, Path::new("/usr/local/bin/bs"), &["mcp"]).unwrap();

        assert!(!plugin_dir.join("hooks.json").exists());
        assert!(!plugin_dir.join("rules").join("AGENTS.md").exists());
        assert!(!plugin_dir.join("skills").join("bs-search").exists());

        assert!(plugin_dir.join("rules").join("beast-search.md").is_file());
        assert!(plugin_dir.join("hooks").join("hooks.json").is_file());
        for (rel_path, expected) in EMBEDDED_SKILL_FILES {
            let full = plugin_dir
                .join("skills")
                .join("beast-search")
                .join(rel_path);
            assert!(full.is_file(), "missing embedded skill file: {rel_path}");
            assert_eq!(std::fs::read_to_string(&full).unwrap(), *expected);
        }
    }

    #[test]
    fn embedded_manifests_use_v050_paths_and_default_emits_no_mode_flag() {
        assert!(!EMBEDDED_RULES_MD.is_empty());
        assert!(!EMBEDDED_HOOKS_JSON.is_empty());
        assert!(!EMBEDDED_PLUGIN_JSON.is_empty());
        let snippet = cli_only_snippet(Path::new("/usr/local/bin/bs"), McpModeArg::Lean, &[]);
        let parsed: Value = serde_json::from_str(&snippet).unwrap();
        let args = parsed["mcpServers"]["beast-search"]["args"]
            .as_array()
            .unwrap();
        assert_eq!(args, &vec![json!("mcp")]);
        assert!(!snippet.contains("--mode"));
    }

    #[test]
    fn cursor_and_gemini_install_wire_pre_tool_hooks_idempotently() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = Path::new("/usr/local/bin/bs");

        install_mcp_configs_for_clients(
            &[McpClient::Cursor, McpClient::Gemini],
            bin,
            McpModeArg::Lean,
            &[],
            false,
            Some(tmp.path()),
            Some(tmp.path()),
        )
        .unwrap();
        // Run a second time to verify idempotency (no duplicate hook entries).
        install_mcp_configs_for_clients(
            &[McpClient::Cursor, McpClient::Gemini],
            bin,
            McpModeArg::Lean,
            &[],
            false,
            Some(tmp.path()),
            Some(tmp.path()),
        )
        .unwrap();

        let cursor_hooks: Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join(".cursor").join("hooks.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(cursor_hooks["version"], json!(1));
        assert_eq!(
            cursor_hooks["hooks"]["beforeShellExecution"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            cursor_hooks["hooks"]["beforeMCPExecution"]
                .as_array()
                .unwrap()
                .len(),
            1
        );

        let gemini_settings: Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join(".gemini").join("settings.json")).unwrap(),
        )
        .unwrap();
        let before_tool = gemini_settings["hooks"]["BeforeTool"].as_array().unwrap();
        assert_eq!(before_tool.len(), 1);
        assert_eq!(
            before_tool[0]["hooks"][0]["name"],
            json!("beast-search-pre-tool-use")
        );
    }

    #[test]
    fn find_toml_section_range_handles_comments_and_multiline_strings() {
        let toml = r#"[other]
note = """
[mcp_servers.beast-search]
fake = true
"""

[mcp_servers.beast-search] # trailing comment
command = "bs"
args = '''
[not_a_section]
still_in_string
'''

[next]
foo = "bar"
"#;
        let (start, end) =
            find_toml_section_range(toml, "[mcp_servers.beast-search]").expect("section found");
        let section = &toml[start..end];
        assert!(section.starts_with("[mcp_servers.beast-search] # trailing comment"));
        assert!(section.contains("[not_a_section]"));
        assert!(!section.contains("[next]"));
        assert!(!section.contains("fake = true"));
    }

    #[test]
    fn repo_root_gate_requires_plugin_json_and_cargo_toml() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("sources")).unwrap();
        assert!(!is_beast_search_repo_root(tmp.path()));

        std::fs::write(tmp.path().join("Cargo.toml"), "[package]\n").unwrap();
        assert!(!is_beast_search_repo_root(tmp.path()));

        std::fs::write(tmp.path().join("plugin.json"), "{}\n").unwrap();
        assert!(is_beast_search_repo_root(tmp.path()));
    }
}

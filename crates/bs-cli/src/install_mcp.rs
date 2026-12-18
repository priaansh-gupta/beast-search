#![forbid(unsafe_code)]
//! Auto-registration of `bs mcp` in local MCP client config files.

use std::fmt;
use std::path::{Path, PathBuf};

use bs_core::error::{BeastError, Result};
use serde_json::{Map, Value, json};

use crate::cli::McpModeArg;

/// Supported MCP host applications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpClient {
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
    /// Google Gemini / Antigravity CLI (`mcpServers`).
    Gemini,
    /// VS Code (`servers`).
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
    const ALL: [Self; 11] = [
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

    /// The 10 coding IDEs/clients presented in the interactive `bs install-mcp` wizard.
    pub const INTERACTIVE_CLIENTS: [Self; 10] = [
        Self::Claude,
        Self::ClaudeCode,
        Self::Cursor,
        Self::Codex,
        Self::Gemini,
        Self::Vscode,
        Self::Windsurf,
        Self::Cline,
        Self::Zed,
        Self::Opencode,
    ];
}

impl fmt::Display for McpClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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
    /// Config file path targeted.
    pub path: PathBuf,
    /// `true` when the file was written (`false` on `--dry-run`).
    pub written: bool,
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

    let owned_tools = tools.join(",");
    let args: Vec<&str> = match mode {
        McpModeArg::Lean => vec!["mcp"],
        McpModeArg::Full => vec!["mcp", "--mode", "full"],
        McpModeArg::Custom => {
            if owned_tools.is_empty() {
                vec!["mcp", "--mode", "custom"]
            } else {
                vec!["mcp", "--mode", "custom", "--tools", owned_tools.as_str()]
            }
        }
    };

    let mut reports = Vec::with_capacity(clients.len());
    for &client in clients {
        let path = client_config_path(client, &home, &appdata);
        if !dry_run {
            match client {
                McpClient::Codex => write_codex_toml(&path, binary_path, &args)?,
                McpClient::Vscode => write_json_config(&path, "servers", binary_path, &args)?,
                McpClient::Zed => write_json_config(&path, "context_servers", binary_path, &args)?,
                McpClient::Opencode => write_opencode_json(&path, binary_path, &args)?,
                _ => write_json_config(&path, "mcpServers", binary_path, &args)?,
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

/// Inspects all 10 interactive clients, returning `(client, config_path, is_detected)`.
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
            let detected = path.exists() || path.parent().is_some_and(Path::exists);
            (client, path, detected)
        })
        .collect())
}

fn detect_clients(home: &Path, appdata: &Path) -> Vec<McpClient> {
    let detected: Vec<McpClient> = McpClient::ALL
        .into_iter()
        .filter(|&c| {
            let p = client_config_path(c, home, appdata);
            p.exists() || p.parent().is_some_and(Path::exists)
        })
        .collect();
    if detected.is_empty() {
        vec![McpClient::Claude, McpClient::Gemini]
    } else {
        detected
    }
}

fn client_config_path(client: McpClient, home: &Path, appdata: &Path) -> PathBuf {
    match client {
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
        McpClient::Gemini => {
            let antigravity = home
                .join(".gemini")
                .join("antigravity")
                .join("mcp_config.json");
            if antigravity.exists() || antigravity.parent().is_some_and(Path::exists) {
                antigravity
            } else {
                home.join(".gemini").join("settings.json")
            }
        }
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

fn write_json_config(path: &Path, top_key: &str, binary_path: &Path, args: &[&str]) -> Result<()> {
    let mut root: Value = if path.exists() {
        let raw = std::fs::read_to_string(path)?;
        if raw.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&raw).map_err(|e| {
                BeastError::Config(format!("invalid JSON in {}: {e}", path.display()))
            })?
        }
    } else {
        json!({})
    };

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

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let formatted = serde_json::to_string_pretty(&root).unwrap_or_else(|_| "{}".to_string());
    std::fs::write(path, format!("{formatted}\n"))?;
    Ok(())
}

fn write_opencode_json(path: &Path, binary_path: &Path, args: &[&str]) -> Result<()> {
    let mut root: Value = if path.exists() {
        let raw = std::fs::read_to_string(path)?;
        if raw.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&raw).map_err(|e| {
                BeastError::Config(format!("invalid JSON in {}: {e}", path.display()))
            })?
        }
    } else {
        json!({})
    };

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

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let formatted = serde_json::to_string_pretty(&root).unwrap_or_else(|_| "{}".to_string());
    std::fs::write(path, format!("{formatted}\n"))?;
    Ok(())
}

fn write_codex_toml(path: &Path, binary_path: &Path, args: &[&str]) -> Result<()> {
    let existing = if path.exists() {
        std::fs::read_to_string(path)?
    } else {
        String::new()
    };

    let section_header = "[mcp_servers.beast-search]";
    let cmd_escaped = binary_path.to_string_lossy().replace('\\', "\\\\");
    let args_toml = args
        .iter()
        .map(|a| format!("\"{a}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let new_block =
        format!("{section_header}\ncommand = \"{cmd_escaped}\"\nargs = [{args_toml}]\n");

    let updated = if let Some(start) = existing.find(section_header) {
        let after_header = start + section_header.len();
        let rest = &existing[after_header..];
        let end_rel = rest.find("\n[").map_or(rest.len(), |idx| idx + 1);
        format!("{}{}{}", &existing[..start], new_block, &rest[end_rel..])
    } else if existing.trim().is_empty() {
        new_block
    } else {
        format!("{}\n\n{}", existing.trim_end(), new_block)
    };

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, updated)?;
    Ok(())
}

fn resolve_home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

fn resolve_appdata_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}

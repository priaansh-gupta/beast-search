#![forbid(unsafe_code)]
//! Surgical removal of Beast Search plugin files and MCP configuration entries.

use std::path::{Path, PathBuf};

use bs_core::error::{BeastError, Result};

use crate::install_mcp::{
    McpClient, atomic_write_utf8, client_config_path, copilot_instructions_path,
    find_toml_section_range, has_copilot_instructions_block, json_top_key, read_json_object_strict,
    remove_copilot_instructions_block, resolve_appdata_dir, resolve_home_dir,
};

const CODEX_SECTION_HEADER: &str = "[mcp_servers.beast-search]";
const SERVER_KEY: &str = "beast-search";

/// Installation state discovered for one client during uninstall inspection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstalledState {
    /// Beast Search MCP entry or plugin bundle is present.
    Installed,
    /// Config file exists and contains malformed JSON (refuse to clobber).
    MalformedJson(String),
    /// Beast Search is not installed in this client.
    NotInstalled,
}

/// Inspection record for one supported client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledClientInfo {
    /// Target client.
    pub client: McpClient,
    /// Config file or plugin directory path.
    pub path: PathBuf,
    /// Detected installation state.
    pub state: InstalledState,
}

/// Result of attempting to uninstall Beast Search from one client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UninstallReport {
    /// Target client.
    pub client: McpClient,
    /// Config file or plugin directory path.
    pub path: PathBuf,
    /// `true` if Beast Search was found and removed (or would be removed on `--dry-run`).
    pub removed: bool,
    /// `true` when files were actually modified (`false` on `--dry-run` or no-op).
    pub modified: bool,
    /// Human-readable status detail.
    pub detail: String,
}

/// Scans all supported clients and returns installation status for each.
pub fn inspect_installed_beast_clients(
    home_override: Option<&Path>,
    appdata_override: Option<&Path>,
) -> Result<Vec<InstalledClientInfo>> {
    let home = home_override
        .map(PathBuf::from)
        .or_else(resolve_home_dir)
        .ok_or_else(|| BeastError::Config("could not determine user home directory".to_string()))?;
    let appdata = appdata_override
        .map(PathBuf::from)
        .or_else(resolve_appdata_dir)
        .unwrap_or_else(|| home.clone());

    Ok(McpClient::ALL
        .into_iter()
        .map(|client| {
            let path = client_config_path(client, &home, &appdata);
            let mut state = probe_client_installed(client, &path);
            if client == McpClient::Vscode
                && state == InstalledState::NotInstalled
                && has_copilot_instructions_block(&copilot_instructions_path(&home))
            {
                state = InstalledState::Installed;
            }
            InstalledClientInfo {
                client,
                path,
                state,
            }
        })
        .collect())
}

fn probe_client_installed(client: McpClient, path: &Path) -> InstalledState {
    match client {
        McpClient::Antigravity => {
            if path.is_dir() && is_beast_plugin_dir(path) {
                InstalledState::Installed
            } else {
                InstalledState::NotInstalled
            }
        }
        McpClient::Codex => match std::fs::read_to_string(path) {
            Ok(raw) => {
                let clean = raw.trim_start_matches('\u{FEFF}');
                if find_toml_section_range(clean, CODEX_SECTION_HEADER).is_some() {
                    InstalledState::Installed
                } else {
                    InstalledState::NotInstalled
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => InstalledState::NotInstalled,
            Err(err) => InstalledState::MalformedJson(format!("unreadable: {err}")),
        },
        _ => {
            let Some(top_key) = json_top_key(client) else {
                return InstalledState::NotInstalled;
            };
            match std::fs::symlink_metadata(path) {
                Ok(_) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                    return InstalledState::NotInstalled;
                }
                Err(err) => return InstalledState::MalformedJson(format!("unreadable: {err}")),
            }
            match read_json_object_strict(path) {
                Ok(root) => {
                    let present = root
                        .get(top_key)
                        .and_then(serde_json::Value::as_object)
                        .is_some_and(|m| m.contains_key(SERVER_KEY));
                    if present {
                        InstalledState::Installed
                    } else {
                        InstalledState::NotInstalled
                    }
                }
                Err(err) => InstalledState::MalformedJson(err.to_string()),
            }
        }
    }
}

fn is_beast_plugin_dir(plugin_dir: &Path) -> bool {
    let ends_with_slug = plugin_dir
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n == SERVER_KEY);
    if !ends_with_slug {
        return false;
    }
    plugin_dir.join("plugin.json").is_file()
        || plugin_dir.join("mcp_config.json").is_file()
        || plugin_dir.join("hooks").join("hooks.json").is_file()
        || plugin_dir.join("rules").join("beast-search.md").is_file()
        // Legacy v0.4.x plugin layout fallback so older installs uninstall cleanly.
        || plugin_dir.join("hooks.json").is_file()
        || plugin_dir.join("rules").join("AGENTS.md").is_file()
}

/// Surgically removes Beast Search from the specified `clients`.
///
/// - Never deletes parent config directories or unrelated user plugins.
/// - Preserves all sibling MCP server entries and unrelated config keys.
/// - Refuses to overwrite malformed JSON files (returns an explicit error).
/// - Uses atomic BOM-free UTF-8 writes.
/// - Re-running on already-uninstalled clients is a clean idempotent no-op.
pub fn uninstall_mcp_configs_for_clients(
    clients: &[McpClient],
    dry_run: bool,
    home_override: Option<&Path>,
    appdata_override: Option<&Path>,
) -> Result<Vec<UninstallReport>> {
    let home = home_override
        .map(PathBuf::from)
        .or_else(resolve_home_dir)
        .ok_or_else(|| BeastError::Config("could not determine user home directory".to_string()))?;
    let appdata = appdata_override
        .map(PathBuf::from)
        .or_else(resolve_appdata_dir)
        .unwrap_or_else(|| home.clone());

    let mut reports = Vec::with_capacity(clients.len());
    for &client in clients {
        let path = client_config_path(client, &home, &appdata);
        let report = match client {
            McpClient::Antigravity => uninstall_antigravity_plugin(&path, dry_run)?,
            McpClient::Codex => uninstall_codex_toml(&path, dry_run)?,
            McpClient::Vscode => {
                let top_key = json_top_key(client).unwrap_or("servers");
                let mut report = uninstall_json_config(client, &path, top_key, dry_run)?;
                let copilot_path = copilot_instructions_path(&home);
                if dry_run {
                    if has_copilot_instructions_block(&copilot_path) {
                        report.removed = true;
                        if report.detail == "not installed" {
                            report.detail =
                                "would remove beast-search block from copilot-instructions.md"
                                    .to_string();
                        } else {
                            report.detail.push_str(
                                "; would remove beast-search block from copilot-instructions.md",
                            );
                        }
                    }
                } else if remove_copilot_instructions_block(&copilot_path)? {
                    report.removed = true;
                    report.modified = true;
                    if report.detail == "not installed" {
                        report.detail =
                            "removed beast-search block from copilot-instructions.md".to_string();
                    } else {
                        report
                            .detail
                            .push_str("; removed beast-search block from copilot-instructions.md");
                    }
                }
                report
            }
            _ => {
                let top_key = json_top_key(client).unwrap_or("mcpServers");
                uninstall_json_config(client, &path, top_key, dry_run)?
            }
        };
        reports.push(report);
    }
    Ok(reports)
}

fn uninstall_antigravity_plugin(plugin_dir: &Path, dry_run: bool) -> Result<UninstallReport> {
    let meta = match std::fs::symlink_metadata(plugin_dir) {
        Ok(m) => m,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(UninstallReport {
                client: McpClient::Antigravity,
                path: plugin_dir.to_path_buf(),
                removed: false,
                modified: false,
                detail: "not installed".to_string(),
            });
        }
        Err(err) => return Err(err.into()),
    };
    if meta.file_type().is_symlink() {
        return Ok(UninstallReport {
            client: McpClient::Antigravity,
            path: plugin_dir.to_path_buf(),
            removed: false,
            modified: false,
            detail: "skipped (refusing to traverse symlink plugin path)".to_string(),
        });
    }
    if !meta.is_dir() || !is_beast_plugin_dir(plugin_dir) {
        return Ok(UninstallReport {
            client: McpClient::Antigravity,
            path: plugin_dir.to_path_buf(),
            removed: false,
            modified: false,
            detail: "skipped (not a recognized beast-search plugin directory)".to_string(),
        });
    }
    if !dry_run {
        std::fs::remove_dir_all(plugin_dir)?;
    }
    Ok(UninstallReport {
        client: McpClient::Antigravity,
        path: plugin_dir.to_path_buf(),
        removed: true,
        modified: !dry_run,
        detail: if dry_run {
            "would remove plugin directory".to_string()
        } else {
            "removed plugin directory".to_string()
        },
    })
}

fn uninstall_json_config(
    client: McpClient,
    path: &Path,
    top_key: &str,
    dry_run: bool,
) -> Result<UninstallReport> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => {}
        Ok(_) => {
            return Ok(UninstallReport {
                client,
                path: path.to_path_buf(),
                removed: false,
                modified: false,
                detail: "not installed".to_string(),
            });
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(UninstallReport {
                client,
                path: path.to_path_buf(),
                removed: false,
                modified: false,
                detail: "not installed".to_string(),
            });
        }
        Err(err) => return Err(err.into()),
    }

    let mut root = read_json_object_strict(path)?;
    let removed = root
        .get_mut(top_key)
        .and_then(serde_json::Value::as_object_mut)
        .is_some_and(|servers| servers.remove(SERVER_KEY).is_some());

    if !removed {
        return Ok(UninstallReport {
            client,
            path: path.to_path_buf(),
            removed: false,
            modified: false,
            detail: "not installed".to_string(),
        });
    }

    if !dry_run {
        let formatted = serde_json::to_string_pretty(&root).map_err(|e| {
            BeastError::Config(format!("failed to serialize {}: {e}", path.display()))
        })?;
        atomic_write_utf8(path, &format!("{formatted}\n"))?;
    }

    Ok(UninstallReport {
        client,
        path: path.to_path_buf(),
        removed: true,
        modified: !dry_run,
        detail: if dry_run {
            format!("would remove '{SERVER_KEY}' from {top_key}")
        } else {
            format!("removed '{SERVER_KEY}' from {top_key}")
        },
    })
}

fn uninstall_codex_toml(path: &Path, dry_run: bool) -> Result<UninstallReport> {
    let raw = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(UninstallReport {
                client: McpClient::Codex,
                path: path.to_path_buf(),
                removed: false,
                modified: false,
                detail: "not installed".to_string(),
            });
        }
        Err(err) => return Err(err.into()),
    };
    let existing = raw.trim_start_matches('\u{FEFF}');
    let Some((start, end)) = find_toml_section_range(existing, CODEX_SECTION_HEADER) else {
        return Ok(UninstallReport {
            client: McpClient::Codex,
            path: path.to_path_buf(),
            removed: false,
            modified: false,
            detail: "not installed".to_string(),
        });
    };

    if !dry_run {
        let before = existing[..start].trim_end_matches(['\r', '\n']);
        let after = existing[end..].trim_start_matches(['\r', '\n']);
        let updated = match (before.is_empty(), after.is_empty()) {
            (true, true) => String::new(),
            (true, false) => format!("{}\n", after.trim_end_matches(['\r', '\n'])),
            (false, true) => format!("{before}\n"),
            (false, false) => format!("{before}\n\n{}\n", after.trim_end_matches(['\r', '\n'])),
        };
        atomic_write_utf8(path, &updated)?;
    }

    Ok(UninstallReport {
        client: McpClient::Codex,
        path: path.to_path_buf(),
        removed: true,
        modified: !dry_run,
        detail: if dry_run {
            format!("would remove {CODEX_SECTION_HEADER}")
        } else {
            format!("removed {CODEX_SECTION_HEADER}")
        },
    })
}

/// Returns post-uninstall instructions for removing the `bs` binary itself and verifying cleanup.
#[must_use]
pub fn binary_uninstall_instructions() -> &'static str {
    "To uninstall the `bs` binary itself:\n  - npm:   npm uninstall -g @priaansh-gupta/beast-search\n  - cargo: cargo uninstall bs-cli\n  - cache: remove ~/.cache/beast-search/ (optional)\n\nVerify removal:\n  - bs uninstall --dry-run   (should report no installed clients)\n  - bs --version             (should report command not found after binary removal)"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::McpModeArg;
    use crate::install_mcp::{
        has_copilot_instructions_block, install_mcp_configs_for_clients,
        upsert_copilot_instructions,
    };

    #[test]
    fn antigravity_plugin_detection_accepts_v050_and_legacy_layouts() {
        let tmp = tempfile::tempdir().unwrap();
        let modern = tmp.path().join("modern").join("beast-search");
        std::fs::create_dir_all(modern.join("rules")).unwrap();
        std::fs::write(modern.join("rules").join("beast-search.md"), "# rules\n").unwrap();
        assert!(is_beast_plugin_dir(&modern));

        let modern_hooks = tmp.path().join("modern-hooks").join("beast-search");
        std::fs::create_dir_all(modern_hooks.join("hooks")).unwrap();
        std::fs::write(modern_hooks.join("hooks").join("hooks.json"), "{}\n").unwrap();
        assert!(is_beast_plugin_dir(&modern_hooks));

        let legacy = tmp.path().join("legacy").join("beast-search");
        std::fs::create_dir_all(legacy.join("rules")).unwrap();
        std::fs::write(legacy.join("rules").join("AGENTS.md"), "# legacy\n").unwrap();
        assert!(is_beast_plugin_dir(&legacy));
    }

    #[test]
    fn vscode_uninstall_removes_mcp_entry_and_copilot_marker_block() {
        let tmp = tempfile::tempdir().unwrap();
        install_mcp_configs_for_clients(
            &[McpClient::Vscode],
            Path::new(r"C:\Users\Jane Doe\bin\bs.exe"),
            McpModeArg::Lean,
            &[],
            false,
            Some(tmp.path()),
            Some(tmp.path()),
        )
        .unwrap();

        let copilot = copilot_instructions_path(tmp.path());
        assert!(has_copilot_instructions_block(&copilot));

        let dry = uninstall_mcp_configs_for_clients(
            &[McpClient::Vscode],
            true,
            Some(tmp.path()),
            Some(tmp.path()),
        )
        .unwrap();
        assert!(dry[0].removed);
        assert!(!dry[0].modified);
        assert!(has_copilot_instructions_block(&copilot));

        let real = uninstall_mcp_configs_for_clients(
            &[McpClient::Vscode],
            false,
            Some(tmp.path()),
            Some(tmp.path()),
        )
        .unwrap();
        assert!(real[0].removed);
        assert!(real[0].modified);
        assert!(!copilot.exists());

        // Re-running uninstall is an idempotent no-op.
        let again = uninstall_mcp_configs_for_clients(
            &[McpClient::Vscode],
            false,
            Some(tmp.path()),
            Some(tmp.path()),
        )
        .unwrap();
        assert!(!again[0].removed);
        assert!(!again[0].modified);
    }

    #[test]
    fn inspect_detects_copilot_marker_only_install_and_uninstalls_it() {
        let tmp = tempfile::tempdir().unwrap();
        let copilot = copilot_instructions_path(tmp.path());
        assert!(upsert_copilot_instructions(&copilot).unwrap());

        let infos = inspect_installed_beast_clients(Some(tmp.path()), Some(tmp.path())).unwrap();
        let vscode = infos
            .iter()
            .find(|i| i.client == McpClient::Vscode)
            .unwrap();
        assert_eq!(vscode.state, InstalledState::Installed);

        let removed = uninstall_mcp_configs_for_clients(
            &[McpClient::Vscode],
            false,
            Some(tmp.path()),
            Some(tmp.path()),
        )
        .unwrap();
        assert!(removed[0].removed);
        assert!(removed[0].modified);
        assert!(!copilot.exists());
    }

    #[test]
    fn uninstall_preserves_siblings_and_refuses_malformed_json() {
        let tmp = tempfile::tempdir().unwrap();
        let cursor_path = client_config_path(McpClient::Cursor, tmp.path(), tmp.path());
        std::fs::create_dir_all(cursor_path.parent().unwrap()).unwrap();
        std::fs::write(
            &cursor_path,
            r#"{"mcpServers":{"other":{"command":"other"},"beast-search":{"command":"bs","args":["mcp"]}},"unrelated":true}"#,
        )
        .unwrap();

        let reports = uninstall_mcp_configs_for_clients(
            &[McpClient::Cursor],
            false,
            Some(tmp.path()),
            Some(tmp.path()),
        )
        .unwrap();
        assert!(reports[0].removed);
        let parsed: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&cursor_path).unwrap()).unwrap();
        assert!(parsed["mcpServers"]["other"].is_object());
        assert!(parsed["mcpServers"].get("beast-search").is_none());
        assert_eq!(parsed["unrelated"], serde_json::json!(true));

        let bad_content = "{not valid json";
        std::fs::write(&cursor_path, bad_content).unwrap();
        assert!(
            uninstall_mcp_configs_for_clients(
                &[McpClient::Cursor],
                false,
                Some(tmp.path()),
                Some(tmp.path()),
            )
            .is_err()
        );
        assert_eq!(std::fs::read_to_string(&cursor_path).unwrap(), bad_content);
    }
}

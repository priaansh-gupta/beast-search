# Uninstalling Beast Search (`bs uninstall` / `bs uninstall-mcp`)

`bs uninstall` (alias `bs uninstall-mcp`) surgically removes the `beast-search` MCP entry or Antigravity plugin directory from local IDEs and CLIs without touching sibling MCP servers or unrelated config keys. It supports `--dry-run`, `--client`, `--all`, and `-y`, and prints exact commands for removing the `bs` binary itself afterward.

## Part 1: Marketing Overview

Removing an MCP server should never mean deleting an entire editor config file or accidentally wiping sibling servers you spent time tuning. Many CLI tools leave stale entries scattered across hidden directories or overwrite shared JSON/TOML settings during cleanup.

`bs uninstall` inspects all 12 supported AI clients, refuses to overwrite damaged configuration files, skips unsafe symlink paths, and removes only the Beast Search entry. Re-running it on already-cleaned clients is a safe no-op, and preview mode shows every change before touching disk.

**Who uses `bs uninstall`:**
- **Developers switching editors** who want clean removal without breaking sibling MCP servers.
- **Team administrators** rolling back registrations safely and predictably across machines.
- **Caution-first users** previewing every planned deletion before committing changes.

---

## Part 2: Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    A["bs uninstall (CLI)"] --> B{"Interactive TTY & no flags?"}
    B -- Yes --> C["Interactive Uninstall Wizard"]
    B -- No --> D["--client / --all / auto-inspect"]
    C --> E["probe_client_installed (12 clients)"]
    D --> E
    E --> F{"Client State"}
    F -- "NotInstalled" --> G["No-op (skipped)"]
    F -- "MalformedJson" --> H["Refuse to clobber (error)"]
    F -- "Installed" --> I{"Client Kind"}
    I -- "Antigravity" --> J["Verify non-symlink plugin dir & remove"]
    I -- "Codex" --> K["Remove [mcp_servers.beast-search] section"]
    I -- "JSON Clients" --> L["Delete beast-search key atomically"]
    J --> M["Print binary uninstall instructions"]
    K --> M
    L --> M
```

### Exact CLI Syntax & Flags

```text
bs uninstall [OPTIONS]
bs uninstall-mcp [OPTIONS]
```

| Flag | Default | Description |
| --- | --- | --- |
| `--client <CLIENT>` | none | Specific client(s) to uninstall (repeatable, comma-separated, or `all`). |
| `--all` | `false` | Uninstall from all clients where Beast Search is currently installed. |
| `--dry-run` | `false` | Show what would be removed without modifying any files. |
| `-y`, `--yes` | `false` | Skip interactive prompts and confirmation. |

Common examples:

```bash
# Interactive wizard (TTY only)
bs uninstall

# Preview removals without touching any files
bs uninstall --dry-run

# Remove from all detected clients non-interactively
bs uninstall --all -y

# Remove from specific clients only
bs uninstall --client cursor,vscode

# Remove Antigravity plugin bundle only
bs uninstall-mcp --client antigravity
```

### Binary Removal & Verification

When `--dry-run` is not set, `bs uninstall` prints the follow-up commands to remove the binary itself:

```text
To uninstall the `bs` binary itself:
  - npm:   npm uninstall -g @priaansh-gupta/beast-search
  - cargo: cargo uninstall bs-cli
  - cache: remove ~/.cache/beast-search/ (optional)

Verify removal:
  - bs uninstall --dry-run   (should report no installed clients)
  - bs --version             (should report command not found after binary removal)
```

### `config.toml` Toggles

`bs uninstall` does not delete your `config.toml` automatically. If you want to reset settings to defaults before removing the binary, run `bs config reset`.

### Safety & Self-Healing Rules

- **Sibling preservation:** Removes only the `beast-search` key from `mcpServers`, `servers`, `context_servers`, or `mcp`, and only `[mcp_servers.beast-search]` from `~/.codex/config.toml`.
- **Symlink guard:** Refuses to traverse or delete a symlinked Antigravity plugin directory.
- **Unrecognized directory guard:** Only removes `~/.gemini/config/plugins/beast-search` when it matches the `beast-search` slug and contains a recognized plugin marker (`plugin.json`, `mcp_config.json`, `hooks/hooks.json`, `rules/beast-search.md`, or legacy v0.4.x markers `hooks.json` / `rules/AGENTS.md` kept for backwards compatibility).
- **Malformed JSON protection:** Never overwrites a corrupt JSON config; returns an explicit error instead.
- **Atomic writes:** Uses BOM-free UTF-8 atomic writes (`atomic_write_utf8`) with Windows rename retry backoff.
- **Idempotency:** Running `bs uninstall --all -y` twice exits cleanly with `skipped` / not-installed status.

### Honest Zero-Key Boundaries

- Runs 100% locally with zero API keys and zero network requests.
- Does not remove the `bs` executable itself, your `config.toml`, or `~/.cache/beast-search/`; those steps are printed explicitly so nothing is deleted unexpectedly.

### FAQ

**Will `bs uninstall` delete my other MCP servers?**
No. Only the `beast-search` key or `[mcp_servers.beast-search]` section is removed; all other entries stay untouched.

**What if one of my IDE config files has invalid JSON?**
`bs uninstall` detects it as `MalformedJson` and refuses to overwrite the file so you do not lose existing configuration.

**Does `bs uninstall` remove the `bs` CLI binary too?**
No. It cleanly removes IDE/client registrations and prints the exact `npm`, `cargo`, and cache-removal commands to finish uninstalling the binary.

[Docs Index](README.md)

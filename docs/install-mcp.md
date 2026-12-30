# Installing Beast Search MCP (`bs install` / `bs install-mcp`)

`bs install` (alias `bs install-mcp`) auto-detects up to 12 supported AI IDEs and CLIs, backs up existing config files as `.bak`, and registers the native `bs` binary atomically without overwriting sibling MCP servers. Run it without flags in a terminal for the interactive 3-step wizard, or pass `--client`, `--mode`, `--tools`, `--dry-run`, or `-y` for scripted setups.

## Part 1: Marketing Overview

Manually connecting a tool server to every AI coding assistant means hunting down a different config file for each editor, matching each app's exact formatting rules, and risking a single misplaced comma that breaks your entire setup.

Beast Search automates installation across up to twelve popular AI editors and command-line assistants. It detects what you have installed, backs up every existing file before touching it, and registers cleanly alongside your other servers, without overwriting anything else you already use.

Who it's for:

- **Developers using multiple AI editors** who want one reliable setup instead of editing config files by hand.
- **Teams onboarding new machines** looking for safe, repeatable, backed-up installation with dry-run previews.
- **Context-conscious users** who prefer lean, minimal tool discovery right out of the box.

---

## Part 2: Technical Reference

### Architecture Diagram

<!-- sanitize:comparison-start -->
```mermaid
flowchart LR
    A["bs install (CLI)"] --> B["resolve_native_binary_path"]
    B --> C{"Interactive TTY & no flags?"}
    C -- Yes --> D["3-Step Wizard (mode -> tools -> clients)"]
    C -- No --> E["detect_clients or --client"]
    D --> F["backup (*.bak)"]
    E --> F
    F --> G{"Client Format"}
    G -- "Antigravity" --> H["Plugin Dir (no agents/ dir)"]
    G -- "Codex" --> I["TOML [mcp_servers.beast-search]"]
    G -- "VS Code / Zed / OpenCode" --> J["JSON (servers / context_servers / mcp)"]
    G -- "Claude / Cursor / Gemini / Windsurf / Cline" --> K["JSON (mcpServers)"]
    H --> L["atomic_write_utf8"]
    I --> L
    J --> L
    K --> L
```
<!-- sanitize:comparison-end -->

### Exact CLI Syntax & Flags

```text
bs install [OPTIONS]
bs install-mcp [OPTIONS]
```

| Flag | Default | Description |
| --- | --- | --- |
| `--client <CLIENT>` | auto-detect | Target one client: `antigravity`, `claude`, `claude-code`, `claude-desktop`, `cursor`, `codex`, `gemini`, `vscode`, `windsurf`, `cline`, `zed`, `opencode`. |
| `--dry-run` | `false` | Print intended config changes without writing any files. |
| `-y`, `--yes` | `false` | Skip interactive prompts and configure all detected clients. |
| `--mode <MODE>` | `lean` | MCP tool mode to register: `lean`, `discover`, `full`, or `custom`. |
| `--tools <LIST>` | none | Comma-separated enabled MCP tools (implies `--mode custom`). |

Common examples:

```bash
# Interactive 3-step wizard (TTY only)
bs install

# Preview auto-detected clients without modifying files
bs install --dry-run

# Non-interactive install for all detected clients in discover mode
bs install -y --mode discover

# Configure Cursor with a custom subset of tools
bs install-mcp --client cursor --tools search,fetch,docs,pkg,research

# Install Antigravity plugin bundle
bs install --client antigravity --mode lean
```

### Supported Clients & Config Paths

<!-- sanitize:comparison-start -->
| Client Flag | Top Key / Format | Default Path |
| --- | --- | --- |
| `antigravity` | Plugin dir + `mcpServers` | `~/.gemini/config/plugins/beast-search/` |
| `claude` | `mcpServers` (JSON) | `~/.claude.json` |
| `claude-code` | `mcpServers` (JSON) | `~/.claude/settings.json` |
| `claude-desktop` | `mcpServers` (JSON) | Windows `%APPDATA%\Claude\claude_desktop_config.json`; macOS `~/Library/Application Support/Claude/claude_desktop_config.json`; Linux `~/.config/Claude/claude_desktop_config.json` |
| `cursor` | `mcpServers` (JSON) | `~/.cursor/mcp.json` |
| `codex` | `[mcp_servers.beast-search]` (TOML) | `~/.codex/config.toml` |
| `gemini` | `mcpServers` (JSON) | `~/.gemini/settings.json` |
| `vscode` | `servers` (JSON) | `%APPDATA%\Code\User\mcp.json` / macOS `~/Library/Application Support/Code/User/mcp.json` / Linux `~/.config/Code/User/mcp.json` |
| `windsurf` | `mcpServers` (JSON) | `~/.codeium/windsurf/mcp_config.json` |
| `cline` | `mcpServers` (JSON) | `<Code User>/globalStorage/saoudrizwan.claude-dev/settings/cline_mcp_settings.json` |
| `zed` | `context_servers` (JSON) | Windows `%APPDATA%\Zed\settings.json`; macOS/Linux `~/.config/zed/settings.json` |
| `opencode` | `mcp` (JSON, `type: "local"`) | `~/.config/opencode/opencode.json` |
<!-- sanitize:comparison-end -->

### Generated Config Examples

Standard JSON clients (`mcpServers`):

```json
{
  "mcpServers": {
    "beast-search": {
      "command": "/usr/local/bin/bs",
      "args": ["mcp", "--mode", "discover"]
    }
  }
}
```

OpenCode (`~/.config/opencode/opencode.json`):

```json
{
  "mcp": {
    "beast-search": {
      "type": "local",
      "command": ["/usr/local/bin/bs", "mcp"],
      "enabled": true
    }
  }
}
```

Codex (`~/.codex/config.toml`):

```toml
[mcp_servers.beast-search]
command = "/usr/local/bin/bs"
args = ["mcp"]
```

### `config.toml` Toggles

When you use the interactive 3-step wizard, your chosen mode and tool list are persisted (best-effort) to `config.toml`:

```toml
mcp_mode = "lean"
enabled_tools = ["search", "fetch"]
```

### Safety, Backup & Self-Healing Rules

- **Atomic writes with retry:** Writes to a sibling temp file, calls `sync_all()`, and retries transient Windows `PermissionDenied` rename locks with backoff (`10, 20, 50, 100, 200ms`).
- **Backups:** Always copies an existing target config to `<filename>.bak` before replacing it.
- **No false-positive detection:** Empty parent folders or `~` never count as installed clients.
- **Zero-IDE guidance:** When no supported IDE is detected, `bs install` prints CLI-only instructions and a copy-paste `mcpServers` snippet.
- **Strict JSON parsing:** Malformed existing JSON files return an explicit error instead of being overwritten.

### Honest Zero-Key Boundaries

- Installation requires zero API keys and makes zero network requests.
- Existing unrelated MCP server entries in your JSON or TOML files are left intact.
- Antigravity plugin installation writes the embedded `plugin.json`, `hooks/hooks.json`, `rules/beast-search.md`, `skills/beast-search/`, and `mcp_config.json` (with no `agents/` directory), and copies `sources/` and `assets/bs-logo.png` when run from a repository checkout.

### FAQ

**Does `bs install` overwrite my other MCP servers?**
No. It parses the existing JSON or TOML file strictly, backs it up to `<filename>.bak`, and updates only the `beast-search` entry.

**What if I use a Windows `.cmd` or `.ps1` wrapper to launch `bs`?**
`resolve_native_binary_path` detects shim extensions (`.cmd`, `.bat`, `.ps1`) and resolves the sibling native `bs.exe` (or the cached binary under `~/.cache/beast-search/v<version>/`) while stripping `\\?\` verbatim prefixes.

**How do I use `bs install` inside a CI script or dotfile bootstrap?**
Pass `-y` (or `--client <name>`) to bypass interactive prompts; the installer also automatically disables prompts when `stdin` or `stdout` is not a TTY.

[Docs Index](README.md)

# Beast Search Skills & Plugin Bundle

Beast Search ships **31 focused `SKILL.md` playbooks** inside `skills/` plus a plugin manifest (`plugin.json`), routing rules (`rules/AGENTS.md`), and a `SessionStart` hook (`hooks.json`). The plugin bundle has no `agents/` directory; it works directly with the host IDE's native agent through skills and MCP tools.

## Part 1 — Marketing Overview

Giving an AI coding assistant dozens of raw commands does not guarantee it picks the cleanest option. Without focused routing guidance, models often scrape bulky pages manually, overlook lightweight documentation endpoints, or waste context budget on verbose output.

Beast Search packages **31 task-specific skills** alongside the MCP server, keeping the full catalog reachable behind a tiny two-tool discovery mode. Each skill teaches the model when to call `bs` and how to keep responses compact and high-signal—without adding a separate agent runtime or background orchestrator.

**Who uses the skills & plugin bundle:**
- **Developers using AI IDEs** who want smart, automatic tool selection out of the box.
- **Team leads** replacing ad-hoc prompt templates with one versioned, auditable routing bundle.
- **Context-conscious builders** keeping assistant token usage minimal while retaining access to every capability.

---

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    A["bs install --client antigravity"] --> B["~/.gemini/config/plugins/beast-search/"]
    B --> C["plugin.json (metadata & prompts)"]
    B --> D["mcp_config.json (bs mcp args)"]
    B --> E["hooks.json (SessionStart context)"]
    B --> F["rules/AGENTS.md (routing rules)"]
    B --> G["skills/ (31 SKILL.md playbooks)"]
    B --> H["assets/bs-logo.png (optional)"]
    C --> I["Host IDE Native Agent (no agents/ dir)"]
    D --> I
    E --> I
    F --> I
    G --> I
```

### Plugin Bundle Layout

When installed into Antigravity (`~/.gemini/config/plugins/beast-search/`), `bs install` writes:

| File / Directory | Source | Purpose |
| --- | --- | --- |
| `plugin.json` | Embedded in binary | Display name, version (`0.2.0`), description, logo path, and 3 suggested prompts. |
| `mcp_config.json` | Generated | Registers `beast-search` under `mcpServers` pointing at the native `bs` binary. |
| `hooks.json` | Embedded in binary | `SessionStart` hook injecting a brief one-line context reminder. |
| `rules/AGENTS.md` | Embedded in binary | Concise routing rules (tool categories, smart input resolution, token hygiene). |
| `skills/` | Copied when run from repo checkout | 31 focused `SKILL.md` playbooks (umbrella + domain workflows). |
| `assets/bs-logo.png` | Copied when run from repo checkout | Optional plugin icon. |

> Note: There is **no `agents/` directory** in the Beast Search plugin bundle.

### Included Skills (31 Folders)

- **Umbrella:** `beast-search`
- **Core web & research:** `search`, `fetch`, `research`, `sources`
- **Developer & ecosystem:** `git`, `docs`, `pkg`, `dataset`, `apis`, `free`, `files`
- **Design & growth:** `ui`, `fonts`, `colors`, `design`, `audit`
- **Startups, funding & communities:** `startups`, `investors`, `sponsors`, `communities`, `visas`, `academia`
- **Intelligence, news & media:** `jobs`, `hunter`, `news`, `media`, `music`, `books`, `papers`, `patents`

### Exact CLI Syntax (Installing & Updating the Bundle)

```bash
# Install the Antigravity plugin bundle (writes plugin.json, hooks.json, rules/AGENTS.md, mcp_config.json, and skills/)
bs install --client antigravity

# Preview changes without writing files
bs install --client antigravity --dry-run

# Install using progressive-discovery 2-tool MCP mode
bs install --client antigravity --mode discover
```

Note that `bs install` copies `skills/` and `assets/bs-logo.png` when invoked from a repository checkout where those directories exist in the current working directory.

### `hooks.json` Reference

```json
{
  "beast-search-session": {
    "SessionStart": [
      {
        "type": "command",
        "command": "node -e \"process.stdout.write(JSON.stringify({additionalContext:'Beast Search (bs) plugin active: 43 zero-key tools (web/fetch/research/jobs/hunter/prospects/safety/news/media/music/books/ui/fonts/colors/apis/free/investors/sponsors/visas/communities/batch). Run bs install to configure IDEs or bs --help.'}))\"",
        "timeout": 5
      }
    ]
  }
}
```

### `config.toml` Toggles

Plugin routing respects your active `mcp_mode` and feature toggles in `config.toml`:

```toml
mcp_mode = "lean"
enabled_tools = ["search", "fetch"]
```

### Caching, Safety & Self-Healing Notes

- The `SessionStart` hook runs with a `5` second timeout and emits a single JSON `additionalContext` string without network calls.
- All file writes inside the plugin directory use atomic UTF-8 temp-file-and-rename writes (`atomic_write_utf8`).
- `rules/AGENTS.md` reminds agents to respect SSRF boundaries, use `--text-only` on social list calls, and prefer `lean` mode for minimal token footprint.
- If a client config fails to parse during installation, `bs install` aborts with an explicit config error rather than overwriting your file.

### Honest Zero-Key Boundaries

- Skills and routing rules require zero API keys and work offline with any compatible editor.
- The `SessionStart` hook in `hooks.json` invokes `node` to print JSON; if `node` is not installed on the machine, the hook simply fails gracefully while the MCP server and skills continue to work.

### FAQ

**Does Beast Search ship custom subagents in an `agents/` folder?**
No. Beast Search provides skills, routing rules, a session hook, and an MCP server, all used directly by your IDE's native agent.

**Why did `skills/` not appear when I ran `bs install` from my home directory?**
The binary embeds `plugin.json`, `hooks.json`, and `rules/AGENTS.md`, while `skills/` and `assets/bs-logo.png` are copied when `bs install` is run from a repository checkout containing those folders.

**How do I remove the plugin bundle cleanly?**
Run `bs uninstall --client antigravity`. It removes only the recognized `beast-search` plugin directory and refuses to traverse symlinks.

[Docs Index](README.md)

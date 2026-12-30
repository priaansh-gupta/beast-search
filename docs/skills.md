# Beast Search Skills & Plugin Bundle (`v0.5.0`)

Beast Search ships **1 unified `SKILL.md` playbook** with **7 lazy domain `references/`** inside `skills/beast-search/`, routing all **`53` `bs_run` MCP actions** (`markets` #53) without flooding your IDE's context window.

## Part 1: Marketing Overview

Loading dozens of separate skill files into every conversation burns prompt budget before you ask a question. Beast Search consolidates all workflows into a single lightweight router skill (`SKILL.md`) that lazily loads only the relevant domain reference guide on demand.

**Who uses the unified skill bundle:**
- **Developers using AI IDEs** who want fast, automatic `bs_run` routing out of the box.
- **Team leads** replacing scattered prompt templates with one versioned, auditable routing bundle.
- **Context-conscious builders** keeping assistant token usage minimal while retaining access to all `53` actions.

---

## Part 2: Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    A["bs install --client antigravity"] --> B["~/.gemini/config/plugins/beast-search/"]
    B --> C["plugin.json (metadata & prompts)"]
    B --> D["mcp_config.json (bs mcp)"]
    B --> E["skills/beast-search/SKILL.md (1 unified skill)"]
    E --> F["references/ (7 lazy domain guides)"]
    C --> G["Host IDE Native Agent (no agents/ dir)"]
    D --> G
    E --> G
```

### Unified Skill Layout (`1` Skill + `7` Lazy References)

```text
skills/beast-search/
├── SKILL.md
└── references/
    ├── academia-security.md
    ├── auth-safety.md
    ├── business-life.md
    ├── dev-design-audit.md
    ├── local-analytics.md
    ├── research-web.md
    └── social-media-news.md
```

| Reference File | Covered Domains & Actions |
| --- | --- |
| `research-web.md` | `search`, `search_batch`, `fetch`, `fetch_batch`, `extract`, `map`, `research`, `batch`, `docs`, `dataset` |
| `dev-design-audit.md` | `git`, `pkg`, `audit`, `design`, `ui`, `fonts`, `colors`, `apis`, `free`, `skill_search`, `mcp_search` |
| `academia-security.md` | `papers`, `patents`, `academia`, `books`, `osint` (`hunter`), `vuln`, `site_check`, `legal`, `safety` |
| `social-media-news.md` | `news`, `reddit`, `youtube`, `x`, `linkedin`, `insta`, `facebook`, `tiktok`, `doomscroll`, `media`, `music`, `communities` |
| `business-life.md` | `jobs`, `startups`, `investors`, `sponsors`, `prospects`, `shop`, `deals`, `markets` (#53), `visas`, `maps`, `events_calc`, `watch`, `intent` |
| `local-analytics.md` | `local`, `analytics`, `status`, `config` |
| `auth-safety.md` | `bs auth` OS keyring safety, SSRF boundaries, untrusted-data framing, and zero-key defaults |

### Exact CLI Syntax (Installing & Updating the Bundle)

```bash
# Install the Antigravity plugin bundle (writes plugin.json, mcp_config.json, and skills/beast-search/)
bs install --client antigravity

# Preview changes without writing files
bs install --client antigravity --dry-run
```

Note that `bs install` copies `skills/beast-search/` when invoked from a repository checkout where `skills/` exists in the current working directory. All `53` canonical `bs_run` actions (`52` leaf `batch` actions, including `markets` #53) are exposed through the single `bs_run` MCP tool (`readOnlyHint: true`, `destructiveHint: false`, `idempotentHint: true`).

### Caching, Safety & Self-Healing Notes

- All file writes inside the plugin directory use atomic UTF-8 temp-file-and-rename writes.
- `SKILL.md` instructs agents to default to `text_only: true`, `budget_tokens`, and `wrap_untrusted: true`, and to batch independent lookups in a single `batch` DAG.
- Never paste credentials, API keys, or OTPs into chat; optional non-YouTube social auth uses local `bs auth`.
- If a client config fails to parse during installation, `bs install` aborts with an explicit error rather than overwriting your file.

### FAQ

**Why 1 unified skill instead of 31 separate skill folders?**
One router `SKILL.md` plus 7 lazy `references/` keeps startup prompt overhead tiny while keeping all `53` `bs_run` actions accurately documented and reachable on demand.

**Does Beast Search ship custom subagents in an `agents/` folder?**
No. Beast Search provides the unified skill bundle and the single-tool `bs_run` MCP server, used directly by your IDE's native agent.

**How do I remove the plugin bundle cleanly?**
Run `bs uninstall --client antigravity`. It removes only the recognized `beast-search` plugin directory and refuses to traverse symlinks.

[Docs Index](README.md)

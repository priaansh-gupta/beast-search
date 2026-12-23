# UI Libraries, Theme Presets & CRO Frameworks (`bs ui`)

`bs ui` searches an embedded, offline catalog of 150+ open-source UI libraries, 50 named theme presets, and 23 Conversion Rate Optimization (CRO) and behavioral psychology frameworks. It answers immediately with zero network requests and zero API keys.

Back to [Docs Index](README.md) · [Design Tokens](design.md) · [Fonts](fonts.md) · [Colors](colors.md)

## Part 1 — Marketing Overview

Starting a frontend project often turns into an hour of searching for the right React, Vue, or Svelte component library, picking a cohesive palette and typography stack, and reviewing landing-page layout principles. Bookmarks go stale and search results get crowded with sponsored listicles.

`bs ui` keeps a clean, curated catalog right inside the tool. Filter component libraries by framework, category, or visual style, browse 50 ready-to-use theme presets with matching font and color tokens, or pull 23 conversion-optimization frameworks before writing landing-page copy.

**Who uses `bs ui`:**
- **Frontend engineers** picking modern component libraries without wading through sponsored listicles.
- **Designers & indie makers** choosing cohesive theme presets, fonts, and color tokens offline.
- **Product marketers** referencing proven landing-page layout and psychology frameworks right from the terminal.

---

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs ui / MCP: ui"] --> Mode{"Selected Mode"}
    Mode -->|"--cro"| CRO["23 Embedded CRO Frameworks"]
    Mode -->|"--theme list or <name>"| Themes["50 Named Theme Presets"]
    Mode -->|"default search"| Catalog["150+ UI Libraries Index"]
    CRO --> Out["Formatted Summary or --json"]
    Themes --> Out
    Catalog --> Out
```

### CLI Syntax & Flags

```text
bs ui [query] [OPTIONS]
```

| Flag | Default | Purpose |
| :--- | :--- | :--- |
| `[query]` | none | Search query for a library, component, pattern, or style. |
| `--framework <fw>` | none | Filter by framework (`react`, `vue`, `svelte`, `css`, etc.). |
| `--category <cat>` | none | Filter by category. |
| `--style <tag>` | none | Filter by style tag. |
| `--theme <name>` | none | Look up a named theme preset, or pass `list` to list all 50 presets. |
| `--cro` | `false` | Print the 23 CRO and behavioral psychology frameworks. |
| `--limit <n>` | `25` | Maximum entries returned (clamped to `1..=100`). |
| `--json` | `false` | Emit structured JSON output. |

### Examples

```bash
bs ui table --framework react --limit 5
bs ui --theme list --json
bs ui --cro
```

### MCP Tool

Tool name: `ui` (available in `full`, `custom`, and `discover` modes; part of the **43-tool** `full` catalog). Runs offline (`openWorldHint: false`).

**Request:**

```json
{
  "name": "ui",
  "arguments": {
    "query": "table",
    "framework": "react",
    "limit": 5
  }
}
```

**Sample Response (abbreviated):**

```json
{
  "entries": [
    {
      "name": "TanStack Table",
      "kind": "Library",
      "category": "data-display",
      "url": "https://tanstack.com/table"
    }
  ]
}
```

To retrieve theme presets over MCP, pass `"theme": "list"` or a preset ID. To get CRO frameworks, pass `"cro": true`.

### `config.toml` Toggles

```toml
[features.design]
enabled = true
ui = true
```

### Caching, Rate Limits & Self-Healing Errors

- Because the catalog is compiled into the `bs` binary, `bs ui` has zero network latency, zero rate limits, and works fully offline.
- If a strict filter combination returns no matches, broaden `--framework`, `--category`, or `--style`. Unknown flags return a structured `ErrorEnvelope` with a valid `retry_example`.

### Zero-Key Boundaries

- Completely offline and zero-key; no external calls are made.
- Catalog entries link to upstream repositories; verify current maintenance status and licensing before adopting a dependency.

### FAQs

**Does `bs ui` require internet access?**
No. All 150+ libraries, 50 theme presets, and 23 CRO frameworks are embedded locally.

**How do I list every built-in theme preset?**
Run `bs ui --theme list` (add `--json` for structured tokens).

[Docs Index](README.md)

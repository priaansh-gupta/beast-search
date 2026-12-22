# Fonts & Colors — Open-Source Fonts & Typography (`bs fonts`)

`bs fonts` searches 113 curated open-source fonts offline (Google Fonts, Fontshare, Bunny Fonts, Open Foundry), queries the zero-key **`1,700+`** Fontsource catalog (`--fontsource`), suggests heading/body/mono pairings (`--pairing`), generates fluid type scales (`--scale`), and runs typography hygiene checks (`--hygiene`). It works as a fast **`fontsource typography scale generator cli`**.

Back to [Docs Index](README.md) · [Colors](colors.md) · [Design Tokens](design.md) · [UI Libraries](ui.md)

## Part 1 — Marketing Overview

Picking readable, matching typefaces usually takes too much guesswork. Designers bounce between foundry sites, check available weights, calculate fluid `clamp()` scales by hand, and test heading-plus-body combinations just to find a balanced pairing without commercial desktop licensing fees.

`bs fonts` gives you instant answers from the terminal. Search the curated offline catalog, tap **`1,700+`** families via `--fontsource`, ask for `--pairing` recommendations tied to a visual style, generate modular `px`/`rem`/`clamp()` scales (`xs`–`4xl`) with `--scale`, and validate readability with `--hygiene`.

Frontend developers, designers, and solo founders use `bs fonts` to set up clean typography systems in minutes instead of browsing ad-supported font aggregators.

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs fonts / MCP: fonts"] --> Mode{"Mode"}
    Mode -->|"--pairing <name>"| Pair["Curated Pairing Matcher (Heading + Body + Mono)"]
    Mode -->|"--fontsource"| FS["Fontsource Catalog (1,700+ families, 24h cache)"]
    Mode -->|"--scale"| Scale["Modular px/rem/clamp() Fluid Scale (xs-4xl)"]
    Mode -->|"--hygiene"| Hyg["Typography Hygiene Checks"]
    Mode -->|"default"| Cat["113 Curated Offline Open-Source Fonts"]
    Pair --> Out["Text Summary or --json"]
    FS --> Out
    Scale --> Out
    Hyg --> Out
    Cat --> Out
```

### CLI Syntax & Flags

```text
bs fonts [query] [OPTIONS]
```

| Flag | Default | Purpose |
| :--- | :--- | :--- |
| `[query]` | none | Font name, designer, or style query. |
| `--category <cat>` | none | Category filter: `sans-serif`, `serif`, `display`, `mono`, or `handwriting`. |
| `--source <src>` | none | Source filter: `google-fonts`, `fontshare`, `bunny-fonts`, or `open-foundry`. |
| `--pairing <name>` | none | Suggest typography pairings for a style or font name. |
| `--fontsource` | `false` | Query the zero-key **`1,700+`** Fontsource catalog (`google-font-metadata`) with a bounded 24-hour file cache. |
| `--scale` | `false` | Generate a modular `px`/`rem`/`clamp()` fluid type scale (`xs`–`4xl`). |
| `--hygiene` | `false` | Run typography hygiene checks. |
| `--limit <n>` | `25` | Maximum results. |
| `--json` | `false` | Emit structured JSON output. |

### Examples

```bash
bs fonts --pairing editorial --limit 3
bs fonts "inter" --fontsource --json
bs fonts --scale --json
bs fonts --hygiene
```

### MCP Tool

Tool name: `fonts` (available in `full`, `custom`, and `discover` modes; part of the **39-tool** `full` catalog). Runs offline by default (`openWorldHint: false`).

**Request:**

```json
{
  "name": "fonts",
  "arguments": {
    "pairing": "editorial",
    "limit": 3
  }
}
```

**Sample Response (abbreviated):**

```json
[
  {
    "style": "editorial",
    "heading": { "family": "Newsreader" },
    "body": { "family": "Inter" },
    "mono": { "family": "JetBrains Mono" },
    "rationale": "High-contrast serif headings paired with clean geometric body text"
  }
]
```

### `config.toml` Toggles

```toml
[features.design]
enabled = true
fonts = true
```

### Caching, Rate Limits & Self-Healing Errors

- The curated catalog and pairing engine execute locally with zero network calls and zero rate limits.
- `--fontsource` uses a bounded 24-hour local file cache so repeated lookups stay fast and polite.
- Unrecognized `--category` or `--source` tokens are handled gracefully or reported with an `ErrorEnvelope` suggesting valid values.

### Zero-Key & License Boundaries

- Zero API keys required.
- Returns metadata, weights, scales, and upstream CDN URLs; does not bulk-download `.woff2` files.
- Always confirm each font's open-source license on its source page before bundling in commercial software.

### FAQs

**How many fonts are available?**
113 curated open-source families offline plus **`1,700+`** families via `--fontsource`.

**Which font sources are indexed offline?**
`google-fonts`, `fontshare`, `bunny-fonts`, and `open-foundry`.

[Docs Index](README.md)

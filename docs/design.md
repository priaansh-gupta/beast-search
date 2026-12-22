# Design Token & `DESIGN.md` Extractor / Linter (`bs design`)

`bs design` extracts structured `DESIGN.md` specifications, color tokens, typography hierarchies, and style DNA from any public URL, validates specs with `--lint`, exports tokens to DTCG/CSS/Tailwind v4 (`--export`), looks up UX patterns (`--patterns`), and prints responsive breakpoints (`--breakpoints`). It doubles as a **`design.md linter dtcg tailwind exporter`**.

Back to [Docs Index](README.md) · [UI Libraries](ui.md) · [Fonts](fonts.md) · [Colors](colors.md)

## Part 1 — Marketing Overview

Building an interface or documenting an existing brand's visual language usually means inspecting CSS in browser DevTools for hours to copy hex codes, font families, spacing scales, and border radii. Keeping those tokens consistent across design docs, CSS custom properties, and Tailwind v4 configs takes even longer.

`bs design` automates extraction, validation, and export in one zero-key command. Point it at a live URL to generate a structured `DESIGN.md`, run `--lint` to check your spec for gaps, or run `--export dtcg|css|tailwind` to convert tokens cleanly into W3C DTCG JSON, CSS custom properties, or Tailwind v4 `@theme` blocks.

Frontend engineers auditing consistency, designers maintaining living style specs, and AI coding agents enforcing design tokens use `bs design` to replace manual DevTools picking and ad-hoc spreadsheets.

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs design / MCP: design"] --> Mode{"Mode"}
    Mode -->|"--lint <file>"| Lint["DESIGN.md Spec Validator + Findings"]
    Mode -->|"--export dtcg|css|tailwind"| Exp["Token Exporter (DTCG / CSS / Tailwind v4)"]
    Mode -->|"--patterns <query>"| Pat["UX Flows & Design Patterns Lookup"]
    Mode -->|"--breakpoints"| BP["Responsive Breakpoints (xs 390px - 2xl 1536px)"]
    Mode -->|"URL"| Tier{"--cdp-url provided?"}
    Tier -->|"No (Tier 1)"| HTTP["Stealth HTTP Fetch + CSS/HTML Parser"]
    Tier -->|"Yes (Tier 2)"| CDP["External CDP Endpoint (Width x Height)"]
    HTTP --> Ext["Token Extractor (Colors, Typography, Motion)"]
    CDP --> Ext
    Lint --> Out["Markdown or --json Output"]
    Exp --> Out
    Pat --> Out
    BP --> Out
    Ext --> Out
```

### CLI Syntax & Flags

```text
bs design <url> [OPTIONS]
```

| Flag | Default | Purpose |
| :--- | :--- | :--- |
| `<url>` | required (unless offline flag) | Target `http://` or `https://` URL. |
| `--cdp-url <url>` | none | Optional Chrome DevTools Protocol HTTP endpoint for rendered computed styles. |
| `--width <px>` | `1920` | Viewport width in pixels. |
| `--height <px>` | `1080` | Viewport height in pixels. |
| `--lint <file>` | none | Validate a `DESIGN.md` spec and report structured findings. |
| `--export <format>` | none | Export tokens as `dtcg` (W3C DTCG JSON), `css` (custom properties), or `tailwind` (Tailwind v4 `@theme`). |
| `--patterns <query>` | none | Look up UX flows and design patterns. |
| `--breakpoints` | `false` | Print the mobile-first responsive breakpoint table (`xs (390px)`–`2xl (1536px)`). |
| `--json` | `false` | Emit structured JSON output. |

### Examples

```bash
bs design https://example.com --json
bs design --lint ./DESIGN.md
bs design --export tailwind --json
bs design --patterns "onboarding"
bs design --breakpoints
```

### MCP Tool

Tool name: `design` (available in `full`, `custom`, and `discover` modes; part of the **39-tool** `full` catalog).

**Request:**

```json
{
  "name": "design",
  "arguments": {
    "url": "https://example.com"
  }
}
```

**Sample Response (abbreviated):**

```json
{
  "url": "https://example.com",
  "colors": ["#ffffff", "#000000", "#38488f"],
  "fonts": ["system-ui", "sans-serif"],
  "design_md": "# Design Specification\n\n## Palette\n- Background: #ffffff\n..."
}
```

### `config.toml` Toggles

```toml
[features.design]
enabled = true
```

### Caching, Rate Limits & Self-Healing Errors

- By default `bs design` uses zero-browser HTTP fetching and static CSS parsing. Use `--cdp-url` only when you need runtime CSS-in-JS computed styles from your own debugging port.
- Invalid URLs or unreachable CDP endpoints return an `ErrorEnvelope`:

```json
{
  "error": "config",
  "message": "Invalid URL or unreachable CDP endpoint",
  "retry_example": "bs design https://example.com --json",
  "hint": "Pass a valid http(s) URL, or omit --cdp-url to use zero-browser static extraction."
}
```

### Zero-Key Boundaries

- Zero API keys or cloud rendering services required.
- Static HTTP mode cannot evaluate styles injected strictly after client-side JS execution; pass `--cdp-url` when needed.
- Always respect copyright and brand ownership when inspecting third-party sites.

### FAQs

**Do I need Chrome installed to run `bs design`?**
No. Tier 1 runs purely over HTTP and HTML/CSS parsing; `--cdp-url` is optional.

**Which token export formats are supported?**
`dtcg` (W3C DTCG JSON), `css` (custom properties), and `tailwind` (Tailwind v4 `@theme`).

[Docs Index](README.md)

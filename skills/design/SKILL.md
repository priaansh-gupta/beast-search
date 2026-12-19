---
name: design
description: "Extract DESIGN.md color, typography, and style tokens from live URLs (bs design)."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/design` (`bs design`)

Extract a structured `DESIGN.md` token and style specification—colors, typography, spacing, borders, and linked stylesheets—directly from any public URL (no headless browser required by default; optional `--cdp-url`).

## When to Use

- Reverse-engineering visual design tokens from a reference website
- Generating a `DESIGN.md` baseline for consistent frontend styling
- Comparing CSS variables, fonts, and palette rules across pages

## CLI Usage

```bash
# Extract DESIGN.md tokens from a live site
bs design https://example.com/ --json

# Specify custom viewport dimensions
bs design https://example.com/ --width 390 --height 844 --json
```

## MCP Usage

- **Full / custom mode:** `design(url, cdp_url?, width?, height?)`

## Notes

- Zero API keys required; fetches up to 3 same-origin linked `.css` sheets automatically.
- Accepts URLs, bare domains, or keywords via smart URL auto-resolution.
- Pair with `/colors` for WCAG contrast checks and OKLCH scales, `/fonts` for open-source font alternatives, and `/ui` for library selection.

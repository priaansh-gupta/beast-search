---
name: ui
description: "Search 156+ UI libraries, 50 theme presets, and 20+ CRO frameworks (bs ui)."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/ui` (`bs ui`)

Embedded zero-key catalog of 156+ real open-source UI, icon, motion, chart, template, and web-component libraries (500+ structured entries), 50 named theme presets (retro, paper, brutalist, dark/sci-fi, clean/modern/tactile), and 20+ CRO & conversion psychology frameworks.

## When to Use

- Picking open-source component, icon, animation, or charting libraries by framework
- Selecting a cohesive visual theme preset with concrete palette, typography, radius, and shadow tokens
- Pulling structured CRO/psychology prompt packs and landing-page conversion guidance

## CLI Usage

```bash
# Search UI libraries and components
bs ui "data table" --framework react --json
bs ui --category icons --limit 15 --json

# Inspect a named theme preset or CRO framework
bs ui --theme brutalist --json
bs ui --cro cialdini --json
```

## MCP Usage

- **Full / custom mode:** `ui` (when registered) — supports query, framework, category, theme preset, and CRO lookups.

## Notes

- Zero API keys and works offline from the embedded catalog.
- Pair with `/design` to extract tokens from live sites, `/fonts` for typography pairings, `/colors` for OKLCH/WCAG math, and `/audit --cro` for page conversion audits.

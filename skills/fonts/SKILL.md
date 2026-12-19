---
name: fonts
description: "Search 80+ open-source fonts with pairings, CDN URLs, and Tailwind snippets (bs fonts)."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/fonts` (`bs fonts`)

Search an embedded catalog of 80+ real open-source fonts from Google Fonts, Fontshare, Bunny Fonts, and Open Foundry—with category/source filtering, variable font flags, licenses, pairing recommendations, CDN import URLs, and Tailwind config snippets.

## When to Use

- Choosing open-source display, sans-serif, serif, mono, or handwriting typefaces
- Getting balanced heading + body font pairings
- Grabbing ready-to-use CDN import URLs or Tailwind font-family snippets

## CLI Usage

```bash
# Search fonts by keyword, category, or source
bs fonts "grotesk" --category sans-serif --json
bs fonts --source fontshare --limit 10 --json

# Suggest pairings for a style or font name
bs fonts --pair "Inter" --json
bs fonts --pair "editorial serif" --json
```

## MCP Usage

- **Full / custom mode:** `fonts` (when registered) — search fonts and suggest pairings.

## Notes

- Zero API keys and works offline from the embedded catalog.
- Pair with `/colors` for WCAG contrast & OKLCH palettes, `/ui` for themes, and `/design` for extracting live site typography.

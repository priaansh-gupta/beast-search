---
name: media
description: "Search Openverse Creative Commons images, audio, and sound effects (bs media)."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/media` (`bs media`)

Search openly licensed images, photographs, music, and sound effects via Openverse with Creative Commons license and category filters.

## When to Use

- Finding CC-licensed stock photography or illustrations
- Discovering royalty-free music tracks or sound effects (`--kind audio`)
- Filtering assets by license (`cc0`, `by`, `by-sa`) for safe attribution

## CLI Usage

```bash
# Search both images and audio
bs media "ambient rain" --limit 10 --json

# CC0 photographs only
bs media "minimal desk" --kind image --license cc0 --category photograph --json

# Sound effects only
bs media "ui click" --kind audio --category sound_effect --limit 10 --json
```

## MCP Usage

- **Full / custom mode:** `media(query, kind?, license?, category?, limit?)`

## Notes

- Zero API keys required.
- Always verify attribution requirements returned in the license metadata before publishing.
- Cross-reference: `/design`, `/ui`, `/colors`, `/fonts`.

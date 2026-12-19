---
name: apis
description: "Browse curated free and public no-auth APIs across 25+ categories (bs apis)."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/apis` (`bs apis`)

Search an embedded directory of verified free, public, no-auth, and freemium APIs across 25+ categories—filterable by query, category, auth model, HTTPS, and CORS support.

## When to Use

- Finding a zero-key public API for prototypes, demos, or data enrichment
- Filtering APIs by CORS compatibility for browser-only apps
- Checking authentication requirements before wiring an external integration

## CLI Usage

```bash
# Search public APIs by topic
bs apis "weather" --json

# Filter by category or no-auth / CORS
bs apis --category finance --auth none --json
bs apis "geocoding" --https --cors --json
```

## MCP Usage

- **Full / custom mode:** `apis` (when registered) — filter by query, category, auth, HTTPS, and CORS.

## Notes

- Zero API keys and works offline via the embedded directory.
- Pair with `/free` for developer free tiers and startup credits, or `/docs` to inspect API docs.

---
name: search
description: "Zero-key concurrent meta-search across free engines with RRF ranking (bs search)."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/search` (`bs search`)

Concurrent multi-engine web search fused with Reciprocal Rank Fusion (`k=60`) and strict `site:` post-filtering. Supports single queries and sequential batch lookups without tripping engine rate limits.

## When to Use

- Finding authoritative documentation, articles, APIs, or current facts
- Running scoped searches with `site:`, exact phrases, or technical keywords
- Executing up to 5 related queries in one call (`search-batch`)

## CLI Usage

```bash
# Single query (default limit 8, max 20)
bs search "rust html5ever tutorial" --limit 5 --json

# Sequential multi-query batch (1..=5 queries)
bs search-batch "tokio joinset" "html5ever rust" --limit 5 --json
```

## MCP Usage

- **Lean mode (default):** `search(query, limit?, scope?)`
- **Full / custom mode:** `search` and `search_batch(queries, limit?)`

## Notes

- Zero API keys required; optional self-hosted SearXNG via `BS_SEARXNG_URL`.
- Use `--json` for structured machine-readable results.
- Cross-reference: `/fetch`, `/research`, `/docs`, `/beast-search`.

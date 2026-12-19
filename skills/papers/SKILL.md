---
name: papers
description: "Search academic papers across arXiv, OpenAlex, Semantic Scholar, and Europe PMC."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/papers` (`bs papers`)

Search scholarly papers and preprints concurrently across arXiv, OpenAlex, Semantic Scholar, and Europe PMC with DOI/title canonical deduplication and recency + citation ranking.

## When to Use

- Surveying recent preprints on AI, systems, physics, math, or biomedicine
- Finding seminal papers by keyword, title, or author
- Comparing citation counts and fetching structured bibliographic metadata

## CLI Usage

```bash
# Search all 4 academic sources
bs papers "speculative decoding" --limit 10 --json

# Restrict to specific sources
bs papers "protein folding" --source arxiv,europepmc --limit 5 --json
```

## MCP Usage

- **Full / custom mode:** `papers(query, sources?, limit?)`

## Notes

- Zero API keys required.
- Supported `--source` values: `arxiv`, `openalex`, `semanticscholar`, `europepmc`.
- Pair with `/research` for multi-hop synthesis with inline citations or `/patents` for prior-art review.

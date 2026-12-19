---
name: audit
description: "Unified SEO, GEO, AEO, and CRO visibility audit with PageRank (bs audit)."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/audit` (`bs audit`, alias `bs seo`)

Run a unified visibility audit covering 125+ SEO rules, internal link-graph PageRank (`redb`), GEO (`/llms.txt` and AI bot directives), AEO (Schema/JSON-LD and extracted keywords), and CRO/conversion-psychology recommendations.

## When to Use

- Auditing a landing page or documentation site for search and AI-answer readiness
- Checking `/llms.txt`, meta tags, headings, canonicals, and structured data
- Extracting AEO target keywords (`--keywords`) or CRO recommendations (`--cro`)

## CLI Usage

```bash
# Full SEO + GEO + AEO audit
bs audit https://example.com/ --json

# Extract AEO keywords only
bs audit https://example.com/ --keywords --json

# Include internal link-graph PageRank crawl
bs audit https://example.com/ --max-graph-pages 20 --json

# Include CRO & psychology framework recommendations
bs audit https://example.com/ --cro --json
```

## MCP Usage

- **Full / custom mode:** `audit(url, keywords?, max_graph_pages?, ...)`

## Notes

- Zero API keys required; alias `bs seo` is supported.
- Accepts URLs, bare domains, or keywords via smart URL auto-resolution.
- Pair with `/design` for visual token inspection or `/ui` for CRO frameworks.

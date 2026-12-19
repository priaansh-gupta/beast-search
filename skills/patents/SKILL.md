---
name: patents
description: "Zero-key Google Patents search by keyword, assignee, or inventor (bs patents)."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/patents` (`bs patents`)

Search Google Patents with zero API keys by keyword, assignee, or inventor, with domain-validated fallback for reliable prior-art discovery.

## When to Use

- Conducting quick prior-art or landscape scans
- Checking patent filings by company/assignee or inventor
- Extracting patent numbers, titles, abstracts, and links as JSON

## CLI Usage

```bash
# Search patents by keyword
bs patents "solid state battery electrolyte" --limit 10 --json

# Search by assignee or technology phrase
bs patents "vector quantization attention" --limit 15 --json
```

## MCP Usage

- **Full / custom mode:** `patents(query, limit?)`

## Notes

- Zero API keys required.
- Pair with `/papers` for academic literature and `/research` for broader technical synthesis.
- Results are informational only and not legal advice.

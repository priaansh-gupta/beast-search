---
name: docs
description: "Live library documentation lookup across docs.rs, MDN, PyPI, npm, Go, and RFCs."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/docs` (`bs docs`)

Fetch and rank live developer documentation across 6 ecosystems (`docs.rs`, MDN, PyPI, npm, Go, RFCs) plus `/llms.txt` site indexes, with MDX/RST cleanup and code-fence-safe ranked chunks.

## When to Use

- Verifying exact API signatures, flags, or version-pinned library behavior
- Querying `/llms.txt` documentation sites directly
- Looking up IETF RFC sections without loading massive HTML pages

## CLI Usage

```bash
# Search ranked docs chunks for a library
bs docs tokio --query "spawn" --limit 5 --json

# Pin version or specify ecosystem
bs docs requests --ecosystem pypi --version 2.32.3 --query "Session" --json

# Direct docs URL or RFC lookup
bs docs https://docs.rs/serde/latest/serde/ --query "Deserialize" --json
bs docs rfc9110 --query "status codes" --json
```

## MCP Usage

- **Full / custom mode:** `docs(target, query?, version?, ecosystem?, limit?)`

## Notes

- Zero API keys required.
- Supported `--ecosystem` values: `docsrs`, `mdn`, `pypi`, `npm`, `go`, `rfc`.
- Pair with `/pkg` for versions/advisories or `/git` for repository digests.

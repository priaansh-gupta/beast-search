---
name: books
description: "Search legal open-access, public-domain, and library metadata books with zero keys."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/books` (`bs books`)

Discover legal open-access, public-domain, and bibliographic book records with zero API keys—covering Open Library, Project Gutenberg, Standard Ebooks, Internet Archive open collections, and public book metadata.

## When to Use

- Finding public-domain classics and open-access textbooks
- Looking up ISBNs, authors, editions, and publication years
- Locating legitimate borrowable or downloadable copies from open digital libraries

## CLI Usage

```bash
# Search legal open/public-domain books
bs books "distributed systems" --limit 10 --json

# Fallback using bs search / bs fetch on open libraries when needed
bs search 'site:openlibrary.org OR site:gutenberg.org "linear algebra"' --limit 8 --json
bs fetch https://openlibrary.org/search.json?q=rust+programming --format text --max-chars 15000
```

## MCP Usage

- Use `books` (when enabled in `--mode full` / `custom`) or pair `search` + `fetch` against open library endpoints (`openlibrary.org`, `gutenberg.org`, `standardebooks.org`, `directory.doabooks.org`).

## Notes

- Zero API keys required.
- Strictly limited to legal public-domain, open-access, and bibliographic metadata sources.
- For scholarly preprints and journal articles, use `/papers`.

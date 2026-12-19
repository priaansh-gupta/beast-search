---
name: fetch
description: "Stealth TLS web fetching, Markdown extraction, CSS selectors, map, and crawl (bs fetch)."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/fetch` (`bs fetch`)

Fetch public `http://` and `https://` pages as clean Markdown with browser TLS impersonation, content pruning, offline QuickJS-NG challenge solving, CSS extraction, site mapping, and bounded crawling.

## When to Use

- Reading articles, docs, or bot-protected pages as clean Markdown
- Extracting targeted elements with CSS selectors (`--css` / `extract`)
- Discovering site URLs via `/llms.txt`, `robots.txt`, and sitemaps (`map`)
- Crawling documentation trees with `robots.txt` and `redb` checkpoints (`crawl`)

## CLI Usage

```bash
# Fetch as Markdown with heading outline and character budget
bs fetch https://docs.rs/tokio/latest/tokio/ --format md --outline --max-chars 20000

# Extract to file with CSS selector
bs extract get https://example.com/ page.md --css-selector "article"

# Map site URLs from /llms.txt, sitemaps, and 1-hop links
bs map https://example.com/ --max-urls 100 --json

# Bounded crawl with robots.txt compliance
bs crawl https://example.com/docs --depth 2 --max-pages 100 --robots --out docs.jsonl
```

## MCP Usage

- **Lean mode (default):** `fetch(url, offset?, impersonate?)` (paginated `40,000`-char chunks)
- **Full / custom mode:** `fetch`, `fetch_batch`, `extract`, `map`

## Notes

- Zero API keys or headless browser required by default.
- SSRF-protected: loopback, private, and link-local IPs are blocked.
- JS challenges run offline in a sandboxed QuickJS-NG runtime (`16 MiB` / `5s`).
- Supports keyword-to-URL auto-resolution (e.g., `bs fetch tokio`).
- Use `--raw` to disable pruning, `--no-links` to strip link targets, or `--impersonate chrome|safari|firefox|edge`.

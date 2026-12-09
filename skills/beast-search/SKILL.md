---
name: beast-search
description: "Fast browserless web search, stealth page fetching, HTML-to-Markdown extraction, and bounded-memory site crawling using Beast Search (bs)."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary (cargo install bs-cli / prebuilt release) or Node.js >= 18 for npx -y @priaansh-gupta/beast-search"
---

# Beast Search (`bs`) Skill

Use **Beast Search** (`bs`) when you need live web search, bot-resistant page fetching, clean Markdown conversion, CSS/regex HTML extraction, or bounded-memory site crawling without launching a headless browser.

## When to Use This Skill

- Searching the web across multiple engines without API keys (`bs search` or MCP `search`)
- Fetching documentation, articles, or bot-protected pages as clean Markdown (`bs fetch` or MCP `fetch`)
- Extracting structured elements with CSS selectors or regex (`bs extract` or MCP `extract` in `--mode full`)
- Crawling documentation sites to JSONL, CSV, or Markdown with `robots.txt` compliance (`bs crawl`)

## Quick Execution Rules

1. **Prefer MCP in lean mode (`930` chars)** when connected:
   - `search(query, limit?)`: Concurrent multi-engine search. Avoid empty queries or `!!` shortcuts.
   - `fetch(url, offset?, impersonate?)`: Fetches a public `http://` or `https://` URL and returns paginated Markdown in `40,000`-character chunks. Pass `offset` to read subsequent chunks.
   - If you need `extract` or `fetch_batch`, launch with `bs mcp --mode full`.
2. **Use CLI flags for structured scripting**:
   - Always pass `--json` when parsing output programmatically (`bs search "..." --json`, `bs fetch URL --json`).
   - Run via `npx -y @priaansh-gupta/beast-search` if `bs` is not installed globally.
3. **Respect SSRF and safety boundaries**:
   - Only public `http://` and `https://` URLs are allowed; loopback, private, and link-local IPs are rejected automatically.
   - JavaScript challenges run offline inside a `16 MiB` / `5s` QuickJS-NG sandbox with zero filesystem or network access.

## Common CLI Commands

```bash
# Multi-engine web search (JSON or text)
bs search "rust html5ever tutorial" --limit 5 --json

# Fetch a page as LLM-clean Markdown or CSS-filtered text
bs fetch https://docs.rs/tokio/latest/tokio/ --format md
bs fetch https://example.com/ -s "main p" --format text

# Extract directly to a local file (.md, .txt, .html, .json)
bs extract get https://example.com/ page.md --css-selector "article"

# Crawl a documentation site with robots.txt compliance
bs crawl https://example.com/docs --depth 2 --max-pages 100 --robots --out docs.jsonl
```

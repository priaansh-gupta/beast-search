# Beast Search (`bs`) Agent Skill

Use **Beast Search** (`bs`) for fast web search, stealth page fetching, HTML-to-Markdown extraction, and site crawling with minimal memory footprint.

## MCP Integration

Register `bs` in your MCP client once:

```bash
bs install-mcp
```

In lean mode (default), `bs mcp` exposes two tools (`930` chars total schema):

- `search(query, limit?)`: Concurrent multi-engine web search returning ranked titles, URLs, and snippets. Rejects empty queries and `!!` shortcuts.
- `fetch(url, offset?, impersonate?)`: Fetches a public HTTP(S) URL with browser TLS impersonation and offline JS challenge solving, returning LLM-clean Markdown paginated in `40,000`-character chunks.

In `--mode full`, `bs mcp` also exposes `extract` (CSS/text/regex selection) and `fetch_batch` (bounded parallel fetching).

## Direct CLI Usage

```bash
# Search the web (plain text or JSON)
bs search "tokio joinset example" --limit 5 --json

# Fetch a page as clean Markdown, plain text, or CSS-filtered output
bs fetch https://docs.rs/tokio/latest/tokio/ --format md
bs fetch https://example.com/ -s "main p" --format text

# Extract HTTP response directly to a file (.md, .txt, .html, .json)
bs extract get https://example.com/ page.md --css-selector "article"

# Crawl a documentation site to JSONL with robots.txt compliance
bs crawl https://example.com/docs --depth 2 --max-pages 100 --robots --out docs.jsonl
```

## Operational Guardrails

- Only public `http://` and `https://` targets are permitted; private/loopback/link-local IPs are rejected.
- Prefer `--json` when parsing `bs search`, `bs fetch`, or `bs crawl` output programmatically.
- Use `offset` on repeated MCP `fetch` calls when a page exceeds `40,000` characters.

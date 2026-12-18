---
name: beast-search
description: "Zero-key Rust web search, stealth page fetching, crawling, domain intelligence, SEO/GEO/AEO audits, and local search using Beast Search (bs)."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary (cargo install bs-cli / prebuilt release) or Node.js >= 18 for npx -y @priaansh-gupta/beast-search"
---

# Beast Search (`bs`) Skill

Use **Beast Search** (`bs`) for live web search, bot-resistant Markdown fetching, extraction, bounded crawling, social and news lookup, Git repo digests, design token extraction, SEO/GEO/AEO audits, local file and AI session search, and multi-step batch workflows. No API keys or headless browser required.

## When to Use This Skill

- Searching the web with zero API keys (`bs search` or MCP `search`)
- Fetching documentation, articles, or bot-protected pages as clean Markdown (`bs fetch` or MCP `fetch`)
- Extracting structured content with CSS selectors or regex (`bs extract`)
- Crawling or mapping sites with `robots.txt` and `/llms.txt` (`bs crawl`, `bs map`)
- Pulling news, Reddit threads, YouTube captions, papers, media, maps, Git digests, `DESIGN.md` tokens, SEO/GEO/AEO audits, or local files/sessions

## Execution Rules

1. **Prefer MCP in 3-tier mode (`lean` default `989` chars, `full`, or `custom`)** when connected:
   - `search(query, limit?, scope?)`: Concurrent multi-engine web search across 7 free engines. Avoid empty queries or `!!` shortcuts.
   - `fetch(url, offset?, impersonate?)`: Fetches a public `http://` or `https://` URL as paginated Markdown (`40,000`-character chunks). Pass `offset` to continue reading.
   - Use `bs mcp --mode full` for all 24 tools including `extract`, `fetch_batch`, `map`, `search_batch`, `batch`, and domain tools, or `bs mcp --mode custom --tools ...` (managed persistently via `bs config`).
2. **Use `--json` for scripted CLI parsing**:
   - Pass `--json` when consuming output programmatically (`bs search "..." --json`, `bs fetch URL --json`, `bs batch --compact --json '[...]'`).
   - Run via `npx -y @priaansh-gupta/beast-search` if `bs` is not installed globally.
3. **Respect SSRF and local-root boundaries**:
   - Only public `http://` and `https://` URLs are fetched; loopback, private, and link-local IPs are rejected automatically.
   - JavaScript challenges run offline inside a `16 MiB` / `5s` QuickJS-NG sandbox with zero filesystem or network access.
   - `bs local` requires explicit `--allow-local-root` (or `allow_local_roots` in `config.toml`) and blocks `.git`, `.ssh`, `.env*`, and credential files.

## Common CLI Commands

```bash
# Core web, fetch, extract, crawl & map
bs search "rust html5ever tutorial" --limit 5 --json
bs search-batch "tokio joinset" "html5ever rust" --json
bs fetch https://docs.rs/tokio/latest/tokio/ --format md --outline
bs extract get https://example.com/ page.md --css-selector "article"
bs crawl https://example.com/docs --depth 2 --max-pages 100 --robots --out docs.jsonl
bs map https://example.com/ --json

# Config, 1-click install & parallel batch workflows
bs config
bs install-mcp
bs batch --compact --json '[{"id":"hn","tool":"news","args":{"query":"rust"}}]'

# News, social, trends, discovery, media, papers, startups & maps
bs news "rust" --json
bs reddit "async rust" --json
bs youtube "tokio" --transcript --json
bs doomscroll "ai" --json
bs intent "web scraper" --json
bs media "rust" --json
bs papers "llm" --json
bs startups "devtools" --json
bs maps "zurich" --json
bs x "rustlang" --json
bs linkedin "rust" --json
bs insta "rustlang" --json
bs tiktok "coding" --json

# Developer, design, visibility audits & local search
bs git https://github.com/priaansh-gupta/beast-search --ingest --diagram --json
bs design https://example.com/ --json
bs audit https://example.com/ --keywords --json
bs local "Cargo.toml" --allow-local-root . --json
bs local "mcp" --sessions --json
```

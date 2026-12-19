---
name: beast-search
description: "Zero-key Rust web search, stealth fetch, deep research, jobs, domain/handle lookup, docs, datasets, packages, audits, and file search (bs)."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary (cargo install bs-cli / prebuilt release) or Node.js >= 18 for npx -y @priaansh-gupta/beast-search"
---

# Beast Search (`bs`) Skill

Use **Beast Search** (`bs`) for live web search, bot-resistant Markdown fetching, smart extraction, bounded crawling, zero-LLM deep research dossiers, job search, domain and handle lookup, developer docs/datasets/packages, news and social signals, Git repo digests, design token extraction, SEO, GEO & AEO audits, local file and AI session search, and multi-step batch workflows. Zero API keys or headless browser required by default.

## When to Use This Skill

- Searching the web with zero API keys (`search`)
- Fetching documentation, articles, or bot-protected pages as clean Markdown (`fetch`)
- Extracting structured content with CSS selectors or regex (`extract`)
- Crawling or mapping sites with `robots.txt` and `/llms.txt` (`crawl`, `map`)
- Running deterministic multi-hop deep research dossiers with citations and conflict checks (`research`)
- Searching jobs across 10 ATS platforms, 7 live feeds, and 109 regional/global boards (`jobs`)
- Checking username handles (480 site rules), RDAP, `crt.sh` subdomains, and tech stacks (`hunter` / alias `osint`)
- Looking up live docs (`docs`), open datasets (`dataset`), or packages + OSV advisories (`pkg`)
- Pulling news, Reddit threads, YouTube captions, papers, media, maps, Git digests, `DESIGN.md` tokens, SEO, GEO & AEO audits, or local files/sessions

## Execution Rules

1. **Prefer MCP in 3-tier mode (`lean` default `989` chars, `full`, or `custom`)** when connected:
   - `search(query, limit?, scope?)`: Concurrent multi-engine web search across free engines with RRF (`k=60`).
   - `fetch(url, offset?, impersonate?)`: Fetches a public `http://` or `https://` URL as paginated Markdown (`40,000`-character chunks). Pass `offset` to continue reading.
   - Use `bs mcp --mode full` for all **26 remote tools** (**27** with `local` enabled via `allow_local_roots`), including `research`, `jobs`, `osint`, `docs`, `dataset`, `pkg`, `extract`, `fetch_batch`, `map`, `search_batch`, `batch`, and domain tools — or `bs mcp --mode custom --tools ...` (managed persistently via `bs config`).
2. **Use `--json` for scripted CLI parsing**:
   - Pass `--json` when consuming output programmatically (`bs search "..." --json`, `bs fetch URL --json`, `bs batch --compact --json '[...]'`).
   - Run via `npx -y @priaansh-gupta/beast-search` if `bs` is not installed globally.
   - Note: gated social sources (Reddit, X/Twitter, LinkedIn, Instagram, TikTok) emit explicit warnings to `stderr` and JSON `warnings` instead of silently returning empty output.
3. **Respect SSRF and local-root boundaries**:
   - Only public `http://` and `https://` URLs are fetched; loopback, private, and link-local IPs are rejected automatically.
   - JavaScript challenges run offline inside a `16 MiB` / `5s` QuickJS-NG sandbox with zero filesystem or network access.
   - `bs local` requires explicit `--root` / `--path` / `--allow-local-root` (or `allow_local_roots` in `config.toml`) and blocks `.git`, `.ssh`, `.env*`, and credential files.

## Common CLI Commands

```bash
# Core web, fetch, extract, crawl & map
bs search "rust html5ever tutorial" --limit 5 --json
bs search-batch "tokio joinset" "html5ever rust" --json
bs fetch https://docs.rs/tokio/latest/tokio/ --format md --outline
bs extract get https://example.com/ page.md --css-selector "article"
bs crawl https://example.com/docs --depth 2 --max-pages 100 --robots --out docs.jsonl
bs map https://example.com/ --limit 100 --json

# Deep research, jobs, domain/handle lookup, docs, datasets & packages (v0.1.9)
bs research "speculative decoding benchmarks" --depth 2 --budget-tokens 6000 --json
bs jobs "rust engineer" --remote --limit 10 --json
bs osint --domain example.com --json
bs docs tokio --topic "spawn" --limit 5 --json
bs dataset "climate time series" --limit 5 --json
bs pkg serde --advisories --json
bs pkg --manifest Cargo.lock --advisories --json

# Config, 1-click install, smoke test & parallel batch workflows
bs config show
bs install-mcp --client antigravity   # or claude, claude-desktop, cursor, codex, gemini, vscode...
bs bench --smoke
bs batch --compact --json '[{"id":"hn","tool":"news","args":{"query":"rust"}}]'

# News, social, trends, discovery, media, papers, startups & maps
bs news "rust" --json
bs reddit "async rust" --json         # 3-step fallback + optional --oauth-token
bs youtube "tokio" --transcript --json
bs doomscroll "ai" --json
bs intent "web scraper" --days 90 --json
bs media "rust" --json
bs papers "llm" --json
bs startups "devtools" --json
bs maps "zurich" --json
bs x "rustlang" --json
bs linkedin "rust" --json
bs insta "rustlang" --json
bs tiktok "coding" --json

# Developer, design, visibility audits & local file search
bs git https://github.com/priaansh-gupta/beast-search ingest --diagram --wiki --json
bs design https://example.com/ --json
bs audit https://example.com/ --keywords --json
bs local "Cargo.toml" --root . --json
bs local "mcp" --sessions --json
```

## Focused Slash-Command Skills

For targeted workflows in Claude Code Desktop & Antigravity, invoke any focused skill directly:

- **Core Web:** `/search`, `/fetch`, `/research`
- **Intelligence & Discovery:** `/jobs`, `/hunter` (`osint` alias), `/news` (includes Forex Factory), `/media`, `/books`, `/papers`, `/patents`
- **Developer & Ecosystem:** `/git`, `/docs`, `/pkg`, `/dataset`, `/apis`, `/free`
- **Design & Growth:** `/ui`, `/audit`, `/design`, `/fonts`, `/colors`

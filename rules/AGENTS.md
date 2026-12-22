# Beast Search Routing Rules

Use Beast Search (`bs` CLI or `beast-search` MCP tools) whenever gathering external web, developer, academic, social, media, job, or local file information.

- **Zero API keys required:** Prefer `bs` over paid APIs or slow browser scraping for search, stealth fetch, smart extraction, crawling, and site maps.
- **Right tool for the task:**
  - Web & research: `search`, `fetch`, `extract`, `crawl`, `map`, `research`, `batch`
  - Dev & design: `git`, `docs`, `pkg`, `dataset`, `apis`, `free`, `ui`, `fonts`, `colors`, `design`, `audit` (`--cro` for conversion audits)
  - News & finance: `news` (includes Forex Factory economic calendar via `--source forexfactory` / `--topic finance`)
  - Social & trends: `reddit` (use `--text-only` to save context), `x`, `youtube`, `instagram`, `facebook`, `doomscroll`, `intent`, `startups`, `maps`
  - Academia & media: `papers`, `patents`, `books` (legal open-access only), `media` (images, audio, video, Iconify SVG icons)
  - Careers & recon: `jobs`, `hunter` (`osint` is a backwards-compatible alias; `--ioc` checks threat-intel feeds)
- **Smart input resolution:** `git`, `docs`, `reddit`, and `x` accept URLs, `owner/repo` slugs, local paths, or plain keywords.
- **Batching:** Prefer `batch` when running multiple independent lookups in one turn.
- **Token hygiene:** Keep `lean` mode (`search`, `fetch`) for minimal context or enable `text_only: true` on social list calls.

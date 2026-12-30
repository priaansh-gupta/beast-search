# Research & Web Reference

Actions: `search`, `search_batch`, `fetch`, `fetch_batch`, `extract`, `map`, `research`, `batch`, `crawl` (CLI-only).

## 1. Web Search (`search`, `search_batch`)
- **Engine behavior**: Concurrent multi-engine zero-key meta-search fused with Reciprocal Rank Fusion (`k=60`) and strict `site:` post-filtering. Optional self-hosted SearXNG via `BS_SEARXNG_URL`.
- **`search_batch`**: Executes 1–5 related queries sequentially without tripping engine rate limits.
- **CLI**:
  ```bash
  bs search "rust async traits" --limit 5 --json
  bs search-batch "tokio joinset" "html5ever rust" --limit 5 --json
  ```
- **MCP**: `{"action":"search","query":"rust async traits","limit":5,"text_only":true,"wrap_untrusted":true}`

## 2. Stealth Fetch & Extraction (`fetch`, `fetch_batch`, `extract`, `map`)
- **`fetch`**: Fetches public `http://`/`https://` pages as clean Markdown with browser TLS impersonation (`--impersonate chrome|safari|firefox|edge`), content pruning, and offline sandboxed QuickJS-NG challenge solving (`16 MiB` / `5s`). Supports keyword-to-URL auto-resolution (e.g., `bs fetch tokio`).
  - Long pages chunk at `40,000` chars with `[Characters X-Y of Z. Use offset=Y to continue]`. Pagination footers are preserved outside truncation.
  - Cached pages carry a 64-bit `snapshot_hash`; mismatched hashes return `SNAPSHOT_STALE`.
  - Use `--raw` to disable pruning, `--no-links` to strip link targets, `--outline` for heading outline.
  - Timeout unit note: `fetch --timeout` is **milliseconds**.
- **`fetch_batch`**: Fetch multiple URLs in one request (`urls`).
- **`extract`**: Targeted extraction with CSS selectors (`--css-selector` / `bs extract get`). Timeout unit note: `extract --timeout` is **seconds**.
- **`map`**: Discovers site URLs from `/llms.txt`, `robots.txt`, sitemaps, and 1-hop links.
- **CLI**:
  ```bash
  bs fetch https://docs.rs/tokio/latest/tokio/ --format md --outline --max-chars 20000 --json
  bs extract get https://example.com/ page.md --css-selector "article"
  bs map https://example.com/ --max-urls 100 --json
  ```

## 3. Deep Research (`research`)
- **When to use**: Cited, token-budgeted dossiers with 4-stage intent routing (`CodeSdkError`, `Scientific`, `ProductSentiment`, `EntityThreat`, `FundingSponsorsAcademia`, `General`), freshness decay (`24h`..`5y`), cross-backend corroboration, and conflict checks.
- **When NOT to use**: Single quick query (`search`) or one known URL (`fetch`).
- **Options**: `--depth 1|2`, `--budget-tokens <N>`, `--per-domain <N>`, `--no-academic`.
- **CLI**:
  ```bash
  bs research "speculative decoding benchmarks" --depth 2 --budget-tokens 6000 --json
  bs research "postgres vs sqlite concurrency" --per-domain 2 --no-academic --json
  ```
- **Recovery**: On sparse results inspect `warnings[]`, `gaps[]`, and `broadening_suggestions[]`. Lower `--budget-tokens` or use `--depth 1` if budget is exceeded; pass `--no-academic` for web-only speed.

## 4. DAG Batch Execution (`batch`)
- Executes up to **32 steps** across **52 leaf actions** (recursive `action: "batch"` is rejected).
- `max_concurrency` clamped `1..=16` (default `8`), total timeout `120000 ms`, `outputs_by_id <= 1 MiB`.
- Chain steps with `id`, `depends_on`, `$prev.<id>`, and `select`. Pass `{compact, max_concurrency}` in `params_json`.
- Server-side action policy is enforced on every step inside `batch`.

## 5. Bounded Crawl (`crawl`, CLI-only)
- Crawls documentation trees with `robots.txt` compliance and `redb` checkpoints.
- **CLI**:
  ```bash
  bs crawl https://example.com/docs --depth 2 --max-pages 100 --robots --out docs.jsonl
  ```

## Safety
- SSRF-protected: loopback, private, link-local, and metadata IPs are blocked across all network actions.
- Set `wrap_untrusted: true` when feeding external page text back into model context.

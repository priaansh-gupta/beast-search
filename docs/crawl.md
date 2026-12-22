# Beast Search `crawl`: Bounded Site Crawler with Checkpoint Resume

`bs crawl` walks a website from a seed URL with bounded memory, concurrent workers, automatic throttling, and optional `redb` checkpointing for pause and resume. It exports discovered pages as JSONL, CSV, or Markdown.

## Part 1 — Marketing Overview

Archiving a documentation site or knowledge base one page at a time is slow, and naive recursive scripts quickly exhaust memory or hammer target servers. When a crawl stops halfway through hundreds of pages, starting over wastes both time and bandwidth.

`bs crawl` gives you controlled, bounded site crawling inside a single Rust binary (`0` `unsafe` blocks, `0` CVEs across 14 crates). You define a depth cap, a page limit, and a worker count; Beast Search enforces allowed domains, adapts request pacing automatically, and exports clean JSONL, CSV, or Markdown. Passing `--crawldir` checkpoints state into an embedded `redb` database so you can pause and resume without re-fetching completed pages.

Documentation teams, search engineers, and researchers use `bs crawl` to build local RAG corpora and mirror structured docs without deploying a Docker cluster or paying per-page crawl metering.

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    SEED["Seed URL"] --> Q["Bounded frontier queue"]
    Q --> ROB["robots.txt & allowed-domain filter"]
    ROB --> W["Concurrent workers (default 4)"]
    W --> FETCH["bs-core stealth fetch + AutoThrottle"]
    FETCH --> EXT["bs-extract (optional CSS selector)"]
    FETCH --> DB["Optional redb checkpoint (--crawldir)"]
    DB -. "resume" .-> Q
    EXT --> OUT["Export (.jsonl / .csv / .md)"]
```

### CLI Syntax & Flags

```bash
bs crawl <URL> [--depth <N>] [--max-pages <N>] [--concurrency <N>] \
  [--out <PATH>] [--format <jsonl|csv|md>] [--crawldir <DIR>] \
  [--robots] [--allowed-domain <DOMAIN>] [-s|--css-selector <SELECTOR>] [--json]
```

| Flag | Default | Description |
| --- | --- | --- |
| `<URL>` | required | Seed URL to start crawling from. |
| `--depth <N>` | `2` | Maximum link depth from the seed URL. |
| `--max-pages <N>` | `500` | Maximum total pages to fetch. |
| `--concurrency <N>` | `4` | Number of concurrent crawl workers. |
| `--out <PATH>` | none | Output file path (`.jsonl`, `.csv`, or `.md`). |
| `--format <FMT>` | inferred | Explicit output format (`jsonl`, `csv`, or `md`). |
| `--crawldir <DIR>` | none | Checkpoint directory for `redb` pause/resume state. |
| `--robots` | `false` | Obey `robots.txt` directives. |
| `--allowed-domain <DOM>` | seed host | Restrict crawl to allowed domain(s) (repeatable). |
| `-s`, `--css-selector <SEL>` | none | Optional CSS selector scoping page extraction. |
| `--json` | `false` | Emit crawl summary statistics as JSON. |

### MCP Tool Status

Site crawling is intentionally a CLI command (`bs crawl`) rather than an MCP tool so long-running crawls do not block interactive AI sessions. For fast, bounded multi-page workflows in MCP, combine `map` with `fetch_batch` (up to 8 URLs) or `batch` (up to 32 DAG steps).

### `config.toml` Toggles

```toml
[features.fetch]
enabled = true
crawl = true
```

### Caching, Rate Limits & Self-Healing Errors

- Crawl state is persisted only when `--crawldir` is supplied, using an embedded `redb` database inside that directory.
- AutoThrottle adapts pacing between requests to avoid hammering a target host.
- `--allowed-domain` prevents crawls from drifting onto external sites, and `--robots` enforces site `robots.txt` rules.

Example self-healing error envelope (`--json`):

```json
{
  "error": "invalid URL",
  "why": "crawl requires a valid http:// or https:// seed URL.",
  "suggestion": "Provide a full seed URL starting with https:// or http://.",
  "example": "bs crawl https://example.com --depth 2 --max-pages 50 --out site.jsonl"
}
```

### Honest Zero-Key Boundaries

`bs crawl` requires no API keys and no external database server. It parses HTML links rather than executing client-side JavaScript routers, so JavaScript-only single-page apps may yield fewer discovered routes unless listed in a sitemap.

### FAQs

**How do I resume an interrupted crawl?**
Pass the same `--crawldir <DIR>` directory on the next run. Beast Search reads completed URLs from the `redb` checkpoint and continues from the remaining queue.

**Which export formats are supported?**
`jsonl`, `csv`, and `md`, either inferred from `--out` extension or set explicitly via `--format`.

**Why isn't `crawl` exposed as an MCP tool?**
Crawling hundreds of pages can take minutes. Inside MCP sessions, use `map` to discover URLs and `fetch_batch` to read the specific pages you need.

Back to [Docs Index](README.md).

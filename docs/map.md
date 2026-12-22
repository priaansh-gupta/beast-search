# Beast Search `map`: Fast Site URL Discovery

`bs map` discovers URLs on a website by reading `/llms.txt`, `/robots.txt`, XML sitemaps, and optional 1-hop HTML links from the seed page. It finishes in seconds without running a full recursive crawl.

## Part 1 — Marketing Overview

Before you fetch documentation or audit a site, you usually just want a clean map of what pages exist. Running a full recursive crawler just to build a URL inventory wastes bandwidth and takes far longer than necessary.

`bs map` works as a fast `/llms.txt` reader and site URL mapper inside a single zero-key binary. It checks `/llms.txt` first for AI-ready indexes, reads `/robots.txt` and linked XML sitemaps, and optionally scans 1-hop links from the seed HTML page. In one call, you get a deduplicated list of URLs ready to feed into `bs fetch`, `bs crawl`, or an MCP `batch` workflow.

Developers, SEO teams, and AI agents use `bs map` to orient themselves on unfamiliar documentation roots and pick the exact pages worth reading—without cloud credit metering or browser startup delays.

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    SEED["Seed URL"] --> SSRF["SSRF guard (bs-core)"]
    SSRF --> MAP["bs map / MCP map"]
    MAP --> LLMS["/llms.txt"]
    MAP --> ROB["/robots.txt"]
    ROB --> SM["XML sitemaps"]
    MAP --> H1["1-hop HTML links (unless --no-links)"]
    LLMS --> MERGE["Deduplicate & cap (--max-urls)"]
    SM --> MERGE
    H1 --> MERGE
    MERGE --> OUT["URL list (text or JSON)"]
```

### CLI Syntax & Flags

```bash
bs map <URL> [--max-urls <N>] [--no-links] [--json]
```

| Flag | Default | Description |
| --- | --- | --- |
| `<URL>` | required | Seed `http://` or `https://` URL. |
| `--max-urls` (`--limit`) | `200` | Maximum discovered URLs to return. |
| `--no-links` | `false` | Skip 1-hop HTML link extraction on the seed page. |
| `--json` | `false` | Emit structured JSON instead of plain-text output. |

### MCP Tool & JSON Example

`map` is available in `full`, `discover`, and `custom` MCP modes.

```json
{
  "name": "map",
  "arguments": {
    "url": "https://docs.rs/clap/latest/clap/",
    "max_urls": 50,
    "include_links": true,
    "timeout_ms": 15000
  }
}
```

Sample output:

```text
https://docs.rs/clap/latest/clap/
https://docs.rs/clap/latest/clap/_derive/index.html
https://docs.rs/clap/latest/clap/_tutorial/index.html
```

### `config.toml` Toggles

```toml
[features.fetch]
enabled = true
map = true
```

### Caching, Rate Limits & Self-Healing Errors

- CLI `bs map` defaults to `--max-urls 200`.
- MCP `map` enforces `MAX_MAP_URLS = 100` and `MAX_MAP_TIMEOUT_MS = 30000` (default `15000` ms) to keep interactive tool calls snappy.
- SSRF checks block loopback, private, and cloud metadata seed URLs.

Example self-healing error envelope (`--json`):

```json
{
  "error": "invalid URL",
  "why": "map requires an http:// or https:// seed URL.",
  "suggestion": "Pass a full origin URL including scheme.",
  "example": "bs map https://example.com --max-urls 100"
}
```

### Honest Zero-Key Boundaries

`bs map` needs no API keys. Sites that omit `/llms.txt`, `/robots.txt`, and XML sitemaps will only expose 1-hop links found on the seed HTML page. Use `bs crawl` if you need deeper multi-hop discovery.

### FAQs

**Does `bs map` check `/llms.txt`?**
Yes. It checks `/llms.txt`, `/robots.txt`, linked XML sitemaps, and optionally 1-hop links from the seed page.

**What is the difference between `bs map` and `bs crawl`?**
`bs map` returns a fast URL inventory from site manifests and 1-hop links. `bs crawl` recursively fetches and exports full page contents with depth, concurrency, and `redb` resume support.

**Can I use `--limit` instead of `--max-urls`?**
Yes. `--limit` is an explicit alias for `--max-urls` in `bs map`.

Back to [Docs Index](README.md).

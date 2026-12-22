# Beast Search `fetch`: Stealth Web Page Fetcher to Markdown

`bs fetch` downloads a web page with browser-like TLS impersonation, runs offline QuickJS bot-challenge solving when needed, and converts HTML into clean Markdown, plain text, or raw HTML. It runs locally in one binary with no headless Chromium install.

## Part 1 — Marketing Overview

Reading a modern web page from a plain HTTP client fails constantly. Sites return bot-check interstitials, wrap articles in navigation clutter, or push you toward a heavy headless browser process just to read a few paragraphs of documentation.

`bs fetch` is a headless browser alternative with native TLS impersonation in Rust. Packaged inside a single `26.647 MiB` binary (`54.16 ms` warm startup), it negotiates Markdown responses when servers support them, prunes menus and boilerplate, and runs supported JavaScript checks offline in a sandboxed QuickJS runtime. In live `v0.2.0` benchmarks (`bs bench --bots`), it passed **`44 / 61` (`72.13%`)** bot-protected sites at `1.4579 s` median latency and `41.42 MiB` RSS.

Writers, engineers, and AI agents use it to pull clean Markdown from docs, blogs, and public forums without installing Chromium or paying per-page cloud metering. For scanned or image-heavy pages, optional local AI OCR and vision sidecar hooks (`compact_extract`, `ocr_mobile`, `vision_model`) can be wired in—strictly off by default, with zero bundled weights and automatic pure-Rust fallback.

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    URL["Target URL (http / https)"] --> SSRF["SSRF guard (bs-core)"]
    SSRF --> TLS["Stealth TLS fetch (safari/chrome/firefox/edge)"]
    TLS --> CHK{"Bot challenge?"}
    CHK -- "Yes" --> QJS["Offline QuickJS solver (bs-challenge)"]
    CHK -- "No" --> EXT["bs-extract (HTML to md/text/html)"]
    QJS --> EXT
    EXT --> AI{"Optional local_ai sidecar?"}
    AI -- "Off (default) / absent" --> CACHE["PageCache (16 pages, 4 MiB, 5m TTL)"]
    AI -- "Configured" --> SC["compact_extract / ocr_mobile / vision_model"]
    SC --> CACHE
    CACHE --> OUT["Chunked output (40,000 chars/chunk)"]
```

### CLI Syntax & Flags

```bash
bs fetch <URL> [--format <md|text|html>] [-s|--css <SELECTOR>] \
  [--impersonate <safari|chrome|firefox|edge|random|none>] \
  [--no-fallbacks] [--no-challenges] [--timeout <MS>] \
  [--raw] [--outline] [--no-links] [--json]
```

| Flag | Default | Description |
| --- | --- | --- |
| `<URL>` | required | Target `http://` or `https://` URL. |
| `--format <FMT>` | `md` | Output format (`md`, `markdown`, `text`, or `html`). |
| `-s`, `--css <SEL>` | none | Optional CSS selector to extract matching elements. |
| `--impersonate <PROF>` | `safari` | Browser TLS impersonation (`safari`, `chrome`, `firefox`, `edge`, `random`, `none`). |
| `--no-fallbacks` | `false` | Disable link-preview fallback user agents when blocked. |
| `--no-challenges` | `false` | Disable offline QuickJS bot-challenge solving. |
| `--timeout <MS>` | `30000` | Total fetch timeout in milliseconds. |
| `--raw` | `false` | Disable Markdown negotiation and content pruning. |
| `--outline` | `false` | Prepend an H1-H3 heading outline with character offsets. |
| `--no-links` | `false` | Strip hyperlink targets while keeping anchor text. |
| `--json` | `false` | Emit structured JSON instead of formatted text. |

### Input Forms

- Full HTTP/HTTPS URLs: `bs fetch https://example.com/docs`
- Targeted extraction with CSS: `bs fetch https://example.com -s "article main"`
- Long-page navigation in MCP: pass `offset` from the end of the previous chunk to read the next `40,000`-character slice from cache without re-fetching.

### MCP Tool & JSON Example

`fetch` is available in `lean`, `discover`, `full`, and `custom` MCP modes. In `lean` mode, only `url` and `offset` are exposed unless `--extended-params` is set (which adds `format` and `css_selector`). In `full` and `custom` modes, `raw`, `outline`, `no_links`, and `max_chars` are also exposed.

```json
{
  "name": "fetch",
  "arguments": {
    "url": "https://example.com/guide",
    "offset": 0,
    "format": "markdown",
    "outline": true
  }
}
```

Sample output:

```markdown
# Example Guide
Source: https://example.com/guide

## Outline
- H1 Example Guide (offset 0)
- H2 Installation (offset 142)

## Installation
Install the single binary and run `bs --help`.
```

### `config.toml` Toggles

```toml
[features.fetch]
enabled = true            # Enable bs fetch
extract = true            # Enable bs extract
map = true                # Enable bs map
crawl = true              # Enable bs crawl
offline_challenges = true # Enable offline QuickJS challenge solving
```

### Caching, Rate Limits & Self-Healing Errors

- MCP `fetch` stores extracted pages in an in-memory byte-bounded LRU cache (`KEPT_PAGES = 16`, `MAX_CACHE_BYTES = 4 MiB`, `PAGE_TTL = 5 minutes`).
- Cache keys include `url`, `format`, `outline`, `prune`, `no_links`, and `max_chars`. Requests with a `css_selector` bypass the cache.
- Responses are returned in chunks of up to `40,000` characters (`PAGE_CHARACTERS = 40_000`) with an `offset` pointer for continuation.
- Concurrent MCP tool execution is bounded to 4 simultaneous invocations (`WORK_CONCURRENCY = 4`).

Example self-healing error envelope (`--json`):

```json
{
  "error": "unsupported --impersonate 'opera'",
  "why": "The requested TLS impersonation profile is not recognized.",
  "suggestion": "Choose one of: safari, chrome, firefox, edge, random, none.",
  "example": "bs fetch https://example.com --impersonate chrome"
}
```

### Optional Local AI Sidecar Hooks (`Vision, OCR & Embeddings`)

`bs-core` includes pure-Rust, zero-C-FFI sidecar hooks (`local_ai`) for optional **Vision, OCR & Embeddings** workflows:

- **`compact_extract`** — tiered layer slicing (`low`: 2–4 layers, `medium`: 10–16 layers, `high`: 20 layers) for extraction, dense embeddings, and routing.
- **`ocr_mobile`** — mobile ONNX OCR pack (or fast/tiny OCR on `low`).
- **`vision_model`** — vision OCR and scene captioning (enabled on `high`).

Local AI defaults to `tier = "off"` with **zero bundled model weights**, **zero automatic downloads**, and **zero C FFI**. If disabled or if a configured sidecar binary is missing, Beast Search returns `LocalAiOutcome::Fallback` and continues smoothly on the pure-Rust `bs-extract` / `BM25F` pipeline. See [Configuration](config.md) for setup keys.

### Honest Zero-Key Boundaries

`bs fetch` does not execute full single-page web applications in a real browser engine, and it will not bypass interactive CAPTCHAs or paywalled logins. When a site requires a full DOM runtime or login session, pass an optional external CDP endpoint in MCP (`bs mcp --cdp-url ws://...`) or export cookies explicitly where supported.

### FAQs

**Does `bs fetch` install Chromium or Playwright?**
No. It uses native Rust TLS impersonation and an embedded offline QuickJS challenge solver.

**How do I read a very long web page in MCP without blowing up context?**
Call `fetch` with `offset: 0`. Each response caps at 40,000 characters and gives you the next `offset` to pull from the 5-minute LRU cache.

**What does `--raw` change?**
It skips Markdown content negotiation and heuristic content pruning, returning the unpruned extraction output.

Back to [Docs Index](README.md).

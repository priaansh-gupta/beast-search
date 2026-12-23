# SEO, GEO, AEO, A11y & CRO Audits (`bs audit`)

`bs audit` (alias `bs seo`) is an **`open source seo geo aeo audit cli`** and **`free keyword research cli autocomplete pageviews`** tool. It runs **125+ SEO/GEO/AEO rules**, **4-signal zero-key `--keywords` discovery**, static HTML **`--a11y`** checks, **`--cro`** behavioral checklists, and optional **`redb`** internal link-graph PageRank persistence without a headless browser.

Back to [Docs Index](README.md) · [UI Libraries](ui.md) · [Design Tokens](design.md)

## Part 1 — Marketing Overview

Publishing a great web page no longer guarantees people will find it. Search engines expect clean metadata and structured markup, while AI answer engines look for concise, direct sentences, clear headings, and verifiable facts. Most teams either skip those checks or pay monthly subscriptions just to audit a landing page and pull basic keyword ideas.

Beast Search puts technical visibility, accessibility, conversion hygiene, and keyword research into one fast zero-key audit. Check any page against over 125 search, generative-engine, and answer-engine rules—or enter a topic phrase to uncover autocomplete ideas, common user questions, demand signals, and content gaps.

Who it's for:

- **Marketing teams & content strategists** uncovering high-intent questions and heading gaps before writing.
- **Indie founders** running fast pre-launch visibility and conversion reviews without monthly SEO subscriptions.
- **Frontend engineers** catching missing metadata and static accessibility issues during development.

---

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs audit / bs seo / MCP: audit"] --> Input{"Input Type"}
    Input -->|"Non-URL seed + --keywords"| KW["4-Signal Keyword Discovery (Autocomplete, Questions, SERP Overlap, Wikimedia Pageviews, H1-H3 Gaps)"]
    Input -->|"checklist + --cro"| CRO["Offline CRO & Behavioral Audit"]
    Input -->|"URL"| Fetch["Stealth HTTP Fetch (SSRF-safe)"]
    Fetch --> Rules["125+ SEO / GEO / AEO Rules"]
    Fetch --> A11y["--a11y Static HTML Checks (alt, headings, labels, lang, dup IDs)"]
    Fetch --> Graph["Optional Link-Graph PageRank (--max-graph-pages)"]
    Graph --> DB["Optional redb Persistence (--graph-db)"]
    Rules --> Out["Audit Report (Text or --json)"]
    A11y --> Out
    KW --> Out
    CRO --> Out
    DB --> Out
```

### CLI Syntax & Flags

```text
bs audit <url_or_seed> [OPTIONS]
bs seo <url_or_seed> [OPTIONS]
```

| Flag | Default | Purpose |
| :--- | :--- | :--- |
| `<url_or_seed>` | required | Target `http://` or `https://` URL, non-URL seed for `--keywords`, or `checklist` with `--cro`. |
| `--keywords` | `false` | For URLs: extract AEO keywords. For non-URL seeds: run **4-signal zero-key keyword discovery** (Google, Bing, DuckDuckGo, YouTube, Wikipedia autocomplete with `a-z` + question modifiers, categorization into `Definitions`, `How-To`, `Comparisons`, `Pricing / Free`, `Troubleshooting`, `Alternatives`, SERP-overlap clustering, Wikimedia REST pageviews demand proxy, and H1–H3 heading gap report). |
| `--a11y` | `false` | Static HTML accessibility checks: missing `<img alt>`, heading level skips, unlabeled form inputs, missing `<html lang>`, duplicate element IDs. |
| `--cro` | `false` | Run CRO and behavioral psychology audit. |
| `--max-graph-pages <n>` | `0` | Additional internal pages to crawl for link-graph PageRank. |
| `--graph-db <path>` | none | Optional `redb` database path for PageRank persistence. |
| `--json` | `false` | Emit structured JSON output. |

### Examples

```bash
bs audit https://example.com
bs seo https://example.com --a11y --json
bs audit "open source web search" --keywords --json
bs audit checklist --cro
bs audit https://example.com --max-graph-pages 15 --graph-db ./pagerank.redb
```

### MCP Tool

Tool name: `audit` (available in `full`, `custom`, and `discover` modes; part of the **39-tool** `full` catalog).

**Request:**

```json
{
  "name": "audit",
  "arguments": {
    "url": "https://example.com",
    "cro": false,
    "max_graph_pages": 5
  }
}
```

**Sample Response (abbreviated):**

```json
{
  "url": "https://example.com",
  "seo_score": 84,
  "geo_score": 72,
  "aeo_score": 78,
  "issues": [
    "Missing JSON-LD structured data",
    "Meta description exceeds recommended length"
  ]
}
```

### `config.toml` Toggles

```toml
[features.audit]
enabled = true
seo = true
geo = true
aeo = true
```

### Caching, Rate Limits & Self-Healing Errors

- When `--max-graph-pages` is `0`, `bs audit` fetches only the target URL. Setting `--graph-db <path>` persists the PageRank graph in an embedded `redb` database across runs.
- Invalid URLs or SSRF-blocked targets return an `ErrorEnvelope`:

```json
{
  "error": "config",
  "message": "Invalid URL for audit",
  "retry_example": "bs audit https://example.com --json",
  "hint": "Provide an http:// or https:// URL, a non-URL seed with --keywords, or `checklist` with --cro."
}
```

### Zero-Key Boundaries

- Zero API keys required for all 125+ SEO/GEO/AEO rules, 4-signal `--keywords`, `--a11y`, `--cro`, and `redb` PageRank checks.
- Does not query proprietary backlink indexes or private Search Console metrics.
- Heavily JavaScript-rendered SPAs may expose fewer static HTML elements than server-rendered pages.

### FAQs

**Does `--keywords` require paid search-volume APIs?**
No. It combines public autocomplete, question classification, SERP-overlap clustering, Wikimedia REST pageviews as a demand proxy, and H1–H3 heading gap analysis.

**What does `--graph-db` store?**
An embedded `redb` database containing the internal link-graph PageRank state for crawled pages.

[Docs Index](README.md)

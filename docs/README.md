# Beast Search (`bs`) Documentation Index

Beast Search (`bs`) is a single-binary, zero-key pure safe-Rust (`14` crates, Rust `1.101.0`, `AGPL-3.0-only`) CLI and 1-tool Model Context Protocol (MCP) server (`bs_run`, `53` canonical actions) for web search, stealth page fetching, structured extraction, crawling, research, developer lookups, OSINT, design tooling, global markets, and read-only local file intelligence. Every command runs locally with zero required API keys, zero headless browser downloads, and predictable JSON or Markdown output.

## Quickstart

Install or build `bs`, then run a search or fetch directly from your terminal:

```bash
# Run a meta-search across concurrent engines
bs search "rust async select" --limit 5

# Fetch a web page as clean Markdown
bs fetch https://example.com --format md

# Register Beast Search with your IDE or AI client (preview first)
bs install --dry-run
```

Global compaction flags work on any command to protect LLM context budgets:

| Flag | Purpose |
| --- | --- |
| `--text-only` | Strip Markdown formatting and redundant fields for compact text output. |
| `--max-chars <N>` | Truncate text output cleanly at `N` characters (UTF-8 and code-fence safe). |
| `--budget-tokens <N>` | Compact text output to roughly `N` tokens (`~4 chars/token`). |

## How Beast Search Fits Together

```mermaid
flowchart LR
    U["User CLI / AI Client"] --> CLI["bs CLI (clap)"]
    U --> MCP["bs mcp (stdio / HTTP)"]
    CLI --> CORE["bs-core (TLS fetch + SSRF guard)"]
    MCP --> CORE
    CORE --> CHAL["bs-challenge (offline QuickJS-NG)"]
    CORE --> EXT["bs-extract (HTML to Markdown)"]
    CORE --> CACHE["PageCache (16 pages, 4 MiB, 5m TTL)"]
    CLI --> CFG["config.toml (feature toggles)"]
    MCP --> CFG
```

## All 68 Feature Guides

### Core Web, Research & Configuration (12)

| Command / Topic | Guide | Summary |
| --- | --- | --- |
| `bs search` / `bs search-batch` | [search.md](search.md) | Concurrent zero-key meta-search with deduplicated results. |
| `bs fetch` | [fetch.md](fetch.md) | Stealth TLS page fetching (`--preset`) to clean Markdown, text, or HTML. |
| `bs extract` | [extract.md](extract.md) | HTTP requests with CSS selector, `section-tree`, `quality`, and export. |
| `bs crawl` | [crawl.md](crawl.md) | Bounded site crawling with `redb` checkpoint resume. |
| `bs map` | [map.md](map.md) | Site URL discovery via `/llms.txt`, `/robots.txt`, and sitemaps. |
| `bs batch` | [batch.md](batch.md) | Concurrent DAG workflows with `$prev.<id>` output chaining. |
| `recipes/*.json` | [recipes.md](recipes.md) | 10 ready-to-run JSON DAG workflow presets (`bs batch @file`, incl. `last30days-pulse`, `storm-brief`). |
| `bs research` | [research.md](research.md) | 4-stage zero-LLM research router with `[1]..[N]` citations. |
| `bs docs` | [docs.md](docs.md) | Live library docs, `--llms`, `--diff`, and `--stackoverflow`. |
| `bs config` | [config.md](config.md) | Persistent `config.toml` toggles, Control Center, and dot-keys. |
| `sources/` & OPML 2.0 | [sources.md](sources.md) | 14 fail-safe overlay domains and OPML 2.0 feed imports. |
| `bs-sdk` | [sdk.md](sdk.md) | Safe Rust SDK with typed builders, hooks, and SSRF-safe webhooks. |

### Developer, Audit, Security & Design (11)

| Command | Guide | Summary |
| --- | --- | --- |
| `bs skill-search` (`skill`) | [skill-search.md](skill-search.md) | Static agent skill discovery, security checks, and SHA-256 pinning. |
| `bs git` | [git.md](git.md) | Git Intelligence: multi-forge ingest, `--anatomy`, `--arch` PageRank map, and `--advise` ADR. |
| `bs pkg` | [pkg.md](pkg.md) | 12 registries, OSV advisories, `--latest`, `--check-manifest`, `--upgrade-plan`. |
| `bs audit` (`seo`) | [audit.md](audit.md) | 125+ SEO/GEO/AEO rules, 4-signal zero-key `--keywords`, `--a11y`, `--cro`, `redb` PageRank. |
| `bs hunter` (`osint`) | [hunter.md](hunter.md) | Passive OSINT v2: handles, RDAP, CT, tech stack, `static secret`-style rules, OWASP links, entity graph, diff-gate. |
| `bs design` | [design.md](design.md) | `DESIGN.md` extraction, `--lint`, `--export dtcg\|css\|tailwind`, `--patterns`, `--breakpoints`. |
| `bs ui` | [ui.md](ui.md) | Search 150+ UI libraries, 50 theme presets, and 23 CRO frameworks. |
| `bs fonts` | [fonts.md](fonts.md) | Fonts & Colors: 113 curated + 1,700+ Fontsource fonts, `--scale`, and `--hygiene`. |
| `bs colors` | [colors.md](colors.md) | Fonts & Colors: WCAG/APCA, `--from-image` PNG extract (`32 MiB` guard), `--combos`, `--shadcn`. |
| `bs apis` | [apis.md](apis.md) | Search curated public APIs with live `--check` HTTP/TLS probes. |
| `bs free` | [free.md](free.md) | Dev/student/startup credits (`CC BY 4.0`), `--stack`, and `--compare`. |

### Data, Jobs, Social & Discovery (31)

| Command | Guide | Summary |
| --- | --- | --- |
| `bs jobs` | [jobs.md](jobs.md) | 120 dedicated pure-Rust ATS parsers + 399 multi-board specs, `match_score`, RFC 4180 CSV, curated tech job feed. |
| `bs papers` | [papers.md](papers.md) | Academic search (arXiv, OpenAlex, Semantic Scholar, Europe PMC) + legal OA `--extract`/`--download`. |
| `bs patents` | [patents.md](patents.md) | Zero-key public Google Patents search by keyword, assignee, or inventor. |
| `bs academia` | [academia.md](academia.md) | Universities & Scholarships (`.ics`, `--compare` Wikidata, `--live-dates`, 10 student visa portals; see `bs visas` for 15 jurisdictions × 8 types). |
| `bs books` | [books.md](books.md) | Legal open-access books and public-domain libraries + `--extract`/`--download`. |
| `bs dataset` | [dataset.md](dataset.md) | Zero-key dataset search across Hugging Face, Zenodo, OpenML, World Bank, OWID, and Data.gov. |
| `bs news` | [news.md](news.md) | 258 verified RSS/Atom feeds, OPML 2.0, Forex Factory, and developer feeds. |
| `bs reddit` | [reddit.md](reddit.md) | Reddit search, threads, comment trees, and user history. |
| `bs youtube` | [youtube.md](youtube.md) | YouTube search, `--list-tracks` captions, transcripts, optional `compact_stt` hook. |
| `bs x` | [x.md](x.md) | Public X / Twitter post and profile discovery. |
| `bs linkedin` | [linkedin.md](linkedin.md) | Public LinkedIn profile and post discovery. |
| `bs insta` | [insta.md](insta.md) | Public Instagram profile and post discovery. |
| `bs facebook` | [facebook.md](facebook.md) | Public Facebook page and post discovery. |
| `bs tiktok` | [tiktok.md](tiktok.md) | Public TikTok video and creator discovery. |
| `bs doomscroll` | [doomscroll.md](doomscroll.md) | Multi-platform trend radar across Reddit, News, YouTube, GitHub, and X. |
| `bs intent` | [intent.md](intent.md) | Discover pain points, alternatives, and how-to intent. |
| `bs communities` | [communities.md](communities.md) | Zero-key Discord, Threads, WhatsApp, Reddit, Facebook, and X communities. |
| `bs music` | [music.md](music.md) | CC0/open MusicBrainz, Cover Art, ListenBrainz, LRCLIB, Radio Browser, and `--kind sfx`. |
| `bs sponsors` | [sponsors.md](sponsors.md) | Events, Vendors & Sponsors, OpenCollective GraphQL v2, GH Sponsors HTML, JSON-LD, ProPublica 990. |
| `bs shop` | [shop.md](shop.md) | Shopping & Coupons, Open Facts, Open Prices, Wikidata GTIN, FX, travel links, WAF diagnostics. |
| `bs deals` | [deals.md](deals.md) | Shopping & Coupons, CheapShark, OzBargain/DealNews RSS, official offers, coupon-farm blocklist. |
| `bs investors` | [investors.md](investors.md) | Startups, Investors & Grants, SEC EDGAR `Form D`/`Form C`, `Form ADV` links, open directories. |
| `bs visas` | [visas.md](visas.md) | Travel, Visas & Maps, 15 official government portals, 8 types, anti-spoofing guard. |
| `bs startups` | [startups.md](startups.md) | Startups, Investors & Grants, `--mode launches\|funding\|funded\|launch\|sponsors\|investors`. |
| `bs media` | [media.md](media.md) | Zero-key Wikimedia, Openverse, NASA, Archive, Met, Art Institute, Iconify, Poly Haven (`gif`/`3d`). |
| `bs maps` | [maps.md](maps.md) | Travel, Visas & Maps, OpenStreetMap Nominatim/Overpass (`--preset`) or Google Maps. |
| `bs prospects` | [prospects.md](prospects.md) | Ethical public-signal B2B/B2C discovery (zero personal email / LinkedIn scraping). |
| `bs legal` | [legal.md](legal.md) | Official legal, regulation, and case-law search across 7 jurisdictions (15 zero-key sources). |
| `bs safety` | [safety.md](safety.md) | openFDA, DailyMed, RxNorm, CPSC, NHTSA, CFPB, NADAC, and Open Food Facts 0–100 score. |
| `bs markets` | [markets.md](markets.md) | Global markets router: 109 zero-key HTTPS endpoints across 70 countries + `GLOBAL`, 10 categories, disclaimer. |
| `bs events-calc` | [events-calc.md](events-calc.md) | Deterministic venue layout sizer, Hamilton budget splitter, and RFP Markdown generator. |

### Local Files, MCP & Operations (14)

| Command / Topic | Guide | Summary |
| --- | --- | --- |
| `bs local` / `bs find` | [local.md](local.md) | Read-only local file search, props/MIME spoof, archives, duplicates, threat scan, and AI sessions. |
| `bs watch` | [watch.md](watch.md) | Local price ATL tracking, restock flip alerts, JSONPath/CSS selectors, and SHA-256 page-diff snapshots. |
| `bs mcp` | [mcp.md](mcp.md) | Run the MCP server over `stdio` or Streamable HTTP (`/mcp`). |
| Skills & Plugins | [skills.md](skills.md) | 1 unified skill (`SKILL.md`) with 7 lazy domain reference guides. |
| `bs install` (`install-mcp`) | [install-mcp.md](install-mcp.md) | Register Beast Search with supported IDEs and AI clients. |
| `bs uninstall` (`uninstall-mcp`) | [uninstall.md](uninstall.md) | Surgically remove Beast Search entries from local IDEs and clients. |
| `bs bench` | [bench.md](bench.md) | Run bot-detection, search quality, and CLI smoke benchmarks. |
| `bs update` (`upgrade`) | [update.md](update.md) | Check or install verified GitHub Release updates for `bs`. |
| `bs shell` | [shell.md](shell.md) | Interactive `bs>` REPL session in the terminal. |
| `bs analytics` | [analytics.md](analytics.md) | Local privacy-preserving NDJSON analytics spool with daily-salted HMAC-SHA256 hashing. |
| `bs auth` | [auth.md](auth.md) | Optional fail-closed OS keyring credentials for login-gated non-YouTube social reads. |
| `bs hook` | [hooks.md](hooks.md) | Native zero-network, fail-open IDE lifecycle hook handlers across hook-capable clients. |
| Monitoring & Canaries | [monitoring.md](monitoring.md) | Source overlay layout, SSRF/size limits, and automated weekly health monitoring. |
| `bs status` (Runtime) | [runtime.md](runtime.md) | On-device `static-embed` runtime asset status, cache paths, and offline flags. |

## Local Runtime (`static-embed` & Deterministic Extraction)

Beast Search requires **no cloud APIs or external runtimes** to run. On-device semantic indexing is provided by `static-embed` (`~29 MiB` cached on disk, `~3.7 MiB` packed in memory, integrity-verified with SHA-256, zero cloud calls), while structured extraction runs via fast deterministic parsers (`JSON-LD`, hydration blobs, HTML tables, DOM density, and markup extractors) with graceful offline fallback. See [runtime.md](runtime.md) for status fields, cache paths, and offline flags.

## License & Honest Zero-Key Design

Beast Search is licensed under **`AGPL-3.0-only`** (see [`LICENSE`](../LICENSE) for `CC BY 4.0` dataset attributions).

Core search, fetching, extraction, crawling, mapping, documentation lookup, research, package metadata, and open datasets require zero API keys. Social platforms with strict login walls may return partial public results unless you pass optional cookie files or an external CDP endpoint. Every network call enforces SSRF checks so private, loopback, and cloud metadata addresses are blocked by default.

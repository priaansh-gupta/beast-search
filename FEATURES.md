# Beast Search (`bs`) Features Reference

**One pure safe-Rust binary (`v0.5.0`, MSRV `1.101` / Rust `1.101.0`, `trim-paths = "object"`) replacing dozens of fragile scrapers, paid APIs, and bloated MCP tool lists.**

Beast Search (`bs`) `v0.5.0` packs **1-tool MCP (`bs_run`, `readOnlyHint: true`, `53` canonical read-only actions, `markets` #53)**, **`68` guides (`69` files incl. `docs/README.md`)**, **`1` unified agent skill + `7` lazy references**, **`10` `recipes/*.json` presets**, **`10` real `ruzstd` Tier-A data packs (`636,640 B` / `15 MiB` cap)**, **`14` fail-safe `sources/` overlays (BYO custom sources)**, **optional fail-closed `bs auth` keyring storage**, **self-healing `ErrorEnvelope` (`did_you_mean`, `suggestion`, `example`)**, and **`14` pure-safe-Rust crates** (`#![forbid(unsafe_code)]`, `6,414` Rust tests `+ 53` doc-tests `+ 71` Go/Py/TS = **`6,489` unique automated tests**, `cargo audit` **`0` vulnerabilities**, `cargo deny` exit `0`). Core workflows run with **zero mandatory API keys**, zero Python/Node/Docker/Chromium runtimes, and **`AGPL-3.0-only`** licensing (see [`CLA.md`](CLA.md)).

---

## Web Search, Fetch, Extraction & Crawling

| Feature | CLI Command | `bs_run` Action | Crate | One-Line Description | Guide |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Web Search** | `bs search <query>` | `search` | `bs-search` | Concurrent zero-key meta-search with RRF (`k=60`) and tracker scrubbing | [docs/search.md](docs/search.md) |
| **Batch Search** | `bs search-batch <q1> ...` | `search_batch` | `bs-search` | Multi-query deduplicated search with overlap diagnostics | [docs/search.md](docs/search.md) |
| **Stealth Fetch** | `bs fetch <url\|keyword>` | `fetch` | `bs-core` | TLS/HTTP2 impersonation, Anubis PoW, QuickJS-NG sandbox, Markdown & `@eN` refs | [docs/fetch.md](docs/fetch.md) |
| **Smart Extract** | `bs extract <method> <url> <out>` | `extract` | `bs-extract` | Deterministic JSON-LD, hydration, table, `jaq`, PDF/markup, and DOM extraction | [docs/extract.md](docs/extract.md) |
| **Site Crawler** | `bs crawl <url\|keyword>` | *(CLI-only)* | `bs-crawl` | Bounded crawler with `redb` spill frontier, `AutoThrottle`, and `robots.txt` | [docs/crawl.md](docs/crawl.md) |
| **Site Map** | `bs map <url\|keyword>` | `map` | `bs-crawl` | URL discovery via `/llms.txt`, `/robots.txt`, sitemaps, and 1-hop links | [docs/map.md](docs/map.md) |
| **On-Device Intelligence** | `bs status --json` | `status` | `bs-core` | `static-embed` local semantic indexing (`~29 MiB` cached / `~3.7 MiB` packed); deterministic extraction fallback | [docs/runtime.md](docs/runtime.md) |

---

## Research, Academia, Books, Patents & Datasets

| Feature | CLI Command | `bs_run` Action | Crate | One-Line Description | Guide |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Deep Research** | `bs research <query>` | `research` | `bs-research` | 4-stage zero-LLM research router with BM25F, MinHash, MMR, and `[1]..[N]` citations | [docs/research.md](docs/research.md) |
| **Research Papers** | `bs papers <query>` | `papers` | `bs-social` | arXiv, OpenAlex, Semantic Scholar, and Europe PMC (legal OA) | [docs/papers.md](docs/papers.md) |
| **Open-Access Books** | `bs books <query>` | `books` | `bs-social` | Open Library, Internet Archive, DOAB, OpenStax, Gutendex, public domain | [docs/books.md](docs/books.md) |
| **Patents** | `bs patents <query>` | `patents` | `bs-social` | Zero-key patent search by keyword, assignee, or inventor | [docs/patents.md](docs/patents.md) |
| **Universities & Scholarships** | `bs academia <subcommand>` | `academia` | `bs-social` | Universities, `.ics` scholarships, exams, exchanges, student visa portals | [docs/academia.md](docs/academia.md) |
| **Open Datasets** | `bs dataset <query>` | `dataset` | `bs-dev` | Hugging Face, Zenodo, OpenML, World Bank v2, OWID, and Data.gov v4 | [docs/dataset.md](docs/dataset.md) |
| **Live Docs** | `bs docs <query>` | `docs` | `bs-dev` | Live `docs.rs`, MDN, PyPI, npm, Go, RFC, `--llms`, `--diff`, and Stack Overflow | [docs/docs.md](docs/docs.md) |
| **Packages & Advisories** | `bs pkg <name\|--manifest>` | `pkg` | `bs-dev` | 12 registries, OSV advisories, `--latest`, `--upgrade-plan`, SPDX, SBOM | [docs/pkg.md](docs/pkg.md) |
| **Public APIs** | `bs apis [query]` | `apis` | `bs-dev` | Curated public APIs across 30 categories with SSRF-guarded `--check` probes | [docs/apis.md](docs/apis.md) |
| **Free Tiers & Credits** | `bs free [query]` | `free` | `bs-dev` | Curated free tiers and startup credits with `--stack` and `--compare` | [docs/free.md](docs/free.md) |

---

## Startups, Markets, Commerce, Safety & Jobs

| Feature | CLI Command | `bs_run` Action | Crate | One-Line Description | Guide |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Startups** | `bs startups <query>` | `startups` | `bs-social` | Launches, funding rounds, directories, and startup signal modes | [docs/startups.md](docs/startups.md) |
| **Investors** | `bs investors <query>` | `investors` | `bs-social` | SEC EDGAR Form D/C, Form ADV links, and open investor directories | [docs/investors.md](docs/investors.md) |
| **Sponsors** | `bs sponsors <query>` | `sponsors` | `bs-social` | OpenCollective v2, GitHub Sponsors HTML, event JSON-LD, ProPublica 990 | [docs/sponsors.md](docs/sponsors.md) |
| **Lead Finder** | `bs prospects <query>` | `prospects` | `bs-social` | Ethical public-signal B2B/B2C discovery via `sources/leads.toml` | [docs/prospects.md](docs/prospects.md) |
| **Global Markets** | `bs markets` | `markets` (`#53`) | `bs-social` | Read-only macro, trade, and market indicators with mandatory disclaimer | [docs/markets.md](docs/markets.md) |
| **Legal & Regulatory** | `bs legal [query]` | `legal` | `bs-social` | Official legislation, regulations, and case law across 7 jurisdictions | [docs/legal.md](docs/legal.md) |
| **Consumer Safety** | `bs safety <query>` | `safety` | `bs-social` | Global recalls, DailyMed v2, RxNorm, CFPB, NADAC, and food scores | [docs/safety.md](docs/safety.md) |
| **Shopping & Prices** | `bs shop <query>` | `shop` | `bs-social` | Open Facts, Open Prices, Wikidata GTIN, FX, honest WAF diagnostics | [docs/shop.md](docs/shop.md) |
| **Deals & Coupons** | `bs deals [query]` | `deals` | `bs-social` | CheapShark, RSS deals, official offers, coupon-farm blocklist | [docs/deals.md](docs/deals.md) |
| **Jobs & ATS** | `bs jobs <query>` | `jobs` | `bs-jobs` | Pure-Rust ATS parsers, multi-board specs, CV `match_score`, safe CSV export | [docs/jobs.md](docs/jobs.md) |

---

## News, Communities, Media, Music & Travel

| Feature | CLI Command | `bs_run` Action | Crate | One-Line Description | Guide |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **News & Feeds** | `bs news [query]` | `news` | `bs-social` | Verified RSS/Atom feeds via `quick-xml` & `feed-rs`, OPML 2.0 (`bs-social::news`) | [docs/news.md](docs/news.md) |
| **Trends Radar** | `bs doomscroll <query>` | `doomscroll` | `bs-social` | Multi-platform trend discovery with TTL cache and `DemandSummary` | [docs/doomscroll.md](docs/doomscroll.md) |
| **Buyer Intent** | `bs intent <query>` | `intent` | `bs-social` | Pain points, alternatives, and comparison intent with sentiment scoring | [docs/intent.md](docs/intent.md) |
| **Communities** | `bs communities <query>` | `communities` | `bs-social` | Public community discovery across open and social platforms | [docs/communities.md](docs/communities.md) |
| **Media Assets** | `bs media <query>` | `media` | `bs-social` | Openverse, Wikimedia, NASA, Archive, Met CC0, AIC IIIF, Iconify, Poly Haven | [docs/media.md](docs/media.md) |
| **Music & SFX** | `bs music <query>` | `music` | `bs-social` | MusicBrainz, Cover Art, LRCLIB, Radio Browser, and `--kind sfx` | [docs/music.md](docs/music.md) |
| **Official Visas** | `bs visas --country <ISO2>` | `visas` | `bs-social` | 15 official government visa portals with anti-spoofing domain guard | [docs/visas.md](docs/visas.md) |
| **Maps & Places** | `bs maps <query>` | `maps` | `bs-social` | OpenStreetMap Nominatim/Overpass `--preset` place and transit helpers | [docs/maps.md](docs/maps.md) |

---

## Social Platforms

| Feature | CLI Command | `bs_run` Action | Crate | One-Line Description | Guide |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Reddit** | `bs reddit <query>` | `reddit` | `bs-social` | PullPush/Arctic Shift fallbacks, comment trees, and optional OAuth | [docs/reddit.md](docs/reddit.md) |
| **X** | `bs x <query>` | `x` | `bs-social` | Public discovery via FxTwitter, syndication embeds, and dork fallback | [docs/x.md](docs/x.md) |
| **YouTube** | `bs youtube <query\|url>` | `youtube` | `bs-social` | Public search, channel RSS, `--list-tracks` captions, and transcripts | [docs/youtube.md](docs/youtube.md) |
| **Instagram** | `bs insta <query>` | `insta` | `bs-social` | Public profile/OG probes and domain-validated dork fallbacks | [docs/insta.md](docs/insta.md) |
| **Facebook** | `bs facebook <query>` | `facebook` | `bs-social` | Public page/OG probes and domain-validated dork fallbacks | [docs/facebook.md](docs/facebook.md) |
| **LinkedIn** | `bs linkedin <query>` | `linkedin` | `bs-social` | Public profile/company/pulse OG probes (no personal profile access) | [docs/linkedin.md](docs/linkedin.md) |
| **TikTok** | `bs tiktok <query>` | `tiktok` | `bs-social` | Public video/creator oEmbed and dork fallback | [docs/tiktok.md](docs/tiktok.md) |

---

## Repo, Security, Design & Visibility Audits

| Feature | CLI Command | `bs_run` Action | Crate | One-Line Description | Guide |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Skill Security** | `bs skill-search <target>` | `skill_search` | `bs-dev` | Static prompt-injection/exfil scanner and SHA-256 rug-pull pinning | [docs/skill-search.md](docs/skill-search.md) |
| **Identity & OSINT** | `bs hunter <target>` | `hunter` | `bs-osint` | Handle signatures, tech fingerprints, RDAP, CT subdomains, and IOC checks | [docs/hunter.md](docs/hunter.md) |
| **Site Security Check** | `bs hunter --site <url>` | `site_check` | `bs-osint` | Passive headers, TLS, DoH DNS, and blocklist checks | [docs/hunter.md](docs/hunter.md) |
| **Vulnerabilities** | `bs vuln <cve\|pkg>` | `vuln` | `bs-osint` | NVD 2.0, CISA KEV, FIRST EPSS, OSV, and GHSA lookups + SARIF export | [docs/hunter.md](docs/hunter.md) |
| **Git Intelligence** | `bs git <cmd>` | `git` | `bs-dev` | Multi-forge ingest, `--anatomy`, `--arch` PageRank, `--advise` ADR, `--reverse`, `--history`, redaction | [docs/git.md](docs/git.md) |
| **Design Systems** | `bs design <url\|keyword>` | `design` | `bs-dev` | `DESIGN.md` extraction, `--lint`, `--export dtcg\|css\|tailwind`, `--breakpoints` | [docs/design.md](docs/design.md) |
| **UI & Themes** | `bs ui <query>` | `ui` | `bs-dev` | 156 UI libraries, 50 themes, and 23 CRO frameworks | [docs/ui.md](docs/ui.md) |
| **Fonts** | `bs fonts [query]` | `fonts` | `bs-dev` | 113 curated + 1,700+ Fontsource fonts with `--scale` and `--hygiene` | [docs/fonts.md](docs/fonts.md) |
| **Colors** | `bs colors <subcommand>` | `colors` | `bs-dev` | WCAG 2.1/APCA contrast, CVD, harmony, `--from-image` (`32 MiB` guard), `--shadcn` | [docs/colors.md](docs/colors.md) |
| **SEO, GEO & AEO** | `bs audit <url\|keyword>` | `audit` | `bs-dev` | 125+ technical rules, `--keywords`, `--a11y`, `--cro`, SARIF export | [docs/audit.md](docs/audit.md) |

---

## Local Files, Automation, Platform & Operations

| Feature | CLI Command | `bs_run` Action | Crate | One-Line Description | Guide |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **File Search & Intel** | `bs local <query>` | `local` | `bs-local` | Read-only search, `grep-searcher`, `--props`, archives, `--scan`, AI sessions (`allow_local_roots = []`) | [docs/local.md](docs/local.md) |
| **Batch DAG Workflows** | `bs batch <json>` | `batch` | `bs-mcp` | Up to 32-step DAG with `$prev.<id>`, `select` projection, and `10` recipes | [docs/batch.md](docs/batch.md) |
| **Price & Page Watch** | `bs watch <subcommand>` | `watch` | `bs-local` | Atomic ATL price tracking, restock flips, and SHA-256 page-diff snapshots | [docs/watch.md](docs/watch.md) |
| **MCP Server** | `bs mcp` | `bs_run` | `bs-mcp` | `stdio` or Streamable HTTP (`/mcp`) serving 1 read-only tool (`53` actions) | [docs/mcp.md](docs/mcp.md) |
| **Runtime Status** | `bs status --json` | `status` | `bs-cli` | 7-field `RuntimeAssetsStatus` health and configuration check | [docs/runtime.md](docs/runtime.md) |
| **Keyring Auth** | `bs auth` | *(CLI-only)* | `bs-core` | Fail-closed OS keyring with opt-in `chacha20poly1305` `auth.enc` | [docs/auth.md](docs/auth.md) |
| **Lifecycle Hooks** | `bs hook` | *(CLI-only)* | `bs-cli` | Native Rust lifecycle hooks across hook-capable IDEs | [docs/hooks.md](docs/hooks.md) |
| **Local Analytics** | `bs analytics` | *(CLI-only)* | `bs-cli` | Local `redb` usage telemetry and optional read-only `GET`-only stats | [docs/analytics.md](docs/analytics.md) |
| **Sources & Overlays** | `bs sources` (`config sources`) | *(CLI-only)* | `bs-core` | BYO custom sources (`bs sources add\|list\|test\|remove\|verify\|sync`), `14` fail-safe overlays, `10` `ruzstd` Tier-A packs, and OPML 2.0 imports | [docs/sources.md](docs/sources.md) |
| **IDE Installer** | `bs install` | *(CLI-only)* | `bs-cli` | Registers `bs` MCP config across supported IDE and CLI hosts with `--dry-run` | [docs/install-mcp.md](docs/install-mcp.md) |
| **IDE Uninstaller** | `bs uninstall` | *(CLI-only)* | `bs-cli` | Removes `bs` MCP entries cleanly while keeping sibling servers untouched | [docs/uninstall.md](docs/uninstall.md) |
| **Self-Update** | `bs update` | *(CLI-only)* | `bs-cli` | SHA-256 verified GitHub Release self-update with atomic binary swap | [docs/update.md](docs/update.md) |
| **Benchmarks** | `bs bench` | *(CLI-only)* | `bs-cli` | Live search, bot-detection, HTML parse, and smoke benchmark suites | [docs/bench.md](docs/bench.md) |
| **Interactive Shell** | `bs shell` | *(CLI-only)* | `bs-cli` | Interactive `bs>` REPL session for running commands without respawning | [docs/shell.md](docs/shell.md) |

---

## Security & Safety Guarantees

- **Zero `unsafe` Code:** `#![forbid(unsafe_code)]` across all `14` workspace crates and `bs-cli/src/main.rs` (`0` `unsafe` blocks, `cargo audit` `0` vulnerabilities, `cargo deny` exit `0`).
- **Fail-Closed `allow_local_roots = []`:** Blocks every local-path MCP action until explicitly allowlisted, with per-tool `batch` taint blocking.
- **Fail-Closed `bs auth` Keyring:** Returns `KEYRING_UNAVAILABLE` when locked/absent; never falls back to plaintext silently.
- **SSRF & DNS Pinning:** Blocks non-public IPs, non-HTTP(S) schemes, mixed DNS answers, and unverified redirect hops (`MAX_REDIRECTS = 5`).
- **Offline QuickJS-NG Sandbox:** `16 MiB` heap / `256 KiB` stack / `5s` timeout; zero filesystem, network, process, or env access.
- **Bounded Archives & XML:** `ruzstd` Tier-A packs (`636,640 B` / `15 MiB` cap), streaming `quick-xml` (no `DocType`/entity expansion), `16 MiB` zip cap (`skill-search`), `32 MiB` inflate guard (`colors`).
- **Self-Healing `ErrorEnvelope`:** Structured CLI and SDK errors return `did_you_mean`, `suggestion`, and `example` fields for single-step recovery.

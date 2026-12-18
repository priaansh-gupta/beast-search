# Beast Search (`bs`) Features Reference

Complete reference for Beast Search `v0.1.6`: every CLI command, flag, alias, engine, embedded registry count, and MCP server tier.

All features ship in one static Rust binary across **13 pure-Rust crates** (`#![forbid(unsafe_code)]`) with **zero API keys required by default** and zero Python, Node.js, Deno, or Docker runtime dependencies.

---

## Core Capability Matrix

| Domain | Commands / MCP Tools | Crate | Key Counts & Highlights |
| :--- | :--- | :--- | :--- |
| **Web Search & Fetch** | `search`, `search-batch`, `fetch`, `extract`, `crawl`, `map` | `bs-search`, `bs-core`, `bs-extract`, `bs-challenge`, `bs-crawl` | 6 web engines + Wikipedia with RRF (`k=60`); BoringSSL TLS impersonation; QuickJS-NG sandbox (`16 MiB` heap / `5s` timeout) |
| **Deep Research** | `research` | `bs-research` | Zero-LLM, 5-angle decomposition, `per_domain = 2` diversity cap, Okapi BM25 compression (`1,000`-char chunks), `[1]..[N]` citations, conflict & staleness detection |
| **Job Search** | `jobs` | `bs-jobs` | 3-tier zero-key search: **125** employers across **10** ATS platforms, **109** regional/global job boards, **7** live feeds, salary/remote/country normalization |
| **OSINT & Domain Pivot** | `osint` | `bs-osint` | **50** declarative site signatures, **60** Wappalyzer-compatible tech fingerprint rules, IANA RDAP lookup, `crt.sh` CT subdomain discovery |
| **Developer Docs** | `docs` | `bs-dev` | **6** ecosystems (`docs.rs`, MDN, PyPI, npm, Go, RFC), `llms.txt` (`Base URL:` support), MDX/RST-to-Markdown conversion, fence-safe chunking |
| **Dataset Discovery** | `dataset` | `bs-dev` | **6** sources: Hugging Face, Zenodo, OpenML, World Bank, Our World in Data, Data.gov (`DEMO_KEY` rate-limit header tracking) |
| **Packages & Advisories** | `pkg` | `bs-dev` | **12** registries, **9** manifest/lockfile families, live OSV `v1/querybatch` vulnerability checks |
| **Social & News** | `news`, `reddit`, `youtube`, `doomscroll`, `intent`, `media`, `papers`, `startups`, `maps`, `x`, `linkedin`, `insta`, `tiktok` | `bs-social` | 3-step Reddit fallback + optional `--oauth-token`, FxTwitter status lookup, `site:` dork fallbacks on authwalls, `--days` recency weighting |
| **Repo, Design & Audits** | `git`, `design`, `audit` (alias `seo`) | `bs-dev` | Repo digest/Mermaid/wiki/awesome search; two-tier `DESIGN.md` token extractor; 125+ SEO/GEO/AEO rules + PageRank |
| **Local File & AI Sessions** | `local` | `bs-local` | Windows/macOS/Linux OS fast paths (`mdfind`, `plocate`, NTFS probe), `ignore` + `nucleo` + `tantivy` + `notify`, **9** AI coding session providers |
| **Automation & Ops** | `batch`, `config`, `install-mcp`, `mcp`, `update`, `bench`, `shell` | `bs-mcp`, `bs-cli` | 32-step DAG runner, 3-tier MCP (`lean`/`full`/`custom`), 10-IDE checkbox TUI, `bs bench --smoke` live smoke suite |

---

## 1. Web Search, Stealth Fetch, Extraction & Crawling

### `bs search` / `bs search-batch`
- Concurrent meta-search across DuckDuckGo, Bing, Yahoo, Startpage, Mojeek, and Wikipedia with Reciprocal Rank Fusion (`k=60`), canonical URL deduplication, and 60-second per-engine circuit breakers.
- `search-batch` accepts 1–5 queries and executes sequentially to avoid rate-limit cooldowns.
- Flags: `--limit <1..=20>` (default `8`), `--json`.

### `bs fetch`
- Socket-level BoringSSL TLS/HTTP2 impersonation (`safari`, `chrome`, `firefox`, `edge`, `random`, `none`) via `wreq`.
- Offline **QuickJS-NG** challenge sandbox (`16 MiB` heap, `256 KiB` stack, `5s` interrupt, native `sha2` WebCrypto shim) with same-origin replay.
- `Accept: text/markdown` negotiation and balanced density pruning by default (opt out with `--raw`).
- Flags: `--format <md|markdown|text|html>`, `-s`/`--css <selector>`, `--impersonate <profile>`, `--no-fallbacks`, `--no-challenges`, `--timeout <ms>` (default `30000`), `--raw`, `--outline` (H1–H3 offsets), `--no-links`, `--max-chars <n>`, `--json`.

### `bs extract`
- Subcommands: `get`, `post`, `put`, `delete` — `bs extract <method> <url> <out-file>`.
- Output format is inferred from file extension (`.md`, `.txt`, `.html`, `.json`).
- Flags: `-s`/`--css-selector <sel>`, `--main-only <bool>` (default `true`), `-H`/`--header "Key: Value"` (repeatable), `-d`/`--data <body>`, `-j`/`--json <body>`, `--cookies <str>`, `--impersonate <profile>`, `--timeout <s>`.

### `bs crawl`
- Bounded frontier (`VecDeque` + optional `redb` disk spill), per-host `AutoThrottle`, RFC 9309 `robots.txt`, and single-pass Markdown/link extraction.
- Flags: `--depth <n>` (default `2`), `--max-pages <n>` (default `500`), `--concurrency <n>` (default `4`), `--out <file>`, `--format <jsonl|csv|md>`, `--crawldir <dir>`, `--robots`, `--allowed-domain <domain>` (repeatable), `-s`/`--css-selector`, `--json`.

### `bs map`
- Discovers URLs from `/llms.txt`, `/llms-full.txt`, `/robots.txt`, `/sitemap.xml` (capped `<sitemapindex>` depth, soft-404 rejection, SSRF filtering), and 1-hop links.
- Flags: `--max-urls <n>` (alias `--limit`, default `200`), `--no-links`, `--json`.

---

## 2. Deep Research Engine (`bs research` / `bs-research`)

Zero-LLM, zero-API-key deep research pipeline that produces citation-grounded Markdown dossiers directly in Rust.

- **5-Angle Deterministic Decomposition:** Automatically expands a topic into `overview`, `benchmarks`, `critiques`, `papers`, and `recency` queries.
- **Recursive Expansion:** Supports depth `1..=3` (default bounded by `max_steps = 12`) using entity expansion from fetched documents and bounded outbound link hydration.
- **Multi-Source Fan-Out:** Parallel web search (`SearchProvider`), academic batch (arXiv, Europe PMC, OpenAlex via `bs-social`), and optional local workspace search (`bs-local`).
- **Diversity-Capped Fusion:** Reuses canonical URL normalization and RRF (`weight / (k + rank)`, `k = 60.0`) with a strict `per_domain = 2` cap so one site cannot dominate the dossier.
- **BM25 Passage Compression:** Code-fence-safe Markdown heading chunking (`MAX_CHUNK_CHARS = 1,000`), Okapi BM25 ranking (`k1 = 1.5`, `b = 0.75`), max 2 chunks per source, strictly capped under `budget_tokens` (default `8,000`).
- **Citations, Conflicts & Staleness:** 1-based `[1]..[N]` inline citations, automatic publication date extraction, staleness flags (`reference_year = 2026`, `stale_after_years = 2`), and conflict detection for numeric metric disagreements (`>= 15%`) and year disagreements across sources.

---

## 3. 3-Tier Job Search Engine (`bs jobs` / `bs-jobs`)

Zero-API-key job aggregation with canonical URL deduplication, RRF ranking (`k = 60.0`), and metadata merge preferring **ATS > Feed > Dork**.

### Tier 1 — Direct ATS Employers (**125** Companies, **10** Platforms)
Bounded concurrent fan-out (`Semaphore(6)`) with automatic ATS URL detection across:

| ATS Platform | Endpoint / Feed Format |
| :--- | :--- |
| **Greenhouse** | Public board JSON API |
| **Lever** | Public postings JSON API |
| **Ashby** | Public job board JSON API |
| **Workday** | CXS POST search API |
| **SmartRecruiters** | Public postings JSON API |
| **Workable** | Widget JSON API (`/api/v1/widget/accounts/{slug}`) |
| **Recruitee** | Public offers JSON API |
| **Personio** | Public XML feed |
| **Teamtailor** | Public RSS feed |
| **Breezy** | Public JSON feed (`https://{slug}.breezy.hr/json`) |

### Tier 2 — Live Zero-Key Job Feeds (**7** Sources)
1. **RemoteOK** (JSON)
2. **Remotive** (JSON)
3. **Arbeitnow** (JSON)
4. **Jobicy** (JSON)
5. **Himalayas** (JSON)
6. **WeWorkRemotely** (RSS)
7. **Hacker News "Who's Hiring"** (Algolia API)

### Tier 3 — Declarative Regional & Global Job Boards (**109** Boards)
Generates targeted `site:<domain>` dork queries executed via `SearchProvider` (`Semaphore(4)`). LinkedIn is dual-listed for both social and jobs discovery.

| Region | Board Count |
| :--- | :---: |
| **Europe** | 28 |
| **APAC** | 22 |
| **Global** | 18 |
| **India** | 14 |
| **Americas** | 14 |
| **MENA** | 7 |
| **Africa** | 6 |
| **Total** | **109** |

### Normalization
- **Salary parsing:** USD, EUR, GBP, INR, CAD, AUD, SGD, CHF, JPY; `k` ranges, full numeric ranges, `LPA`, and hourly-to-annual conversion.
- **Signals:** `remote` detection, country inference, HTML snippet stripping, canonical apply URL, source tier badge, and sort controls.

---

## 4. OSINT & Domain Pivot Engine (`bs osint` / `bs-osint`)

Zero-API-key entity, handle, and domain intelligence without launching a browser.

- **Handle Presence Registry (`data/sites.json`):** **50** declarative site signatures spanning 15 categories (`code`, `packages`, `ai`, `forum`, `social`, `blog`, `identity`, `academic`, `video`, `design`, `startup`, `creator`, `audio`, `gaming`, `reference`). Driven by HTTP status codes, body substrings/regexes, and redirect patterns under bounded concurrency.
- **Tech Stack Fingerprinting (`data/tech_fingerprints.json`):** **60** Wappalyzer-compatible regex rules covering CDN, hosting/PaaS, web servers, frameworks, JS libraries, UI kits, build tools, CMS, ecommerce, analytics, security, payments, and docs platforms — supports `\;version:\1` and `\;confidence:N`.
- **RDAP Domain Lookup:** Fetches the IANA RDAP bootstrap registry and queries authoritative RDAP servers for normalized registration/status/nameserver records.
- **Certificate Transparency (`crt.sh`):** Parses CT log responses with wildcard stripping, multi-line SAN splitting, root-scope filtering, deduplication, `cert_count`, `first_seen`, and `last_expires`.
- **Combined Pivot:** `OsintEngine::pivot_domain` bundles RDAP, CT subdomains, and tech fingerprinting in one call.

---

## 5. Developer Docs, Datasets & Packages (`bs-dev`)

### Documentation Lookup (`bs docs`)
- **6 Ecosystems:** `docs.rs`, `MDN`, `PyPI`, `npm`, `Go`, `RFC`.
- **`llms.txt` Support:** Parses `llms.txt` / `llms-full.txt` including `Base URL:` header directives and resolves relative doc links.
- **Document Ingestion:** Cleans MDX, converts RST to Markdown, performs code-fence-safe Markdown chunking, and scores chunks for relevance.

### Dataset Discovery (`bs dataset`)
- **6 Zero-Key Sources:** Hugging Face, Zenodo, OpenML, World Bank, Our World in Data (`OWID` catalog CSV), and Data.gov (`DEMO_KEY` with rate-limit header tracking).

### Package Registries & Security Advisories (`bs pkg`)
- **12 Registries:** `crates.io`, `npm`, `PyPI`, `Go`, `Maven Central`, `NuGet`, `RubyGems`, `Packagist`, `Hex`, `Pub`, `CocoaPods`, `Homebrew`.
- **9 Manifest / Lockfile Formats:** `Cargo.toml` / `Cargo.lock`, `package.json` / `package-lock.json`, `requirements.txt` / `pyproject.toml`, `go.mod`, `Gemfile` / `Gemfile.lock`, `composer.json`, `pom.xml`, `pubspec.yaml`, `*.csproj`.
- **OSV Advisory Scanning:** Queries `POST https://api.osv.dev/v1/querybatch` against parsed dependencies and returns structured vulnerability findings.

---

## 6. Social, News, Trends, Media, Papers & Maps (`bs-social`)

All social commands emit explicit diagnostics on `stderr` (and in JSON `warnings`) whenever an upstream platform returns `AuthRequired`, `RateLimited`, or `SchemaChanged` — plain-text mode never silently exits 0 with blank output.

| Command | Sources & Features | Notable Flags |
| :--- | :--- | :--- |
| `bs news` | Hacker News (Algolia), Lobsters, Product Hunt, Dev.to, Hashnode, RSS/Atom with dedup & RRF | `--json` |
| `bs reddit` | **3-step fallback:** `www.reddit.com/*.json` (optional cookie/OAuth) -> `api.reddit.com` / `oauth.reddit.com` / `.rss` -> `site:reddit.com` DDG dork with `uddg=` unwrapping | `--sort`, `--thread`, `--oauth-token`, `--json` |
| `bs youtube` | Zero-key `ytInitialData` search, channel RSS watcher, caption/transcript extraction, timestamp quote search | `--transcript`, `--rss`, `--json` |
| `bs doomscroll` | Concurrent trend radar across Reddit, News, YouTube, GitHub, and X ranked by engagement velocity | `--json` |
| `bs intent` | Pain-point & alternative discovery with recency multiplier weighting (neutral `1.0` for undated hits) | `--days <n>` (default `90`), `--json` |
| `bs media` | Openverse REST API for Creative Commons images, audio, and SFX | `--json` |
| `bs papers` | arXiv, OpenAlex, Semantic Scholar, Europe PMC (abstract, PDF URL, BibTeX) | `--json` |
| `bs startups` | YC directory, Show HN, and Product Hunt launches | `--json` |
| `bs maps` | OpenStreetMap (Nominatim/Overpass) by default; explicit diagnostics for gated fallbacks | `--osm`, `--json` |
| `bs x` | FxTwitter (`api.fxtwitter.com`) direct status lookup + `site:` dork fallback on authwall | `--json` |
| `bs linkedin` | Public profile/post discovery with `site:` dork fallback on 401/403/authwall | `--json` |
| `bs insta` | Public profile/post discovery with `site:` dork fallback on 401/403/authwall | `--json` |
| `bs tiktok` | Public video/creator discovery (including oEmbed) + `site:` dork fallback on authwall | `--json` |

---

## 7. Repository, Design & Visibility Audits (`bs-dev`)

- **`bs git`:** Repository ingest (`--ingest`, `--compress`, `.gitignore` aware, token counts), Mermaid module diagrams (`--diagram`), wiki/module map + `llms.txt` (`--wiki`), package ecosystem search, and `awesome-*` list search. Supports positional subcommand aliases: `search`, `ingest`, `diagram`, `wiki`.
- **`bs design`:** Two-tier `DESIGN.md` extractor — strips CSS comments, parses raw `<style>` fallbacks, handles `font:`/`background:`/`color:` shorthands and `html`/`a`/`:root` rules, fetches up to 3 same-origin linked `.css` sheets, and optionally overlays rendered `getComputedStyle` via `--cdp-url`.
- **`bs audit` (alias `seo`):** Unified SEO + GEO + AEO visibility audit: 125+ technical rules, `redb` link graph + power-iteration PageRank, `/llms.txt` + `/llms-full.txt` + `/.well-known/ai.json` + 12+ AI bot `robots.txt` rules, Schema.org/JSON-LD (`FAQPage`, `HowTo`, `QAPage`, `@graph`, dates, author), question headings, and `--keywords` extraction.

---

## 8. Local File & AI Session Search (`bs local` / `bs-local`)

One unified crate across Windows, macOS, and Linux:

- **Automatic OS Fast Paths:** `mdfind` (macOS), `plocate` (Linux), NTFS/USN probe (Windows).
- **Portable Fallback Stack:** `.gitignore`-aware parallel traversal (`ignore`), fuzzy path matching (`nucleo`), BM25 content indexing (`tantivy` on `spawn_blocking`), and live watching (`notify`).
- **AI Session Search (`--sessions`):** Searches local session history across **9** AI coding tools (`claude`, `claude-desktop`, `codex`, `cursor`, `antigravity`, `pi`, `prime-agent`, `aistudio`, `gemini-cli`).
- **CLI Aliases & Diagnostics:** `--root` and `--path` aliases for `--allow-local-root`. Emits an actionable warning when `allow_local_roots` is empty rather than silently returning zero results.
- **Security:** Fail-closed in MCP unless `allow_local_roots` is explicitly granted; strict denylist blocks `.git`, `.ssh`, `.env*`, and credential files.

---

## 9. Batch DAGs, Config, MCP Server & Maintenance

### `bs batch`
- Chains up to 32 heterogeneous tool calls in one CLI or MCP invocation with `$prev.<id>`, `$prev.<id>.first_url`, and `$prev.<id>.urls` substitution, topological cycle detection, per-host concurrency caps (`2` concurrent + `50 ms` spacing), partial-failure resilience, and `--compact` output.

### `bs config` & `bs install-mcp`
- Persists `mcp_mode`, `enabled_tools`, and `allow_local_roots` to OS-standard `beast-search/config.toml`.
- `bs config` supports positional `show` and `set` aliases alongside `--show`, `--mode`, `--tools`, `--allow-local-root`, and `--reset`.
- `bs install-mcp` supports interactive multi-select TUI plus `--client` values: `claude`, `claude-code`, `claude-desktop`, `cursor`, `codex`, `gemini`, `antigravity` (alias), `vscode`, `windsurf`, `cline`, `zed`, `opencode`.

### `bs mcp` (3-Tier Exposure)
| Tier | Default | Exposed Tools | Purpose |
| :--- | :---: | :--- | :--- |
| **`lean`** | Yes | `search` (`query`, `limit?`, `scope?`), `fetch` (`url`, `offset?`) | **989 chars** (`<= 1,100` cap) — minimal agent context footprint |
| **`full`** | No | All remote tools (`search`, `fetch`, `extract`, `fetch_batch`, `map`, `search_batch`, `batch`, `research`, `jobs`, `osint`, `docs`, `dataset`, `pkg`, `news`, `reddit`, `youtube`, `doomscroll`, `intent`, `media`, `papers`, `startups`, `maps`, `x`, `linkedin`, `insta`, `tiktok`, `git`, `design`, `audit`) + `local` (when `allow_local_roots` is non-empty) | Full multi-domain research & engineering surface |
| **`custom`** | No | Exact user allowlist via `--tools` or `config.toml` | Tailor schema precisely to a project or workflow |

- **Transports:** `stdio` (default) or Streamable HTTP (`/mcp`) via `--http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"`.

### `bs update`, `bs bench` & `bs shell`
- `bs update` (alias `bs upgrade`): SHA-256 verified self-update from GitHub Releases (`--check`, `--version`).
- `bs bench`: `--search` (30-query meta-search benchmark), `--bots` (61-site bot-protection suite), `--smoke` (live end-to-end smoke check across domains reporting PASS/WARN/FAIL).
- `bs shell`: Interactive `bs>` REPL.

---

## Security & Safety Guarantees

- **Zero `unsafe` Code:** `#![forbid(unsafe_code)]` in all 13 workspace crates.
- **SSRF & DNS Pinning:** Rejects non-HTTP(S) schemes, embedded credentials, `localhost`, private/loopback/link-local/CGNAT/ULA IPv4 & IPv6 literals, IPv4-mapped IPv6, and NAT64 (`64:ff9b::/96`), pins the validated socket IP, and re-validates every redirect (`MAX_REDIRECTS = 5`).
- **Offline QuickJS-NG Sandbox:** No filesystem, network, process, or environment access (`16 MiB` heap / `256 KiB` stack / `5s` timeout).
- **HTTP MCP Hardening:** `Origin` rejection (`403`), `Host` allowlists, Bearer auth on non-loopback binds (`401`), `1 MiB` request cap, rate limiting, and `2 MiB` streaming body cutoff.

# Changelog

All notable changes to Beast Search (`bs`) are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.9] - 2026-12-19

### Added
- **Forex Factory Economic Calendar (`bs news` / `bs-social`):** Added `NewsSource::ForexFactory` (`--source forexfactory`, `--topic finance`, `--currency`, `--impact`) fetching live weekly macro events from `nfs.faireconomy.media` with zero API keys required.
- **Threat-Intel IOC Mode (`bs hunter` / `bs-osint`):** Added zero-key TweetFeed v1 IOC lookup and checking (`--ioc`, `--ioc-window today|week|month|year`, `--ioc-type`, `--check-url`, `--check-ip`, `--check-hash`) with JSON/CSV parsing, HTML `&amp;` unescaping, defanged indicator normalization, domain host matching, and transient `5xx` retry.
- **TTL File Cache & Demand Scoring (`bs doomscroll`, `bs intent` / `bs-social`):** Added atomic local TTL file caching (`DEFAULT_CACHE_TTL = 900s`) with graceful degradation and attached `DemandSummary` engagement metrics (`stories_count`, `top5_points_sum`, `total_engagement`, `total_comments`, `avg_engagement`).
- **Reddit & X Polish (`bs reddit`, `bs x` / `bs-social`):** Added PullPush canonical normalized URL crosspost deduplication, Arctic Shift `post` / `user-posts` / `user-comments` lookups, and `--text-only` payload trimming on `reddit` and `x`.
- **Legal Open-Access Books (`bs books` / `bs-social`):** Added zero-key search across Open Library, Internet Archive, DOAB, OpenStax/LibreTexts, Gutendex, and Google Books (`filter=free-ebooks`) with ISBN/title/URL RRF deduplication.
- **Expanded Media Search (`bs media` / `bs-social`):** Added Wikimedia Commons, Internet Archive, and Iconify (200k+ SVG icons via direct `api.iconify.design` URLs) alongside Openverse, with `--source` and `--kind video|icon|all` filters.
- **UI Library, Theme & CRO Catalog (`bs ui`, `bs audit --cro` / `bs-dev`):** Added **156** UI libraries (**782** sorted entries), **50** theme presets (`retro`, `paper`, `brutalist`, `scifi-dark`, `clean-modern`), and **23** CRO/psychology frameworks plus HTML CRO evaluation and checklist lookup via `bs audit --cro`.
- **Open-Source Font Catalog (`bs fonts` / `bs-dev`):** Added **113** curated open-source fonts across Google Fonts (71), Fontshare (16), Bunny Fonts (14), and Open Foundry (12) with metadata, CDN/CSS/Tailwind snippets, and style/partner pairings.
- **Pure-Rust Color Engine (`bs colors` / `bs-dev`):** Added `convert`, `contrast` (WCAG 2.1 AA/AAA), `diff` (OKLab Delta-E + CIE76), `harmony`, `mix`, `lightness` (11-step OKLCH `50`..`950`), and `palette` (**20** built-in palettes).
- **Curated Public APIs (`bs apis` / `bs-dev`):** Added **125** curated public APIs across **30** categories (filterable by query, category, auth, HTTPS, CORS) plus an online APIs.guru helper with offline fallback.
- **Developer Free Tiers (`bs free` / `bs-dev`):** Added **84** free-tier items across `dev` (24), `students` (16), `startups` (14), `opensource` (14), and `designers` (16).
- **21 Focused `/` Command Skills (`skills/`):** Added 21 standalone slash-command skill directories for Claude Code Desktop and Antigravity (`search`, `fetch`, `research`, `jobs`, `hunter`, `news`, `media`, `books`, `papers`, `patents`, `ui`, `audit`, `design`, `git`, `docs`, `pkg`, `dataset`, `apis`, `fonts`, `colors`, `free`).
- **Accessibility Statement (`ACCESSIBILITY.md`):** Added a community accessibility statement covering current support, supported environments, known limitations, and barrier reporting.

### Changed
- **Smart Input Auto-Resolution (`bs-cli`, `bs-mcp`):** Extended `resolve.rs` to auto-resolve slugs, URLs, and handles for `git`, `docs`, `reddit`, and `x`.
- **Interactive Banner (`bs-cli`):** Replaced the slanted ASCII banner in `bs shell` with a flat block-letter `BEAST SEARCH` banner.
- **MCP Tool Expansion (`bs-mcp`):** Added `books`, `ui`, `fonts`, `colors`, `apis`, and `free` (plus `hunter` alias to `osint`) to `--mode full` (**32** remote tools total) while keeping `--mode lean` (`search` & `fetch`) unchanged under the `1,100`-char cap.

## [0.1.8] - 2026-12-19

### Added
- **Expanded Handle Hunter (`bs hunter` / `bs-osint`):** Promoted **`bs hunter`** as the primary command (with `bs osint` kept as a backwards-compatible alias) and expanded `crates/bs-osint/data/sites.json` from **50** to **480** deduplicated declarative site signatures.

### Changed
- **Feature Matrix & Docs (`assets/bs-features.{json,svg}`, `FEATURES.md`):** Simplified labels (**Hunter**, **Packages & Security**, **Community Insights**, **Papers & Patents**), replaced the `X/Twitter` icon with a clean **X** logo mark, replaced the `Media` icon with a **gallery/image** icon, and added **Facebook**.

## [0.1.7] - 2026-12-19

### Added
- **Zero-Key Patents (`bs patents` / `bs-social`):** Added Google Patents public `/xhr/query` JSON search with domain-validated `site:patents.google.com/patent` dork fallback — zero API keys required.
- **Global + Local Country News (`bs news` / `bs-social`):** Added **196** direct RSS news channels across **32** countries + `GLOBAL` (`crates/bs-social/data/news_feeds.json`) plus Google News RSS (`--country`, `--topic`, `--local` auto-detection via `ipwho.is` / locale).
- **LinkedIn Guest Jobs (`bs-jobs`):** Added zero-key, zero-cookie Tier 2 adapter for LinkedIn's public guest job search endpoint with Chrome TLS impersonation and jittered `429` retry.
- **Expanded ATS Employer Registry (`bs-jobs`):** Expanded `ats_companies.json` from **125** to **533** verified live HTTP 200 OK global employers across all 10 ATS platforms (replacing stale 404 slugs `backbase` → `bunq`, `breezyhr` → `ninjaholdings`).
- **Smart Keyword-to-URL Auto-Resolution (`bs-cli`):** Added shared `resolve_target_url` helper so `bs map`, `bs design`, `bs audit`, `bs fetch`, and `bs crawl` accept either a URL, a bare domain, or a plain keyword (`"qobiq"` → `https://qobiq.com/`).
- **Facebook + Optional Session/CDP Support (`bs-social`, `bs-cli`):** Added `bs facebook`, Instagram `web_profile_info` probe (`X-IG-App-ID` + stealth TLS), X `cdn.syndication.twimg.com` fallback, and opt-in `--cookie-file` / `--cdp-url` flags (plus `BS_SEARXNG_URL` in `bs-search`).

### Fixed
- **Reddit Zero-Key Access (`bs-social`):** Added **PullPush** (`api.pullpush.io`) global keyword search and **Arctic Shift** (`arctic-shift.photon-reddit.com`) subreddit/author/comment-tree support with relative `/r/...` URL normalization and post ID/URL deduplication.
- **Strict `site:` Filtering (`bs-search`, `bs-jobs`, `bs-social`):** Added post-fetch `site:` enforcement + `lite.duckduckgo.com/lite/` POST fallback in `bs-search` and strict `board.domain` validation in `bs-jobs/src/dorks.rs` so fallback engines never leak off-site pages (`geeksforgeeks.org`, `w3schools.com`) under job board or social labels.
- **Data.gov Catalog API v4 (`bs-dev`):** Migrated retired CKAN v3 (`HTTP 404`) to `api.gsa.gov/technology/datagov/v4/search` (`DEMO_KEY` rate-limit tracking), replaced dead OWID raw CSV (`404`) with `/api/search`, and handled OpenML multi-word/412 responses cleanly.
- **OSINT CT Subdomain Fallbacks (`bs-osint`):** Added `crt.sh` retry on `502`/`503`/`504` with automatic cascade to **CertSpotter** and **HackerTarget**.
- **2 MiB Truncation & Schema Fixes (`bs-jobs`, `bs-social`):** Raised `max_bytes` to `16 MiB` for large Greenhouse boards, `arbeitnow`, and YC `all.json` (`11 MiB`); handled YC `team_size: -1` safely; switched Lobsters to `newest.json`; removed deprecated Hashnode GraphQL (`301`).
- **Academic Papers (`bs-social`):** Added DOI/title canonical deduplication, recency+citation ranking, and Semantic Scholar `429` retry.
- **Duplicate Social Warnings (`bs-cli`):** Stopped echoing social `warnings` to both `stderr` and `stdout` when results are empty.

### Changed
- **Features Reference (`FEATURES.md`):** Reformatted with every single command and feature on its own row, grouped by category, updated for `v0.1.7`.

## [0.1.6] - 2026-12-18

### Added
- **Deep Research Engine (`crates/bs-research` / `bs research`):** Added a zero-LLM, zero-API-key research pipeline with 5-angle query decomposition (`overview`, `benchmarks`, `critiques`, `papers`, `recency`), recursive depth `1..=3` expansion, RRF fusion with `per_domain = 2` diversity cap, code-fence-safe Okapi BM25 passage compression (`1,000`-char chunks under `budget_tokens = 8,000`), `[1]..[N]` inline citations, staleness flags, and numeric/year conflict detection.
- **3-Tier Job Search Engine (`crates/bs-jobs` / `bs jobs`):** Added zero-key job search spanning **125** global employers across **10** ATS platforms (Greenhouse, Lever, Ashby, Workday, SmartRecruiters, Workable, Recruitee, Personio, Teamtailor, Breezy), **7** live feeds (RemoteOK, Remotive, Arbeitnow, Jobicy, Himalayas, WeWorkRemotely RSS, HN "Who's Hiring"), and **109** declarative regional/global job boards (Europe 28, APAC 22, Global 18, India 14, Americas 14, MENA 7, Africa 6), with salary/remote/country normalization and RRF dedup preferring ATS > Feed > Dork.
- **OSINT & Domain Pivot Engine (`crates/bs-osint` / `bs osint`):** Added **50** declarative handle-check site signatures across 15 categories, **60** Wappalyzer-compatible regex tech fingerprints (version and confidence extraction), IANA RDAP bootstrap domain lookup, and `crt.sh` Certificate Transparency subdomain discovery.
- **Developer Docs, Datasets & Packages (`bs-dev`):**
  - `docs`: **6** ecosystems (`docs.rs`, MDN, PyPI, npm, Go, RFC), `llms.txt` parser with `Base URL:` header directive support, MDX cleanup, RST-to-Markdown conversion, and fence-safe chunking.
  - `dataset`: **6** zero-key sources (Hugging Face, Zenodo, OpenML, World Bank, Our World in Data, Data.gov with `DEMO_KEY` rate-limit header tracking).
  - `pkg`: **12** registries (`crates.io`, `npm`, `PyPI`, `Go`, `Maven Central`, `NuGet`, `RubyGems`, `Packagist`, `Hex`, `Pub`, `CocoaPods`, `Homebrew`), **9** manifest/lockfile families, and OSV `v1/querybatch` vulnerability checks.
- **Complete Feature Reference (`FEATURES.md`):** Added a single reference document covering every CLI command, flag, alias, embedded registry count, and MCP tier.
- **Live Smoke Check (`bs bench --smoke`):** Added an end-to-end live smoke runner (`crates/bs-cli/tests/live_smoke.rs`) reporting PASS/WARN/FAIL across search, fetch, social, dev, and local domains.

### Fixed
- **Reddit 3-Step Fallback (`bs-social`):** Added fallback chain (`www.reddit.com/*.json` with optional `--oauth-token` / cookie -> `api.reddit.com` / `oauth.reddit.com` / `.rss` -> `site:reddit.com` DuckDuckGo dork with `uddg=` redirect unwrapping) and explicit diagnostics.
- **Social Platform Fallbacks (`bs-social`):** Added FxTwitter (`api.fxtwitter.com`) direct status lookup for `bs x` and `site:` dork fallback on 401/403/authwalls for `x`, `linkedin`, `insta`, and `tiktok`.
- **Intent Recency Weighting (`bs-social`):** Added `--days` (default `90`) and recency multiplier scoring (neutral `1.0` for undated hits) on `bs intent`.
- **Local Search Empty-Roots Warning (`bs-local`):** Replaced silent empty output when `allow_local_roots` is unset with an actionable warning pointing to `--root`/`--path` and `bs config set allow_local_roots`.
- **Design CSS Extraction (`bs-dev`):** Added CSS comment stripping, raw `<style>` fallback, shorthand `font:`/`background:`/`color:` parsing, `html`/`a`/`:root` rules, and fetching up to 3 same-origin linked `.css` sheets.
- **Plain-Text Diagnostic Surfacing (`bs-cli`):** Always prints `warnings` to `stderr` (and `stdout` when results are empty) so degraded or gated sources never exit 0 silently.

### Changed
- **CLI Ergonomic Aliases (`bs-cli`):** Added `--root`/`--path` on `bs local`, `--limit` alias on `bs map`, positional `search`/`ingest`/`diagram`/`wiki` on `bs git`, `show`/`set` on `bs config`, `--client antigravity` on `bs install-mcp` (`claude-desktop` preserved), `--oauth-token` on `bs reddit`, and `--days` on `bs intent`.
- **MCP Tier Governance (`bs-mcp`):** Exposed new `v0.1.6` tools under `--mode full` and `--mode custom` only, keeping default `--mode lean` under the `1,100`-char schema cap.
- **Workspace Expansion:** Expanded from 10 to **13 pure-Rust crates** (`bs-research`, `bs-jobs`, `bs-osint` added), all enforcing `#![forbid(unsafe_code)]`.
- Updated `README.md`, `llms.txt`, `CHANGELOG.md`, and `server.json` for `v0.1.6`.

## [0.1.5] - 2026-12-18

### Added
- **Persistent Config & Multi-Select TUI (`bs config`):** Added `config.toml` persistence plus an interactive arrow-key / spacebar multi-select checkbox wizard for picking MCP modes, custom tool subsets, and up to 10 coding IDEs (`claude`, `claude-code`, `cursor`, `codex`, `gemini`, `vscode`, `windsurf`, `cline`, `zed`, `opencode`).
- **3-Tier MCP Server (`lean` / `full` / `custom`):** Kept `--mode lean` (`search` with compact `scope` + `fetch`) at **989 characters** (`<= 1,100`), expanded `--mode full` to all 24 tools including `batch`, and added `--mode custom` (`--tools` or `config.toml`).
- **Parallel Batch Workflows (`bs batch` / MCP `batch`):** Added concurrent multi-step DAG execution (up to 32 steps) with `$prev.<id>` chaining, per-host rate limiting, partial-failure resilience, and `--compact` output.
- **Domain & Social Intelligence (`bs-social`):** Added `bs news`, `bs reddit`, `bs youtube` (with `--transcript` and `--rss`), `bs doomscroll`, `bs intent`, `bs media`, `bs papers`, `bs startups`, `bs maps` (`--osm` default), `bs x`, `bs linkedin`, `bs insta`, and `bs tiktok` CLI commands and MCP tools.
- **Developer, Design & Visibility Tools (`bs-dev`):** Added `bs git` (repo ingest, compression, Mermaid diagrams, wiki, and ecosystem/awesome search), `bs design` (two-tier `DESIGN.md` token and style extractor), and `bs audit` (125+ SEO rules, `redb` PageRank, GEO `/llms.txt` + AI bot rules, AEO Schema/JSON-LD + `keywords`).
- **Smart Cross-Platform Local Search (`bs-local`):** Added one unified `bs local` crate across Windows, macOS, and Linux using `ignore`, `nucleo`, `tantivy`, `notify`, AI coding `--sessions` search (9 providers), automatic OS fast-path detection (`mdfind`, `plocate`, Windows NTFS/USN probe), and fail-closed `allow_local_roots` + sensitive-path denylist enforcement.
- **Rusty Theme, Brand Assets & Dynamic Features SVG:** Styled CLI help, interactive TUI, logo (`assets/bs-logo.svg`, `assets/bs-logo.png`), banner, and 10-crate architecture diagram with the Rusty palette (`#c74d33`, `#c7964d`, `#839794`), and added a transparent, dynamically generated radial feature diagram (`assets/bs-features.svg` from `assets/bs-features.json`).

### Changed
- Standardized Beast Search around zero-key, one-click installation across the workspace (removed optional BYOK API-key plumbing).
- Consolidated Windows NTFS probing directly inside `crates/bs-local/src/fast_path.rs` instead of maintaining a separate crate, keeping the workspace at 10 pure-Rust crates.
- Updated `README.md`, `npm/README.md`, `INSTALLATION.md`, `CONTRIBUTING.md`, `BENCHMARKS.md`, `SECURITY.md`, `llms.txt`, and `skills/beast-search/SKILL.md` for `v0.1.5`.

## [0.1.4] - 2026-12-17

### Added
- Smart `DefaultFetch` pruning (`PruneMode::Balanced`) enabled by default on `bs fetch` and MCP `fetch` (opt out with `--raw` or `--main-only false`), stripping link-dense clutter and boilerplate when `<main>` or `<article>` tags are missing.
- `--outline` (H1-H3 heading tree with character offsets), `--no-links`, and fence-safe `--max-chars` controls on `bs fetch` and MCP `--mode full`.
- `Accept: text/markdown` content negotiation on `bs fetch` and MCP `fetch` (`FetchRequest::negotiate_markdown`), with HTML/bot-check sniffing and script/URI sanitization.
- `bs map <url>` CLI command and bounded MCP `--mode full` `map` tool probing `/llms.txt`, `/llms-full.txt`, `/robots.txt`, `/sitemap.xml` (capped `<sitemapindex>` depth, soft-404 rejection, SSRF filtering), and 1-hop links.
- Sequential `search_batch` (`<= 5` queries) in `bs-cli` and MCP `--mode full` to run multi-query lookups without tripping engine rate-limit cooldowns.
- Automated `CHANGELOG.md` release-notes extraction in `.github/workflows/release.yml` for tagged GitHub Releases.

### Changed
- Eliminated duplicate HTML parsing in `bs-crawl` (`Document::extract_markdown_and_links` single pass) so crawled pages are parsed once instead of twice.
- Replaced abrupt `.clear()` eviction on `4,096`-entry maps in `PinnedResolver` and `AutoThrottle` with bounded oldest-entry eviction.
- Keyed `bs-mcp` `PageCache` by extraction options (`format`, `outline`, `prune`, `no_links`, `max_chars`) while keeping `--mode lean` under `1,100` characters.

## [0.1.3] - 2026-12-10

### Added
- Interactive TTY mode (`bs` / `bs shell`) with Beast Search ASCII art banner, interactive `bs install-mcp` client/mode wizard (`-y/--yes` to skip), and TTY-only `stderr` progress lines.

### Fixed
- Upgraded `zip` dependency from `2.6` to `9.x` in `bs-cli`, resolving all 6 Dependabot security advisories.
- Scoped `PathBuf` import in `bs-cli` `update.rs` to Windows builds so Unix Clippy (`-D warnings`) passes cleanly.

## [0.1.2] - 2026-12-10

### Added
- `bs update` (alias `bs upgrade`) self-update command with SHA-256 verification and atomic binary swap (`--check`, `--version`).
- Claude Desktop `.mcpb` Desktop Extension manifest (`mcpb/manifest.json`) packaged into `beast-search.mcpb` on GitHub Releases.

## [0.1.1] - 2026-12-10

### Added
- Open-source community health files (`CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `CHANGELOG.md`, issue forms, PR template, Dependabot config, and `CODEOWNERS`).
- Cross-IDE `SKILL.md` package (`skills/beast-search/SKILL.md`) and native plugin manifests (`.claude-plugin/`, `.codex-plugin/`, `.cursor-plugin/`, `plugin.json`, `mcp_config.json`, `gemini-extension.json`, `.mcp.json`).
- `server.json` and `mcpName` in `npm/package.json` for Official MCP Registry publishing.
- Automated GHCR and Docker Hub container publishing in `.github/workflows/release.yml`.
- `--client claude-desktop` and cross-platform Claude Desktop (`claude_desktop_config.json`) auto-detection in `bs install-mcp`.

### Changed
- Reorganized SVG assets into `assets/` and benchmark documentation into `BENCHMARKS.md`.
- Updated `bs-core` MSRV to `1.98` and collapsed nested `if let` chains across crates for Rust 1.98+ Clippy compatibility.

## [0.1.0] - 2026-12-08

### Added
- Initial public release of Beast Search (`bs`), a 7-crate Rust workspace (`bs-core`, `bs-extract`, `bs-challenge`, `bs-search`, `bs-crawl`, `bs-mcp`, `bs-cli`) with `#![forbid(unsafe_code)]`.
- Concurrent multi-engine web search (`bs search`) with Reciprocal Rank Fusion (RRF), URL normalization, and engine health tracking.
- Stealth HTTP/TLS impersonation fetcher (`bs fetch`) with SSRF protection, DNS pinning, rate limiting, and offline QuickJS-NG challenge solving (`bs-challenge`).
- HTML parser, CSS selector filtering, adaptive extraction, and clean Markdown output (`bs extract`).
- Bounded-memory web crawler (`bs crawl`) with `robots.txt` support and JSONL/CSV/Markdown export.
- Lean (`930`-character schema: `search`, `fetch`) and full (`search`, `fetch`, `extract`, `fetch_batch`) MCP server (`bs mcp`) over `stdio` and authenticated Streamable HTTP, plus `bs install-mcp`.
- Cross-platform static release archives and SHA-256 checksums for Linux (`x86_64`, `aarch64` `musl`), macOS (`x86_64`, `aarch64`), and Windows (`x86_64`), plus `npx` wrapper and `FROM scratch` Dockerfile.

# Beast Search (`bs`) Features Reference

Complete feature-by-feature reference for Beast Search (`bs`) `v0.1.9`. Every command and capability has its own row, grouped by category.

All features ship in one static Rust binary across **13 pure-Rust crates** (`#![forbid(unsafe_code)]`) with **zero API keys required by default** and zero Python, Node.js, Deno, or Docker runtime dependencies.

---

## Web Search, Fetch, Extraction & Crawling

| Feature | Command | Crate | What It Does |
| :--- | :--- | :--- | :--- |
| **Web Search** | `bs search <query>` | `bs-search` | Concurrent meta-search across DuckDuckGo (+ Lite POST fallback), Bing, Yahoo, Startpage, Mojeek, Wikipedia, and optional `BS_SEARXNG_URL` with RRF (`k=60`) and strict `site:` post-filtering |
| **Batch Web Search** | `bs search-batch <q1> ...` | `bs-search` | Runs 1–5 meta-search queries sequentially with per-query deduplicated results |
| **Stealth Fetch** | `bs fetch <url\|keyword>` | `bs-core`, `bs-challenge` | BoringSSL TLS/HTTP2 impersonation, offline QuickJS-NG challenge solver, Markdown pruning, and keyword-to-URL auto-resolution |
| **HTTP Extract** | `bs extract <method> <url> <out>` | `bs-extract` | Sends `get`/`post`/`put`/`delete` requests and writes `.md`, `.txt`, `.html`, or `.json` output |
| **Site Crawler** | `bs crawl <url\|keyword>` | `bs-crawl` | Bounded frontier with optional `redb` disk spill, per-host `AutoThrottle`, RFC 9309 `robots.txt`, and keyword-to-URL auto-resolution |
| **Site Map** | `bs map <url\|keyword>` | `bs-crawl` | Discovers URLs from `/llms.txt`, `/llms-full.txt`, `/robots.txt`, `/sitemap.xml`, and 1-hop links with keyword-to-URL auto-resolution |

---

## Research, Papers, Patents & Datasets

| Feature | Command | Crate | What It Does |
| :--- | :--- | :--- | :--- |
| **Deep Research** | `bs research <query>` | `bs-research` | Zero-LLM 5-angle decomposition, `per_domain = 2` cap, Okapi BM25 compression, `[1]..[N]` citations, conflict & staleness detection |
| **Academic Papers** | `bs papers <query>` | `bs-social` | Searches arXiv, OpenAlex, Semantic Scholar (with `429` retry), and Europe PMC with DOI/title deduplication and recency+citation ranking |
| **Patents** | `bs patents <query>` | `bs-social` | Zero-key Google Patents search (`/xhr/query` JSON + domain-validated dork fallback) returning IDs, assignees, inventors, dates, and abstracts |
| **Datasets** | `bs dataset <query>` | `bs-dev` | Searches 6 zero-key catalogs: Hugging Face, Zenodo, OpenML, World Bank v2, Our World in Data (`/api/search`), and Data.gov Catalog API v4 (`DEMO_KEY`) |
| **Developer Docs** | `bs docs <query>` | `bs-dev` | Looks up `docs.rs`, MDN, PyPI, npm, Go, and RFC docs with smart input auto-resolution, `/llms.txt` (`Base URL:`), MDX/RST-to-Markdown, and fence-safe chunking |
| **Packages & Security** | `bs pkg <name\|--manifest>` | `bs-dev` | Queries 12 registries, parses 9 manifest/lockfile families, and checks live OSV (Open Source Vulnerabilities) advisories |
| **Books (Open Access)** | `bs books <query>` | `bs-social` | Legal open-access and public-domain book search across Open Library, Internet Archive, DOAB, OpenStax/LibreTexts, Gutendex, and Google Books (`free-ebooks`) with ISBN/title/URL RRF dedup |
| **Public APIs** | `bs apis [query]` | `bs-dev` | **125** curated public APIs across **30** categories (filterable by auth, HTTPS, CORS) plus a live APIs.guru helper with offline fallback |
| **Free Tiers** | `bs free [query]` | `bs-dev` | **84** curated free-tier items across `dev`, `students`, `startups`, `opensource`, and `designers` |

---

## Jobs & Career Intelligence

| Feature | Command | Crate | What It Does |
| :--- | :--- | :--- | :--- |
| **Jobs** | `bs jobs <query>` | `bs-jobs` | 3-tier zero-key search: **533** verified employers across **10** ATS APIs, **8** live feeds (incl. stealth zero-cookie LinkedIn Guest Jobs), and **109** regional/global job boards with strict domain filtering |

---

## News, Communities & Trend Discovery

| Feature | Command | Crate | What It Does |
| :--- | :--- | :--- | :--- |
| **News** | `bs news [query]` | `bs-social` | Global + local country news via **196** direct RSS channels across **32** countries + GLOBAL, Google News RSS (`--country`, `--topic`, `--local`), Forex Factory economic calendar (`--source forexfactory`, `--topic finance`, `--currency`, `--impact`), Hacker News, Lobsters (`newest.json`), Product Hunt, and Dev.to |
| **Reddit** | `bs reddit <query>` | `bs-social` | Zero-key PullPush global search (canonical URL crosspost dedup) + Arctic Shift `post`, `user-posts`, `user-comments`, and comment trees + smart target resolution + `--text-only` + optional OAuth/cookies + `site:reddit.com` fallback |
| **YouTube** | `bs youtube <query>` | `bs-social` | Zero-key `ytInitialData` video search, channel RSS watcher, caption/transcript extraction, and timestamp quote lookup |
| **Trend Radar** | `bs doomscroll <query>` | `bs-social` | Concurrent trend discovery across GitHub, Reddit (PullPush/Arctic Shift), News, YouTube, and X with local TTL file cache and `DemandSummary` engagement velocity scoring |
| **Community Insights** | `bs intent <query>` | `bs-social` | Searches communities for pain points, comparisons, alternatives, feedback, and how-to discussions with `--days` recency weighting, local TTL file cache, and `DemandSummary` scoring |
| **Startups** | `bs startups <query>` | `bs-social` | Searches Y Combinator directory (`16 MiB` full JSON), Show HN, and Product Hunt launches |
| **Media** | `bs media <query>` | `bs-social` | Searches Openverse, Wikimedia Commons, Internet Archive, and Iconify (200k+ SVG icons) with `--source` and `--kind video\|icon\|all` filters |
| **Maps** | `bs maps <query>` | `bs-social` | OpenStreetMap (Nominatim/Overpass) place search with optional `--cdp-url` fallback |

---

## Social Platforms

| Feature | Command | Crate | What It Does |
| :--- | :--- | :--- | :--- |
| **X/Twitter** | `bs x <query>` | `bs-social` | `FxTwitter` + `cdn.syndication.twimg.com` embed fallback + smart target normalization + `--text-only` + stealth TLS + domain-validated `site:x.com` dork + optional `--cookie-file` / `--cdp-url` |
| **LinkedIn** | `bs linkedin <query>` | `bs-social` | Public `/in/`, `/company/`, `/pulse/` OG/JSON-LD probe with stealth TLS + domain-validated `site:linkedin.com` dork + optional `--cookie-file` / `--cdp-url` (never touches personal browser sessions) |
| **Instagram** | `bs insta <query>` | `bs-social` | Public `web_profile_info` probe (`X-IG-App-ID` + stealth TLS) + OG/JSON-LD + domain-validated `site:instagram.com` dork + optional `--cookie-file` / `--cdp-url` |
| **Facebook** | `bs facebook <query>` | `bs-social` | Public OG/JSON-LD probe with stealth TLS + domain-validated `site:facebook.com` dork + optional `--cookie-file` / `--cdp-url` |
| **TikTok** | `bs tiktok <query>` | `bs-social` | Follow-redirect `GET` oEmbed + domain-validated `site:tiktok.com` dork + optional `--cookie-file` / `--cdp-url` *(ISP-blocked in India; community PRs welcome)* |

---

## Domain, Repo, Design & Visibility Audits

| Feature | Command | Crate | What It Does |
| :--- | :--- | :--- | :--- |
| **Hunter** | `bs hunter <target>` | `bs-osint` | Alias `bs osint`; **480** handle site signatures, **60** Wappalyzer-compatible tech fingerprints, IANA RDAP, CT subdomains (`crt.sh` → CertSpotter → HackerTarget), and TweetFeed v1 threat-intel IOC mode (`--ioc`, `--ioc-window`, `--ioc-type`, `--check-url`, `--check-ip`, `--check-hash`) |
| **Git Intelligence** | `bs git <search\|ingest\|diagram\|wiki>` | `bs-dev` | Repo ingest (`.gitignore`-aware token counts), smart slug/URL resolution, Mermaid diagrams, wiki/module maps, ecosystem search, and `awesome-*` lookup |
| **Design Systems** | `bs design <url\|keyword>` | `bs-dev` | Two-tier `DESIGN.md` token extractor (CSS/shorthands/linked sheets + optional `--cdp-url` computed styles) with keyword-to-URL auto-resolution |
| **UI & CRO Catalog** | `bs ui <query\|theme\|cro>` | `bs-dev` | **156** UI libraries (**782** sorted entries), **50** theme presets, and **23** CRO & psychology frameworks |
| **Fonts** | `bs fonts [query]` | `bs-dev` | **113** curated open-source fonts (Google Fonts, Fontshare, Bunny Fonts, Open Foundry) with CDN/CSS/Tailwind snippets and style pairings |
| **Colors** | `bs colors <subcommand>` | `bs-dev` | Pure-Rust `convert`, `contrast` (WCAG 2.1), `diff` (OKLab Delta-E/CIE76), `harmony`, `mix`, `lightness` (OKLCH `50`..`950`), and `palette` (**20** built-in palettes) |
| **SEO, GEO, AEO & CRO Audit** | `bs audit <url\|keyword>` | `bs-dev` | Alias `bs seo`; 125+ technical rules, `redb` PageRank, `/llms.txt` + AI bot `robots.txt` checks, Schema.org/JSON-LD, `--cro` HTML evaluation/checklist, and keyword-to-URL auto-resolution |

---

## Local Files & AI Sessions

| Feature | Command | Crate | What It Does |
| :--- | :--- | :--- | :--- |
| **File Search** | `bs local <query>` | `bs-local` | Cross-platform fast paths (`mdfind`, `plocate`, NTFS probe), `ignore` + `nucleo` + `tantivy` + `notify`, fail-closed `allow_local_roots` |
| **AI Session Search** | `bs local --sessions <query>` | `bs-local` | Searches local session history across 9 AI coding tools |

---

## Batch, MCP Server & CLI Operations

| Feature | Command | Crate | What It Does |
| :--- | :--- | :--- | :--- |
| **Batch DAGs** | `bs batch <json>` | `bs-mcp` | Chains up to 32 tool calls with `$prev.<id>` substitution, cycle detection, and per-host concurrency limits |
| **MCP Server** | `bs mcp [--mode lean\|full\|custom]` | `bs-mcp` | `stdio` or Streamable HTTP (`/mcp`); `lean` (`search`, `fetch`, `<= 1,100` chars), `full` (**32** remote tools incl. `books`, `ui`, `fonts`, `colors`, `apis`, `free`, and `hunter` alias), or `custom` allowlist |
| **Slash-Command Skills** | `skills/*/SKILL.md` | — | **21** focused `/` command skills plus `beast-search` for Claude Code Desktop and Antigravity |
| **MCP Installer** | `bs install-mcp` | `bs-cli` | Interactive multi-select TUI registering `bs mcp` in 12+ coding clients (`claude-desktop`, `antigravity`, `cursor`, `codex`, etc.) |
| **Config** | `bs config <show\|set>` | `bs-cli` | Persists `mcp_mode`, `enabled_tools`, and `allow_local_roots` in `beast-search/config.toml` |
| **Self-Update** | `bs update` | `bs-cli` | Alias `bs upgrade`; SHA-256 verified self-update from GitHub Releases (`--check`, `--version`) |
| **Benchmarks & Smoke** | `bs bench <--search\|--bots\|--smoke>` | `bs-cli` | 30-query search benchmark, 61-site bot suite, and live PASS/WARN/FAIL smoke check |
| **Interactive Shell** | `bs shell` | `bs-cli` | Interactive `bs>` REPL with flat block-letter `BEAST SEARCH` ASCII banner |

---

## Security & Safety Guarantees

- **Zero `unsafe` Code:** `#![forbid(unsafe_code)]` across all 13 workspace crates.
- **SSRF & DNS Pinning:** Rejects non-HTTP(S) schemes, credentials, `localhost`, private/loopback/link-local/CGNAT/ULA IPv4 & IPv6, IPv4-mapped IPv6, and NAT64; pins validated IPs and re-validates every redirect (`MAX_REDIRECTS = 5`).
- **Offline QuickJS-NG Sandbox:** No filesystem, network, process, or env access (`16 MiB` heap / `256 KiB` stack / `5s` timeout).
- **Local Account Safety:** Never reads, modifies, or automates personal browser profiles; optional session cookies are strictly opt-in via `--cookie-file` or env vars.
- **HTTP MCP Hardening:** `Origin` rejection (`403`), `Host` allowlists, Bearer auth on non-loopback binds (`401`), `1 MiB` request cap, rate limiting, and `2 MiB` streaming body cutoff.

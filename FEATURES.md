# Beast Search (`bs`) Features Reference

**One static 27.77 MiB Rust binary that replaces a dozen paid APIs, fragile scrapers, and bloated MCP servers.**

Beast Search (`bs`) `v0.4.2` packs **47 MCP tools**, **63 documentation files** (`62` feature guides + `docs/README.md`), **31 focused agent skills**, **10 `recipes/*.json` presets**, and **15 pure-safe-Rust crates** (`#![forbid(unsafe_code)]`, `918` passed / `0` failed / `0` ignored) into a single executable (`27.774 MiB` / `29,123,072` B stripped Fat-LTO, `93.57 ms` median warm start). Core workflows run immediately with **zero mandatory API keys**, zero Python, Node.js, Deno, Docker, or Chromium dependencies, and **`AGPL-3.0-only`** licensing (commercial dual license available; see [`CLA.md`](CLA.md)).

---

## Web Search, Fetch, Extraction & Crawling

| Feature | Command | Crate | What It Does |
| :--- | :--- | :--- | :--- |
| **Web Search** | `bs search <query>` | `bs-search` | Concurrent meta-search across DuckDuckGo (+ Lite POST fallback), Bing, Yahoo, Startpage, Mojeek, Wikipedia, and optional `BS_SEARXNG_URL` with RRF (`k=60`), strict `site:`/wildcard filtering, tracker scrubbing, country helpers, and similar-page fan-out |
| **Batch Web Search** | `bs search-batch <q1> ...` | `bs-search` | Runs 1–5 meta-search queries sequentially with per-query deduplicated results and overlap warnings |
| **Stealth Fetch** | `bs fetch <url\|keyword>` | `bs-core`, `bs-challenge`, `bs-extract` | BoringSSL TLS/HTTP2 coherent persona engine, zero-proxy resilience (AIMD backoff, `BlockKind`, Wayback CDX), native SHA-256 Anubis PoW + offline QuickJS-NG solver, Soft-429/SPA detection, JS/form mining, Markdown negotiation, CSS pruning, `@eN` refs, `--preset`, diffing, and pure-Rust binary doc extraction |
| **Smart Extract** | `bs extract <method> <url> <out>` | `bs-extract` | Sends `get`/`post`/`put`/`delete` requests and writes `.md`, `.txt`, `.html`, or `.json` output with enhanced structured extraction |
| **Site Crawler** | `bs crawl <url\|keyword>` | `bs-crawl` | Bounded frontier with optional `redb` disk spill, per-host `AutoThrottle`, RFC 9309 `robots.txt`, and keyword-to-URL auto-resolution |
| **Site Map** | `bs map <url\|keyword>` | `bs-crawl` | Discovers URLs from `/llms.txt`, `/llms-full.txt`, `/robots.txt`, `/sitemap.xml`, and 1-hop links with keyword-to-URL auto-resolution |
| **Vision, OCR & Embeddings** | *(sidecar hooks)* | `bs-core` | Optional off-by-default sidecar hooks in `crates/bs-core/src/local_ai.rs` — zero bundled weights, zero C FFI, pure-Rust fallback |

---

## Research, Academia, Books, Patents & Datasets

| Feature | Command | Crate | What It Does |
| :--- | :--- | :--- | :--- |
| **Deep Research** | `bs research <query>` | `bs-research` | Dynamic 4-stage zero-LLM router (`ResearchIntent`, `FreshnessWindow` `24h..5y` recency decay, `score_with_confidence` RRF `k=60` + cross-backend corroboration + authority prior, `FallbackMeta` gaps/warnings/suggestions), BM25F + `q-log`, MinHash dedup, MMR reranking, 2-hop expansion, `[1]..[N]` citations, conflict checks |
| **Papers, Books & Patents** | `bs papers <query>` | `bs-social` | Searches arXiv, OpenAlex, Semantic Scholar (with `429` retry), and Europe PMC with DOI/title deduplication, recency+citation ranking, and legal OA `--extract`/`--download` |
| **Open-Access Books** | `bs books <query>` | `bs-social` | Legal open-access and public-domain book search across Open Library, Internet Archive, DOAB, OpenStax/LibreTexts, Gutendex, and Google Books (`free-ebooks`) with ISBN/title/URL RRF dedup and legal OA `--extract`/`--download` |
| **Patents** | `bs patents <query>` | `bs-social` | Zero-key Google Patents search (`/xhr/query` JSON + domain-validated dork fallback) returning IDs, assignees, inventors, dates, and abstracts |
| **Universities & Scholarships** | `bs academia <subcommand>` | `bs-social` | Global universities (`uni` + `--compare`, Wikidata public/private), scholarships (`.ics` export), entrance exams (`tests` + `--live-dates`), exchange programs & regional registries (`exchanges`), and **10** official student visa portals (`visa`, incl. GOV.UK Content API JSON) ([guide](docs/academia.md)) |
| **Open Datasets** | `bs dataset <query>` | `bs-dev` | Searches 6 zero-key catalogs: Hugging Face, Zenodo, OpenML, World Bank v2, Our World in Data (`/api/search`), and Data.gov Catalog API v4 (`DEMO_KEY`) |
| **Live Docs** | `bs docs <query>` | `bs-dev` | Looks up `docs.rs`, MDN, PyPI, npm, Go, and RFC docs with `--llms` (`/llms-full.txt` → `/llms.txt`), `--diff <pkg>@<v1>..<v2>`, `--stackoverflow`, real-time version verification, offline local docs, OpenAPI parsing, and fence-safe chunking |
| **Packages & Security** | `bs pkg <name\|--manifest>` | `bs-dev` | Queries 12 registries, parses 9 manifest/lockfile families, checks live OSV advisories, `--latest`, `--check-manifest`, `--upgrade-plan`, SPDX license policy, typosquatting, SBOM generation, and GitHub Actions workflow linting |
| **APIs & Free Tiers** | `bs apis [query]` / `bs free [query]` | `bs-dev` | **125** curated public APIs across **30** categories with live `--check` HTTP/TLS/latency probes (SSRF-guarded); curated free-tier & startup credit items across `dev`, `students`, `startups` (`CC BY 4.0` `curated startup credits catalog`), `opensource`, and `designers` plus `--stack` and `--compare` |

---

## Startups, Investors, Grants, Sponsors & Jobs

| Feature | Command | Crate | What It Does |
| :--- | :--- | :--- | :--- |
| **Startups, Investors & Grants** | `bs startups <query>` / `bs investors <query>` | `bs-social` | `startups --mode launches\|funding\|funded\|launch\|sponsors\|investors` (YC `16 MiB` JSON, Show HN, PH, funding/grants, `CC BY 4.0` launch directories); zero-key `investors` (SEC EDGAR `Form D`/`Form C`, `Form ADV` links, OpenVC, Colaeb, FindFunding.vc, FishTank, NFX Signal) ([guide](docs/investors.md)) |
| **Events, Vendors & Sponsors** | `bs sponsors <query>` | `bs-social` | Public-signal sponsor discovery: OpenCollective GraphQL v2, GitHub Sponsors HTML, event JSON-LD, ProPublica Nonprofit Explorer v2 (Form 990), and press/CFP query builders ([guide](docs/sponsors.md)) |
| **Lead Finder** | `bs prospects <query>` | `bs-social` | B2B/B2C public company & community signals via `sources/leads.toml` (HN, Reddit, Dev.to, Stack Exchange, ATS jobs, OSM, SEC EDGAR, GLEIF, App Store RSS); zero personal email / SMTP / LinkedIn scraping ([guide](docs/prospects.md)) |
| **Consumer Safety** | `bs safety <query>` | `bs-social` | Zero-key global recalls & safety across 26 sources (Americas, Europe, Asia, Oceania, Africa, Global WHO), DailyMed v2 labels, RxNorm, CFPB complaints, Medicaid NADAC drug pricing, and Open Food Facts food score; mandatory non-medical/non-financial disclaimer ([guide](docs/safety.md)) |
| **Legal & Regulatory Search** | `bs legal [query]` | `bs-social` | 15 zero-key official sources across 7 jurisdictions (`US`, `GB`, `EU`, `DE`, `CA`, `AU`, `JP`) for legislation, regulations, case law, and official journals ([guide](docs/legal.md)) |
| **Shopping & Coupons** | `bs shop <query>` / `bs deals [query]` | `bs-social`, `bs-extract` | Open Food/Products/Beauty/Pet Food Facts, Open Prices, Wikidata `wdt:P3962`, optional `UPCITEMDB_KEY`, cached Frankfurter FX, deterministic flight/train comparison links, honest WAF/CAPTCHA diagnostics, pure-Rust fixed-point `Money` + JSON-LD/Shopify/WooCommerce extractors ([shop](docs/shop.md)); CheapShark, OzBargain/DealNews RSS, first-party `/deals`/`/offers`/`/student-discount`/`/sales` URLs, coupon-farm blocklist, `VerifiedStatus` provenance ([deals](docs/deals.md)) |
| **Jobs** | `bs jobs <query>` | `bs-jobs` | 3-tier zero-key search: **120** dedicated pure-Rust ATS parsers + **399** multi-board specs, **533** verified employers, **8** live feeds (incl. stealth zero-cookie LinkedIn Guest Jobs & curated tech job feed), **109** regional/global job boards, `match_score` CV matching, RFC 4180 CSV with formula-injection neutralization, authenticity scoring, and delta tracking |

---

## News, Events, Communities, Media, Music & Travel

| Feature | Command | Crate | What It Does |
| :--- | :--- | :--- | :--- |
| **News & Trends** | `bs news [query]` / `bs doomscroll <query>` | `bs-social` | **258** live-verified RSS/Atom channels across **33** countries + GLOBAL, OPML 2.0 import, Google News RSS, Forex Factory economic calendar, HN, Lobsters, PH, Dev.to; concurrent trend discovery with TTL cache & `DemandSummary` |
| **Events & Communities** | `bs communities <query>` / `bs intent <query>` | `bs-social` | Zero-key public community & event discovery across Discord, Threads, WhatsApp Channels, Reddit, Facebook Groups, X Communities/Lists, Lemmy, Matrix, Slack, and forums (no Turnstile bypass); buyer-intent pain points & comparisons with sentiment scoring ([guide](docs/communities.md)) |
| **Media, Music & Sound** | `bs media <query>` / `bs music <query>` | `bs-social` | Zero-key Openverse, Wikimedia Commons (`gif`/`3d`), NASA, Internet Archive, Met Museum CC0, Art Institute of Chicago IIIF, Iconify (200k+ SVGs), Poly Haven CC0; MusicBrainz (`1.1s` governor), Cover Art Archive, ListenBrainz, LRCLIB, Radio Browser, Wikidata, **`--kind sfx`** (BBC RemArc warning, Mixkit/Pixabay, Open Audio Search) ([guide](docs/music.md)) |
| **Travel, Visas & Maps** | `bs visas --country <ISO2>` / `bs maps <query>` | `bs-social` | **15** official government visa portals across 8 visa types (`tourist`, `business`, `digital-nomad`, `startup`, `investor`, `work`, `student`, `transit`) with anti-spoofing official-domain guard and GOV.UK live JSON ([guide](docs/visas.md)); OpenStreetMap (Nominatim/Overpass) `--preset` place search |

---

## Social Platforms

| Feature | Command | Crate | What It Does |
| :--- | :--- | :--- | :--- |
| **Reddit & Discord** | `bs reddit <query>` | `bs-social` | Zero-key PullPush global search (canonical crosspost dedup) + Arctic Shift `post`, `user-posts`, `user-comments`, and comment trees + `--text-only` + optional OAuth/cookies + `site:reddit.com` fallback; public Discord discovery via `bs communities` |
| **X & Threads** | `bs x <query>` | `bs-social` | `FxTwitter` + `cdn.syndication.twimg.com` embed fallback + `--text-only` + stealth TLS + domain-validated `site:x.com` dork + optional `--cookie-file` / `--cdp-url`; public Threads discovery via `bs communities` |
| **YouTube, IG & Facebook** | `bs youtube` / `bs insta` / `bs facebook` | `bs-social` | Zero-key `ytInitialData` search, channel RSS, `--list-tracks` captions, transcript extraction; public Instagram `web_profile_info` & Facebook OG/JSON-LD probes + domain-validated dorks + optional `--cookie-file` / `--cdp-url` |
| **LinkedIn & TikTok** | `bs linkedin` / `bs tiktok` | `bs-social` | Public `/in/`, `/company/`, `/pulse/` OG/JSON-LD probes; TikTok follow-redirect oEmbed + dork fallback *(ISP-blocked in India; personal browser profiles never touched)* |

---

## Repo, Security, Design & Visibility Audits

| Feature | Command | Crate | What It Does |
| :--- | :--- | :--- | :--- |
| **Skill Security** | `bs skill-search <target>` | `bs-dev` | Alias `bs skill`; discovery (`skills.sh`, GitHub, MCP Registry) + 100% static prompt-injection, Unicode smuggling, exfil, exec, MCP-poisoning, typosquatting, and SPDX checks + SHA-256 rug-pull `--pin` / `--verify-pin` (`16 MiB` zip cap) |
| **Identity Lookup** | `bs hunter <target>` | `bs-osint` | Alias `bs osint`; passive OSINT v2 + `site_check` + `vuln`, **480** handle site signatures, **60** Wappalyzer-compatible tech fingerprints, IANA RDAP, CT subdomains (`crt.sh` → CertSpotter → HackerTarget), confidence/pivot scoring, favicon hashing, soft-404 filtering, matchers, case helpers, and TweetFeed v1 IOC mode |
| **Git Intelligence** | `bs git <search\|ingest\|diagram\|wiki>` | `bs-dev` | Multi-forge support (GitHub, GitLab, Codeberg, SourceHut), `--anatomy` repo breakdown, `--arch` 4-layer Personalized PageRank map, `--advise` ADR + capacity sizing + Mermaid flowchart, repo ingest, skeletonizer, secret redaction, diff blast radius, and `awesome-*` lookup |
| **Design Systems** | `bs design <url\|keyword>` | `bs-dev` | Two-tier `DESIGN.md` extractor, `--lint`, multi-URL spec merger, `--export dtcg\|css\|tailwind`, `--patterns` UX lookup, and `--breakpoints` mobile-first table |
| **UI & Themes** | `bs ui <query\|theme\|cro>` | `bs-dev` | **156** UI libraries (**782** sorted entries), **50** theme presets, and **23** CRO & psychology frameworks |
| **Fonts & Colors** | `bs fonts [query]` / `bs colors <subcommand>` | `bs-dev` | **113** curated + **`1,700+`** Fontsource fonts (`--scale`, `--hygiene`); pure-Rust `convert`, `contrast` (WCAG 2.1 + APCA), `diff`, CVD, `harmony`, `mix`, `lightness`, `--from-image` PNG palette extract (`32 MiB` inflate guard), `--combos`, `--shadcn`, **20** built-in palettes |
| **SEO, GEO & AEO** | `bs audit <url\|keyword>` | `bs-dev` | Alias `bs seo`; 125+ technical rules, `redb` PageRank, `/llms.txt` + AI bots, 4-signal zero-key `--keywords` discovery + heading gap report, `--a11y` static HTML checks, `hreflang`, SimHash, Schema.org/JSON-LD, and `--cro` |

---

## File Search, Customizability & Automation

| Feature | Command | Crate | What It Does |
| :--- | :--- | :--- | :--- |
| **File Search** | `bs local <query>` / `bs find` | `bs-local` | Cross-platform fast paths, read-only `intel` (`--props` SHA-256 + magic-byte MIME spoof detection, `--all-drives`, `--list-archive` zip/tar/tar.gz, `--duplicates`, `--scan` pure-Rust threat + YARA-like rules + git badge + local AV check), fail-closed `allow_local_roots`, and **9** AI coding tool `--sessions` search |
| **Batch Workflows** | `bs batch <json>` | `bs-mcp` | Chains up to 32 tool calls with `$prev.<id>` substitution, dot-path `select` projection, cycle detection, and per-host concurrency limits; includes **10** ready-to-run `recipes/*.json` presets ([recipes](docs/recipes.md)) |
| **Price, Restock & Page Watch** | `bs watch price\|page\|status` | `bs-local` | Atomic local JSON watch state (`16 MiB` cap) with JSONPath/CSS selectors for all-time-low (ATL) price tracking, `OutOfStock -> InStock` restock flips, and SHA-256 page-diff snapshots ([guide](docs/watch.md)) |
| **MCP Server** | `bs mcp [--mode lean\|discover\|full\|custom]` | `bs-mcp` | `stdio` or Streamable HTTP (`/mcp`); supports `lean`, `discover`, `full` (**47** tools incl. `site_check` & `vuln`), and `custom` modes, `--compact-schemas`, spill-file truncation hint, and self-healing `ErrorEnvelope` |
| **Customizability** | `sources/` + `config.toml` + `skills/` | `bs-core`, `bs-cli` | **14 fail-safe `sources/` overlay domains**, OPML 2.0 feed imports (`bs config sources`), persistent `config.toml`, and **31** focused `/` command skills (`description <= 16` words) ([guide](docs/sources.md)) |
| **Operations** | `install`, `uninstall`, `update`, `bench`, `shell` | `bs-cli` | Dynamic IDE installer & surgical uninstaller, SHA-256 verified self-update, 30-query search & 61-site bot benchmarks + smoke check, interactive `bs>` REPL |

---

## Security & Safety Guarantees

- **Zero `unsafe` Code:** `#![forbid(unsafe_code)]` across all 15 workspace crates and `bs-cli/src/main.rs` (`918` passed / `0` failed / `0` ignored).
- **SSRF & DNS Pinning:** Rejects non-HTTP(S) schemes, credentials, `localhost`, private/loopback/link-local/CGNAT/ULA IPv4 & IPv6, IPv4-mapped IPv6, NAT64, and 6to4; pins validated IPs and re-validates every redirect (`MAX_REDIRECTS = 5`).
- **Offline QuickJS-NG Sandbox:** Zero filesystem, network, process, or env access (`16 MiB` heap / `256 KiB` stack / `5s` timeout).
- **Bounded Archives & Parsers:** `16 MiB` zip cap and traversal rejection in `skill-search`; `32 MiB` inflate guard and truncated `FDICT` check in `colors`; bounded PDF stream loops in `docs_bin`.
- **Local Account Safety:** Never reads, modifies, or automates personal browser profiles; optional social/media BYOK tokens (`required: false`) use host-native masked fields or env vars and redact secrets in `Debug` logs.
- **HTTP MCP Hardening:** `Origin` rejection (`403`), `Host` allowlists, Bearer auth on non-loopback binds (`401`), `1 MiB` request cap, rate limiting, and `2 MiB` streaming body cutoff.

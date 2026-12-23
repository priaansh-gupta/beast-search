# Beast Search (`bs`) Frequently Asked Questions

Direct, answer-first reference for developers, teams, and AI agents using Beast Search (`bs`) `v0.2.0`.

Back to [README.md](README.md) · [Docs Index](docs/README.md) · [Features](FEATURES.md) · [Benchmarks](BENCHMARKS.md) · [Installation](INSTALLATION.md)

---

## 1. Install & Runtime

### How do I install Beast Search (`bs`) with `npx`, `npm`, `cargo`, or Docker?

Run `npx @priaansh-gupta/beast-search` (Node.js 18+) to launch immediately and open the interactive `bs install` wizard. You can also install globally via `npm install -g @priaansh-gupta/beast-search`, build from source with `cargo install bs-cli` (Rust 1.98+), download a static archive from GitHub Releases, or run `ghcr.io/priaansh-gupta/beast-search:latest`. See [INSTALLATION.md](INSTALLATION.md).

### Does `bs` require Python, Node.js, Deno, Docker, or Chromium at runtime?

No. The compiled `bs` binary is standalone and runs without Python, Node.js, Deno, Docker, or headless Chromium. It uses BoringSSL TLS impersonation and an isolated offline QuickJS-NG sandbox instead of launching a browser fleet.

### How large is the `bs` release binary and how fast is warm startup?

The stripped Fat-LTO `bs.exe` (`v0.2.0`) release binary is `26.647 MiB` (`27,941,888` bytes) with a `54.16 ms` median warm startup (`bs --version`, 5 warm runs ranging from `51.54` to `59.79 ms`).

### Which AI coding IDEs and MCP clients does `bs install` configure automatically?

`bs install` detects and configures installed clients including Google Antigravity, Claude Code, Claude Desktop, OpenAI Codex CLI, Cursor, OpenCode, VS Code Copilot, Gemini CLI, Windsurf, Cline, and Zed. It only lists clients detected on your machine.

### How do I preview IDE config changes with `bs install --dry-run`?

Run `bs install --dry-run` (or `bs install-mcp --dry-run`) to print the exact MCP config entries that would be added or updated without writing any files. Once you review the diff, run `bs install` to apply it.

### How do I uninstall `bs` without modifying other MCP servers?

Run `bs uninstall` (alias `bs uninstall-mcp`). It surgically removes only the `beast-search` entry from each client's configuration file while leaving all sibling MCP servers and comments intact.

### How do I run the minimal read-only GHCR container for `bs mcp`?

Run `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp`. For progressive discovery across all 43 tools, append `--mode discover`.

### How do I verify and install updates via `bs update --check`?

Run `bs update --check` to inspect the latest GitHub Release tag and checksums without modifying your binary. Run `bs update` to download and replace the binary with a verified release build.

---

## 2. Zero-Key Promise & Optional BYOK

### Which Beast Search commands work completely free with zero API keys?

Core web meta-search, stealth fetching, extraction, crawling, mapping, 4-stage deep research, `Shopping & Coupons` (`bs shop`, `bs deals`), skill security scanning, `jobs`, `Identity Lookup` (`bs hunter`/`bs osint`), developer docs, package advisory scans, `Papers, Books & Patents` (legal OA), datasets, `Universities & Scholarships`, `Travel, Visas & Maps`, `Startups, Investors & Grants`, `Events, Vendors & Sponsors`, 258 news feeds, zero-key `Media, Music & Sound`, `Fonts & Colors`, design specs, `SEO`/`GEO`/`AEO`/`a11y` audits, and read-only local file intel all work with zero API keys.

### When are optional BYOK tokens needed and are they required for core search?

Optional Bring-Your-Own-Key (BYOK) tokens are never required for core search or fetching. They are only needed if you want deeper authenticated coverage on strict social platforms (X, LinkedIn, Instagram, TikTok, Reddit OAuth) or optional commercial media providers (Unsplash, Pexels, Pixabay, Freesound, Tenor, Giphy, Sketchfab).

### How do I pass optional social and media keys safely without pasting them into chat?

Configure optional keys (`required: false`) through host-native masked fields—`mcpb/manifest.json` `user_config`, `.claude-plugin/plugin.json` `userConfig`, `.cursor-plugin/plugin.json` `variables`—or local environment variables. Never paste API keys, cookies, or OTPs into LLM chat.

### What happens when an optional `${VAR}` template token is unset in MCP config?

Unset or unexpanded `${...}` template strings are treated as absent and cleanly ignored. Beast Search automatically falls back to anonymous/zero-key mode instead of sending broken headers or crashing at startup.

### Does `bs` redact secrets and cookies in debug logs?

Yes. All token, API key, and cookie values are redacted to `[REDACTED]` in `Debug` implementations and structured diagnostic logs.

### Does `bs` ever read, modify, or automate my personal browser profile?

No. Beast Search never reads browser cookie stores, modifies user profiles, or drives personal desktop browsers. Session cookies are strictly opt-in via `--cookie-file` or explicit environment variables.

### How do custom `sources/` overlays and OPML 2.0 imports extend zero-key feeds?

Beast Search supports **14 fail-safe `sources/` overlays** for adding custom registries, RSS feeds, job boards, and investor/community directories without recompiling, plus **OPML 2.0** import in `bs news`. Invalid overlay entries warn safely and never break built-in sources. See [docs/sources.md](docs/sources.md).

---

## 3. MCP Modes, Context Budgets & `ErrorEnvelope`

### What is the difference between `lean`, `discover`, `full`, and `custom` MCP modes?

- `--mode lean` *(default)* exposes `search` and `fetch` for ultra-low context overhead.
- `--mode discover` exposes `search_tools` and `call_tool` as a dynamic meta-router over all **43** tools.
- `--mode full` exposes all **43** tools directly (add `--compact-schemas` to trim prose).
- `--mode custom --tools <list>` exposes only the exact comma-separated allowlist you need (or `enabled_tools` from `config.toml`).

### How many tools and characters does `discover` mode use compared to `full`?

`discover` exposes `2` tools using `1,022` RPC chars (`941` tools JSON, `~235` tokens)—a **`-96.3%`** reduction versus `full` (`43` tools, `25,680` RPC chars, `25,599` tools JSON, `~6,400` tokens). `lean` uses `2` tools and `1,033` RPC chars (`989` tools JSON, `~247` tokens), staying under the `1,100`-char cap.

### How does `discover` mode prevent MCP tool bloat on Turn 0?

Instead of injecting 43 verbose JSON schemas into every conversation prompt, `discover` advertises only `search_tools` and `call_tool`. The agent searches for relevant tools on demand, pulls only the schema it needs, and invokes it immediately—keeping Turn 0 context lean.

### When should I use `bs mcp --mode full --compact-schemas`?

Use `--mode full --compact-schemas` when your client cannot easily call a meta-router and wants all 43 tools immediately visible at half the token cost. It uses `12,952` RPC chars (`12,871` tools JSON, `~3,218` tokens)—**`-49.7%`** versus full verbose schemas.

### How do I enable only specific MCP tools with `--mode custom`?

Pass `--mode custom --tools search,fetch,docs,pkg,research` on the CLI, or set `mcp_mode = "custom"` and `enabled_tools = [...]` inside `config.toml`. This gives teams strict least-privilege control (`Customizability`).

### How do I run `bs mcp` over Streamable HTTP with Bearer auth and `Host`/`Origin` guards?

Run `BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080`. The `/mcp` endpoint enforces a `1 MiB` request body limit, a sliding-window rate limiter (`120` requests per `60` seconds per IP), DNS-rebinding `Host`/`Origin` checks, and Bearer auth on non-loopback bindings.

### What happens when an MCP response exceeds context limits?

Oversized tool outputs are compacted in place and saved to a local spill file (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`). The response includes a truncation hint (`[Truncated — Full output saved: <path>]`) so nothing is silently lost.

### What is `ErrorEnvelope` and how do agents self-heal from `isError: true`?

When a tool fails, `bs mcp` returns `isError: true` alongside `structuredContent` formatted as a self-healing `ErrorEnvelope`. Instead of opaque stack traces, agents receive machine-readable diagnostics (`blocked_captcha`, `rate_limited`, `upstream_timeout`, `not_found`, `network_error`, `invalid_query`) to recover in a single retry turn.

### Which `ErrorEnvelope` fields guide automated retries?

Every `ErrorEnvelope` includes `code`, `message`, `retryable`, `did_you_mean`, `retry_example`, and `hint`. Agents can check `retryable`, swap in `did_you_mean`, or run the exact `retry_example` without guessing syntax.

### How do `--text-only`, `--max-chars`, `--budget-tokens`, and `--wrap-untrusted` save tokens?

These global flags work on every CLI command and MCP call to keep LLM context compact and safe. `--text-only` strips formatting overhead, `--max-chars <N>` and `--budget-tokens <N>` perform UTF-8- and code-fence-safe truncation, and `--wrap-untrusted` wraps external text in boundary tags to neutralize prompt injection.

---

## 4. Web Search & Bot-Protected Fetch

### Which search engines does `bs search` combine and how does RRF (`k=60`) rank results?

`bs search` fans out concurrently across DuckDuckGo (plus Lite fallback), Bing, Yahoo, Startpage, Mojeek, and Wikipedia, plus optional `BS_SEARXNG_URL`. Results are deduplicated, tracker-scrubbed, strictly filtered for `site:` queries, and fused via Reciprocal Rank Fusion (`k=60`).

### How accurate is live web search in `bs bench --search`?

In the verified `v0.2.0` live run of `bs bench --search`, Beast Search passed **`29 / 30` (`96.67%`)** queries with `0.7565 s` median latency, `1.3159 s` p95, and `20.57 MiB` RSS. The single miss was `arch linux wiki` (expected `archlinux.org`; `ddg_instant` and `wiby` returned `en.wikipedia.org/wiki/Arch_Linux` while several engines were in cooldown and `bing`/`wikipedia`/`yahoo` returned transient errors).

### Can I plug my own self-hosted SearXNG instance into `bs` via `BS_SEARXNG_URL`?

Yes. Set `BS_SEARXNG_URL=http://127.0.0.1:8888` (or your self-hosted instance URL) to include SearXNG alongside the built-in engines during meta-search fusion. No Docker setup is required if you leave it unset.

### How does `bs fetch` handle TLS/HTTP2 fingerprinting without headless Chromium?

`bs fetch` uses BoringSSL TLS/HTTP2 client personas (`--preset`) so requests present coherent modern browser TLS handshakes, cipher suites, and ALPN/header ordering directly from Rust. It avoids Chromium's multi-hundred-megabyte memory footprint per tab.

### What bot-protection providers pass `bs bench --bots` and what are the measured rates?

The verified `v0.2.0` run passed **`44 / 61` (`72.13%`)** sites with `1.4579 s` median latency, `5.1848 s` p95, and `41.42 MiB` RSS. Breakdown: Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, In-house `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`.

### How does `bs fetch` solve Anubis PoW or lightweight JS challenges offline?

`bs-challenge` includes a native pure-Rust SHA-256 Proof-of-Work solver (`pow_challenge.rs`) for Anubis-style challenges plus an embedded offline QuickJS-NG runtime for lightweight interstitial JS challenges. No external browser or network callback is required.

### What are the security limits of the offline QuickJS-NG sandbox?

Untrusted challenge JavaScript executes inside an isolated offline QuickJS-NG sandbox capped at a `16 MiB` heap, `256 KiB` stack, and `5 s` interrupt timeout. It has zero filesystem access, zero network access, and zero host process execution.

### How does `bs fetch --preset` extract clean Markdown, text, or `@eN` refs?

`bs fetch` negotiates Markdown responses, runs fast pure-Rust HTML parsing (`bs_5000` benchmark: `1.0099 ms` avg, `37.3×` faster than `37.70 ms` Python), supports CSS selector pruning, and can emit `@eN` element references for downstream agent actions.

### How do `bs crawl` (`redb` spill) and `bs map` (`/llms.txt`, sitemaps) avoid runaway crawls?

`bs crawl` bounds its frontier with `redb` disk spill, `AutoThrottle`, and RFC 9309 `robots.txt` compliance so memory stays flat across large sites. `bs map` discovers URLs cleanly via `/llms.txt`, `/robots.txt`, and XML sitemaps without blind recursion.

### How does `bs` enforce SSRF protection, DNS pinning, and redirect validation?

Every outbound request validates URLs against non-HTTP(S) schemes, embedded credentials, `localhost`, private/loopback/link-local/CGNAT/ULA IPv4 & IPv6, NAT64, and 6to4 addresses. Sockets pin the validated IP to defeat DNS rebinding, and every redirect hop is re-validated (`MAX_REDIRECTS = 5`). Webhook checks reuse `bs_core::ssrf::is_public_ip`.

---

## 5. Deep Research & 4-Stage Router

### How does `bs research` run 4-stage deep research without calling an LLM API?

`bs research` runs a deterministic pure-Rust 4-stage router: (1) intent classification and query planning, (2) concurrent multi-source search and fetching, (3) deduplication, ranking, and 2-hop link expansion, and (4) evidence synthesis with inline `[1]..[N]` citations. Zero paid LLM keys are needed.

### What are `ResearchIntent` and `FreshnessWindow` (`24h..5y` recency decay)?

`ResearchIntent` classifies queries (e.g., news, technical, comparison, evergreen) so ranking adapts automatically. `FreshnessWindow` applies a time-decay curve spanning `24h` to `5y` so breaking-news queries favor recent sources while foundational topics preserve authoritative references.

### How does `score_with_confidence` combine RRF, corroboration, and domain authority?

Scoring blends Reciprocal Rank Fusion (`k=60`), cross-source corroboration bonuses (claims confirmed by independent domains), BM25F + `q-log` lexical relevance, and domain authority priors into a transparent confidence score.

### What does `FallbackMeta` report when evidence is thin or conflicting?

When primary sources return sparse hits, rate limits, or conflicting claims, `FallbackMeta` explicitly records which fallbacks ran and where confidence dropped. Agents get honest provenance instead of silent gaps.

### How does 2-hop expansion produce inline `[1]..[N]` citations?

After retrieving Stage 1–2 seed results, `bs research` follows high-signal outbound links (2-hop expansion), verifies supporting passages, and emits structured numbered citations (`[1]..[N]`) mapped directly to source URLs.

### How does `bs research` handle conflicting sources and duplicate URLs?

Near-duplicate pages are collapsed with MinHash deduplication, diversity is preserved via Maximal Marginal Relevance (MMR) reranking, and conflicting quantitative or factual claims are surfaced side by side for verification.

### How do I cap research output size with `--depth` and `--budget-tokens`?

Pass `--depth <N>` to bound expansion/hop effort and `--budget-tokens <N>` to compact the synthesized brief to fit your agent's context window cleanly.

### When should I use `bs search-batch` or `bs batch` DAGs instead of `bs research`?

Use `bs search-batch` when you want raw parallel search results for multiple independent queries. Use `bs batch` when orchestrating up to `32` dependent DAG steps using `$prev.<id>` output chaining and `select` projection.

---

## 6. Optional Local AI Sidecars (`Vision, OCR & Embeddings`)

### Are any Vision, OCR, Embeddings, or STT models bundled inside the `bs` binary?

No. The `bs` binary ships with **zero bundled model weights** and zero mandatory AI sidecars. The core binary remains compact (`26.647 MiB`) and runs purely in Rust.

### How do optional `local_ai` sidecar hooks stay off by default?

In `config.toml` and `schema/beast-v1.json`, `local_ai.tier` defaults to `off`. No external sidecar process, model path, or inference backend is probed or launched unless you explicitly opt in.

### How do I configure `extract_model_path` or `vision_model_path` in the SDK or config?

If you bring your own compatible local sidecar, set `extract_model_path` (for `compact_extract`) or `vision_model_path` (for `vision_model`) inside your `local_ai` configuration or SDK builder. Paths remain strictly local and are never transmitted externally.

### What is the `ocr_mobile` fallback flag and when does it activate?

`ocr_mobile` is an optional fallback flag for OCR extraction on scanned PDFs or image-heavy pages when pure-Rust text extraction yields empty output. It remains disabled by default and activates only when explicitly enabled with an external sidecar present.

### Which 7 languages does the optional CPU-only `compact_stt` hook support?

For audio/video transcription when timedtext captions are absent, the optional CPU-only `compact_stt` sidecar hook supports 7 European languages: `en`, `es`, `fr`, `de`, `it`, `pt`, and `nl`. It is off by default and bundles no weights.

### Do optional local AI sidecars require C FFI bindings in the core Rust binary?

No. All 14 workspace crates enforce `#![forbid(unsafe_code)]` with zero `unsafe {` blocks and zero C FFI bindings to local AI runtimes. Any optional sidecar runs completely outside the core safe Rust binary.

### Does `bs` stay 100% functional with zero AI sidecars installed?

Yes. Every core workflow—search, fetch, Markdown extraction, 4-stage research, shopping/deals, YouTube `--list-tracks` captions, local file intel, audits, and all 43 MCP tools—works completely with pure-Rust fallbacks and zero AI sidecars.

---

## 7. Skill Security & Supply-Chain Pinning

### What threats does `bs skill-search` detect statically without executing code?

`bs skill-search` (alias `bs skill`) performs 100% static, zero-execution inspection covering prompt injection (`PI-001..003`), Unicode smuggling (`UNI-001..004`), secret exfiltration (`EXFIL-001..003`), dangerous shell/eval execution (`EXEC-001..005`), MCP tool poisoning (`MCP-001..004`), typosquatting, and SPDX license issues (`SUP-001..003`).

### How does `bs skill-search` catch MCP tool poisoning and hidden prompt injection?

It inspects `SKILL.md`, script payloads, hidden HTML comments, and `mcp.json` tool descriptions for instruction-override phrases, exfiltration directives, and schema mismatches designed to hijack coding agents. Findings include exact `file:line` evidence.

### Does `bs skill-search` detect Unicode smuggling (zero-width, bidi, homoglyphs)?

Yes. Rules `UNI-001..004` flag invisible zero-width characters, bidirectional (bidi) override controls, and mixed-script homoglyphs commonly used to hide instructions from human reviewers while remaining readable to LLMs.

### How do the `0..=100` risk score and `Safe`/`Caution`/`DoNotInstall` verdicts work?

Every scan aggregates weighted rule severities into a deterministic `0..=100` risk score and assigns one of three verdicts: `Safe`, `Caution`, or `DoNotInstall`, complete with exact rule IDs and `file:line` locations.

### How do I prevent agent skill rug pulls using `--pin` and `--verify-pin`?

Run `bs skill-search <target> --pin skill.pin.json` to record a deterministic SHA-256 snapshot of `SKILL.md`, script files, and MCP `tools/list` schema JSON. Before updating or running a skill later, run `--verify-pin skill.pin.json` to catch added, removed, or mutated files and schema drift.

### What archive limits protect `bs skill-search` from zip bombs and path traversal?

Zip archive inspection caps reads at `16 MiB` and rejects path-traversal (`../`), absolute path, Windows drive-letter, and null-byte entries before examining contents in memory.

### Can `bs skill-search` scan local directories, `.zip` files, `mcp.json`, and GitHub repos?

Yes. Pass keywords, `owner/repo` slugs, URLs, local directories, `.zip` archives, or `mcp.json` files directly to `bs skill-search <target>`.

### Does `bs skill-search` check typosquatting and SPDX license issues?

Yes. Rules `SUP-001..003` check package/skill names for lookalike typosquatting and verify declared SPDX license metadata for missing or incompatible licenses. See [docs/skill-search.md](docs/skill-search.md).

---

## 8. Jobs & Career Intelligence

### How does `bs jobs` query 533 employers across 10 ATS APIs with zero keys?

`bs jobs` hits public, unauthenticated JSON endpoints across 533 employers spanning 10 ATS platforms (including Greenhouse, Lever, Ashby, and Workable-style feeds) in parallel with zero API keys required.

### Which live remote job feeds and regional boards are included in `bs jobs`?

Alongside ATS endpoints, `bs jobs` aggregates 8 live remote job feeds and 109 regional/global job boards so startup, enterprise, and remote listings stay fresh without scraping login walls.

### How does zero-cookie LinkedIn Guest Jobs search work in `bs jobs`?

`bs jobs` queries LinkedIn's public Guest Jobs search endpoint anonymously with zero cookies and zero account credentials, returning structured job titles, companies, locations, and direct posting links.

### Can `bs jobs` match listings against a CV or track deltas between runs?

Yes. Pass your local CV/resume file to score role relevance, and compare saved run snapshots to spot newly posted or removed openings.

### How does `bs jobs` compute posting authenticity scores?

Each listing receives an authenticity score weighing ATS origin, direct employer domain match, duplicate/repost signals, and freshness heuristics to help filter stale or ghost listings.

### Can I filter `bs jobs` by remote, role, or country without scraping login walls?

Yes. Use role keywords plus remote and location/country filters to narrow results across public ATS and regional feeds cleanly.

### How do I add custom job boards via `sources/` overlays?

Drop a custom overlay JSON/TOML entry in your `sources/` directory to register extra ATS slugs or regional job boards without recompiling `bs`. See [docs/jobs.md](docs/jobs.md) and [docs/sources.md](docs/sources.md).

---

## 9. `Identity Lookup` (`bs hunter` / `bs osint`) & Domain Recon

### How does `bs hunter` (`bs osint`) compare to Sherlock, Maigret, and Findomain?

`bs hunter` (alias `bs osint`) consolidates username enumeration, passive subdomain discovery, technology fingerprinting, RDAP lookups, and IOC checks into one compiled zero-key Rust binary—no Python virtualenvs or separate tools required.

### How many handle signatures and Wappalyzer-compatible tech fingerprints are built in?

`bs hunter` includes **480 handle signatures** for cross-platform username discovery and **60 Wappalyzer-compatible tech fingerprints** for identifying frameworks, CDNs, analytics, and server stacks.

### Which passive Certificate Transparency sources does `bs hunter` use?

It queries public passive Certificate Transparency (CT) logs to enumerate subdomains without sending intrusive active scan traffic to target infrastructure.

### How does `bs hunter` reduce false positives with soft-404 filtering and favicon hashing?

Instead of trusting HTTP 200 alone, `bs hunter` validates body signatures against soft-404 patterns and computes favicon hashes to verify identity and cut noise in automated recon.

### Does `bs hunter` support IANA RDAP lookups and domain pivot scoring?

Yes. It queries official IANA RDAP endpoints for registration metadata, nameservers, and lifecycle dates, and scores domain pivot relationships across discovered infrastructure.

### What is TweetFeed v1 IOC mode in `bs hunter`?

IOC mode pulls public threat intelligence indicators from TweetFeed v1 (IPs, domains, URLs, hashes) for defensive triage and enrichment with zero API keys.

### Is `bs hunter` passive/read-only and SSRF-guarded?

Yes. All lookups are passive/read-only and run through the shared SSRF guard, blocking private, loopback, link-local, and cloud metadata IP ranges.

### How do I run `bs hunter` in JSON mode for CI or SOC pipelines?

Add `--json` to any `bs hunter <target>` command to emit structured machine-readable records ready for `jq`, SIEM ingestion, or CI checks. See [docs/hunter.md](docs/hunter.md).

---

## 10. `Universities & Scholarships`, `Travel, Visas & Maps`, and `Papers, Books & Patents`

### What subcommands does `bs academia` offer?

`bs academia` provides five focused subcommands: `uni` (university discovery & comparison), `scholarships` (deadlines & funding), `tests` (entrance exams & live dates), `exchanges` (international exchange registries), and `visa` (10 official student visa portals). See [docs/academia.md](docs/academia.md).

### How do I compare universities or check public/private status with `bs academia uni`?

Run `bs academia uni --compare` with your target institutions to view structured side-by-side comparisons enriched with Wikidata public/private classification.

### Can `bs academia scholarships` export deadlines as `.ics` calendar files?

Yes. `bs academia scholarships` supports `.ics` calendar export so you can import application deadlines directly into Google Calendar, Apple Calendar, or Outlook.

### How many official student visa portals are included in `bs academia visa`?

`bs academia visa` links directly to **10 official government student visa portals**, including live GOV.UK Content API JSON lookups.

### How does `bs visas --country <ISO2>` cover 15 official government portals and 8 visa types?

`bs visas --country <ISO2>` routes queries directly to **15 official government immigration portals** across **8 visa types** (work, student, tourist, digital nomad, transit, etc.) without routing users through third-party lead-gen sites. See [docs/visas.md](docs/visas.md).

### How does the anti-spoofing official-domain guard protect `bs visas`?

Every returned portal URL is validated against an allowlist of official government domain suffixes so spoofed or commercial lookalike sites cannot appear as official immigration guidance.

### Does `bs papers` support legal open-access `--extract` and `--download`?

Yes. `bs papers` searches arXiv, OpenAlex, Semantic Scholar, and Europe PMC, and supports `--extract` and `--download` strictly for legal open-access (OA) full-text PDFs and preprints. It never bypasses publisher paywalls.

### Which legal public-domain and OA libraries power `bs books`?

`bs books` aggregates Open Library, Internet Archive, DOAB, OpenStax/LibreTexts, Gutendex, and Google Books (`free-ebooks` filter), with legal OA `--extract` and `--download`. See [docs/books.md](docs/books.md) and [docs/patents.md](docs/patents.md).

### What place-search providers power `bs maps --preset`?

`bs maps` searches places and POIs using OpenStreetMap Nominatim and Overpass (zero keys) with optional Google Maps URL support and `--preset` formatting for concise agent output. See [docs/maps.md](docs/maps.md).

---

## 11. `Startups, Investors & Grants` & Sponsors

### What modes does `bs startups --mode` support?

`bs startups --mode` supports `launches`, `funding`, `funded`, `launch`, `sponsors`, and `investors`—covering product launch directories, funding announcements, sponsor discovery, and investor research from one command. See [docs/startups.md](docs/startups.md).

### How does `bs investors` query SEC EDGAR Form D/C and Form ADV links with zero keys?

`bs investors` queries official public SEC EDGAR `Form D` and `Form C` filings plus IARD/SEC AdviserInfo `Form ADV` links directly with zero API keys required. See [docs/investors.md](docs/investors.md).

### What rate cap and User-Agent rules apply to SEC EDGAR queries in `bs investors`?

To respect SEC Fair Access rules, `bs investors` enforces a `110 ms` rate governor between EDGAR requests and sends a compliant identifying `User-Agent` header.

### Which public open investor directories are indexed by `bs investors`?

Alongside SEC EDGAR, `bs investors` searches OpenVC, Colaeb, FindFunding.vc, FishTank, NFX Signal, and custom entries from the `investors` `sources/` overlay.

### How does `bs sponsors` discover sponsors via OpenCollective, GitHub Sponsors, JSON-LD, and ProPublica 990?

`bs sponsors` combines OpenCollective GraphQL v2, GitHub Sponsors public HTML, event JSON-LD sponsor blocks, ProPublica Nonprofit Explorer v2 (Form 990 filings), and press/CFP queries. See [docs/sponsors.md](docs/sponsors.md).

### Where do startup credit and grant catalogs live (`bs free`)?

`bs free` searches curated developer free tiers, cloud startup credits, and grant listings—with `--stack` for zero-cost stack recommendations and `--compare` for Markdown comparison matrices. See [docs/free.md](docs/free.md).

### How does `bs shop` handle product lookup, barcodes, FX, and travel comparison links?

`bs shop <query> --kind product|barcode|flights|trains` queries Open Food/Products/Beauty/Pet Food Facts, Open Prices, Wikidata `wdt:P3962`, and optional `UPCITEMDB_KEY`, converts currencies with cached Frankfurter FX (`24h` TTL), emits deterministic flight/train deep links (`source_type: "comparison_link"`), and reports honest `blocked_waf`/`captcha_required` diagnostics for gated marketplaces (`amazon.*`, `walmart.com`, `target.com`, `ebay.*`, `flipkart.com`, `aliexpress.com`, `shopping.google.com`). Structured merchant pages use `bs-extract::commerce`'s pure-Rust fixed-point `Money` math (zero `f64` drift) and isolate `New` ahead of `Refurbished`/`Used`/`Unknown`. See [docs/shop.md](docs/shop.md).

### How does `bs deals` find deals while blocking SEO coupon farms?

`bs deals [query] --category general|tech|games|groceries|travel|student|tickets` queries CheapShark (preserving required `cheapshark.com/redirect?dealID=...` attribution links), OzBargain and DealNews RSS, first-party `/deals`/`/offers`/`/student-discount`/`/sales` URLs, and Reddit deal subreddits. SEO coupon farms are filtered by `BLOCKED_COUPON_FARM_DOMAINS`, and every item carries explicit `VerifiedStatus` provenance (`MerchantOfficial`, `CommunityReported`, `ExpiredReported`, `Unverified`) plus a mandatory disclaimer that checkout validity is never guaranteed. See [docs/deals.md](docs/deals.md).

### What `CC BY 4.0` datasets power `bs free` and `bs startups --mode launch`?

`bs free` incorporates `curated startup credits catalog` (`CC BY 4.0`), and `bs startups --mode launch` incorporates `curated launch directory catalog` (`CC BY 4.0`). Full attributions are listed in [NOTICE](NOTICE).

### How does `bs free --stack` recommend a zero-cost starter stack?

`bs free --stack` selects complementary free-tier providers across hosting, database, auth, storage, email, and monitoring so indie builders can launch without upfront cloud spend.

---

## 12. News, `Media, Music & Sound`, and `Events & Communities`

### How many verified RSS/Atom feeds and countries are built into `bs news`?

`bs news` includes **258** live-verified RSS/Atom feeds across **32 countries** plus global topics (`ai`, `business`, `crypto`, `finance`, `forex`, `health`, `markets`, `science`, `sports`, `technology`, `world`), Hacker News, Lobsters, Product Hunt, and Dev.to.

### Does `bs news` include OPML 2.0 import and the Forex Factory economic calendar?

Yes. Import your own feed lists via **OPML 2.0**, pull Google News RSS, and check scheduled macro releases from the Forex Factory economic calendar. See [docs/news.md](docs/news.md).

### How does `bs media` search zero-key image, audio, video, GIF, 3D, and icon sources?

`bs media` searches Wikimedia Commons (`gif`/`3d`), Openverse, NASA Image/Video/Audio Library, Internet Archive (`gif`), Met Museum CC0, Art Institute of Chicago IIIF, Iconify (200k+ SVGs), and Poly Haven CC0 (`gif`/`3d`). Optional BYOK providers (Unsplash, Pexels, Pixabay, Freesound, Tenor, Giphy, Sketchfab) are excluded from defaults.

### What does `bs music` support?

`bs music` searches zero-key open catalogs including MusicBrainz, Cover Art Archive, ListenBrainz, LRCLIB (lyrics), Radio Browser, Wikidata, and Openverse Audio. Deezer and FMA are excluded by default; `--source itunes` is opt-in. See [docs/music.md](docs/music.md).

### How does `bs music --kind sfx` handle licensing warnings like BBC RemArc non-commercial audio?

`bs music --kind sfx` queries open sound-effect catalogs (Openverse, BBC, Mixkit, Pixabay, Freesound when keyed) and surfaces explicit licensing warnings—for example flagging BBC RemArc entries as non-commercial/restricted so you do not ship them in commercial builds by mistake.

### Which public platforms does `bs communities` discover without bypassing Turnstile gates?

`bs communities` discovers public communities across `Reddit & Discord`, Threads, WhatsApp Channels, Facebook Groups, `X & Threads` Communities/Lists, Lemmy, Matrix, Slack, and web forums. It never bypasses login walls or Turnstile/CAPTCHA gates. See [docs/communities.md](docs/communities.md).

### How do `bs doomscroll` and `bs intent` measure trends, pain points, and `DemandSummary`?

`bs doomscroll` aggregates trending signals across Reddit, News, YouTube, GitHub, and X. `bs intent` extracts recurring pain points, alternative-seeking threads, how-to demand, and a compact `DemandSummary` for product and content research.

### How does `bs youtube --list-tracks` fetch multi-language captions without video downloads?

`bs youtube --list-tracks` lists every available public timedtext/subtitle track across all languages instantly without downloading video files. `bs youtube --transcript` prefers exact manual language matches, then regional prefixes, then any manual track, then the first available track.

### What zero-key sources power `bs reddit` and when is OAuth needed?

`bs reddit` uses public JSON/archive fallbacks such as PullPush and Arctic Shift for zero-key search and threads. Because Reddit rate-limits anonymous traffic aggressively, strict queries or live comment sorting may return an `auth_required` warning unless optional Reddit OAuth credentials are configured.

---

## 13. Social Platforms & BYOK Privacy

### Which social commands work publicly without login?

`bs x`, `bs linkedin`, `bs insta`, `bs facebook`, and `bs tiktok` (spanning `X & Threads` and `YouTube, IG & Facebook`) discover public profiles, posts, and videos using zero-key public endpoints and domain-validated search dorks.

### Why do strict social login walls return partial results in anonymous mode?

Major social networks aggressively gate profiles, comment trees, and deep pagination behind login walls and anti-bot challenges. Beast Search surfaces partial public data with explicit warnings rather than silently returning empty output or bypassing authentication.

### How do optional `--cookie-file` and `--cdp-url` work without touching personal profiles?

If you need authenticated access, pass an explicit `--cookie-file <path>` you exported yourself or `--cdp-url ws://...` pointing to an already-running browser instance you control. Beast Search never reads your default browser profile directory.

### Why is TikTok flagged as ISP-blocked in India and how does fallback behave?

TikTok is blocked at the ISP/regulatory level in India, so direct anonymous requests from Indian IPs fail or time out. `bs tiktok` detects network blocks honestly, flags the restriction, and falls back to domain-validated public search snippets where available.

### How does `bs x` use FxTwitter and syndication embed fallbacks?

When direct anonymous X pages return login gates, `bs x` falls back to public FxTwitter and syndication embed endpoints plus domain-validated search results to retrieve tweet text and metadata without API keys. See [docs/x.md](docs/x.md).

### How do domain-validated `site:` dorks prevent spoofed social results?

When using search-engine fallback for social discovery, `bs` enforces strict domain matching against canonical hosts (`x.com`, `linkedin.com`, `instagram.com`, `facebook.com`, `tiktok.com`) so copycat scraper sites and SEO spam are filtered out.

### How do host-native masked config fields protect tokens?

MCP bundles and plugins declare optional BYOK secrets via masked native fields (`user_config`, `userConfig`, `variables`) so your IDE handles storage securely outside prompt history and repository files.

---

## 14. `Git Intelligence`, Docs, Packages, Design, `Fonts & Colors` & Audit

### What does `bs git --arch` output with its 4-layer Personalized PageRank map?

`bs git --arch` computes a 4-layer Personalized PageRank symbol map (`alpha=0.85`, `25` power iterations over import/def/ref edges) fitted cleanly under `--budget-tokens` so AI agents immediately understand repository hubs and module boundaries.

### What is included in a `bs git --advise` ADR, capacity sizing, and Mermaid flowchart?

`bs git --advise` produces a pure-Rust system design report covering storage/API/cache/queue trade-offs, CAP/PACELC posture, failure modes, QPS/storage/egress capacity sizing, and a 1-page Architecture Decision Record (ADR) with a Mermaid flowchart. See [docs/git.md](docs/git.md).

### Which git forges does `bs git` support beyond GitHub?

`bs git` supports multi-forge repository ingestion (including GitHub, GitLab, Codeberg/Gitea, and local repositories) with secret redaction, diff blast-radius analysis, skeletonization, and wiki generation.

### How do `bs docs --llms`, `--diff`, and `--stackoverflow` work?

`bs docs --llms` fetches `/llms-full.txt` and falls back to `/llms.txt`. `--diff <pkg>@<v1>..<v2>` compares library documentation across versions. `--stackoverflow` runs zero-key Stack Exchange searches alongside `docs.rs`, MDN, PyPI, npm, Go, RFC, offline Markdown, and OpenAPI parsing. See [docs/docs.md](docs/docs.md).

### Which ecosystems and advisories does `bs pkg --upgrade-plan` check?

`bs pkg` covers **12 registries** and **9 manifest/lockfile families**, running OSV vulnerability advisories, semver delta classification (`--latest`, `--check-manifest`, `--upgrade-plan`), changelog URL inference, SPDX license checks, typosquatting scans, SBOM output, and GitHub Actions linting. See [docs/pkg.md](docs/pkg.md).

### What does `bs design --lint`, `--export dtcg|css|tailwind`, and `--breakpoints` do?

`bs design` extracts and merges `DESIGN.md` specs from one or more URLs, validates them with `--lint`, exports tokens as W3C DTCG JSON, CSS variables, or Tailwind v4 (`--export dtcg|css|tailwind`), looks up UX patterns (`--patterns`), and emits mobile-first breakpoints (`--breakpoints`). See [docs/design.md](docs/design.md).

### How many UI libraries, themes, and CRO frameworks are in `bs ui`?

`bs ui` catalogs **156 UI libraries** (`782` entries), **50 themes**, and **23 CRO frameworks**—searchable locally with zero network calls. See [docs/ui.md](docs/ui.md).

### How many fonts are in `bs fonts --fontsource` and how do `--scale` and `--hygiene` work?

Alongside **113 curated** open-source fonts, `bs fonts --fontsource` queries **`1,700+`** Fontsource fonts with a 24-hour local cache. `--scale` generates a modular `px`/`rem`/`clamp()` type scale, and `--hygiene` checks typography pairing and readability issues. See [docs/fonts.md](docs/fonts.md).

### How does `bs colors --from-image` extract PNG palettes safely?

`bs colors --from-image <path>` runs pure-Rust PNG decoding and palette extraction protected by a **`32 MiB` inflate guard** to stop decompression bombs—zero external Python/Pillow dependencies.

### How do `bs colors --combos` (WCAG/APCA) and `--shadcn` generate accessible themes?

`bs colors --combos` computes WCAG 2.1 and APCA contrast-checked pairings across palettes, while `--shadcn` outputs drop-in `shadcn/ui` CSS theme variables. It also supports color conversion, CVD simulation, harmony, mixing, OKLCH ramps, and 20 built-in palettes. See [docs/colors.md](docs/colors.md).

### How does `bs audit --keywords` perform 4-signal keyword discovery with zero paid APIs?

`bs audit <seed> --keywords` combines public autocomplete engines (Google, Bing, DuckDuckGo, YouTube, Wikipedia) with `a-z` and question modifiers, question intent classification, SERP-overlap clustering, Wikimedia REST pageviews as a free demand proxy, and an H1–H3 heading gap report.

### What static HTML checks run in `bs audit --a11y` and the 125+ SEO/GEO/AEO rules?

`bs audit` (alias `seo`) runs 125+ SEO rules, `redb` PageRank link scoring, GEO `/llms.txt` and AI bot checks, AEO JSON-LD checks, and CRO checks. `--a11y` statically detects missing `<img alt>`, skipped heading levels, unlabeled form inputs, missing `<html lang>`, and duplicate IDs. See [docs/audit.md](docs/audit.md).

---

## 15. Local File Intel & AI Session Search

### Is `bs local` (`bs find`) strictly read-only and fail-closed in MCP?

Yes. `bs local` (aliases `bs find` / `bs files`) is **100% read-only** with zero silent destructive actions. In MCP and by default in `config.toml`, `features.local.enabled` is `false` and `allow_local_roots` is empty, so general file search fails closed until you explicitly approve directories.

### How do I enable `allow_local_roots` in `config.toml` safely?

Run `bs config set allow_local_roots "/path/to/repo"` and `bs config set features.local.enabled true`, or pass `--allow-local-root <PATH>` (`--root` / `--path`) per CLI invocation. Always scope roots to specific project folders rather than your entire home directory.

### Which sensitive paths (`.git`, `.ssh`, `.env*`, credentials) are blocked in `bs local`?

`SecurityPolicy` unconditionally blocks `.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure`, `.netrc`, `.npmrc`, `.pypirc`, `.htpasswd`, `.env*` secrets, `credentials*`, `secrets.json`/`.yaml`/`.yml`, SSH private keys (`id_rsa`, `id_ed25519`, `id_ecdsa`, `id_dsa`), `authorized_keys`, `known_hosts`, and `.pem`/`.key`/`.p12`/`.pfx`/`.kdbx` files.

### What does `bs local --props` check?

`--props <PATH>` prints ISO-8601 UTC timestamps, file flags, streaming SHA-256 (bounded at `64 MiB`), a `2 KiB` UTF-8 preview, and **magic-byte MIME spoof detection** (`check_extension_spoof`) that flags executables disguised with harmless extensions.

### Can `bs local` inspect archives, find duplicates, or scan all drives?

Yes, read-only: `--list-archive <PATH>` inspects `.zip`, `.tar`, and `.tar.gz` with zero disk extraction (flagging `zip-slip`, absolute paths, drive prefixes, and null bytes), `--duplicates` uses size buckets plus streaming SHA-256 on collisions, and `--all-drives` enumerates mounted drives.

### What does `bs local --scan` run?

`--scan <PATH>` runs a pure-Rust heuristic/signature threat scan with YARA-like rules and a git status badge. `--check-scanners` checks whether local AV scanners exist on disk. Neither command ever uploads or executes scanned files.

### Which 9 AI coding tools does `bs local --sessions` search?

`--sessions` searches local logs from Claude Code (`~/.claude/projects`), Claude Desktop, OpenAI Codex (`~/.codex/sessions`), Cursor, Antigravity (`~/.gemini/antigravity/brain`), Pi, Prime Agent, Google AI Studio, and Gemini CLI (capped at `20,000` files, depth `12`, `8 MiB` per file). See [docs/local.md](docs/local.md).

---

## 16. License, SDKs & Troubleshooting

### What license does Beast Search use and how do I request a commercial dual license?

Beast Search `v0.2.0` is licensed under the **GNU Affero General Public License v3.0 only (`AGPL-3.0-only`)** ([LICENSE](LICENSE)). Organizations that cannot adopt `AGPL-3.0-only` may request a **Commercial Dual License** via the repository maintainer (see [CLA.md](CLA.md)).

### What third-party `CC BY 4.0` attributions are documented in `NOTICE` and `CLA.md`?

[NOTICE](NOTICE) documents `CC BY 4.0` attributions for `curated startup credits catalog` (used in `bs free`) and `curated launch directory catalog` (used in `bs startups --mode launch`). [CLA.md](CLA.md) covers contributor copyright/patent grants and commercial dual-licensing terms.

### Which SDKs ship with `bs`?

Beast Search ships four SDKs:
- **Rust:** `crates/bs-sdk` (plus all 13 individual workspace crates)
- **Python:** `sdk/python/` (`beast-search`)
- **TypeScript:** `sdk/ts/` (`@priaansh-gupta/beast-search-sdk`)
- **Go:** `sdk/go/`

### Are all 14 Rust crates `#![forbid(unsafe_code)]` with zero `unsafe` blocks?

Yes. All **14** workspace crates (`bs-challenge`, `bs-cli`, `bs-core`, `bs-crawl`, `bs-dev`, `bs-extract`, `bs-jobs`, `bs-local`, `bs-mcp`, `bs-osint`, `bs-research`, `bs-sdk`, `bs-search`, `bs-social`) enforce `#![forbid(unsafe_code)]`, with `0` `unsafe {` blocks, `688` passed / `0` failed / `0` ignored tests across 46 suites, and `0` CVEs (`cargo-audit`).

### Why might `bs search` show `cooldown (CAPTCHA)` or `HTTP 429` on some engines?

Search engines temporarily rate-limit repeated automated queries from the same IP. Beast Search tracks per-engine cooldowns automatically and routes around throttled engines using remaining healthy sources so searches keep returning results.

### How do I troubleshoot `auth_required` warnings on Reddit or optional media providers?

An `auth_required` warning indicates an upstream endpoint denied anonymous access (common on Reddit rate limits or optional media providers like Unsplash/Pexels/Pixabay/Freesound). Use default zero-key sources (`Openverse`, `Wikimedia`, `NASA`, `Met CC0`, `Iconify`, `Poly Haven`) or supply an optional BYOK token via environment variables / masked IDE config fields.

### Why do some bot-protected sites (Imperva, Fastly, strict Cloudflare/DataDome) still fail in `bs fetch`?

Certain sites enforce aggressive JavaScript fingerprinting, TLS/HTTP3 challenges, or interactive CAPTCHAs that Beast Search intentionally refuses to solve or bypass. In `v0.2.0`, `bs fetch` passes `44/61` (`72.13%`) bot-protected sites (`0/2` Imperva, `0/1` Fastly, `10/16` Cloudflare, `5/11` DataDome). For sites you own or are authorized to access, pass `--cdp-url` to your own browser or use an official API.

### How do I run `bs bench --smoke` or `bs config show` to diagnose setup issues?

Run `bs config show` to inspect active `config.toml` toggles, MCP mode, and `allow_local_roots`. Run `bs bench --smoke` (or `bs --version`) to verify startup health and local execution without hammering external sites.

### How do I keep CI/build setups working offline or with custom proxy/timeout settings?

Use `--json` and deterministic local commands (`bs local`, `bs audit` on local HTML, `bs skill-search` on local dirs/zips, `bs pkg --check-manifest`, `bs git --arch`) in offline CI, and configure standard `HTTP_PROXY`/`HTTPS_PROXY` environment variables or `config.toml` timeout settings for proxied runners. On Windows, ensure `%USERPROFILE%\.cargo\bin` or your npm global bin is on `PATH`.

---

## 17. How It Compares (Factual Open-Source Overview)

*Neutral, factual comparisons focused on runtime, API key requirements, binary footprint, and licensing.*

### How does Beast Search compare to Firecrawl?

Firecrawl provides a cloud API and Docker-based self-hosted stack for scraping and crawling with credit-based billing. Beast Search provides local URL-to-Markdown, bounded crawling, and `/llms.txt` mapping inside a single `26.647 MiB` Rust binary (`AGPL-3.0-only`) with zero API keys, zero Docker, and zero per-page metering.

### How does Beast Search compare to Tavily?

Tavily is a hosted search API built for AI agents with API-key authentication and tiered usage pricing. Beast Search runs concurrent zero-key meta-search with RRF fusion (`k=60`) and a 4-stage cited research router locally via CLI or MCP with no mandatory API key.

### How does Beast Search compare to Exa?

Exa offers neural/semantic search APIs tuned for LLMs via hosted keys. Beast Search focuses on zero-key local web search, docs, legal OA papers, and ultra-compact MCP routing (`discover` mode: `2` tools, `1,022` RPC chars, `-96.3%` vs `full`).

### How does Beast Search compare to Perplexity Deep Research?

Perplexity Deep Research uses hosted LLMs and cloud retrieval to synthesize multi-source reports. Beast Search provides a zero-LLM 4-stage pure-Rust research router (`ResearchIntent`, `FreshnessWindow`, corroboration scoring, `FallbackMeta`, inline `[1]..[N]` citations) that runs locally without LLM API bills.

### How does Beast Search compare to Crawl4AI or Playwright?

Crawl4AI and Playwright rely on Python/Node runtimes and headless Chromium instances (often hundreds of MiB of RAM per browser context). Beast Search uses BoringSSL TLS impersonation and an offline QuickJS-NG sandbox (`16 MiB` heap / `5 s` timeout), using `41.42 MiB` RSS during the 61-site bot benchmark.

### How does Beast Search compare to self-hosted SearXNG?

SearXNG is a strong self-hosted meta-search engine typically deployed via Docker and Python. Beast Search ships as a single static binary with built-in concurrent meta-search—no Docker required—and supports connecting your existing SearXNG instance via `BS_SEARXNG_URL`.

### How does Beast Search compare to Sherlock, Maigret, and Findomain?

Sherlock, Maigret, and Findomain are specialized Python/Rust OSINT tools typically installed and run separately. `bs hunter` bundles `480` handle signatures, `60` Wappalyzer-compatible tech fingerprints, passive CT subdomains, IANA RDAP, and TweetFeed IOC enrichment inside the same `bs` binary.

### How does Beast Search compare to DataForSEO or Ahrefs for keyword discovery?

DataForSEO and Ahrefs offer comprehensive commercial backlink databases and paid keyword APIs. Beast Search does not replace paid backlink indices; instead, `bs audit --keywords` delivers free 4-signal keyword discovery from public autocomplete engines, question clustering, Wikimedia REST pageviews, and H1–H3 heading gap analysis.

### How does Beast Search compare to Snyk Agent Scan, SkillSpector, or mcp-scanner?

Those tools provide commercial or ecosystem-specific agent security scanning. `bs skill-search` ships built into the CLI with zero-execution static checks (prompt injection, Unicode smuggling, MCP tool poisoning, exfil, typosquatting, SPDX), `0..=100` risk scoring, `file:line` evidence, and SHA-256 rug-pull `--pin` / `--verify-pin` verification.

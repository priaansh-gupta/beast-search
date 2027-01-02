# Changelog

All notable changes to Beast Search (`bs`) are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.5.5] - 2027-01-02

### Added
- **Color, Font & Design Grading, Auto-Fix & Heuristic Psychology:** Added `colors::grade` (WCAG 2.2 AA/AAA, APCA-W3 `|Lc|`, CVD Delta-E, 60-30-10 balance, halation/duplicate/neon/neutral checks, nearest-OKLCH WCAG auto-fix, heuristic psychology), `fonts::grade`, `design::grade`, and CLI/MCP wiring (`bs colors grade|psychology`, `bs fonts --grade|--psychology`, `bs design --grade`, and `bs_run` `colors`/`fonts`/`design`).
- **Public Contact & Reachability Discovery:** Added `bs-osint::contact` (E.164 normalization, RFC 9116 `security.txt`, `humans.txt`, passive MX provider classification incl. Null-MX, HTML/JSON-LD `mailto:`/`tel:`/`rel="me"`/`schema.org` extraction, unverified `pattern_guess` hints) and full RDAP contact roles (`registrant`/`administrative`/`technical`/`abuse`), wired into `bs hunter --contact` (with bounded DoH MX lookup) and MCP `osint` (`contact`/`reachability`).
- **Expanded Scientific Literature, openFDA & Bio-Data:** Added `PubMed`, `BioRxiv` (31-day guardrail), `MedRxiv`, and `ClinicalTrials.gov` APIv2 sources, deeper Europe PMC OA XML/PDF handling, `OpenFdaEndpoint` (`event`, `label`, `drugsfda`, `510k`, `ndc`), and `bs-social::bio` (PubChem, UniProt, ChEMBL, RCSB PDB).
- **Zero-Key Public APIs Catalog & Icon Helpers:** Added `catalog/public_apis_free.json` (50 curated zero-key HTTPS APIs, zero binary bloat) with `bs sources catalog --catalog public-apis`, plus `bs-dev::ui::icons` (`bs ui --icons`).
- **Motion DNA, Enriched Forms, Watch Selectors & News Recency:** Expanded `MotionDna` detection and `DESIGN.md` YAML serialization; enriched `extract_forms` (`<label for>`, `enctype`, `autocomplete`, constraints, `option_items`, `submit_buttons`) and wired MCP `extract` `preset`; wired `WatchSelector` ordered diff reports and MCP `watch` `mode: "price"`; added `window`/`days`/`since`/`until` to `NewsQuery` across CLI and MCP.
- **Smart BYO Auto-Discovery & Guardrails:** Added `ByoMode` (`Off | Fallback | Always`, zero-key-first default), `ByoResearchPolicy`, and `ByoResearchHook` in `bs-research`, secret-free `byo_sources` and `hooks` summaries in `bs status --json` and `bs_run(action="status")`, and `cache_hit` telemetry on MCP BYO executions.
- **8,000+ Automated Tests:** Expanded property-based (`proptest`) and matrix test suites across `bs-core`, `bs-extract`, `bs-dev`, `bs-osint`, `bs-social`, `bs-crawl`, `bs-jobs`, `bs-cli`, and `bs-local`.

### Changed
- **CI/Release Speedup & Fuzzing:** Switched `.github/workflows/ci.yml` to `--profile ci-release` (skipping duplicate release builds on tag / `chore(release):` commits); added `node -c mcpb/server/bs.js`, BOM-free UTF-8 SHA-256 writes, advisory CI check guard, and non-Linux `sccache` to `.github/workflows/release.yml`; rewired `fuzz/fuzz_targets/clearurls_regex.rs` to fuzz `bs_crawl::clearurls` and extended `money_parse.rs` for mismatched currencies.
- **BYO Catalog & Hooks:** Fixed `catalog/byo_presets.json` placeholders and added standard `body_template` entries; added idempotent hook config writers for `ClaudeCode`, `Codex`, and `OpenCode` in `install_mcp.rs`; prioritized explicit IDE payload keys over ambient env vars in `hook.rs`.

### Fixed
- **Security, OOM, Data Safety & Supply Chain:** Bumped `zbus` to `5.19.3` (`RUSTSEC-2026-0752`); hardened `PinnedResolver`/proxy/redirect SSRF checks (`(host, port)` pins, `strip_query_params`); bounded XLSX shared-string allocation and PDF `/FlateDecode` inflation; switched `sources_cli.rs`, `bench.rs`, `health.rs`, and `papers.rs` to `fs_atomic::atomic_write_bytes` with shared Windows lock retries (`5 | 32 | 33`); neutralized CSV formula injection after leading whitespace; fixed `clearurls` dot-boundary matching and 4 KiB queryless cap; fixed MCP `POST` BYO cache poisoning, fail-closed auth, `Basic` base64 encoding, `ApiKeyPath` encoding, non-caching of 4xx/5xx responses, and redirect secret scrubbing.
- **Panics, Parsing, Parity & Live Bugs:** Fixed UTF-8 slicing panics in `markdown.rs`, `rerank.rs`, `decompose.rs`, and `openapi.rs`; fixed `Retry-After` `i64` overflow and `robots.rs` UA/wildcard-block merging; fixed drive-relative Windows sensitive paths (`C:.env`); fixed arXiv exact ranking, retry/backoff, `<arxiv:doi>`, `normalize_doi` dedup, BibTeX escaping/key disambiguation, `https://`, and DOI routing; fixed WebVTT/SRT `-0.0`/dialogue/rolling-dedup bugs and multi-client InnerTube fallback; added `HarmonyScheme::Monochromatic`; fixed `"tokio spawn"` docs ranking; unified MCP `extract` `preset: "tables"` with CLI `fetch --preset tables`; added direct-URL metadata/RSS extraction in `bs media`; fixed `startups`/`legal`/`safety`/`fonts`/`academia` `ActionSpec` parity; implemented compact SARIF 2.1.0 output for `audit`; fixed `path_to_file_url` `#`/`?`/`%` relative encoding; added `text_only`/`max_chars`/`budget_tokens` kwargs to Python `BeastClient.fetch()`.

## [0.5.4] - 2027-01-02

### Fixed
- **CLI `--engines` Allowlist Filtering (`BUG-01`):** Threaded `--engines` from `bs search` through `MetaSearchEngine::search_with_engines` and `run_meta_search_filtered` so only requested engines are spawned. Disabled early web-engine quorum cutoffs when an allowlist is active, accounted for timed-out or unconfigured requested engines in `unresponsive_engines`, and returned a structured `INVALID_ENGINE` error (`exit_code: 2`) with `did_you_mean` suggestions for unknown engine names.
- **Flaky Windows CI PoW Timing Test (`BUG-02`):** Kept the strict `100 ms` SHA-256 PoW solve budget in release builds while allowing `1,000 ms` headroom under debug builds to prevent intermittent failures on loaded shared CI runners.

### Changed
- **CI Action Maintenance (`PR-20`):** Updated `mozilla-actions/sccache-action` from `v0.0.9` to `v0.0.11` in `.github/workflows/ci.yml`.

## [0.5.3] - 2027-01-01

### Added
- **Pure Safe-Rust YouTube & Multi-Media HTTP Pipeline:** Upgraded `YouTubeTranscript` with rich metadata (`title`, `author`, `description`, `duration_seconds`, `view_count`, `keywords`, `chapters`, `heat_markers`, `top_replayed` deep links, `thumbnail_urls`, `storyboard_url`, `gating_flags`), read-only InnerTube `player` fallback, automatic `oEmbed` fallback, and pure-Rust `parse_webvtt`, `parse_srt`, `dedup_rolling_segments`, `parse_podcast_rss`, and `fetch_media_oembed` helpers with zero local media binaries.
- **5 Zero-Key JSON Search Engines:** Added `marginalia`, `archive_org`, `stackexchange`, `wikidata`, and `openlibrary` adapters with independent `engine_family` IDs in family-aware RRF.
- **290 Live-Verified Zero-Key Sources:** Expanded `sources/*.toml` from 144 to 290 unique zero-key endpoints across all 12 packs (including OpenTape trading/crypto APIs, CourtListener, UK Find a Tender, USAspending, DBnomics, DEX Screener, GeckoTerminal, Stooq, French Enterprise Register, Nager.Date, HIBP k-anonymity, UK Police, Fraunhofer Energy-Charts, UK Carbon Intensity, CelesTrak, Launch Library 2, and Spaceflight News).
- **100 API-Key-Only BYO Presets & CLI Imports:** Added `catalog/byo_presets.json` (on-demand, zero binary bloat) and wired `bs source` alias, `bs source catalog` (local + GitHub Raw fallback), `bs source import`, `bs source import-json`, `bs source import-openapi`, `CustomSourceAuthMode::ApiKeyBody`/`ApiKeyPath`, and optional `content_type` for POST requests.
- **Magic Scraper Pure-Rust Modules & CLI Wiring:** Added `bs-extract::tables` (HTML `<table>`, JSON-LD lists, repeating card grids, CSV formula-injection neutralization, Markdown escaping), wired `bs fetch --preset tables` and `bs extract --mode tables`, and added `bs-crawl::drill` + 80+ language carousel-safe pagination detector (`links.rs`).

### Changed
- **CLI Ergonomics & Assets:** Bound lowercase `-v` alongside `-V`/`--version`, added `visible_alias = "source"` on `Commands::Sources`, and regenerated `assets/bs-features.png` (`1960x1101`) from `assets/bs-features.svg`.
- **Self-Healing & Error Envelopes:** Made `load_custom_doc` fail closed with `.bak` recovery hints, mapped HTTP `401/403`/`404`/`400`/`422`/`429` (honoring numeric and HTTP-date `Retry-After`)/`5xx` to structured `ErrorEnvelope` codes, and updated `SOURCES_SUBCOMMANDS`/`KNOWN_SUBCOMMANDS`.

### Fixed
- **MCP `bs_run` & Domain Handlers:** Removed stray `validate_youtube_url_host` checks from `run_media`, `run_papers`, `run_startups`, `run_social`, and `run_git`, guarded bare 11-letter search terms in `run_youtube` and CLI `bs youtube`, accounted for `wrap_overhead` before `max_chars`/`json_cap` compaction, and stripped duplicate `wrap_untrusted` in `exec_bs_run_batch` `steps:`.
- **Pagination, Subtitles & Source Packs:** Fixed UTF-8 char-boundary safety and closed sibling `</div>`/`</section>` carousel checks in `links.rs`, stopped `parse_srt` from corrupting dialogue commas, removed duplicate URLs from `sources/*.toml`, and fixed `format`/`kind` metadata on `ecb-eur-usd`, `spamhaus-edrop`, and `schneier-security-rss`.

## [0.5.2] - 2026-12-31

### Added
- **Active Hook Interception & IDE Wiring:** Added `HookMode` (`nudge` default, `redirect` hard-deny, `off`) via `BS_HOOK_MODE` and `BS_HOOK_BYPASS=1` opt-out in `bs hook`. Intercepts built-in web tools, competing web MCPs, and raw `curl`/`wget`/`Invoke-WebRequest`/`iwr` calls to public URLs while allowlisting `bs_run`, `bs`, local code tools, and localhost/private IPs. Wired `PreToolUse` in `hooks/hooks.json`, `beforeShellExecution`/`beforeMCPExecution` in Cursor (`~/.cursor/hooks.json`), and `BeforeTool` in Gemini (`~/.gemini/settings.json`).

### Changed
- **Unified Installer & Launcher Cache Discovery (`UPD-01`, `SDK-N1`):** Updated `npm/bin/bs.js`, `packaging/pypi-cli/beast_search_cli/__main__.py`, `mcpb/server/bs.js`, and all 4 SDKs (Rust, Python, TypeScript, Go) to discover the newest cached `v*` binary across `~/.cache/beast-search` and `%LOCALAPPDATA%\beast-search` on Windows. Updated `bs update` to detect managed package installs (Homebrew, Scoop, Winget, AUR, Docker) and report exact upgrade commands.
- **Docs, Badges & Assets (`DOC-N1`):** Updated `docs/install-mcp.md` (removed deprecated `--mode`/`--tools` flags) and `docs/hooks.md` (documented `HookMode`, `BS_HOOK_BYPASS=1`, and OpenCode). Removed the crate count badge from `README.md` and 19 `i18n/README/*.md` files, and standardized `assets/*.svg` version labels to `v0.5`.

### Fixed
- **CLI & Hooks (`CLI-04`, `CLI-06`, `CLI-N1`, `HOOK-01`):** Stripped JATS/XML tags and `O_ST_ABS`/`C_ST_ABS` markers from research/search snippets (`CLI-04`), preserved `<head>`, `<title>`, `<meta>`, `<style>`, `<script>`, and `<!doctype html>` under `bs fetch --format html --raw` (`CLI-06`), replaced the nonexistent `bs doctor` hint with `bs status` (`CLI-N1`), and stripped leading UTF-8 BOM bytes before parsing JSON in `bs hook` (`HOOK-01`).
- **MCP `bs_run` (`MCP-N1`..`MCP-N6`):** Mapped `query` to `target` for `docs` and `osint` (`MCP-N1`), validated YouTube hosts and stripped CLI-only flags from `youtube`/`doomscroll` warnings (`MCP-N2`), aligned `colors` and `git` help schemas (`MCP-N3`), rejected invalid `params_json` types for `fonts`, `git`, and `audit` (`MCP-N4`), updated `Fix:`/`retry_example` strings to valid `bs_run` JSON with canonical action names (`MCP-N5`), and added SSRF validation to `watch` (`MCP-N6`).
- **Security, Packaging & Release (`SEC-N1`, `VER-N1`, `REL-01`):** Added `.sha256` verification and atomic extraction to `mcpb/server/bs.js` (`SEC-N1`), synced `sdk/python/beast_search/__init__.py` `__version__` (`VER-N1`), and pinned `mcp-publisher` in `.github/workflows/release.yml` with curl retries (`REL-01`).

## [0.5.1] - 2026-12-31

### Fixed
This patch release fixes 36 bugs across setup, MCP, the CLI, and all 4 SDKs.

- **Platforms, Installer & Hooks (9 fixes):**
  - `opencode.json` now points to `rules/beast-search.md` instead of the removed `rules/AGENTS.md` (`PLT-01`).
  - Removed the old `Lean`/`Discover`/`Full`/`Custom` MCP picker from `bs install-mcp` interactive setup and stopped overwriting legacy `mcp_mode`/`enabled_tools` config keys (`PLT-02`).
  - `install-mcp` configs and CLI snippets now always emit `["mcp"]` without legacy `--mode`/`--tools` flags, printing a deprecation note on stderr only if a user passes `--mode` (`PLT-03`).
  - `write_antigravity_plugin` now embeds `skills/beast-search/SKILL.md` and all 7 `references/*.md` files directly, checks against symlinks, and cleans up old `hooks.json`, `rules/AGENTS.md`, and legacy skill folders (`PLT-04`).
  - `bs hook` auto-detection now recognizes OpenCode env vars and payload fields and returns `{"additionalContext": ...}` (`PLT-05`).
  - `bs update` now refreshes already-installed `beast-search` client configs without touching sibling entries, with `BS_UPDATE_NO_SYNC` opt-out (`PLT-06`).
  - Updated `.claude-plugin/plugin.json` and `.claude-plugin/marketplace.json` wording from "Zero-dependency Rust" to "Zero-key single-binary Rust" (`PLT-07`).
  - Updated `docs/install-mcp.md` and `docs/uninstall.md` to reflect `hooks/hooks.json`, `rules/beast-search.md`, and legacy marker cleanup (`PLT-08`).
  - Removed the `postinstall` banner script from `npm/package.json` so global installs stay quiet (`PLT-09`).
- **MCP `bs_run` (11 fixes):**
  - `skill_search` now accepts both `target` and `query` (`MCP-01`).
  - `visas` now accepts both `country` and `query` (`MCP-02`).
  - `git` `history_file` omits `?sha=` when no `git_ref` is given so GitHub uses the repo default branch, and `branch` is now an allowed `bs_run` parameter (`MCP-03`).
  - `osint`/`hunter` now accepts `action` as a fallback alias for `kind` (`MCP-04`).
  - `watch` now returns a clear `note` when `current_snapshot` is omitted and updates `help` docs to match (`MCP-05`).
  - `reddit` now rejects non-Reddit URLs with `INVALID_URL` before fetching (`MCP-06`).
  - `pkg` now accepts `query` as a fallback alias for `name` (`MCP-07`).
  - `papers` now truncates combined results to the global `limit` after merging sources (`MCP-08`).
  - `compact_action_schema` now reports accurate `number`, `integer`, and `boolean` types for `fonts` and `git` flags (`MCP-09`).
  - Updated `markets` and `shop` help examples to inputs that return real results (`MCP-10`).
  - Kept the empty `@` marker in redacted userinfo URL errors (like `http://@example.com/`) and updated old discover-mode hints to point to `bs_run(action="help")` (`MCP-11`).
- **CLI (8 fixes):**
  - `bs vuln --format sarif --json` and `bs vuln --sbom-file ... --json` now print one valid JSON `ErrorEnvelope` and exit 2 instead of two concatenated JSON objects (`CLI-01`, `CLI-02`).
  - Scoped `InvalidSubcommand` suggestions to the active parent command so `bs watch list --json` no longer suggests `bs git` (`CLI-03`).
  - Stripped inline JATS/XML/HTML tags and decoded basic XML entities in Crossref paper abstracts (`CLI-04`).
  - Switched Reddit fallback success diagnostics (Arctic Shift, PullPush, dork) from `source_error` to a new `fallback_used` informational kind (`CLI-05`).
  - `bs fetch --format html --raw` now keeps `<head>`, `<title>`, and `<script>` tags intact (`CLI-06`).
  - `bs auth set` now validates the platform name first and returns `UNSUPPORTED_PLATFORM` right away (`CLI-07`).
  - Clarified `bs markets [QUERY]` help text and empty-result warnings to state it filters the curated source registry (`CLI-08`).
- **SDKs (8 fixes):**
  - Rust `bs-sdk` `HookOptions` and `build_hook_args` now emit `--ide <ide>` and drop `--json` to match `bs hook --help` (`SDK-01`).
  - Rust `bs-sdk` `default_cache_dirs()` now checks `USERPROFILE` before `HOME` on Windows (`SDK-02`).
  - TypeScript `sdk/ts` `resolveBinary()` now checks `USERPROFILE` before `HOME`/`homedir()` on Windows (`SDK-03`).
  - Rust `bs-sdk` `StdProcessRunner::run` now enforces `req.timeout_ms`, killing the child process and returning a timeout error when exceeded (`SDK-04`).
  - Marked `SNAPSHOT_STALE` as retryable across TypeScript (`RETRYABLE_ERROR_CODES` / `isRetryable()`), Python, and Go SDKs to match Rust and MCP (`SDK-05`).
  - Re-exported missing Tier-2 option interfaces from `sdk/ts/src/index.ts` and made `news()` accept `query?: string` (`SDK-06`).
  - Added `branch`, `subpath`, `awesome`, and `limit` fields to Rust `bs-sdk` `GitOptions` (`SDK-07`).
  - Python `BeastTimeoutError` now sets `code="TIMEOUT"`, and `doomscroll("")` populates `error_envelope` (`SDK-08`).

## [0.5.0] - 2026-12-30

### Added
- **1-tool read-only MCP server (`bs_run`):** Consolidated MCP exposure to a single tool (`readOnlyHint: true`, `destructiveHint: false`, `idempotentHint: true`) routing **53** canonical read-only actions (`52` leaf `batch` actions, including **`markets`** as `#53`), strict JSON Schema compatibility, spill-file truncation hints, and self-healing `ErrorEnvelope`.
- **On-device intelligence (`local_runtime`):** Shipped pure safe-Rust **`static-embed`** semantic indexing (`~29 MiB` cached on disk, `~3.7 MiB` packed, SHA-256 integrity verification, detached `ed25519-dalek` manifest verification, `BS_OFFLINE=1` skip, zero cloud calls). Kept **`compact-extract`** honestly scoped as pure-Rust deterministic fallback (`compact_extract_ready: false`) using JSON-LD, hydration blobs, HTML tables, DOM density, and PDF/markup extractors.
- **New CLI & platform capabilities:** Added `bs status --json` (7-field `RuntimeAssetsStatus`), `bs auth` (fail-closed OS keyring with opt-in `chacha20poly1305` `auth.enc`), `bs hook` (native Rust lifecycle hooks), and `bs analytics` (`redb` local usage store + read-only `GET`-only stats).
- **Pure-Rust data & parser upgrades:** Added `10` real **`ruzstd`** Tier-A data packs (`636,640 B` / `15 MiB` cap), streaming `quick-xml`, `feed-rs`, `jaq-core`/`jaq-std`/`jaq-json` (AST-allowlisted sandbox), `dom_smoothie`, `pdf_oxide` (no C FFI), `grep-searcher`/`grep-regex`, and `serde-sarif` export.
- **Unified agent skill:** Consolidated `31` legacy skill folders into **`1` unified skill** (`skills/beast-search/SKILL.md`) with **`7` lazy-loaded references**.
- **Rust `1.101.0` & verification gates:** Upgraded workspace to **MSRV `1.101`** (Edition `2024`, `trim-paths = "object"` in `[profile.release]`), **`6,414` Rust tests (`+ 53` doc-tests) + `75` Go/Py/TS tests = `6,489` unique automated tests**, `cargo audit` **`0` vulnerabilities**, `cargo deny` exit `0`, and **`96` verified 14-column clone-ledger entries**.

### Changed
- **Workspace consolidation (`15` → `14` crates):** Merged `bs-news` into `bs-social::news` across all 14 pure-safe-Rust crates (`#![forbid(unsafe_code)]`).
- **Docs & metadata sync:** Updated root documentation, `docs/` (`68` guides), `llms*.txt`, and package metadata to `v0.5.0` and MSRV `1.101`. Removed user-facing MCP server `--mode`/`--tools` flags and `bs_config`.

### Security
- **Fail-closed `allow_local_roots = []`:** Enforced across every local-path MCP action (`local` incl. `props`/`scan`/`sessions`, `git` `ingest`/`diagram`/`wiki`, `skill_search` `{target, verify_pin}`, `pkg.manifest`, `colors.from_image`, and `design.lint`) with per-tool `batch` taint blocking.
- **Fail-closed OS keyring (`bs auth`):** Returns `KEYRING_UNAVAILABLE` when no OS keyring is available; plaintext fallback never occurs silently. Replaced hardcoded analytics salts with CSPRNG keys and redacted secrets in `Debug` output.

## [0.4.10] - 2026-12-28

### Fixed
- **Updater, grants & crawl/map:** Hardened updater archive extraction and cache-dir handling, fixed UTF-8 boundary slicing in `grants`, and tightened `crawl`/`map` URL filtering and error reporting.
- **News & provider reliability:** Fixed `news` feed parsing, classification, and fallback handling across configured sources.
- **Strict CLI flags & unified JSON errors:** Enforced strict CLI flag validation and emitted unified JSON error envelopes consistently across `--json` commands, including documenting `--wrap-untrusted` support on `search`, `fetch`, `shop`, and `deals`.
- **MCP parity & strict validation:** Enforced strict `limit` validation, consistent `ErrorEnvelope` responses, and `site_check` hardening in `bs-mcp`.
- **SDK parity (TypeScript, Python & Go):** Updated `extract` to use `--json-body` and aligned method/error parity across TypeScript, Python, and Go SDKs.

## [0.4.9] - 2026-12-27

### Fixed
- **SDK Windows shim & `cmd.exe` injection fix:** Hardened binary resolution and spawning across TypeScript, Python, and Go SDKs to avoid Windows npm shim / `cmd.exe` shell injection, and added Go `HasLimit` and `ErrorEnvelope.Code` support.
- **`site_check` & `hunter --site` security & DNSSEC:** Enforced SSRF validation and fixed `dnssec_enabled` detection across `site_check` and `hunter --site`.
- **Systematic `limit: 0` & global caps:** Short-circuited `limit: 0` immediately and enforced global result truncation caps across CLI, MCP, and `investors`.
- **HTML entity decoding:** Replaced sequential entity decoding with a single-pass HTML entity decoder and fixed `open-products-facts` `&quot;` decoding.
- **`crawl --json` error envelope:** Emitted a single structured error envelope on failure under `crawl --json`.
- **`git/ingest.rs` boundary & output cap:** Enforced subpath boundary checks and CLI output size caps in `git/ingest.rs`.
- **`academia` `urban_ipeds` gating:** Consistently gated `urban_ipeds` enrichment to US regions.
- **`news --source hashnode` classification:** Improved HTML/Cloudflare challenge detection and error classification for Hashnode feeds.
- **`batch` nested JSON:** Fixed handling of nested JSON payloads in `batch`.
- **`youtube` `media_sidecar` & caption redaction:** Fixed `media_sidecar` handling and redacted sensitive query parameters from caption URLs.
- **`sites.json` regex anchors:** Tightened regex anchors in `sites.json`.
- **`bs update` versioned cache dir:** Stored downloaded updates in a versioned cache directory (`~/.cache/beast-search/v0.4.9/`).

## [0.4.8] - 2026-12-27

### Fixed
- **TS SDK Windows shim resolution (BUG-01):** Resolve `PATHEXT` shims when spawning `bs` on Windows in `sdk/ts/src/client.ts`.
- **CLI `extract` & `fetch` (BUG-02, BUG-04):** Fix double-encoded JSON output in `extract --json` and improve invalid URL handling in `fetch`.
- **OSINT GitHub metadata (BUG-03):** Fix GitHub `og:title` regex matching in `bs-osint`.
- **Global `limit=0` short-circuit & truncation (BUG-05, BUG-06, BUG-07):** Short-circuit `limit: 0` immediately and truncate merged results globally across `bs-jobs` and `bs-social` (`academia`, `doomscroll`, `legal`, `media`, `music`, `news`, `patents`, `startups`).
- **SDK metadata sync (BUG-09):** Bump v0.4.8 metadata across Go, Python, and TypeScript SDKs.
- **Git clone, `shop`, CLI hints & `urban_ipeds` (BUG-08, BUG-10, BUG-12, BUG-13):** Use shallow single-branch `git clone` in `bs-dev`, decode HTML entities in `shop` commerce extraction, add exit-2 usage hints in CLI, and skip `urban_ipeds` enrichment for non-US regions in MCP.

## [0.4.7] - 2026-12-27

### Fixed
- **MCP `reddit`:** Allow empty `query` when `subreddit` is set (route to subreddit listing with fallback) and short-circuit `limit: 0` immediately (`elapsed_ms: 0`, `items: []`).
- **MCP `academia`:** Enforce normalized `region` filtering (e.g., `europe` → `eu`) on `uni` and `exchanges`.
- **MCP `safety`:** Accept `action: "food-score"` alongside `category` and validate unknown values with a clear error.
- **MCP `intent`:** Omit empty `url` and `snippet` fields under `text_only: true`.
- **MCP `pkg`:** Map `registry` → `ecosystem` and return a clear error listing valid options on unrecognized values.
- **CLI `reddit`, `x` & `communities`:** Short-circuit `reddit` `limit: 0` immediately (`elapsed_ms: 0`, `items: []`); return graceful `exit 0` with diagnostic warning on `bs x` timeout; deduplicate identical `bs communities` warnings with `(xN)` suffix.
- **CLI `dataset` & `academia scholarships`:** Truncate merged `bs dataset` results globally to `--limit`, and emit a warning when `bs academia scholarships` free-text query matches 0 static catalog items.

## [0.4.6] - 2026-12-27

### Fixed
- **Core, CLI & budget:** Added `extract --json` and `-` stdout support, optional values on `design --patterns` / `--lint`, `config show --json`, `update --check --json`, and `osint` alias for `hunter`; tightened core error handling, exit codes, and budget truncation behavior across CLI surfaces.
- **Git, npm, Crawl & Map:** Resolved edge cases in `git` metadata/history queries, `npm` package lookups, bounded `crawl` link/SSRF accounting, and `map` URL discovery.
- **Social, Media, News & Research:** Improved fallback handling, diagnostics, and output cleanliness across social, media, news, and deep research commands.
- **Jobs, Maps, Legal, Safety, Shop, Academia & MCP:** Added `maps --city`/`--lat`/`--lon` flags and fixed query routing, filtering, pagination, and schema parity across `jobs`, `maps`, `legal`, `safety`, `shop`, `academia`, and MCP tools.

## [0.4.5] - 2026-12-27

### Fixed
- **Core reliability, limits & CLI ergonomics:** Bounded `communities` deadlines, `--limit 0`, and `elapsed_ms` (removed dead `awesome-communities` 404); fixed `pkg react` (npm abbreviated metadata + 16 MiB cap) and `academia uni MIT` 4 MiB truncation; counted `crawl` SSRF `NonPublicAddress` as `blocked_requests`; added `git` compact default limits and `docs` npm README extraction; unshadowed global `--json` via `extract -j, --json-body`; made `design <URL>` optional for offline flags; added `batch` UTF-8 BOM stripping and shared 48-entry leaf-tool allowlist; supported `--limit 0` in `ui`/`fonts`/`apis`/`free`; and emitted Clap `rc=2` JSON error envelopes under `--json`.
- **Domain search & provider accuracy:** Added `jobs` word-boundary token matching (`rust`/`go`/`zzzzqqqq9999`) and HTML entity decoding; routed `maps <amenity> <city>` via Overpass + Nominatim bbox; added `deals` hardware query filter and empty warning; sanitized `legal` punctuation with EU-first `GDPR` prioritization; added `safety` bare vehicle make hint and mojibake normalization; added `academia scholarships --field` aliases; suppressed false `insta` `404`/`auth_required` warnings and rejected bare `TikTok` OG shells; added `news` `hashnode` empty/HTML guard and `lobsters` tag matching; normalized `music` Openverse keys, added MusicBrainz 503 hint, and labeled `bbc_sfx` search links.
- **MCP parity & social `--text-only`:** Added MCP parity for `vuln` CISA KEV plain-keyword fallback, `site_check` Cloudflare DoH `ImpersonateProfile::None` + graceful URLhaus `401`, `reddit` `r/...` normalization, dead schema param cleanup (`youtube.media_sidecar`, `git.anatomy`, `jobs.analyze`, `dataset.preview`), and CLI `--text-only` parity on social commands.
- **`bs youtube` direct URLs & redaction:** Resolved direct video, `/shorts/`, `/live/`, `youtu.be/`, `m.youtube.com/`, and `/post/` URLs directly via oEmbed / community post fetchers in CLI and MCP, warned when `search_youtube` returns 0 items, and redacted ephemeral signed query params (`signature`, `ei`, `expire`, `sparams`) from `--list-tracks` output.
- **`reddit` thread fallback:** Skipped bare base36 post IDs in thread handling and added PullPush archive fallback timeout handling.

## [0.4.4] - 2026-12-26

### Fixed
- **MCP Registry endpoint:** Updated `/v0/servers` → `/v0.1/servers` with a `>= 3`-char search guard and `limit`.
- **Centralized `USER_AGENT`:** Added `bs_core::USER_AGENT` and removed all hardcoded `beast-search/0.x` User-Agent strings.
- **Windows `bs update` lock (`os error 5`):** Used unique `<exe>.old.<pid>.<seq>` backup filenames, added opportunistic stale backup cleanup, and emitted a helpful error hint.
- **`bs colors` accuracy:** Fixed the `bs colors convert` HSL 100× scaling bug and synthesized a 5-color OKLCH harmony palette in `bs colors palette` for parseable color inputs (e.g. `#3b82f6`).
- **`bs jobs` HTML cleanup:** Decoded HTML entities before stripping tags in Greenhouse snippets so raw HTML no longer leaks.
- **`bs vuln` keyword routing:** Fixed bare-keyword HTTP 404 by routing non-advisory keywords (e.g. `openssl`) to CISA KEV keyword filtering with a warning.
- **`bs reddit` & social diagnostics:** Detected DDG bot-walls accurately instead of mislabeling as `auth_required`, tightened per-leg timeouts, rejected bare `"X"`/`"Twitter"`/`"Instagram"` OG shells, preserved partial public IG OG metadata with a warning, and returned structured diagnostics on direct LinkedIn/Facebook 404s.
- **YouTube community posts:** Added `/post/<id>` parsing (`backstagePostRenderer` / `backstagePostThreadRenderer`) wired into `bs youtube`.
- **CLI & MCP polish:** Added clear domain/URL hints for bare hostless names in `bs hunter --site`, fixed the `bs communities` feed URL (`/master/README.md`), added an Urban IPEDS `&limit=` truncation guard in `bs academia`, and warned on the default `"tls"` check in MCP `site_check`.
- **Sidecar spawn resilience:** Retried sidecar spawn on transient Linux `ETXTBSY`.

### Changed
- **Release automation:** Added `index-go-sdk` job to `.github/workflows/release.yml` to push `sdk/go/v*` tags and ping `proxy.golang.org` automatically on release.

## [0.4.3] - 2026-12-26

### Fixed
- **HTTP 4xx/5xx dead-branch sweep:** Audited and cleaned dead or non-viable HTTP status handling branches across providers so real upstream errors surface cleanly without masking failures.
- **Unified `--json` budget enforcement & error envelopes:** Unified `--json --max-chars` and `--budget-tokens` enforcement with valid tiny-budget JSON envelopes, and emitted structured JSON error envelopes when CLI commands fail under `--json`.
- **`bs git` reliability & latency:** Improved default-branch resolution, added bounded timeouts, short-circuited 404 responses, and applied a 5-minute cache.
- **`bs hunter <handle>` speed & accuracy:** Raised probe concurrency to `24` with a `4.5s` per-probe timeout and `15s` overall deadline, and classified HTTP `404` responses as `missing`.
- **`bs academia` fixes:** Moved `urban_ipeds` enrichment to run post-match with empty-result caching in `bs academia uni`, and fixed a bogus `--field` warning in `bs academia scholarships`.
- **Concurrency & deadlines (`bs map`, `bs dataset`):** Parallelized sitemap fetches in `bs map` with a `10s` deadline and seed-first ordering, and switched `bs dataset` to concurrent source fan-out.
- **`bs news` / `doomscroll`:** Handled nullable Lobsters response fields without deserialization failures.
- **`bs media`:** Added Chrome impersonation, `AIC-User-Agent`, and package-versioned `User-Agent` headers.
- **`bs-extract` quality:** Added space-aware `all_text_spaced()` extraction, tightened SERP selectors, and enabled full HTML entity decoding.
- **CLI polish (`bs startups`, `bs vuln`, `bs local`):** Fixed `bs startups` output formatting, deduplicated GHSA records in `bs vuln`, and stripped Windows verbatim `\\?\` path prefixes in `bs local`.

## [0.4.2] - 2026-12-26

### Fixed
- **MCP `vuln` & `site_check` (no stubs):** Replaced placeholder handlers in `bs-mcp` with live NVD 2.0, CISA KEV, FIRST EPSS, GHSA, and OSV vulnerability queries plus passive security-header, Cloudflare DoH (`MX`/`TXT`/`_dmarc`), and URLHaus `site_check` scoring. Also enriched CLI `bs vuln CVE-*` with CISA KEV and FIRST EPSS.
- **MCP Parity & Config (`47` default `full` tools + fail-closed `local` = `48` total):** Made bare `bs mcp` honor `config.toml`'s `mcp_mode` (explicit `--mode` still overrides), synced `AVAILABLE_TOOLS` and `TOOL_CATALOG` 1-to-1 with `bs-mcp`, wired `patents`, `legal`, and `facebook` (in `social`), raised `MAX_DISCOVER_LIMIT` to `50`, and added legacy tool-alias migration.
- **`bs investors` SEC EDGAR HTTP 403:** Added a compliant contact email to `SEC_EDGAR_USER_AGENT` with optional `BEAST_SEC_USER_AGENT` override so Form D/C lookups return live results.
- **`bs git` HTTP 429:** Switched GitHub archive downloads to `codeload.github.com` with `github.com/.../archive/` fallback, optional `GITHUB_TOKEN`/`GH_TOKEN`, `Retry-After` backoff, a 5-minute local cache, and `git clone --depth 1` fallback.
- **`bs local search` latency:** Wired persistent incremental Tantivy indexing (`(mtime, size)` manifest), pre-open binary extension skipping, parallel `std::thread::scope` extraction, non-stored `body_field` with on-demand snippets, fallback skip dirs (`target`, `node_modules`, etc.), and removed dead Windows `fsutil` spawns.
- **`bs legal` latency & endpoints:** Parallelized source queries via `JoinSet` (`8s` per-source timeout), replaced dead HUDOC RSS (`404`) with the live HUDOC JSON API (`/app/query/results`), and updated EUR-Lex SPARQL to Virtuoso `bif:contains` + date bounds with OJ RSS fallback.
- **Discovery quality & UX:**
  - `bs sponsors`: auto-probes OpenCollective and GitHub Sponsors on bare queries and adds ProPublica 990 token-similarity / grantmaker NTEE (`T*`) filtering.
  - `bs books`: adds `7s` per-source timeouts, title/author/subject relevance scoring, field-scoped Internet Archive queries, and honest OpenLibrary `open_access_only` drop warnings.
  - `bs safety`: adds `auto`/`all` fan-out across openFDA drug/food/device recalls, treats openFDA `404` (`No matches found!`) as empty `[]`, and safely quotes multi-word Lucene queries.
  - `bs academia`: expands scholarship search across `field`/`funding_type`/`origin_country` (`"all"` eligible), adds `--field` and separated `--host-country`/`--origin-country`, and parallelizes IPEDS university enrichment (`Semaphore(6)`, capped at top 5, `FileCache`).
  - `bs hunter`: auto-routes bare `@handle` and dot-less targets to `check_handle`, defaults `--ioc` limit to `50`, and routes JSON output through shared valid-JSON budget compaction (`print_json_or_pretty`).
- **Latency tuning & `bs research` router:** Added path-prefix scoping + concurrent seed links in `bs map`; bounded timeouts, PullPush hedging, and `Semaphore(2)` in `bs reddit` and `bs intent`; 1-wave dorks/ATS (`MAX_CONCURRENT_ATS=8`) in `bs jobs`; and wired `route_query` → `sources`, `fetch_pages` default for `depth >= 2`, `crossref`/`biorxiv`/`medrxiv`, and vertical adapters (`vuln`, `legal`, `safety`, `patents`, `youtube`, `docs`, `git`, `pkg`) in `bs-research`.
- **CI, Security & Hygiene:** Added root `deny.toml` (`AGPL-3.0-only` compatible allowlist, crates.io-only), switched `.github/dependabot.yml` to monthly grouped updates, added an npm CDN propagation poll loop to `.github/workflows/release.yml` (`mcp-registry`), and fixed the Linux flake in `bs-core::local_ai::mock_sidecar_enforces_output_size_limit`.

### Changed
- Renamed opt-in media sidecar flag to generic `--media-sidecar` and removed unused document-conversion optional feature alias in favor of pure-Rust extraction.
- Added `[profile.dev]` bloat guards (`incremental = false`, `[profile.dev.package."*"] debug = false`) in `Cargo.toml`.

## [0.4.1] - 2026-12-25

### Fixed & Changed
- **Dependencies:** Updated `tokio` from `1.54.2` to `1.55.0` (supersedes Dependabot PR `#18`).
- **Official MCP Registry:** Shortened `server.json` description to `95` characters to satisfy the `<= 100` character schema limit.
- **CI & Formatting:** Formatted `crates/bs-osint/src/sec/rules.rs` test fixtures (`cargo fmt --all -- --check` clean across all OSes).
- **Release Automation:** Added `pypi-cli` GitHub Actions environment so both `beast-search` (Python SDK) and `beast-search-cli` (Python launcher) publish automatically via PyPI Trusted Publishing.
- **Distribution Docs:** Updated install documentation for live **Homebrew** (`priaansh-gupta/homebrew-search`), **Scoop** (`priaansh-gupta/search-scoop`), **cargo-binstall**, **npm SDK** (`@priaansh-gupta/beast-search-sdk`), **PyPI**, **Go SDK** (`sdk/go/v0.4.1`), and **multi-arch Docker** (`linux/amd64`, `linux/arm64`).

## [0.4.0] - 2026-12-25

### Added
- **Jobs ATS Expansion (`bs jobs` / `bs-jobs`):** Added `120` dedicated pure-Rust ATS parsers plus `399` multi-board specs, `match_score` ranking, RFC 4180 CSV export with formula-injection neutralization, and curated tech job feed feed support.
- **Passive OSINT v2, `site_check` & `vuln` (`bs hunter` / `bs-osint`):** Added passive OSINT v2 enrichment, `site_check`, and `vuln` checks.
- **MCP 45-Tool Catalog (`bs-mcp`):** Added `site_check` and `vuln` to `full` mode (`43 -> 45` tools; `lean` = `2` and `discover` = `2` unchanged).
- **Watch Enhancements (`bs watch` / `bs-local`):** Added JSONPath/CSS selector targeting with a `16 MiB` state cap.
- **Git Anatomy (`bs git --anatomy`):** Added repository anatomy reporting.
- **Extract Enhancements (`bs extract`):** Expanded structured extraction capabilities.
- **Workflow Recipes:** Expanded `recipes/*.json` to `10` ready-to-run workflow presets.
- **Pure-Safe-Rust Workspace:** Expanded to `15` crates (`#![forbid(unsafe_code)]`, `918` passed / `0` failed / `0` ignored tests).

## [0.3.0] - 2026-12-24

### Added
- **Smart Categorized Research Orchestrator (`bs research`):** Added `--category` (`general`, `dev`, `academic`, `legal`, `safety`, `startup`, `commerce`, `travel`, `career`, `design`, `community`) and `--country` metadata routing in `crates/bs-research/src/router.rs`.
- **Global Consumer Safety (`bs safety`):** Expanded `sources/safety.toml` to 26 global sources across Americas, Europe, Asia, Oceania, Africa, and Global WHO with live RSS/Atom dispatch, `--country`, `--region`, `--list-sources`, and partial-failure resilience.
- **Lead Finder (`bs prospects`):** Added public-signal B2B/B2C company & community lead discovery (`sources/leads.toml`, 10 zero-key sources; zero personal email or LinkedIn scraping).
- **Legal & Finance Sources (`bs legal`):** Added `sources/legal.toml` (15 sources) and `sources/finance.toml` (11 macro sources).
- **Price & Page Watch (`bs-local::watch`):** Added atomic JSON `WatchStateStore` for price-drop, restock, and page-diff tracking.
- **Open Transit Helpers (`bs-social::maps`):** Added SBB, DB HAFAS, Valhalla, and OSRM open-transit helpers (`<= 1 req/s`).
- **IP-Safe Health & Replay Bench (`bs bench`):** Added disk-persisted engine circuit breaker (`engine_health.json`), `--delay-ms`, `--cooldown-aware`, `--max-queries`, `--engines`, `--record-dir`, and `--replay-dir`.
- **Batch Recipes, Fuzzing & Security CI:** Added 6 `BatchRequest` DAG presets in `recipes/*.json`, isolated `fuzz/` targets (`url_norm`, `ssrf_guard`, `money_parse`, `html_extract`), `extract_perf.rs` bench, and `.github/workflows/security-deep.yml`.
- **MCP 43-Tool Catalog (`bs-mcp`):** Added `prospects` and `safety` to `full` mode (`41 -> 43` tools; `lean` = `2` and `discover` = `2` unchanged).
- **SDKs & Visual Assets:** Bumped all 22 manifests and `Cargo.lock` to `0.3.0`; added `prospects`, `legal`, `safety`, `watch_*`, and `research` `--category`/`--country` wrappers across Rust, TypeScript, Python, and Go SDKs; refreshed `assets/bs-features.{json,svg,png}` to symmetrical `18 × 18` (`36` pills).

### Changed
- Renamed `Prospects` to **Lead Finder** and `Safety & Recalls` to **Consumer Safety** across the `18 × 18` feature matrix and docs.
- Removed standalone `bs events-calc` CLI subcommand (retained as internal `bs-social::events_calc` helper).

## [0.2.0] - 2026-12-22

### Added

#### Startups, Investors, Sponsors & Visas
- **Investors (`bs investors`):** Zero-key investor discovery (also `bs startups --mode investors`) with SEC EDGAR `Form D`/`Form C` (`110 ms` rate governor, contactable User-Agent), IARD/SEC AdviserInfo `Form ADV` links, OpenVC, Colaeb, FindFunding.vc, FishTank, NFX Signal, and fail-safe `investors` overlay ([guide](docs/investors.md)).
- **Sponsors (`bs sponsors`):** Public-signal sponsor discovery via OpenCollective GraphQL v2, GitHub Sponsors HTML, event JSON-LD, ProPublica Nonprofit Explorer v2 (`Form 990`), and press/CFP query builders, plus `bs startups --mode sponsors` delegation ([guide](docs/sponsors.md)).
- **Travel & Visas (`bs visas`):** Unified visa portal lookup across **15** official government jurisdictions (`US`, `GB` + GOV.UK live JSON, `CA`, `AU`, `EU`, `EE`, `ES`, `PT`, `DE`, `FR`, `AE`, `MY`, `JP`, `SG`, `IN`) and **8** visa types (`tourist`, `business`, `digital-nomad`, `startup`, `investor`, `work`, `student`, `transit`) with strict anti-spoofing official-domain guard and zero hardcoded stale fees ([guide](docs/visas.md)).
- **Startups Modes & Credits:** Extended `bs startups` with `--mode launches|funding|funded|launch|sponsors|investors` (including `CC BY 4.0` curated launch directories) and `bs free` startup credits (`CC BY 4.0` `curated startup credits catalog`).

#### Communities, Music, SFX & Media
- **Communities (`bs communities`):** Zero-key public community and event discovery across Discord, Threads, WhatsApp Channels, Reddit, Facebook Groups, X Communities/Lists, Lemmy, Matrix, Slack, and forums; excludes Turnstile-gated directories and private invite pools ([guide](docs/communities.md)).
- **Music, Lyrics, Radio & SFX (`bs music`):** Zero-key CC0/open backbone using MusicBrainz (`1.1 s` governor), Cover Art Archive, ListenBrainz, LRCLIB, Radio Browser, Wikidata, and Openverse Audio; added **`--kind sfx`** (BBC Sound Effects with explicit RemArc non-commercial warning, Mixkit/Pixabay discovery, Open Audio Search, and optional `FREESOUND_API_KEY`) ([guide](docs/music.md)).
- **Expanded Media, Captions & 258 Verified RSS Feeds:** Added `MediaKind::{Gif, Model3d}`, zero-key NASA, Met Museum CC0, Art Institute of Chicago IIIF, and Poly Haven CC0 sources; added `list_caption_tracks()` multi-language YouTube caption selection; expanded `news_feeds.json` from 196 to **258** live-verified RSS/Atom feeds with OPML 2.0 import.

#### Research, Academia & Read-Only File Intel
- **Dynamic 4-Stage Research Router (`bs-research/src/router.rs`):** Added `ResearchIntent`, `FreshnessWindow` (`24h`..`5y`) decay, `score_with_confidence` (RRF `k=60` + authority prior + cross-backend corroboration + `per_domain` cap), and `FallbackMeta` (`gaps`, `warnings`, `broadening_suggestions`).
- **Deep Research Engine Upgrades:** Added custom time-window parsing/filtering (`window.rs`), BM25F field-weighted passage scoring with `q-log` length normalization, MinHash near-duplicate filtering, MMR diversity reranking, and bounded 2-hop link expansion.
- **Expanded Academia (`bs academia`):** Added global university search/`--compare` with Wikidata public/private classification, scholarships (`.ics` export), entrance exams (`--live-dates`), exchange programs/regional registries (`bs academia exchanges`), **10** official student visa portals (`bs academia visa`), and legal open-access `--extract`/`--download` on `bs papers` and `bs books` ([guide](docs/academia.md)).
- **Read-Only File Intelligence (`bs-local::intel`):** Added `--props` (SHA-256 + magic-byte MIME spoof detection), `--all-drives`, `--list-archive` (`.zip`/`.tar`/`.tar.gz`), size-bucketed `--duplicates`, pure-Rust `--scan` threat/YARA-like rules + git status badge + local AV scanner existence check, and double-confirm safety structs.

#### Shopping, Deals & Coupons
- **Shopping & Product Lookup (`bs shop`):** Zero-key product search and barcode lookup across Open Food/Products/Beauty/Pet Food Facts, Open Prices, Wikidata `wdt:P3962`, optional `UPCITEMDB_KEY`, cached Frankfurter FX (`24h` TTL), deterministic flight/train comparison deep links (`source_type: "comparison_link"`), and honest `blocked_waf`/`captcha_required` diagnostics for gated marketplaces (`amazon.*`, `walmart.com`, `target.com`, `ebay.*`, `flipkart.com`, `aliexpress.com`, `shopping.google.com`) ([guide](docs/shop.md)).
- **Deals & Coupons (`bs deals`):** Zero-key deals via CheapShark (preserving required `cheapshark.com/redirect?dealID=...` links), OzBargain/DealNews RSS, first-party `/deals`/`/offers`/`/student-discount`/`/sales` URLs, Reddit deal subreddit suggestions, strict SEO coupon-farm blocklist (`BLOCKED_COUPON_FARM_DOMAINS`), `VerifiedStatus` provenance (`MerchantOfficial|CommunityReported|ExpiredReported|Unverified`), and mandatory `DEAL_DISCLAIMER` (never claims checkout validity) ([guide](docs/deals.md)).
- **Pure-Rust Commerce Engine (`bs-extract::commerce`):** Fixed-point `Money` (zero `f64` drift, checked integer arithmetic, 0-decimal currency rounding), landed/unit pricing, `New` ahead of `Refurbished`/`Used`/`Unknown` condition isolation, JSON-LD `Product`/`Offer`/`AggregateOffer`, Shopify `/products.json`, and WooCommerce Store API extractors.

#### MCP Server, Context Hygiene & Developer Experience
- **MCP 41-Tool Catalog & Progressive Discovery (`bs-mcp`):** Expanded `full` to **41** tools (`shop`, `deals`, `investors`, `visas`, `communities`, `music`, `sponsors`, extended `academia`), added `--mode discover` (`search_tools` + `call_tool`, `1,022` RPC chars, `-96.3%` vs `full`), `--compact-schemas` (`12,952` RPC chars, `-49.7%`), stateless MCP `2026-07-28` `server/discover`, `ttlMs` + `cacheScope: "public"`, spill-file truncation hints, and self-healing `ErrorEnvelope` on `isError: true`. `--mode lean` remains compact (`1,033` RPC chars, `2` tools).
- **Global Output Compaction & Batch Projection:** Added opt-in `--text-only`, `--max-chars`, `--budget-tokens`, and `--wrap-untrusted` (`bs_core::compact`) with UTF-8/fence-safe truncation, prompt-injection delimiter neutralization, and dot-path `select` field projection on `bs batch` DAGs.
- **31 Focused Skills, 56 Guides & Custom Overlays:** Added focused `skills/*/SKILL.md` directories (**31** total, `description <= 16` words), **56** feature guides under `docs/` (incl. `shop.md` and `deals.md`), **14 fail-safe `sources/` overlays** (`bs config sources`), thin `AGENTS.md`/`CLAUDE.md`/`.cursor/rules/beast-search.mdc`, and `testdata/` test-fixture convention.
<!-- sanitize:comparison-start -->
- **Interactive `bs uninstall`, Dynamic `bs install` & Plugin Bundle:** Added surgical `bs uninstall` (preserving sibling MCP servers), smart installed-only `bs install` TUI, and native plugin manifests across Antigravity, Claude Code, Claude Desktop, OpenAI Codex, Cursor, OpenCode, VS Code Copilot, and Gemini CLI.
<!-- sanitize:comparison-end -->
- **Skill Security & Rug-Pull Pinning (`bs skill-search`):** Added discovery (`skills.sh`, GitHub, MCP Registry) with 100% static prompt-injection, Unicode smuggling, exfil, exec, MCP-poisoning, typosquatting, and SPDX checks plus SHA-256 `--pin` / `--verify-pin`.
- **Fonts, Colors, Design, Docs, Pkg, APIs, Free, Git & Audit (`bs-dev`):** Added Fontsource **`1,700+`** catalog + `--scale`/`--hygiene`; pure-Rust PNG palette extraction (`--from-image`), `--combos`, `--shadcn`; `DESIGN.md` `--lint`, spec merger, `--export dtcg|css|tailwind`, `--patterns`, `--breakpoints`; `apis --check` live HTTP/TLS probe; `free --stack`/`--compare`; `docs --llms`/`--diff`/`--stackoverflow`; `pkg --latest`/`--check-manifest`/`--upgrade-plan`; `git --arch` Personalized PageRank map & `--advise` ADR/capacity advisor; 4-signal zero-key `audit --keywords` & static HTML `--a11y`.
- **Fetch, Search, Crawl, OSINT & Core Primitives:** Added coherent TLS/header/UA persona engine, `BlockKind`, AIMD backoff, Wayback CDX helper, `fetch --preset`, `maps --preset`, native SHA-256 Anubis PoW solver, Soft-429/SPA detection, `docs_bin.rs`, Markdown content negotiation, CSS pruning, `@eN` refs, tracker scrubbing, wildcard domain matching, `similar.rs`, `TtlLruCache`, bounded atomic `FileCache`, and OSINT confidence/pivot/favicon/soft-404 analysis.
- **Governance & Licensing:** Relicensed workspace, manifests, and plugin metadata to **`AGPL-3.0-only`** with Commercial Dual License option documented in [`CLA.md`](CLA.md).
- **Optional Local AI Sidecar Hooks:** Added off-by-default **Vision, OCR & Embeddings** trait interfaces in `crates/bs-core/src/local_ai.rs` (zero bundled weights, zero C FFI, pure-Rust fallback).
- **Brand Graphics:** Refreshed `assets/bs-banner.svg`, `assets/bs-architecture.svg` (14 crates + optional sidecar hooks), `assets/bs-bench.svg`, `assets/bs-bench-stacked.svg`, and consolidated `assets/bs-features.{json,svg}` to **32** bold Rusty-themed capsules (`16/16`).

### Fixed
- **CLI Polish:** Fixed `bs media --source iconify --limit N` (and Openverse/Wikimedia/IA) to truncate strictly to `N`. Made positional query/target optional on `bs news --source forexfactory` and `bs hunter --ioc`.
- **Security & Bounds Hardening:** Capped `bs update` tar/zip extraction (`128 MiB`) and `.sha256` downloads (`16 KiB`), validated release tags strictly, switched staging to atomic `.bs-update.<pid>.<seq>.tmp` with `sync_all()`, blocked cross-domain/bare-TLD `Set-Cookie` poisoning, escaped TOML basic strings in Codex config writes, defaulted loopback HTTP MCP `Host` validation, refused symlinked dirs in `bs uninstall`, capped user regex compilation (`1 MiB`), hardened `bs-local` against symlink loops/ADS/TOCTOU, replaced line-split CSV parsing with RFC-4180 parsers, clamped QuickJS-NG limits, fixed truncated zlib `FDICT` slice panic in `colors/palette_extract.rs`, unified webhook IP checks onto `bs_core::ssrf::is_public_ip`, added `16 MiB` zip cap and traversal rejection in `skill_search`, bounded PDF `stream..endstream` loops in `docs_bin.rs`, and restricted `fetch_llms_first` joining to `http`/`https`.
- **Host-Native Optional BYOK Redaction:** Added optional `required: false` masked credential declarations in `mcpb/manifest.json`, `.claude-plugin/plugin.json`, and `.cursor-plugin/plugin.json`; redacted secrets in `Debug` logs and neutralized unset `${...}` templates.
- **Dev Build Hygiene:** Added `[profile.dev] debug = "line-tables-only"` to keep Windows `target\debug\` compact.

## [0.1.9] - 2026-12-19

### Added
- **Forex Factory Economic Calendar (`bs news` / `bs-social`):** Added `NewsSource::ForexFactory` (`--source forexfactory`, `--topic finance`, `--currency`, `--impact`) fetching live weekly macro events from `nfs.faireconomy.media` with zero API keys required.
- **Threat-Intel IOC Mode (`bs hunter` / `bs-osint`):** Added zero-key TweetFeed v1 IOC lookup and checking (`--ioc`, `--ioc-window today|week|month|year`, `--ioc-type`, `--check-url`, `--check-ip`, `--check-hash`).
- **TTL File Cache & Demand Scoring (`bs doomscroll`, `bs intent` / `bs-social`):** Added atomic local TTL file caching (`DEFAULT_CACHE_TTL = 900s`) and `DemandSummary` engagement metrics.
- **Reddit & X Polish (`bs reddit`, `bs x` / `bs-social`):** Added PullPush canonical normalized URL crosspost deduplication, Arctic Shift `post` / `user-posts` / `user-comments` lookups, and `--text-only` payload trimming.
- **Legal Open-Access Books (`bs books` / `bs-social`):** Added zero-key search across Open Library, Internet Archive, DOAB, OpenStax/LibreTexts, Gutendex, and Google Books (`filter=free-ebooks`).
- **Expanded Media Search (`bs media` / `bs-social`):** Added Wikimedia Commons, Internet Archive, and Iconify (200k+ SVG icons) alongside Openverse.
- **UI Library, Theme & CRO Catalog (`bs ui`, `bs audit --cro` / `bs-dev`):** Added **156** UI libraries (**782** entries), **50** theme presets, and **23** CRO/psychology frameworks.
- **Open-Source Font Catalog (`bs fonts` / `bs-dev`):** Added **113** curated open-source fonts with CDN/CSS/Tailwind snippets and pairings.
- **Pure-Rust Color Engine (`bs colors` / `bs-dev`):** Added `convert`, `contrast` (WCAG 2.1 AA/AAA), `diff`, `harmony`, `mix`, `lightness`, and **20** built-in palettes.
- **Curated Public APIs (`bs apis` / `bs-dev`):** Added **125** curated public APIs across **30** categories plus APIs.guru helper.
- **Developer Free Tiers (`bs free` / `bs-dev`):** Added **84** free-tier items across `dev`, `students`, `startups`, `opensource`, and `designers`.
- **21 Focused `/` Command Skills (`skills/`):** Added standalone slash-command skill directories.
- **Accessibility Statement (`ACCESSIBILITY.md`):** Added community accessibility statement.

### Changed
- **Smart Input Auto-Resolution (`bs-cli`, `bs-mcp`):** Extended `resolve.rs` to auto-resolve slugs, URLs, and handles for `git`, `docs`, `reddit`, and `x`.
- **Interactive Banner (`bs-cli`):** Replaced the slanted ASCII banner in `bs shell` with a flat block-letter `BEAST SEARCH` banner.
- **MCP Tool Expansion (`bs-mcp`):** Added `books`, `ui`, `fonts`, `colors`, `apis`, and `free` (plus `hunter` alias) to `--mode full` (**32** tools).

## [0.1.8] - 2026-12-19

### Added
- **Expanded Handle Hunter (`bs hunter` / `bs-osint`):** Promoted **`bs hunter`** as the primary command (`bs osint` kept as alias) and expanded `crates/bs-osint/data/sites.json` from **50** to **480** deduplicated declarative site signatures.

### Changed
- **Feature Matrix & Docs:** Simplified feature labels and refreshed `assets/bs-features.{json,svg}`.

## [0.1.7] - 2026-12-19

### Added
- **Zero-Key Patents (`bs patents`):** Google Patents public `/xhr/query` JSON search with domain-validated dork fallback.
- **Global + Local Country News (`bs news`):** **196** direct RSS news channels across **32** countries + `GLOBAL` plus Google News RSS.
- **LinkedIn Guest Jobs (`bs-jobs`):** Zero-key, zero-cookie Tier 2 adapter for LinkedIn public guest job search.
- **Expanded ATS Employer Registry (`bs-jobs`):** Expanded `ats_companies.json` from **125** to **533** verified employers across 10 ATS platforms.
- **Smart Keyword-to-URL Auto-Resolution (`bs-cli`):** Shared `resolve_target_url` helper across `map`, `design`, `audit`, `fetch`, and `crawl`.
- **Facebook + Optional Session/CDP Support (`bs-social`, `bs-cli`):** Added `bs facebook`, Instagram `web_profile_info` probe, X syndication fallback, opt-in `--cookie-file` / `--cdp-url`, and `BS_SEARXNG_URL`.

### Fixed
- **Reddit Zero-Key Access (`bs-social`):** Added PullPush global search and Arctic Shift support with crosspost deduplication.
- **Strict `site:` Filtering (`bs-search`, `bs-jobs`, `bs-social`):** Added post-fetch `site:` enforcement and `lite.duckduckgo.com/lite/` POST fallback.
- **Data.gov Catalog API v4 (`bs-dev`):** Migrated retired CKAN v3 to `api.gsa.gov/technology/datagov/v4/search`.
- **OSINT CT Subdomain Fallbacks (`bs-osint`):** Added `crt.sh` retry with cascade to CertSpotter and HackerTarget.
- **2 MiB Truncation & Schema Fixes (`bs-jobs`, `bs-social`):** Raised `max_bytes` to `16 MiB` for large boards and YC `all.json`.
- **Academic Papers (`bs-social`):** Added DOI/title deduplication and Semantic Scholar `429` retry.
- **Duplicate Social Warnings (`bs-cli`):** Stopped echoing warnings to both `stderr` and `stdout` when empty.

## [0.1.6] - 2026-12-18

### Added
- **Deep Research Engine (`bs-research` / `bs research`):** Zero-LLM 5-angle decomposition, depth `1..=3`, RRF fusion, Okapi BM25 passage compression, `[1]..[N]` citations, and conflict detection.
- **3-Tier Job Search Engine (`bs-jobs` / `bs jobs`):** **125** employers across 10 ATS platforms, 7 live feeds, and 109 regional/global job boards.
- **OSINT & Domain Pivot Engine (`bs-osint` / `bs osint`):** 50 handle signatures, 60 Wappalyzer-compatible fingerprints, RDAP, and `crt.sh` CT subdomains.
- **Developer Docs, Datasets & Packages (`bs-dev`):** `docs` (6 ecosystems), `dataset` (6 zero-key sources), and `pkg` (12 registries, 9 manifests, OSV advisories).
- **Live Smoke Check (`bs bench --smoke`):** End-to-end live PASS/WARN/FAIL smoke runner.

### Fixed
- Added Reddit 3-step fallback, FxTwitter lookup, `bs intent --days`, empty-roots warning on `bs local`, and CSS extraction improvements on `bs design`.

## [0.1.5] - 2026-12-18

### Added
- Persistent `config.toml` & multi-select TUI (`bs config`), 3-tier MCP (`lean`/`full`/`custom`), parallel `bs batch` DAGs, `bs-social`, `bs-dev`, `bs-local`, Rusty brand assets, and dynamic `assets/bs-features.svg`.

## [0.1.4] - 2026-12-17

### Added
- Smart `PruneMode::Balanced` default on `bs fetch`, `--outline`, `--no-links`, `--max-chars`, `Accept: text/markdown` negotiation, `bs map`, `search_batch`, and automated release-notes extraction.

## [0.1.3] - 2026-12-10

### Added
- Interactive TTY mode (`bs shell`), interactive `bs install-mcp` wizard, and `zip` `9.x` security upgrade.

## [0.1.2] - 2026-12-10

### Added
<!-- sanitize:comparison-start -->
- `bs update` SHA-256 verified self-update and Claude Desktop `.mcpb` manifest.
<!-- sanitize:comparison-end -->

## [0.1.1] - 2026-12-10

### Added
- Community health files, cross-IDE `SKILL.md` package, native plugin manifests, `server.json`, GHCR/Docker Hub publishing, and Rust MSRV `1.98`.

## [0.1.0] - 2026-12-08

### Added
- Initial public release of Beast Search (`bs`), a 7-crate Rust workspace with `#![forbid(unsafe_code)]`, concurrent meta-search, stealth fetch, QuickJS-NG sandbox, HTML-to-Markdown extraction, bounded crawling, and lean/full MCP server.

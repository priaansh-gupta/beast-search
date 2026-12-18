# Changelog

All notable changes to Beast Search (`bs`) are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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

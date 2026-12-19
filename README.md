<p align="center">
  <img src="assets/bs-banner.svg" alt="Beast Search (bs) - Zero-key Rust web search, stealth fetch, deep research, jobs, OSINT, and MCP server" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 unsafe blocks" />
  <a href="FEATURES.md"><img src="https://img.shields.io/badge/docs-FEATURES-c7964d.svg" alt="Features Reference" /></a>
  <a href="INSTALLATION.md"><img src="https://img.shields.io/badge/docs-INSTALLATION-839794.svg" alt="Installation Guide" /></a>
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-839794.svg" alt="License: MIT OR Apache-2.0" /></a>
</p>

# Beast Search (`bs`)

**Beast Search (`bs`)** is a single-binary Rust search, fetch, research, and MCP server with **zero API keys required by default** and zero Python, Node.js, Deno, or Docker runtime dependencies. Run it from your terminal, connect it to your coding agent over MCP, or embed any of its 13 pure-Rust crates.

One install gives you web meta-search, stealth Markdown fetching, bounded-memory crawling, zero-LLM deep research dossiers, 3-tier job search, OSINT and domain pivoting, developer docs, dataset, and package lookup, news and social signals, Git repository analysis, design token extraction, SEO, GEO & AEO audits, cross-platform local file and AI session search, and multi-step batch DAGs.

- **Zero API Keys by Default:** Works right after install across 6 web search engines + Wikipedia with Reciprocal Rank Fusion (`k=60`). No signups or key rotation.
- **Built for AI Context Budgets:** Default `--mode lean` exposes `search` and `fetch` in **under 1,100 characters**. Switch to `--mode full` for all **32** remote tools (`33` with `local`) and `batch` DAG execution, or pick an exact subset with `--mode custom`.
- **Browserless Stealth Fetching:** Uses BoringSSL TLS impersonation (`safari`, `chrome`, `firefox`, `edge`, `random`) plus an isolated **QuickJS-NG** sandbox (`16 MiB` heap / `5s` timeout, native `sha2` WebCrypto) to handle bot interstitials without launching Chromium.
- **Memory-Safe & Fast:** Compiles all 13 crates with `#![forbid(unsafe_code)]`. Baseline `bs_5000` extraction runs in **0.6316 ms**, and Peak RSS measured **18.54 MiB** under 4-way concurrent MCP stress.

See **[`FEATURES.md`](FEATURES.md)** for the full catalog of every CLI command, flag, alias, ATS/board count, OSINT rule count, ecosystem, and MCP tier.

---

## Feature Matrix

<p align="center">
  <img src="assets/bs-features.svg" alt="Beast Search (bs) feature ecosystem diagram" width="100%" />
</p>

| Category | Commands / Tools | Highlights |
| :--- | :--- | :--- |
| **Web & Crawling** | `search`, `search-batch`, `fetch`, `extract`, `crawl`, `map` | 6 engines + Wikipedia (`k=60` RRF), BoringSSL TLS, QuickJS-NG sandbox, `redb` spill crawling |
| **Deep Research** | `research` | Zero-LLM 5-angle decomposition, `per_domain = 2` cap, BM25 compression (`1,000`-char chunks), `[1]..[N]` citations, conflict & staleness detection |
| **Job Search** | `jobs` | **533** employers / **10** ATS platforms, **7** live zero-key feeds, **109** regional/global job boards, LinkedIn dual-listed, salary & remote normalization |
| **Domain, Handles & IOCs** | `hunter` (`osint`) | **480** handle site signatures, **60** Wappalyzer-compatible tech fingerprints, IANA RDAP, CT subdomains, TweetFeed v1 IOC lookup & checks |
| **Docs, Books, APIs & Packages** | `docs`, `dataset`, `pkg`, `books`, `apis`, `free` | **6** doc ecosystems, **6** dataset sources, **12** package registries + OSV, legal open-access books, **125** curated APIs, **84** free tiers |
| **Social, News & Media** | `news`, `reddit`, `youtube`, `doomscroll`, `intent`, `media`, `papers`, `patents`, `startups`, `maps`, `x`, `linkedin`, `insta`, `facebook`, `tiktok` | Forex Factory economic calendar, PullPush/Arctic Shift + `--text-only`, TTL cache + demand scoring, Wikimedia/IA/Iconify media |
| **Repo, UI, Fonts, Colors & Audits** | `git`, `design`, `ui`, `fonts`, `colors`, `audit` (`seo`) | Repo ingest/Mermaid/wiki; `DESIGN.md` tokens; **156** UI libs (**782** entries), **50** themes, **23** CRO frameworks; **113** fonts; OKLCH color math; SEO/GEO/AEO/CRO audit |
| **File Search** | `local` | OS fast paths (`mdfind`, `plocate`, Windows NTFS probe), `ignore`/`nucleo`/`tantivy`/`notify`, **9** AI session providers |
| **Automation & Ops** | `batch`, `config`, `install-mcp`, `mcp`, `update`, `bench`, `shell` | 32-step DAG runner, 3-tier MCP (`lean`/`full`/`custom`), 10-IDE TUI, `bs bench --smoke` |

---

## Quick Examples

```bash
# Search the web (zero API keys)
bs search "rust async traits" --limit 5

# Fetch a page as clean Markdown
bs fetch https://example.com --format md

# Deep research dossier with numbered citations and conflict checks
bs research "rust vs go concurrency benchmarks" --depth 2 --budget-tokens 6000

# Job search across 10 ATS platforms, 7 live feeds, and 109 regional boards
bs jobs "rust engineer" --remote --limit 10

# OSINT handle, RDAP, subdomain, and tech-stack pivot
bs osint --domain example.com --json

# Live documentation, open datasets, and package + OSV advisory scans
bs docs tokio --topic "spawn" --limit 5
bs dataset "climate time series" --limit 5
bs pkg --manifest Cargo.lock --advisories

# Social, news, papers, maps, design tokens, audits, and local search
bs reddit "rust" --limit 5
bs papers "speculative decoding" --limit 5
bs design https://example.com --json
bs audit https://example.com --keywords
bs local "Cargo.toml" --root .
```

---

## Quick Install & 1-Click MCP Setup

See **[`INSTALLATION.md`](INSTALLATION.md)** for prebuilt static binaries (Linux `musl`, macOS, Windows), SHA-256 verification, source build dependencies, and Streamable HTTP options.

### 1. Install `bs`

```bash
# Run immediately via npx (requires Node.js >= 18, no Rust toolchain needed)
npx -y @priaansh-gupta/beast-search --help

# Install from crates.io (Rust 1.98+)
cargo install bs-cli

# Or run the minimal container from GHCR
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Connect Your AI Coding IDE

Native manifests ship alongside [`skills/beast-search/SKILL.md`](skills/beast-search/SKILL.md) and [`.mcp.json`](.mcp.json):

| IDE / Agent | Manifest | Setup Command |
| :--- | :--- | :--- |
| **Claude Code** | [`.claude-plugin/plugin.json`](.claude-plugin/plugin.json) + [`.mcp.json`](.mcp.json) | `/plugin marketplace add priaansh-gupta/beast-search` then `/plugin install beast-search@beast-search` |
| **Google Antigravity** | [`plugin.json`](plugin.json) + [`mcp_config.json`](mcp_config.json) | `bs install-mcp --client antigravity` (or `--client gemini`) |
| **OpenAI Codex CLI** | [`.codex-plugin/plugin.json`](.codex-plugin/plugin.json) | `bs install-mcp --client codex` |
| **Cursor** | [`.cursor-plugin/plugin.json`](.cursor-plugin/plugin.json) | `bs install-mcp --client cursor` |
| **Gemini CLI** | [`gemini-extension.json`](gemini-extension.json) | `gemini extensions install https://github.com/priaansh-gupta/beast-search` |
| **Claude Desktop, VS Code, Windsurf, Cline, Zed, OpenCode** | `SKILL.md` + standard MCP | `bs install-mcp` (interactive multi-select wizard) |

Manage modes, custom tool lists, or local roots anytime with `bs config`:

```bash
bs config                                   # Interactive checkbox editor
bs config show                              # Print active configuration (alias for --show)
bs config --mode custom --tools search,fetch,research,jobs,osint
bs config set allow_local_roots /path/to/repo
bs install-mcp --dry-run                    # Preview config edits without writing
```

<details>
<summary><strong>Manual MCP Config Snippets (JSON & TOML)</strong></summary>

**Claude Desktop, Claude Code, Antigravity, Cursor, Windsurf, Cline, Kiro:**

```json
{
  "mcpServers": {
    "beast-search": {
      "command": "npx",
      "args": ["-y", "@priaansh-gupta/beast-search", "mcp"]
    }
  }
}
```

**VS Code Copilot (`.vscode/mcp.json` or user `mcp.json`):**

```json
{
  "servers": {
    "beast-search": {
      "command": "npx",
      "args": ["-y", "@priaansh-gupta/beast-search", "mcp"]
    }
  }
}
```

**OpenAI Codex CLI (`~/.codex/config.toml`):**

```toml
[mcp_servers.beast-search]
command = "npx"
args = ["-y", "@priaansh-gupta/beast-search", "mcp"]
```

**OpenCode (`opencode.json`):**

```json
{
  "mcp": {
    "beast-search": {
      "type": "local",
      "command": ["npx", "-y", "@priaansh-gupta/beast-search", "mcp"]
    }
  }
}
```

Add `"--mode", "full"` or `"--mode", "custom", "--tools", "search,fetch,research"` to `args`. For Streamable HTTP instead of `stdio`:

```bash
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

</details>

---

## Common Commands

All commands accept `--json`. Full flag list: [`FEATURES.md`](FEATURES.md).

```bash
# Web search, stealth fetch, extraction & crawl
bs search "rust async traits" --limit 5
bs fetch https://example.com/ --outline --no-links --max-chars 6000
bs extract get https://example.com/ article.md --css-selector "article"
bs crawl https://example.com/ --depth 2 --max-pages 200 --robots --out corpus.jsonl
bs map https://example.com/ --limit 100 --json

# New in v0.1.9: Forex Factory, IOCs, open-access books, UI/fonts/colors, APIs & free tiers
bs news --source forexfactory --currency USD --impact high --json
bs hunter --ioc --ioc-window today --ioc-type url --json
bs books "distributed systems" --json
bs ui "table" --json
bs fonts "inter" --json
bs colors contrast "#111111" "#ffffff" --json
bs apis "weather" --json
bs free --category dev --json
bs audit https://example.com/ --cro --json

# Deep research, jobs, OSINT, docs, datasets & packages
bs research "speculative decoding benchmarks" --json
bs jobs "rust engineer" --json
bs hunter --domain example.com --json
bs docs tokio --json
bs dataset "climate time series" --json
bs pkg serde --json

# News, social, trends, media, papers & maps
bs news "rust" --json
bs reddit "async rust" --sort top --json
bs youtube "tokio tutorial" --transcript --json
bs intent "markdown scraper" --days 90 --json
bs papers "speculative decoding" --json
bs maps "coffee zurich" --osm --json

# Developer, design, visibility audits & local search
bs git https://github.com/priaansh-gupta/beast-search ingest --diagram --wiki --json
bs design https://example.com/ --json
bs audit https://example.com/ --keywords --json
bs local "Cargo.toml" --root . --json
bs local "mcp" --sessions --json

# Maintenance & smoke checks
bs bench --smoke     # Live end-to-end smoke check (PASS/WARN/FAIL)
bs bench --search    # 30-query meta-search benchmark
bs bench --bots      # 61-site bot-protection suite
bs update            # Verified self-update from GitHub Releases
```

---

## How Beast Search Compares (Measured Baselines)

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="assets/bs-bench-stacked.svg" />
    <img src="assets/bs-bench.svg" alt="Beast Search Benchmark Comparison" width="100%" />
  </picture>
</p>

| Approach | Runtime / Install | Peak Memory RSS | Bot-Protected Pages | Search Accuracy (30 Queries) | Median Search Latency | MCP Schema Size |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| **Beast Search (`bs`)** | **12.00 MiB static binary** | **18.5 MiB** (MCP) / **32.5 MiB** (Bots) | **72.1% (44/61)** | **30/30 (100%)** | **0.68s** | **989 chars** (2 tools, lean) |
| **Exa (hosted)** | Cloud API key | Cloud | 69.0% | 29/30 | 0.70s | 2,430 chars (2 tools) |
| **Container Python + JS** | Docker (376 MB) | 235 MiB | 67.2% (41/61) | 30/30 | 0.92s | 974 chars (2 tools) |
| **Headless Stealth Browser** | Chromium (1.58 GB) | 1,226 MiB | 48.0% | - | - | 49,861 chars (17 tools) |
| **Meta-Search + Solver** | Docker + FlareSolverr | 1,243 MiB | 38.0% | - | - | 7,602 chars (4 tools) |
| **Python TLS HTTP** | Python runtime | 240 MiB | 32.8% (20/61) | - | - | 49,861 chars (17 tools) |
| **Playwright MCP** | Node + Chromium | 773 MiB | 9.0% | - | - | 22,260 chars (25 tools) |

> Beast Search rows are measured locally using the compiled LLVM PGO + Fat LTO binary (`v0.1.0` host baseline). Other rows reflect published baselines for context. Full 61-site breakdown: [`BENCHMARKS.md`](BENCHMARKS.md).

---

## Architecture (13 Pure-Rust Crates)

<p align="center">
  <img src="assets/bs-architecture.svg" alt="Beast Search Rust workspace architecture" width="100%" />
</p>

| Crate | Responsibility |
| :--- | :--- |
| [`crates/bs-core`](crates/bs-core) | SSRF IPv4/IPv6/NAT64 guard, pinned DNS, BoringSSL TLS impersonation (`wreq`), Singleflight, `TokenBucket`, link-preview fallbacks |
| [`crates/bs-extract`](crates/bs-extract) | Streaming `html5ever` parser, React `$RC`/`$RS` hydration, CSS3/text/regex selectors, `redb` adaptive relocation, density pruning, Markdown renderer |
| [`crates/bs-challenge`](crates/bs-challenge) | Offline QuickJS-NG sandbox (`16 MiB` heap / `5s` timeout), minimal DOM + native `sha2` WebCrypto shim |
| [`crates/bs-search`](crates/bs-search) | Zero-key async meta-search (DuckDuckGo, Bing, Yahoo, Startpage, Mojeek, Wikipedia) with RRF (`k=60`) and 60s circuit breakers |
| [`crates/bs-crawl`](crates/bs-crawl) | Bounded frontier (`VecDeque` + `redb` spill), `AutoThrottle`, RFC 9309 `robots.txt`, `bs map` |
| [`crates/bs-research`](crates/bs-research) | Zero-LLM deep research dossiers (5-angle decomposition, BM25 compression, `[1]..[N]` citations, conflict & staleness detection) |
| [`crates/bs-jobs`](crates/bs-jobs) | 3-tier job search: 533 employers / 10 ATS platforms, 7 live feeds, 109 regional/global job boards |
| [`crates/bs-osint`](crates/bs-osint) | **480** handle site signatures, **60** Wappalyzer-compatible tech fingerprints, IANA RDAP, CT subdomains, TweetFeed v1 threat-intel IOC mode |
| [`crates/bs-social`](crates/bs-social) | `news` (incl. Forex Factory), `reddit`, `youtube`, `doomscroll`, `intent` (TTL cache + demand scoring), `books`, `media` (incl. Wikimedia/IA/Iconify), `papers`, `patents`, `startups`, `maps`, `x`, `linkedin`, `insta`, `facebook`, `tiktok` |
| [`crates/bs-dev`](crates/bs-dev) | `git`, `design`, `ui` (156 libs / 782 entries, 50 themes, 23 CRO frameworks), `fonts` (113), `colors` (20 palettes), `apis` (125), `free` (84), `audit` (SEO/GEO/AEO/CRO), `docs`, `dataset`, `pkg` |
| [`crates/bs-local`](crates/bs-local) | Cross-platform `ignore`, `nucleo`, `tantivy`, `notify`, OS fast paths (`mdfind`, `plocate`, Windows NTFS probe), AI `--sessions` search |
| [`crates/bs-mcp`](crates/bs-mcp) | JSON-RPC 2.0 MCP server (`stdio` + Streamable HTTP `/mcp`), `lean`/`full`/`custom`, `batch` DAG runner, byte-bounded TTL LRU cache |
| [`crates/bs-cli`](crates/bs-cli) | Unified `bs` CLI, `bs config`, multi-select TUI, `bs install-mcp`, `bs update`, `bs bench` (`--smoke`), `bs shell` |

---

## Rust SDK

Embed Beast Search directly in Rust applications (add only the crates you need):

```toml
[dependencies]
bs-core = "0.1.9"
bs-search = "0.1.9"
bs-extract = "0.1.9"
bs-crawl = "0.1.9"
# Optional vertical engines:
# bs-research = "0.1.9"
# bs-jobs = "0.1.9"
# bs-osint = "0.1.9"
# bs-social = "0.1.9"
# bs-dev = "0.1.9"
# bs-local = "0.1.9"
```

All crates compile with `#![forbid(unsafe_code)]`, Rust Edition `2024`, MSRV `1.98`, and dual `MIT OR Apache-2.0` licensing.

---

## Security Model

- **SSRF & DNS-Rebinding Guard:** Rejects non-HTTP(S) schemes, embedded credentials, `localhost`, private/loopback/link-local/CGNAT/ULA IPv4 & IPv6 literals, IPv4-mapped IPv6, and NAT64 (`64:ff9b::/96`), pins the validated socket IP, and re-validates every redirect (`MAX_REDIRECTS = 5`).
- **Offline QuickJS-NG Sandbox:** Untrusted challenge scripts run in an isolated `rquickjs` runtime (`16 MiB` heap, `256 KiB` stack, `5s` interrupt) with no filesystem, network, process, or environment access.
- **Fail-Closed Local Search:** `local` stays disabled in MCP unless `allow_local_roots` is explicitly configured; `.git`, `.ssh`, `.env*`, and credential files are blocked on every path and watch event.
- **HTTP MCP Hardening:** Enforces `Origin` checks (`403`), `Host` allowlists, Bearer auth on non-loopback binds (`401`), `1 MiB` request limits, rate limits, and `2 MiB` streaming body cutoffs.
- **Memory Safety:** `#![forbid(unsafe_code)]` in every workspace crate (`0` unsafe blocks).

---

## Frequently Asked Questions

<details>
<summary><strong>Does Beast Search require API keys or paid accounts?</strong></summary>

No. Beast Search works right after installation with zero API keys required by default, no account signups, and no Docker, Python, or Node.js runtime.

</details>

<details>
<summary><strong>How does Beast Search fetch bot-protected pages without Chromium?</strong></summary>

It impersonates browser TLS and HTTP/2 fingerprints (`safari`, `chrome`, `firefox`, `edge`) via BoringSSL (`wreq`), solves Proof-of-Work and JS interstitials offline inside an isolated QuickJS-NG sandbox (`16 MiB` heap / `5s` timeout), and falls back to link-preview headers when blocked.

</details>

<details>
<summary><strong>How does Beast Search run deep research without an LLM?</strong></summary>

`bs research` uses deterministic 5-angle query decomposition (`overview`, `benchmarks`, `critiques`, `papers`, `recency`), canonical URL dedup with a `per_domain = 2` diversity cap, Okapi BM25 passage compression (`1,000`-char chunks under an `8,000`-token budget), 1-based `[1]..[N]` citations, staleness flags, and numeric/year conflict detection — no LLM or API key needed.

</details>

<details>
<summary><strong>Which MCP tools are exposed in lean mode vs. full mode?</strong></summary>

`--mode lean` (default) exposes only `search` and `fetch` in **under 1,100 characters** to preserve agent context windows. `--mode full` unlocks **32** remote tools (`batch`, `research`, `jobs`, `hunter`/`osint`, `books`, `ui`, `fonts`, `colors`, `apis`, `free`, `docs`, `dataset`, `pkg`, `git`, `design`, `audit`, social, papers, patents, maps, and more — `33` when `local` is enabled via `allow_local_roots`). `--mode custom` lets you pick an exact subset with `bs config` or `--tools`.

</details>

<details>
<summary><strong>How many ATS platforms, job boards, and OSINT rules are built in?</strong></summary>

`bs jobs` ships **533** global employers across **10** ATS platforms (Greenhouse, Lever, Ashby, Workday, SmartRecruiters, Workable, Recruitee, Personio, Teamtailor, Breezy), **7** live zero-key feeds, and **109** regional/global job boards. `bs osint` ships **50** handle site signatures and **60** Wappalyzer-compatible tech fingerprint rules alongside IANA RDAP and `crt.sh` CT lookup.

</details>

<details>
<summary><strong>Why does `bs` warn instead of returning blank output on gated social platforms?</strong></summary>

When platforms like Reddit, X, LinkedIn, Instagram, or TikTok return an authwall or rate limit, `bs` runs fallback paths (such as Reddit's 3-step chain or FxTwitter + `site:` dorks) and prints explicit diagnostics to `stderr` and JSON `warnings`. Plain-text mode never silently exits 0 with empty output.

</details>

<details>
<summary><strong>Is `bs local` exposed to AI agents by default?</strong></summary>

No. `local` stays disabled in MCP until you explicitly grant directories with `--root` / `--allow-local-root` or `allow_local_roots` in `config.toml`. Even when enabled, `.git`, `.ssh`, `.env*`, and credential files are blocked.

</details>

---

## Verification

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace -j 2
```

## Documentation & Community

- [Features](FEATURES.md)
- [Installation Guide](INSTALLATION.md)
- [Benchmarks & Verification Matrix](BENCHMARKS.md)
- [Contributing Guide](CONTRIBUTING.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Security Policy](SECURITY.md)
- [Accessibility Statement](ACCESSIBILITY.md)
- [Changelog](CHANGELOG.md)
- [LLM Index](llms.txt)

## License

Dual-licensed under either of:

- **MIT License** ([`LICENSE-MIT`](LICENSE-MIT))
- **Apache License, Version 2.0** ([`LICENSE-APACHE`](LICENSE-APACHE))

at your option.

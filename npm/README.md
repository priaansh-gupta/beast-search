<p align="center">
  <img src="assets/bs-banner.svg" alt="Beast Search (bs) - Zero-key Rust web search, stealth fetch, crawler, local search, and MCP server" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 unsafe blocks" />
  <a href="INSTALLATION.md"><img src="https://img.shields.io/badge/docs-INSTALLATION-839794.svg" alt="Installation Guide" /></a>
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-839794.svg" alt="License: MIT OR Apache-2.0" /></a>
</p>

**Beast Search (`bs`)** is a single-binary Rust search, fetch, extraction, crawling, and MCP server with **zero API keys** and zero Python, Node, Deno, or Docker runtime requirements. Run it from your terminal, plug it into your coding agent, or embed the crates in Rust.

One install covers web meta-search, bot-resistant Markdown fetching, bounded-memory crawling, news and social signals, Git repository analysis, design token extraction, SEO/GEO/AEO audits, cross-platform local file and AI session search, and multi-step batch workflows.

- **One-Click, Zero API Keys:** Works straight after install across 7 search engines with Reciprocal Rank Fusion (`k=60`). No account signups or key rotation.
- **Built for AI Context Budgets:** Default `--mode lean` exposes `search` and `fetch` in **989 characters**. Switch to `--mode full` for all 24 tools and `batch` DAG execution, or pick an exact subset with `--mode custom` and `bs config`.
- **Browserless Stealth Fetching:** Uses BoringSSL TLS impersonation (`safari`, `chrome`, `firefox`, `edge`, `random`) plus an isolated **QuickJS-NG** sandbox (`16 MiB` heap / `5s` timeout, native `sha2` WebCrypto) to handle bot interstitials without launching Chromium.
- **Fast and Memory-Safe:** Compiles all 10 crates with `#![forbid(unsafe_code)]`. Baseline `bs_5000` extraction runs in **0.6316 ms**, and Peak RSS measured **18.54 MiB** under 4-way concurrent MCP stress.

---

## Feature Ecosystem

<p align="center">
  <img src="assets/bs-features.svg" alt="Beast Search (bs) feature ecosystem diagram showing 20 capabilities around the circular Beast Search logo" width="100%" />
</p>

Every feature lives in the same `bs` binary and ships behind clean CLI subcommands and MCP tools. To update this graphic when adding features, edit [`assets/bs-features.json`](assets/bs-features.json) and run `python assets/generate_features_svg.py`.

---

## Quick Install & 1-Click MCP Setup

See **[`INSTALLATION.md`](INSTALLATION.md)** for prebuilt `v0.1.5` binaries (Linux `musl`, macOS, Windows), SHA-256 verification, source build dependencies, and Streamable HTTP options.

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

Beast Search ships native manifests alongside [`skills/beast-search/SKILL.md`](skills/beast-search/SKILL.md) and [`.mcp.json`](.mcp.json), so one repo works across major coding agents:

| IDE / Agent | Manifest | Setup Command |
| :--- | :--- | :--- |
| **Claude Code** | [`.claude-plugin/plugin.json`](.claude-plugin/plugin.json) + [`.mcp.json`](.mcp.json) | `/plugin marketplace add priaansh-gupta/beast-search` then `/plugin install beast-search@beast-search` |
| **Google Antigravity** | [`plugin.json`](plugin.json) + [`mcp_config.json`](mcp_config.json) | `bs install-mcp --client gemini` or `npx skills add priaansh-gupta/beast-search` |
| **OpenAI Codex CLI** | [`.codex-plugin/plugin.json`](.codex-plugin/plugin.json) | `bs install-mcp --client codex` |
| **Cursor** | [`.cursor-plugin/plugin.json`](.cursor-plugin/plugin.json) | `bs install-mcp --client cursor` |
| **Gemini CLI** | [`gemini-extension.json`](gemini-extension.json) | `gemini extensions install https://github.com/priaansh-gupta/beast-search` |
| **Claude Desktop, VS Code, Windsurf, Cline, Zed, OpenCode** | `SKILL.md` + standard MCP | `bs install-mcp` (interactive multi-select wizard) |

Run `bs install-mcp` without flags to walk through a minimal checkbox wizard:
1. Pick your MCP mode: **`lean`** (2 tools), **`full`** (24 tools + `batch`), or **`custom`**.
2. If you pick `custom`, toggle exact tools with `↑`/`↓`, `Space`, `a` (toggle all), and `Enter`.
3. Multi-select any subset of the 10 supported IDEs/clients (`claude`, `claude-code`, `cursor`, `codex`, `gemini`, `vscode`, `windsurf`, `cline`, `zed`, `opencode`).

Change your mode, enabled tools, or `--allow-local-roots` any time later with **`bs config`**:

```bash
bs config                                   # Interactive checkbox editor (saves config.toml)
bs config --show                            # Print active configuration
bs config --mode custom --tools search,fetch,news,git
bs install-mcp --dry-run                    # Preview exact config edits without writing
bs install-mcp --client claude-desktop --mode full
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

*(If `bs` is installed locally via `cargo install bs-cli` or a release archive, swap `"command"` to `"bs"` and `"args"` to `["mcp"]`.)*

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

Add `"--mode", "full"` or `"--mode", "custom", "--tools", "search,fetch,git"` to `args`. To serve Streamable HTTP instead of `stdio`:

```bash
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

</details>

---

## Command Guide

All commands support `--json` for scripts and agents.

### Web Search, Stealth Fetch, Extraction & Crawling

```bash
# Concurrent meta-search across DuckDuckGo, Bing, Yahoo, Startpage, Mojeek, and Wikipedia
bs search "rust async traits" --limit 5
bs search-batch "tokio joinset" "html5ever rust" --json

# DefaultFetch smart Markdown (opt out with --raw, inspect structure with --outline)
bs fetch https://example.com/
bs fetch https://example.com/ --outline --no-links --max-chars 6000
bs fetch https://example.com/ --format text -s "main p" --impersonate chrome

# Save extracted output directly (.md, .txt, .html, .json inferred from extension)
bs extract get https://example.com/ article.md --css-selector "article"
bs extract post https://httpbin.org/post resp.json -j '{"hello":"world"}'

# Bounded-memory crawl with optional redb checkpointing and robots.txt
bs crawl https://example.com/ --depth 2 --max-pages 200 --robots --out corpus.jsonl

# Discover /llms.txt, /llms-full.txt, /robots.txt, /sitemap.xml, and 1-hop links
bs map https://example.com/ --json
```

### News, Social, Trends, Media, Papers & Maps

```bash
bs news "rust" --json                          # HN, Lobsters, Product Hunt, Dev.to, Hashnode, RSS
bs reddit "async rust" --sort top --json       # Search or inspect nested comment trees (--thread)
bs youtube "tokio tutorial" --transcript --json # ytInitialData search, channel --rss, captions
bs doomscroll "ai agents" --json               # Concurrent trend radar ranked by engagement velocity
bs intent "markdown scraper" --json            # Active pain-point and alternative discovery
bs media "ambient rain" --json                 # Openverse CC images, audio, and SFX
bs papers "speculative decoding" --json        # arXiv, OpenAlex, Semantic Scholar, Europe PMC
bs startups "developer tools" --json           # YC directory, Show HN, and Product Hunt launches
bs maps "coffee zurich" --json                 # OpenStreetMap (Nominatim/Overpass) by default

# Public social search (surfaces explicit AuthRequired / SchemaChanged diagnostics when gated)
bs x "rustlang" --json
bs linkedin "systems engineer" --json
bs insta "rustlang" --json
bs tiktok "coding" --json
```

### Developer, Design & Unified Visibility Audits (`SEO + GEO + AEO`)

```bash
# Repository digest (--compress), Mermaid module diagram, wiki/llms.txt, ecosystem & awesome search
bs git https://github.com/priaansh-gupta/beast-search --ingest --diagram --wiki --json

# Two-tier DESIGN.md token, typography, motion, and style extractor (optional --cdp-url)
bs design https://example.com/ --json

# 125+ SEO rules, PageRank link graph (redb), GEO llms.txt & AI bot checks, AEO JSON-LD & keywords
bs audit https://example.com/ --keywords --json
```

### Smart Cross-Platform Local Search & AI Sessions

Beast Search uses a single `bs-local` crate across Windows, macOS, and Linux. It automatically picks the best OS fast path available (`mdfind` on macOS, `plocate` on Linux, NTFS/USN probe on Windows) and falls back cleanly to parallel `.gitignore`-aware traversal (`ignore`), fuzzy path matching (`nucleo`), BM25 content indexing (`tantivy`), and live watching (`notify`).

```bash
# Search allowed files (fail-closed unless --allow-local-root or config.toml grants access)
bs local "Cargo.toml" --allow-local-root . --json

# Search local AI coding session history across Claude Code, Cursor, Codex, Antigravity & more
bs local "mcp" --sessions --json
```

### Parallel Batch Workflows (`bs batch`)

Chain up to 32 heterogeneous steps in a single CLI or MCP call with `$prev.<id>` references, per-host rate limiting, partial-failure resilience, and `--compact` output:

```bash
bs batch --compact --json '[
  {"id":"hn","tool":"news","args":{"query":"rust"}},
  {"id":"repo","tool":"git","args":{"target":"https://github.com/priaansh-gupta/beast-search","diagram":true}},
  {"id":"site","tool":"audit","args":{"url":"https://example.com/"}}
]'
```

### Maintenance & Interactive Shell

```bash
bs update            # Self-update from verified GitHub Releases (alias: bs upgrade)
bs bench --search    # Run live 30-query meta-search benchmark
bs bench --bots      # Run live 61-site bot-protection suite
bs shell             # Launch the interactive Beast Search shell (bs>)
```

---

## Measured Benchmarks (LLVM PGO + Fat LTO)

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="assets/bs-bench-stacked.svg" />
    <img src="assets/bs-bench.svg" alt="Beast Search Benchmark Comparison" width="100%" />
  </picture>
</p>

| Metric | Measured Result | Scope / Notes |
| :--- | :--- | :--- |
| **Static Binary Size (v0.1.0 baseline)** | **12.00 MiB** (`12,578,304` B) | Single executable, zero runtime dependencies |
| **Cold Start (`bs --help`)** | **24.14 ms** median | Instant CLI and `stdio` MCP boot |
| **5,000-Node HTML Parse + `.item` CSS** | **0.6316 ms** avg | `0.6346 ms` parse + `0.1000 ms` query (`59.7x` vs `37.70 ms` Python baseline) |
| **30-Query Meta-Search (`bs bench --search`)** | **30/30 (100.0%)**, `0.6750s` med | `0.8100s` p95, `18.70 MiB` Peak RSS |
| **61-Site Bot-Check Suite (`bs bench --bots`)** | **44/61 (72.13%)**, `0.9678s` med | `3.5528s` p95, `32.52 MiB` Peak RSS |
| **4-Way Concurrent MCP + Challenge** | **18.54 MiB** Peak RSS | Simultaneous `search` + 3 live `fetch` calls (`200,200,200,200`) |
| **Lean MCP Schema (`v0.1.5`)** | **989 chars** (2 tools) | `search` (with compact `scope`) + `fetch`; `--mode full` unlocks 24 tools |
| **Workspace Verification (`v0.1.5`)** | **177 passed, 0 failed** | 36 unit, integration & doc suites (`1` live gate ignored), `0` unsafe blocks |

<details>
<summary><strong>Full Competitive Comparison Table (Measured vs. Published Baselines)</strong></summary>

> **Methodology note:** Beast Search (`bs`) rows are measured locally using the compiled LLVM PGO + Fat LTO binary (`v0.1.0` host benchmark baseline, `bs bench --bots` across 61 sites, `bs bench --search` across 30 queries, and 4-way concurrent MCP stress). Other rows reflect published benchmark baselines for context.

| Approach | Runtime / Install | Peak Memory RSS | Bot-Protected Pages | Search Accuracy (30 Queries) | Median Search Latency | MCP Schema Size |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| **Beast Search (`bs`)** | **12.00 MiB static binary** | **18.5 MiB** (MCP) / **32.5 MiB** (Bots) | **72.1% (44/61)** | **30/30 (100%)** | **0.68s** | **989 chars** (2 tools, lean) |
| **Exa (hosted)** | Cloud API key | Cloud | 69.0% | 29/30 | 0.70s | 2,430 chars (2 tools) |
| **Container Python + JS** | Docker (376 MB) | 235 MiB | 67.2% (41/61) | 30/30 | 0.92s | 974 chars (2 tools) |
| **Headless Stealth Browser** | Chromium (1.58 GB) | 1,226 MiB | 48.0% | - | - | 49,861 chars (17 tools) |
| **Meta-Search + Solver** | Docker + FlareSolverr | 1,243 MiB | 38.0% | - | - | 7,602 chars (4 tools) |
| **Python TLS HTTP** | Python runtime | 240 MiB | 32.8% (20/61) | - | - | 49,861 chars (17 tools) |
| **Browser Automation Agent** | Node + Chromium | 2,682 MiB | 31.0% | - | - | 36,043 chars (10 tools) |
| **DuckDuckGo MCP** | Python / uvx | 94 MiB | 23.0% | 0/30 | - | 3,161 chars (2 tools) |
| **Fetch MCP** | Python / uvx | 94 MiB | 16.0% | - | - | 1,161 chars (1 tool) |
| **Open WebSearch MCP** | Node.js / npx | 176 MiB | 13.0% | - | - | 2,792 chars (6 tools) |
| **Built-in Coding Agent Web** | Host IDE / CLI | - | 13.0% | - | - | 2,024 chars (2 tools) |
| **Playwright MCP** | Node + Chromium | 773 MiB | 9.0% | - | - | 22,260 chars (25 tools) |

See the complete 61-site URL-by-URL breakdown in [`BENCHMARKS.md`](BENCHMARKS.md).

</details>

---

## Rust SDK (`bs-core`, `bs-extract`, `bs-search`, `bs-crawl`)

```rust
use std::sync::Arc;
use bs_core::{BeastFetcher, FetchRequest, Fetcher, SearchProvider};
use bs_crawl::{CrawlFormat, Spider, SpiderConfig};
use bs_extract::{BeastExtractor, Selector};
use bs_search::MetaSearchEngine;

async fn example() -> bs_core::Result<()> {
    let fetcher = Arc::new(BeastFetcher::new()?);

    let search = MetaSearchEngine::new(fetcher.clone());
    let hits = search.search("tokio joinset", 5).await?;
    println!("Found {} hits", hits.hits.len());

    let resp = fetcher.fetch(FetchRequest::get("https://example.com/")).await?;
    let sel = Selector::parse(&String::from_utf8_lossy(&resp.body), &resp.url);
    let paragraphs = sel.css_texts("main p")?;
    println!("Extracted {} paragraphs", paragraphs.len());

    let mut cfg = SpiderConfig::for_url("https://example.com/");
    cfg.max_depth = 2;
    cfg.max_pages = 200;
    cfg.format = CrawlFormat::Jsonl;
    cfg.output_path = Some("corpus.jsonl".into());
    let stats = Spider::new(cfg, fetcher, Arc::new(BeastExtractor::new())).run().await?;
    println!("Crawled {} pages", stats.pages_crawled);
    Ok(())
}
```

---

## Architecture (10 Pure-Rust Crates)

<p align="center">
  <img src="assets/bs-architecture.svg" alt="Beast Search 10-crate Rust workspace architecture" width="100%" />
</p>

| Crate | Responsibility |
| :--- | :--- |
| [`crates/bs-core`](crates/bs-core) | Core traits, SSRF IPv4/IPv6/NAT64 guard, pinned DNS, BoringSSL TLS impersonation (`wreq`), Singleflight coalescing, `TokenBucket` rate limiting, link-preview fallbacks |
| [`crates/bs-extract`](crates/bs-extract) | Streaming `html5ever` parser, React `$RC`/`$RS` hydration, CSS3/text/regex selectors, `redb` adaptive relocation, density pruning, Markdown renderer |
| [`crates/bs-challenge`](crates/bs-challenge) | Offline QuickJS-NG sandbox (`16 MiB` heap / `5s` timeout), minimal DOM + native `sha2` WebCrypto shim, same-origin replay |
| [`crates/bs-search`](crates/bs-search) | Zero-key async meta-search (DuckDuckGo, Bing, Yahoo, Startpage, Mojeek, Wikipedia) with RRF fusion (`k=60`) and 60s circuit breakers |
| [`crates/bs-crawl`](crates/bs-crawl) | Bounded frontier (`VecDeque` + `redb` spill), per-host `AutoThrottle`, RFC 9309 `robots.txt`, `bs map`, streaming JSONL/CSV/Markdown export |
| [`crates/bs-social`](crates/bs-social) | `news`, `reddit`, `youtube` (+transcripts/RSS), `doomscroll`, `intent`, `media`, `papers`, `startups`, `maps` (OSM default), `x`, `linkedin`, `insta`, `tiktok` |
| [`crates/bs-dev`](crates/bs-dev) | `git` (repo ingest, compress, Mermaid diagram, wiki, awesome search), `design` (`DESIGN.md` extractor), `audit` (125+ SEO/GEO/AEO rules + PageRank) |
| [`crates/bs-local`](crates/bs-local) | Smart cross-platform local search (`ignore` + `nucleo` + `tantivy` + `notify`), automatic OS fast paths (`mdfind`, `plocate`, Windows NTFS probe), AI `--sessions` search |
| [`crates/bs-mcp`](crates/bs-mcp) | JSON-RPC 2.0 MCP server (`stdio` + Streamable HTTP `/mcp`), 3-tier `lean`/`full`/`custom`, `batch` DAG runner, byte-bounded `16`-page / `4 MiB` TTL LRU cache |
| [`crates/bs-cli`](crates/bs-cli) | Unified `bs` CLI, `bs config` & `bs install-mcp` multi-select checkbox TUI, `bs update`, `bs bench`, and `bs shell` |

---

## Security Model

- **SSRF & DNS-Rebinding Guard:** Rejects non-HTTP(S) schemes, embedded credentials, `localhost`, private/loopback/link-local/CGNAT/ULA IPv4 and IPv6 literals, IPv4-mapped IPv6, and NAT64 (`64:ff9b::/96`), pins the validated socket IP, and re-validates every redirect (`MAX_REDIRECTS = 5`).
- **Offline QuickJS-NG Sandbox:** Untrusted challenge scripts run inside an isolated `rquickjs` runtime (`16 MiB` heap, `256 KiB` stack, `5s` interrupt) with no filesystem, network, process, or environment access.
- **Fail-Closed Local Search:** `bs local` is excluded from MCP unless `allow_local_roots` is explicitly configured. A strict denylist blocks `.git`, `.ssh`, `.env*`, and credential files on every path and watch event.
- **HTTP MCP Hardening:** Enforces `Origin` checks (`403`), `Host` allowlists, Bearer auth on non-loopback binds (`401`), `1 MiB` request limits, `SlidingWindowCounter` rate limits, and `2 MiB` streaming body cutoffs.
- **Memory Safety:** `#![forbid(unsafe_code)]` is enforced in every workspace crate (`0` unsafe blocks).

---

## Frequently Asked Questions (FAQ)

<details>
<summary><strong>Does Beast Search require API keys or paid accounts?</strong></summary>

No. Beast Search works immediately after installation with zero API keys, no account registration, and no external Docker, Python, or Node runtime.

</details>

<details>
<summary><strong>How does Beast Search fetch bot-protected pages without Chromium?</strong></summary>

Beast Search impersonates real browser TLS and HTTP/2 fingerprints (`safari`, `chrome`, `firefox`, `edge`) at the socket layer via BoringSSL (`wreq`), solves Proof-of-Work and JS interstitials offline in an isolated QuickJS-NG sandbox (`16 MiB` heap / `5s` timeout), and falls back to link-preview headers when blocked.

</details>

<details>
<summary><strong>How do MCP modes (`lean`, `full`, and `custom`) work?</strong></summary>

`--mode lean` is the default and exposes `search` and `fetch` in **989 characters** so agents keep their context window clean. `--mode full` unlocks all 24 tools including `batch`, `git`, `design`, `audit`, `news`, `reddit`, `youtube`, `papers`, and `maps`. `--mode custom` lets you toggle an exact subset using `bs config` or `--tools`.

</details>

<details>
<summary><strong>How does `bs local` stay fast on Windows, macOS, and Linux?</strong></summary>

`bs local` detects the host OS automatically: it probes `mdfind` on macOS, `plocate` on Linux, and NTFS/USN availability on Windows, then falls back cleanly to parallel `.gitignore`-aware traversal (`ignore`), fuzzy path matching (`nucleo`), and Tantivy BM25 content search.

</details>

<details>
<summary><strong>Is `bs local` exposed to AI agents by default?</strong></summary>

No. `local` stays disabled in MCP until you explicitly grant directories with `--allow-local-root` or `allow_local_roots` in `config.toml`. Even when enabled, `.git`, `.ssh`, `.env*`, and credential files are always blocked.

</details>

<details>
<summary><strong>What is the difference between Beast Search and `bs`?</strong></summary>

**Beast Search** is the project, 10-crate Rust workspace, and MCP server; `bs` (`bs.exe` on Windows) is the compiled CLI binary used for commands like `bs search`, `bs fetch`, `bs audit`, `bs local`, and `bs mcp`.

</details>

---

## Verification & Checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace -j 2
```

For full per-suite details, the 61-site bot matrix, 30-query search suite, SSRF matrix, and E2E MCP verification, see [`BENCHMARKS.md`](BENCHMARKS.md).

## Contributing & Community

- [Installation Guide](INSTALLATION.md)
- [Contributing Guide](CONTRIBUTING.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Security Policy](SECURITY.md)
- [Changelog](CHANGELOG.md)
- [LLM Index (`llms.txt`)](llms.txt)

## License

Dual-licensed under either of:

- **MIT License** ([`LICENSE-MIT`](LICENSE-MIT))
- **Apache License, Version 2.0** ([`LICENSE-APACHE`](LICENSE-APACHE))

at your option.

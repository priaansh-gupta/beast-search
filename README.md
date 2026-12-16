<p align="center">
  <img src="assets/bs-banner.svg" alt="Beast Search (bs) - Zero-dependency Rust stealth search, fetch, extraction, crawl & MCP" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=f97316" alt="Release" /></a>
  <img src="https://img.shields.io/badge/rust-1.85%2B-orange.svg" alt="Rust 1.85+" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-10b981.svg" alt="0 unsafe blocks" />
  <a href="INSTALLATION.md"><img src="https://img.shields.io/badge/docs-INSTALLATION-22d3ee.svg" alt="Installation Guide" /></a>
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg" alt="License: MIT OR Apache-2.0" /></a>
</p>

[![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-priaansh-gupta-beast-search-30d05639/badge.svg)](https://www.tensorblock.co/mcp/servers/github-priaansh-gupta-beast-search-30d05639)

**Beast Search (`bs`)** is a standalone, zero-dependency Rust stealth web search, fetch, HTML extraction, bounded-memory crawler, and ultra-lean MCP server compiled into a single **12.00 MiB** native binary.

- **Minimal LLM Footprint:** Lean 2-tool MCP (`search`, `fetch`) fits in **930 characters** of schema to avoid 50K-char context bloat, with optional `--mode full` (`extract`, `fetch_batch`).
- **Browserless Stealth:** Native BoringSSL TLS impersonation (`safari`, `chrome`, `firefox`, `edge`, `random`) paired with an isolated **QuickJS-NG** challenge sandbox (`16 MiB` heap / `5s` timeout, native `sha2` WebCrypto) and link-preview fallbacks.
- **Sub-Millisecond Extraction:** `html5ever` DOM + React `$RC`/`$RS` hydration + scratch-buffer Markdown + CSS/text/regex/`redb` adaptive selectors (**0.6316 ms** for 5,000 nodes).
- **Predictable Memory Ceiling:** **18.54 MiB** Peak RSS under 4-way concurrent MCP + Anubis PoW stress, **32.52 MiB** Peak RSS across 61 live bot-protected sites, and **33.41 MiB** on a 600-page crawl.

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
| **Static Binary Size** | **12.00 MiB** (`12,578,304` B) | Single executable, zero Python/Node/Deno/Docker runtime deps |
| **Cold Start (`bs --help`)** | **24.14 ms** median | Instant CLI & `stdio` MCP boot |
| **5,000-Node HTML Parse + `.item` CSS** | **0.6316 ms** avg | `0.6346 ms` parse + `0.1000 ms` query (`59.7×` faster vs `37.70 ms` Python baseline) |
| **30-Query Meta-Search (`bs bench --search`)** | **30/30 (100.0%)**, `0.6750s` med | `0.8100s` p95, `18.70 MiB` Peak RSS |
| **61-Site Bot-Check Suite (`bs bench --bots`)** | **44/61 (72.13%)**, `0.9678s` med | `3.5528s` p95, `32.52 MiB` Peak RSS |
| **4-Way Concurrent MCP + Challenge** | **18.54 MiB** Peak RSS | Simultaneous `search` + 3 live `fetch`es (`200,200,200,200`) |
| **Lean MCP Schema** | **930 chars** (2 tools) | `search` + `fetch`; `--mode full` adds `extract` & `fetch_batch` |
| **Verification & Safety** | **70 tests + 38 doctests** | `0` compiler/clippy warnings, `#![forbid(unsafe_code)]` (`0` unsafe blocks) |

<details>
<summary><strong>Expand Full Competitive Comparison Table (Measured vs. Published Baselines)</strong></summary>

> **Methodology note:** **Beast Search (`bs`)** metrics are directly measured on this host using the compiled LLVM PGO + Fat LTO binary (`bs bench --bots` across 61 sites, `bs bench --search` across 30 queries, and 4-way concurrent MCP stress). Other rows reflect published benchmark baselines for context.

| Approach | Runtime / Install | Peak Memory RSS | Bot-Protected Pages | Search Accuracy (30 Queries) | Median Search Latency | MCP Tool Schema Size |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| **Beast Search (`bs`)** | **12.00 MiB static binary** | **18.5 MiB** (MCP) / **32.5 MiB** (Bots) | **72.1% (44/61)** | **30/30 (100%)** | **0.68s** | **930 chars** (2 tools) |
| **Exa (hosted)** | Cloud API key | Cloud (N/A local) | 69.0% | 29/30 | 0.70s | 2,430 chars (2 tools) |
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

#### Feature & Architecture Comparison

| Capability | Beast Search (`bs`) | Hosted Search API | Container Python + JS | Headless Stealth Browser | Python TLS HTTP | DuckDuckGo / Fetch MCP |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Zero Runtime Dependencies** | Yes (12 MiB static) | Cloud API | Docker (376 MB) | Chromium (1.58 GB) | Python runtime | Python / `uvx` |
| **No API Key Required** | Yes | No | Yes | Yes | Yes | Yes |
| **Browserless TLS Impersonation** | Yes (BoringSSL) | Cloud-side | Partial | Full browser | Yes | No |
| **Offline JS Challenge Solving** | Yes (QuickJS-NG) | Cloud-side | Yes (in container) | Full browser | No | No |
| **SSRF Guard + DNS Pinning** | Yes (IPv4/IPv6/NAT64) | Cloud-side | Varies | No | Manual | Basic |
| **Bounded-Memory Crawler** | Yes (33.4 MiB / 600p) | Paid tier | Custom | High RAM | Custom | No |
| **HTML-to-Markdown + CSS/Regex** | Yes (0.63 ms / 5k) | Yes | Yes | Manual | Yes | Basic MD |
| **Lean MCP Server (`stdio` + HTTP)** | Yes (930 chars) | 2,430 chars | 974 chars | 49,861 chars | 49,861 chars | 1,161 chars |
| **License** | MIT / Apache-2.0 | Proprietary | Open source | Open source | Open source | Open source |

</details>

<details>
<summary><strong>Expand 5,000-Node HTML Parse &amp; Selection Breakdown (`bs_5000`)</strong></summary>

| Parser / Engine | 5,000-Node Parse + `.item` CSS Select | Speedup vs. Python Baseline |
| :--- | :---: | :---: |
| **Beast Search (`bs-extract`, PGO)** | **0.6316 ms** (`0.6346 ms` parse, `0.1000 ms` select) | **59.7× faster** |
| **Python TLS HTTP (`lxml` / CSS)** | 1.99 ms | 18.9× faster |
| **BS4 + `html5lib` (Python baseline)** | 37.70 ms | 1.0× |

</details>

<details>
<summary><strong>Expand 61-Site Bot-Check Breakdown by Defense System (44 / 61 Passed)</strong></summary>

| Defense System | Passed / Total | Pass Rate | Notes |
| :--- | :---: | :---: | :--- |
| **Akamai** | 8 / 8 | **100.00%** | Nike, Adidas, Home Depot, eBay, Delta, Washington Post, SEC, Idealo |
| **PerimeterX** | 6 / 6 | **100.00%** | Zillow, Walmart, Fiverr, Bloomberg, Seeking Alpha, Skyscanner |
| **AWS WAF** | 3 / 3 | **100.00%** | IMDb, Trustpilot, Redfin |
| **Anubis** | 3 / 3 | **100.00%** | `lore.kernel.org`, `sourceware.org`, `trac.ffmpeg.org` (native SHA-256 PoW) |
| **In-house** | 7 / 8 | 87.50% | Reddit, LinkedIn, Amazon US/IT, Bing, DuckDuckGo, Expedia |
| **Kasada** | 2 / 3 | 66.67% | Arc'teryx, Realestate.com.au |
| **Cloudflare** | 9 / 16 | 56.25% | npm, Glassdoor, Indeed, Medium, Genius, Coinbase, Idealista, Quora, ManoMano |
| **DataDome** | 6 / 11 | 54.55% | Leboncoin, NYTimes, TheFork, Yelp, Reuters, Subito |
| **Imperva** | 0 / 2 | 0.00% | - |
| **Fastly** | 0 / 1 | 0.00% | - |

See the complete URL-by-URL measured matrix in [`BENCHMARKS.md`](BENCHMARKS.md).

</details>

---

## Install & 1-Click MCP Setup

See **[`INSTALLATION.md`](INSTALLATION.md)** for prebuilt `v0.1.0` binaries (Linux `musl`, macOS, Windows), SHA-256 checksum verification, OS build dependencies, `npx`, `Dockerfile`, and full MCP transport flags.

### 1. Quick Install (`npx`, `cargo install`, Prebuilt Binary, or Docker)

```bash
# Run immediately via npm (zero Rust toolchain required)
npx -y @priaansh-gupta/beast-search --help

# Install from crates.io (Rust 1.98+)
cargo install bs-cli

# Or pull the minimal container from GHCR
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. AI Coding IDEs: Full Plugin, Cross-IDE Skill & 1-Click MCP

**Beast Search** ships native plugin/extension manifests alongside [`skills/beast-search/SKILL.md`](skills/beast-search/SKILL.md) and [`.mcp.json`](.mcp.json) so one repository works across major coding agents:

| IDE / Agent | Manifest / Format | 1-Step Install / Registration |
| :--- | :--- | :--- |
| **Claude Code** | [`.claude-plugin/`](.claude-plugin/plugin.json) + [`.mcp.json`](.mcp.json) | `/plugin marketplace add priaansh-gupta/beast-search` then `/plugin install beast-search@beast-search` |
| **Google Antigravity** | [`plugin.json`](plugin.json) + [`mcp_config.json`](mcp_config.json) | `bs install-mcp` or `npx skills add priaansh-gupta/beast-search` |
| **OpenAI Codex CLI** | [`.codex-plugin/plugin.json`](.codex-plugin/plugin.json) | `bs install-mcp --client codex` + `npx skills add priaansh-gupta/beast-search` |
| **Cursor** | [`.cursor-plugin/plugin.json`](.cursor-plugin/plugin.json) | `bs install-mcp --client cursor` + `npx skills add priaansh-gupta/beast-search` |
| **Gemini CLI** | [`gemini-extension.json`](gemini-extension.json) | `gemini extensions install https://github.com/priaansh-gupta/beast-search` |
| **VS Code Copilot / OpenCode / Kiro / Windsurf / Cline / Goose / Zed** | `SKILL.md` + standard MCP | `npx skills add priaansh-gupta/beast-search` + MCP config below |

```bash
# Auto-register the local MCP server (Claude Code, Claude Desktop, Cursor, Codex, Antigravity, VS Code)
bs install-mcp

# Preview exact config changes without writing, or register full 4-tool mode
bs install-mcp --dry-run
bs install-mcp --client claude-desktop --mode full
```

<details>
<summary><strong>Manual MCP Config Snippets (Claude Desktop, Claude Code, Antigravity, Cursor, VS Code Copilot, Codex, Kiro, OpenCode)</strong></summary>

**Claude Desktop (`%APPDATA%\Claude\claude_desktop_config.json` on Windows, `~/Library/Application Support/Claude/claude_desktop_config.json` on macOS, `~/.config/Claude/claude_desktop_config.json` on Linux), Claude Code (`~/.claude.json`), Antigravity (`~/.gemini/antigravity/mcp_config.json`), Cursor (`~/.cursor/mcp.json`), Kiro (`.kiro/settings/mcp.json`):**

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

*(If `bs` is installed locally via `cargo install bs-cli` or a release binary, you can replace `"command": "npx"` and `"args"` with `"command": "bs"`, `"args": ["mcp"]`.)*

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

Pass `"--mode", "full"` to expose `extract` and `fetch_batch` alongside `search` and `fetch`. For Streamable HTTP transport:

```bash
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

</details>

---

## Usage: CLI, Rust SDK & Crawler

### CLI (`bs`)

```bash
# Concurrent meta-search (plain text or structured JSON)
bs search "rust async traits" --limit 5
bs search "rust async traits" --json

# Stealth fetch -> LLM-clean Markdown, plain text, HTML, or CSS selector
bs fetch https://example.com/
bs fetch https://example.com/ --format text -s "main p"
bs fetch https://example.com/ --impersonate chrome --json

# HTTP extraction to file (.md, .txt, .html, .json inferred from extension)
bs extract get https://example.com/ out.md --css-selector "article"
bs extract post https://httpbin.org/post resp.json -j '{"hello":"world"}'

# Bounded-memory crawl with optional redb checkpointing and robots.txt
bs crawl https://example.com/ --depth 2 --max-pages 200 --robots --out corpus.jsonl
bs crawl https://example.com/ --crawldir .crawl-state --format md --out docs.md

# Run live search and bot-detection benchmarks
bs bench --search --json
bs bench --bots --json

# Self-update bs to the latest verified GitHub Release (alias: bs upgrade)
bs update

# Launch interactive Beast Search shell (`bs>`)
bs shell
```

See [`skills/beast-search/SKILL.md`](skills/beast-search/SKILL.md) for the cross-IDE agent skill reference.

### Rust SDK (`bs-core`, `bs-extract`, `bs-search`, `bs-crawl`)

```rust
use std::sync::Arc;
use bs_core::{BeastFetcher, FetchRequest, Fetcher, SearchProvider};
use bs_crawl::{CrawlFormat, Spider, SpiderConfig};
use bs_extract::{BeastExtractor, Selector};
use bs_search::MetaSearchEngine;

async fn example() -> bs_core::Result<()> {
    let fetcher = Arc::new(BeastFetcher::new()?);

    // 1. Concurrent RRF meta-search
    let search = MetaSearchEngine::new(fetcher.clone());
    let hits = search.search("tokio joinset", 5).await?;
    println!("Found {} hits", hits.hits.len());

    // 2. Stealth fetch + CSS extraction
    let resp = fetcher.fetch(FetchRequest::get("https://example.com/")).await?;
    let sel = Selector::parse(&String::from_utf8_lossy(&resp.body), &resp.url);
    let paragraphs = sel.css_texts("main p")?;
    println!("Extracted {} paragraphs", paragraphs.len());

    // 3. Bounded-memory Spider crawl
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

## Architecture

<p align="center">
  <img src="assets/bs-architecture.svg" alt="Beast Search Workspace Architecture" width="100%" />
</p>

| Crate | Responsibility |
| :--- | :--- |
| [`crates/bs-core`](crates/bs-core) | Core traits, errors, SSRF IPv4/IPv6/NAT64 guard & pinned DNS, BoringSSL TLS impersonation (`wreq`), Singleflight coalescing, `TokenBucket` rate limiting, link-preview fallbacks |
| [`crates/bs-extract`](crates/bs-extract) | Streaming-aware `html5ever` parser, React `$RC`/`$RS` hydration, CSS3/text/regex selectors, `redb` adaptive relocation, zero-alloc scratch-buffer Markdown renderer |
| [`crates/bs-challenge`](crates/bs-challenge) | Offline sandboxed QuickJS-NG runner (`16 MiB` heap / `5s` timeout), minimal DOM + native `sha2` WebCrypto shim, same-origin multi-round replay |
| [`crates/bs-search`](crates/bs-search) | Native async meta-search engine adapters (DuckDuckGo, Bing, Yahoo, Startpage, Mojeek, Wikipedia) with RRF fusion (`k=60`) and 60s circuit breakers |
| [`crates/bs-crawl`](crates/bs-crawl) | Bounded frontier (`VecDeque` + `redb` spill), per-host `AutoThrottle`, RFC 9309 `robots.txt`, streaming JSONL/CSV/Markdown export |
| [`crates/bs-mcp`](crates/bs-mcp) | JSON-RPC 2.0 MCP server (`stdio` early-EOF safe + Streamable HTTP `/mcp`), byte-bounded `16`-page / `4 MiB` TTL LRU cache |
| [`crates/bs-cli`](crates/bs-cli) | Unified `bs` CLI, `install-mcp`, and `bench` runner |

---

## Security Model

- **SSRF & DNS-Rebinding Prevention:** Rejects non-HTTP(S) schemes, embedded credentials, `localhost`, private/loopback/link-local/CGNAT/ULA IPv4 & IPv6 literals, IPv4-mapped IPv6, and NAT64 (`64:ff9b::/96`), then pins the validated socket IP into `wreq`'s resolver and re-validates every redirect hop (`MAX_REDIRECTS = 5`).
- **Offline QuickJS-NG Sandbox:** Untrusted challenge scripts execute inside an isolated `rquickjs` runtime (`16 MiB` heap cap, `256 KiB` stack cap, `5s` interrupt handler) with zero filesystem, network, process, or environment globals, strict same-origin navigation enforcement, and raw-JS-only evaluation.
- **HTTP MCP Hardening:** Enforces `Origin` rejection (`403`), `Host` allowlists, mandatory Bearer auth on non-loopback binds (`401`), `1 MiB` request body limits, `SlidingWindowCounter` rate limiting, and `2 MiB` streaming body cutoffs.
- **Compile-Time Memory Safety:** `#![forbid(unsafe_code)]` is enforced across every workspace crate (`0` unsafe blocks).

---

## Frequently Asked Questions (FAQ)

<details>
<summary><strong>How does Beast Search fetch protected pages without Chromium or API keys?</strong></summary>

Beast Search impersonates real browser TLS/HTTP2 fingerprints (`safari`, `chrome`, `firefox`, `edge`) at the socket layer via BoringSSL (`wreq`), solves Proof-of-Work and JS interstitials offline in an isolated QuickJS-NG sandbox (`16 MiB` heap / `5s` timeout), and falls back to link-preview headers when needed.

</details>

<details>
<summary><strong>Why does the MCP server use a 930-character schema by default?</strong></summary>

Many MCP servers expose 15+ tools and consume 40,000+ characters of system prompt budget before the conversation even begins. Beast Search defaults to `--mode lean` (`search` and `fetch` in `930` characters) and lets you opt into `--mode full` (`extract` and `fetch_batch`) only when needed.

</details>

<details>
<summary><strong>How do I install Beast Search in Claude Code, Antigravity, Cursor, Codex, Kiro, or OpenCode?</strong></summary>

Run `npx skills add priaansh-gupta/beast-search` for the cross-IDE `SKILL.md` workflow guide, and use `bs install-mcp` (or add `npx -y @priaansh-gupta/beast-search mcp` to your IDE's MCP config) to enable live `search` and `fetch` tools.

</details>

<details>
<summary><strong>How does Beast Search prevent SSRF and DNS rebinding?</strong></summary>

Before connecting, Beast Search rejects non-HTTP(S) schemes, embedded credentials, `localhost`, private/loopback/link-local/CGNAT/ULA IPv4 and IPv6 ranges, IPv4-mapped IPv6, and NAT64 (`64:ff9b::/96`), pins the validated IP into `wreq`'s resolver, and re-validates every redirect hop (`MAX_REDIRECTS = 5`).

</details>

<details>
<summary><strong>What is the difference between Beast Search and the `bs` command?</strong></summary>

**Beast Search** is the project, Rust workspace, and MCP server; `bs` (`bs.exe` on Windows) is the compiled CLI binary name used for commands such as `bs search`, `bs fetch`, `bs crawl`, and `bs mcp`.

</details>

---

## Verification & Test Suite

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
cargo test --workspace --doc --all-features
```

For full per-suite details, the 61-site bot matrix, 30-query search suite, SSRF matrix, QuickJS sandbox checks, and 18-check E2E MCP verification, see [`BENCHMARKS.md`](BENCHMARKS.md).

## Contributing & Community

- [Contributing Guide](CONTRIBUTING.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Security Policy](SECURITY.md)
- [Changelog](CHANGELOG.md)

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).

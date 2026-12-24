<p align="center">
  <img src="assets/bs-banner.svg" alt="Beast Search (bs) — Zero-key Rust web search, stealth fetch, deep research, shopping & coupons, Identity Lookup, and MCP server" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.3.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/binary-26.92%20MiB-1D1B1A.svg" alt="Binary 26.92 MiB" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 unsafe blocks" />
  <img src="https://img.shields.io/badge/MCP-43%20tools-c7964d.svg" alt="MCP 43 tools" />
  <a href="docs/README.md"><img src="https://img.shields.io/badge/docs-62%20guides-839794.svg" alt="62 guides" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="License: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Stop paying per-credit API fees or spinning up gigabytes of headless Chrome just to search the web.**
**One 26.92 MiB Rust binary gives you 32+ zero-key search, research, shopping, and intelligence workflows — ready as an AI Agent Plugin, a standalone CLI, and a multi-language SDK.**

No Python, Node.js, Deno, Docker, or Chromium required.

```bash
npx @priaansh-gupta/beast-search   # Run immediately & launch interactive `bs install`
```

**[Quick Install](#quick-install--connect-your-ai-agent)** · **[Features](FEATURES.md)** · **[Docs (62 Guides)](docs/README.md)** · **[Benchmarks](BENCHMARKS.md)** · **[FAQ](FAQ.md)** · **[SDKs](#sdks--packages)** · **[Security & License](#security-privacy--licensing)**

---

## Feature Matrix

<p align="center">
  <img src="assets/bs-features.svg" alt="Beast Search 32-card feature matrix (16 left, 16 right)" width="100%" />
</p>

| Core Web, AI, Dev & Design | Ecosystems, Discovery & Everyday Life |
| :--- | :--- |
| **Web Search** — Clean, ranked results across multiple search engines with zero API keys | **Startups, Investors & Grants** — Track new launches, active funding, investor filings, and non-dilutive grants |
| **Stealth Fetch** — Read modern, protected web pages cleanly without bloated browser memory | **Events, Vendors & Sponsors** — Find venues, local vendors, public communities, and past event sponsors |
| **Smart Extract** — Turn cluttered pages, PDFs, docs, and sheets into Markdown (optional pure-Rust `anydoc`) | **Shopping & Coupons** — Compare products worldwide, check currency-adjusted prices, and find honest deals |
| **Site Crawl & Map** — Discover an entire site's structure, sitemaps, and key pages in seconds | **APIs & Free Tiers** — Browse curated public APIs and build a zero-cost starter stack for any project |
| **Deep Research** — Get structured, cited briefs built from corroborated sources and fresh results | **Customizability** — Add your own feeds, directories, and preferences without risking built-in defaults |
| **Batch Workflows** — Chain dozens of steps together so multi-part research runs in one go | **Jobs & ATS** — Freehire-powered adapters, `JobPosting` JSON-LD, zero-LLM facets & `bs jobs --analyze` |
| **Vision, OCR & Embeddings**\* — Optional local add-ons that read images and save AI tokens | **Web Check & Identity** — Passive `bs hunter --site` (headers, TLS, DoH DNS, blocklists) + footprints |
| **Skill Search** — Discover agent skills and scan them for risks before they touch your setup | **Universities & Scholarships** — Compare global schools, scholarships, entrance exams, and exchange programs |
| **Live Docs** — Pull up-to-date framework, library, and language docs without stale guesses | **Papers, Books & Patents** — arXiv, bioRxiv, medRxiv, Crossref, BibTeX/RIS & provenance ledgers |
| **Open Datasets** — Cross-source reranker, HF licenses & preview, plus DataTrove quality heuristics | **News & Trends** — Follow global and local news, economic calendars, and rising community topics |
| **Packages, CVE & Security** — `bs vuln`/`cve`/`sec` (NVD 2.0, KEV, EPSS, OSV, GHSA, MITRE) + static rules | **Media, Music & Sound** — Find free images, videos, icons, tracks, lyrics, radio, and sound effects |
| **Git Anatomy & Intel** — `bs git --anatomy`, fingerprint cache, and `estimated_tokens_saved` receipts | **Reddit & Discord** — Surface real discussions, pain points, and active public servers |
| **SEO, GEO & AEO** — Spot ranking gaps, AI-readiness issues, keywords, and accessibility fixes | **X & Threads** — Track public conversations, updates, and discussions across microblogs |
| **Design Systems** — Capture colors, spacing, and tokens from live sites into ready-to-use specs | **YouTube, IG & Facebook** — Shorts/embed/live IDs, `oEmbed`, `json3`/`srv3`, optional `--yt-dlp-sidecar` |
| **UI & Themes** — Pick from curated component libraries, theme presets, and conversion patterns | **Travel, Visas & Maps** — Explore official government visa guides and rich local place discovery |
| **Fonts & Colors** — Explore open fonts, build fluid type scales, and check accessible palettes | **File Search** — Inspect local files safely for duplicates, metadata, threats, and past AI chats |

*\*Optional **Vision, OCR & Embeddings** hooks are off by default, include zero bundled model weights, and fall back cleanly when not configured.*

### What's New in `v0.4.0`

All `v0.4.0` capabilities remain **zero-key, passive, pure-Rust** (`#![forbid(unsafe_code)]`), and **`AGPL-3.0-only`**:

| Area | Highlights |
| :--- | :--- |
| **Cybersecurity & Vulnerability Search** | `bs vuln` / `bs cve` / `bs sec` unify **NVD 2.0**, **CISA KEV**, **FIRST EPSS**, **OSV**, **GHSA**, and read-only **MITRE ATT&CK / D3FEND / ATLAS** cross-refs |
| **Passive Web Check & Static Rules** | `bs hunter --site` scores security headers (A–F), TLS certs, DoH DNS posture, **AdvisoryGroup** triage, and **URLHaus / PhishTank** blocklists alongside deterministic static rules |
| **Freehire-Powered Jobs Upgrade** | Multi-wave zero-key ATS adapters, generic **`schema.org/JobPosting` JSON-LD** parsing, zero-LLM deterministic facets, and **`bs jobs --analyze`** |
| **YouTube & Media Fixes** | Parses `/shorts/`, `/embed/`, `/live/`, and `/v/` URLs; reports empty-200 `timedtext` diagnostics; adds `oEmbed`, `json3`/`srv3`, and opt-in `--yt-dlp-sidecar` |
| **Academic & Dataset Upgrades** | Adds **bioRxiv**, **medRxiv**, and **Crossref**; provenance ledger, **BibTeX/RIS** export, and comparison matrix; HF reranker, license parsing, `--preview`, and DataTrove quality heuristics |
| **Document Parsing & Git Anatomy** | Optional pure-Rust `--features anydoc` extraction (`bs-extract`) and **`bs git --anatomy`** with incremental fingerprint caching and `estimated_tokens_saved` receipts |

---

## Benchmarks

All numbers below are from the verified **`v0.3.0`** release build. Full 61-site breakdown and reproducible commands: [`BENCHMARKS.md`](BENCHMARKS.md).

| Metric | Verified `v0.3.0` Result | Detail |
| :--- | :--- | :--- |
| **Binary size** | **`26.916 MiB`** (`28,223,488` B) | Stripped single executable (`bs 0.3.0`) |
| **Warm startup** | **`61.28 ms`** median | 3 warm runs (`59.64`–`90.36 ms`) |
| **Live search (30 queries)** | **`30 / 30` (`100.0%`)** | `0.8553 s` med, `1.1173 s` p95, `29.13 MiB` RSS |
| **Bot-protected fetch (61 sites)** | **`44 / 61` (`72.13%`)** | `1.4579 s` med, `5.1848 s` p95, `41.42 MiB` RSS |
| **HTML parse (`bs_5000`)** | **`1.0099 ms`** avg | **`37.3×`** faster than `37.70 ms` Python baseline |
| **MCP `discover` (2 tools)** | **`1,022` RPC chars** | `~235` tokens (**`-96.5%`** vs full catalog) |
| **MCP `lean` (2 tools)** | **`1,033` RPC chars** | `~247` tokens (default lightweight mode) |
| **MCP `full --compact-schemas` (43)** | **`13,598` tools JSON chars** | `~3,400` tokens (`-49.6%` vs full catalog) |
| **MCP `full` (43 tools)** | **`26,993` tools JSON chars** | `~6,748` tokens (baseline) |
| **Tests & safety** | **`710` passed / `0` failed / `0` ignored** | `0` `unsafe` blocks, `0` known CVEs |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="assets/bs-bench-stacked.svg" />
    <img src="assets/bs-bench.svg" alt="Beast Search v0.3.0 Benchmark Comparison" width="100%" />
  </picture>
</p>

### How It Compares

Factual positioning across common open-source and hosted workflows:

| Approach | Beast Search (`bs`) | Alternative Workflow |
| :--- | :--- | :--- |
| **URL-to-Markdown & Crawling** | Single local Rust binary, zero per-credit fees, no Docker required | Hosted APIs (e.g., Firecrawl) trade local execution for managed cloud queues |
| **Agent Search & Cited Research** | Zero-key multi-engine search and 4-stage cited research briefs | API-first search tools (e.g., Tavily, Exa, Perplexity) offer managed indexes and LLM synthesis |
| **Protected Page Fetching** | Lightweight TLS impersonation and sandboxed JS (`41.42 MiB` Peak RSS) | Headless browsers (e.g., Crawl4AI, Playwright) run full Chromium for heavy client-side apps |
| **Self-Hosted Meta-Search** | Built-in engines in one binary, plus optional custom SearXNG support | Hosted SearXNG provides a multi-user web UI and pluggable Python server via Docker |
| **Identity Lookup** | Handles, domains, tech stacks, RDAP, CT, and IOC checks in one command | Dedicated tools (e.g., Sherlock, Maigret, Findomain) focus deeply on single recon tasks |
| **SEO, GEO & AEO Audits** | Public-signal keyword discovery, page audits, and accessibility checks | Commercial suites (e.g., DataForSEO, Ahrefs) add proprietary clickstream and backlink graphs |
| **Agent Skill Security** | Static scanning and tamper-detection pinning before install | Enterprise scanners (e.g., Snyk Agent Scan, SkillSpector) integrate with policy dashboards |

---

## Quick Install & Connect Your AI Agent

### 1. Install the CLI

```bash
# Run immediately via npx (Node.js >= 18) or install globally
npm install -g @priaansh-gupta/beast-search
bs install

# Or install from crates.io (Rust 1.98+)
cargo install bs-cli
bs install

# Or run the minimal read-only container
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Connect Your AI Coding IDE

Run `bs install` (or `bs install --dry-run`) to configure installed clients without touching sibling MCP servers. Remove anytime with `bs uninstall`.

| IDE / Agent | Setup |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` then `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (interactive multi-select TUI) |

### 3. Choose Your MCP Mode

```bash
bs mcp --mode lean                         # Default: search + fetch (2 tools)
bs mcp --mode discover                     # Meta-router over all 43 tools (2 tools, -96.5% chars)
bs mcp --mode full --compact-schemas       # All 43 tools compressed (-49.6% chars)
bs mcp --mode full                         # Full 43-tool catalog
bs mcp --mode custom --tools search,fetch,research,git
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

Every error returns a structured self-healing envelope (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) so both humans and AI agents recover cleanly on the next try.

---

## Architecture

<p align="center">
  <img src="assets/bs-architecture.svg" alt="Beast Search 14-crate Rust workspace architecture" width="100%" />
</p>

---

## Feature Catalog & Docs

Every capability ships with its own **Marketing Overview**, **Technical Reference**, **Mermaid architecture diagram**, and copy-paste CLI/MCP examples inside **[`docs/README.md`](docs/README.md)** (`62` guides):

| Category | Guides | Key Workflows |
| :--- | :---: | :--- |
| **Core Web, Research & Config** | `12` | Web search, stealth fetch, Markdown extraction, site crawl & map, batch DAGs, workflow recipes (`recipes/*.json`), deep research, custom overlays, SDKs |
| **Developer, Security & Design** | `11` | Live docs, git architecture, package audits, skill security, Identity Lookup, SEO/GEO/AEO audits, design systems, UI, fonts, colors, APIs & free tiers |
| **Data, Commerce & Discovery** | `30` | Shopping & coupons, Lead Finder (`prospects`), legal search (`legal`), Consumer Safety (`safety`), jobs, startups, investors, grants, sponsors, universities & scholarships, travel & visas, papers, books, patents, datasets, news, communities, music & SFX, media, maps, and social platforms |
| **Local Files, MCP & Ops** | `9` | Read-only file intel, price/restock/page-diff watch (`watch`), AI session history, MCP server modes, agent skills, installer, benchmarks, self-update, interactive shell |

---

## SDKs & Packages

Embed Beast Search directly inside your own apps, agents, or CI pipelines — same binary, typed clients, zero vendor lock-in:

| Ecosystem | Package | Best For |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.3.0"` ([guide](docs/sdk.md)) | Native typed builders, hooks, SSRF-safe webhooks, or direct crate embedding |
| **Python** | [`sdk/python/`](sdk/python/) (`beast-search`) | AI pipelines, data workflows, and optional local sidecar configuration |
| **TypeScript** | [`sdk/ts/`](sdk/ts/) (`@priaansh-gupta/beast-search-sdk`) | Node.js services, web apps, and agent toolchains (ESM & CJS) |
| **Go** | [`sdk/go/`](sdk/go/) | Lightweight backend services wrapping the local `bs` CLI |
| **npm CLI** | `@priaansh-gupta/beast-search` | Instant install with automatic SHA-256 binary verification (no Rust toolchain needed) |

---

## Security, Privacy & Licensing

- **Memory & Dependency Safety:** `#![forbid(unsafe_code)]` across all 14 workspace crates and `bs-cli/src/main.rs` (`0` `unsafe {` blocks); `cargo-audit` reports **`0` CVEs** (see [`SECURITY.md`](SECURITY.md) for the transitive unmaintained warning note).
- **SSRF & DNS Pinning:** Rejects non-HTTP(S) schemes, credentials, `localhost`, private/loopback/link-local/CGNAT/ULA IPv4 & IPv6, NAT64, and 6to4; pins validated IPs and re-checks every redirect (`MAX_REDIRECTS = 5`).
- **Offline QuickJS-NG Sandbox:** `16 MiB` heap, `256 KiB` stack, `5s` interrupt; zero filesystem, network, process, or env access.
- **Anti-Spoofing Official Visa Guard:** `bs visas` restricts portals to verified official government domains and avoids hardcoded stale fees.
- **Read-Only `bs local`:** Fail-closed in MCP unless `allow_local_roots` is explicitly configured; blocks `.git`, `.ssh`, `.env*`, and credential files.
- **Optional Social-Only BYOK:** Secrets are redacted in `Debug` logs, unset `${...}` templates fall back to anonymous mode, and personal browser profiles are never read or automated.
- **License:** Published under **[`AGPL-3.0-only`](LICENSE)**. A **Commercial Dual License** is available for organizations that cannot adopt `AGPL-3.0-only` (see [`CLA.md`](CLA.md)). Third-party `CC BY 4.0` data attributions live in [`NOTICE`](NOTICE).

---

[Contributing](CONTRIBUTING.md) · [Code of Conduct](CODE_OF_CONDUCT.md) · [Security Policy](SECURITY.md) · [Accessibility](ACCESSIBILITY.md) · [FAQ](FAQ.md) · [Changelog](CHANGELOG.md) · [CLA](CLA.md) · [LLM Index](llms.txt) · [Full LLM Reference](llms-full.txt)

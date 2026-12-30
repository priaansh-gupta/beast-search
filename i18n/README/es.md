<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs): Zero-key Rust web search, stealth fetch, deep research, shopping & coupons, Identity Lookup, and 1-tool MCP server" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.5.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.101%2B-c74d33.svg" alt="Rust 1.101+" />
  <img src="https://img.shields.io/badge/crates-14%20pure%20safe%20Rust-1D1B1A.svg" alt="14 pure safe-Rust crates" />
  <img src="https://img.shields.io/badge/memory-~12%20MiB%20RSS-c7964d.svg" alt="~12 MiB RSS" />
  <img src="https://img.shields.io/badge/MCP-1%20tool%20%2F%2053%20actions-c7964d.svg" alt="1-tool MCP bs_run (53 actions)" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-68%20guides-839794.svg" alt="68 guides" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="License: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Deja de pagar tarifas API por crédito o levantar gigabytes de Chrome sin cabeza solo para buscar en la web.**
**Un único binario Rust seguro (`v0.5.0`, MSRV `1.101`) ofrece 40 flujos sin claves API para búsqueda, investigación, mercados e inteligencia como CLI, servidor MCP de 1 herramienta (`bs_run`, `readOnlyHint: true`, `53` acciones canónicas) y SDK en 4 idiomas.**

> *Nota: Esta página está sincronizada con el `README.md` principal de **`v0.5.0`** (MSRV `1.101`, `14` crates, `53` acciones de `bs_run`, `1` skill unificada + `7` referencias, `5,099` pruebas Rust / `5,170` totales). Consulta también [FAQ (500 preguntas)](../FAQ/es.md).*

No Python, Node.js, Deno, Docker, or Chromium required. Zero mandatory API keys. On install, `bs` sets up its **custom-packed local runtime** (`static-embed` on-device semantic indexing, `~29 MiB` cached on disk / `~3.7 MiB` packed, integrity-verified SHA-256) so semantic indexing runs **100% locally on your CPU** with zero cloud calls and graceful offline fallback. Structured extraction (`compact-extract`) runs fast pure-Rust deterministic parsers (`JSON-LD`, hydration blobs, HTML tables, DOM density, PDF/markup extractors) with zero neural extraction download.

```bash
npx @priaansh-gupta/beast-search
```

*Runs immediately and launches the interactive `bs install` setup. See [all install options](#quick-install--connect-your-ai-agent) for Homebrew, Scoop, Cargo, Python (`uvx`), and Docker.*

**[Quick Install](#quick-install--connect-your-ai-agent)** · **[Features](../../FEATURES.md)** · **[Docs (68 Guides)](../../docs/README.md)** · **[Benchmarks](../../BENCHMARKS.md)** · **[FAQ](../FAQ/es.md)** · **[SDKs](#sdks--packages)** · **[Security & License](#security-privacy--licensing)**

---

## Feature Matrix

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Beast Search 40-card feature matrix (20 left, 20 right)" width="100%" />
</p>

| Core Web, AI, Dev & Design | Ecosystems, Discovery & Everyday Life |
| :--- | :--- |
| **Web Search**: Clean, ranked results across multiple search engines with zero API keys | **Startups, Investors & Grants**: Track new launches, active funding, investor filings, and non-dilutive grants |
| **Stealth Fetch**: Read modern, protected web pages cleanly without bloated browser memory | **Lead Finder**: Surface ethical B2B/B2C public company and community buying signals |
| **Smart Extract**: Turn cluttered pages, PDFs, docs, and sheets into Markdown | **Events, Vendors & Sponsors**: Find venues, local vendors, public communities, and past event sponsors |
| **Document Index**: Zero-embedding section trees, boilerplate scoring, and clean table extraction | **Shopping & Coupons**: Compare products worldwide, check currency-adjusted prices, and find honest deals |
| **Site Crawl & Map**: Discover an entire site's structure, sitemaps, and key pages in seconds | **Legal & Finance**: Search official legislation, regulations, case law, and public filings across 7 jurisdictions |
| **Deep Research**: Get structured, cited briefs built from corroborated sources and fresh results | **Consumer Safety**: Check global recalls, drug labels, pricing, and food scores across 26 sources |
| **Multi-Step Workflows**: Chain 32-step DAG workflows with 10 ready-to-run `recipes/*.json` presets | **APIs, Free Tiers & Alternatives**: Browse curated public APIs and build a zero-cost starter stack for any project |
| **Price & Page Watch**: Track all-time-low prices, restock flips, and JSONPath/CSS page diffs locally | **Global Markets, Trade & Crypto**: Read-only macro, trade, and market indicators (`markets` #53) with mandatory disclaimer |
| **On-Device Intelligence**: `static-embed` CPU semantic indexing (`~29 MiB` cached) + deterministic structured extraction | **Jobs & Hiring**: Pure-Rust ATS parsers, multi-board specs, JSON-LD, zero-LLM facets & `bs jobs --analyze` |
| **Skill Search**: Discover agent skills and scan them for risks before they touch your setup | **Web & Identity Check**: Passive `bs hunter --site` (headers, TLS, DoH DNS, blocklists) + footprints |
| **Live Docs**: Pull up-to-date framework, library, and language docs without stale guesses | **Universities & Scholarships**: Compare global schools, scholarships, entrance exams, and exchange programs |
| **Open Datasets**: Cross-source reranker, HF licenses & preview, plus heuristic quality checks | **Papers, Books & Patents**: arXiv, bioRxiv, medRxiv, Crossref, BibTeX/RIS & provenance ledgers |
| **Package Safety & Bugs**: `bs vuln`/`cve`/`sec` (NVD 2.0, KEV, EPSS, OSV, GHSA, MITRE) + SARIF export | **News & Trends**: Streaming RSS/Atom feeds via `quick-xml`/`feed-rs` (`bs-social::news`), calendars & trends |
| **Security Scanner**: Passive static secret rules, OWASP links, PR diff-gating & triage schemas | **Media, Music & Sound**: Find free images, videos, icons, tracks, lyrics, radio, and sound effects |
| **Git Intelligence**: `bs git --anatomy`, PageRank maps, ADR advice & `estimated_tokens_saved` receipts | **Reddit & Discord**: Surface real discussions, pain points, and active public servers |
| **SEO, GEO & AEO**: Spot ranking gaps, AI-readiness issues, keywords, and accessibility fixes | **X & Threads**: Track public conversations, updates, and discussions across microblogs |
| **Design Systems**: Capture colors, spacing, and tokens from live sites into ready-to-use specs | **YouTube, TikTok & IG**: Shorts/embed/live IDs, `oEmbed`, captions & optional `--media-sidecar` |
| **UI & Themes**: Pick from curated component libraries, theme presets, and conversion patterns | **Travel, Visas & Maps**: Explore official government visa guides and rich local place discovery |
| **Fonts & Colors**: Explore open fonts, build fluid type scales, and check accessible palettes | **File Search**: Inspect local files safely with `grep-searcher`, duplicates, metadata, threats & AI chats |
| **Intent & Pain Points**: Surface buyer-intent discussions, complaints, and comparisons with sentiment scoring | **Analytics & Monitoring**: `bs status --json`, `bs analytics` (`redb`), `bs hook`, and weekly source canaries |

---

## Benchmarks & Verified `v0.5.0` Facts

Final LLVM PGO `bs 0.5.0` benchmark numbers are tracked in [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json) and [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Metric | Verified `v0.5.0` Result | Detail |
| :--- | :--- | :--- |
| **Workspace & toolchain** | **`14` pure safe-Rust crates** | MSRV **`1.101`** (Rust `1.101.0`, Edition `2024`, `trim-paths = "object"`) |
| **Automated tests** | **`5,099` Rust (+ `53` doc) + `71` Go/Py/TS = `5,170`** | `0` failing, `0` ignored |
| **Security & licenses** | **`0` CVEs · `cargo deny` exit `0`** | `#![forbid(unsafe_code)]`, `96` verified clone-ledger entries |
| **Data packs (`ruzstd`)** | **`10` Tier-A packs (`636,640 B`)** | Compressed against `15 MiB` cap (`4.05%`) |
| **MCP `bs_run` (200 calls)** | **`0.18 ms` `p50` / `0.31 ms` `p95`** | `1` tool (`53` actions), `11.71 MiB` RSS, `0` errors |
| **Arranque en frío y binario (PGO `v0.5.0`)** | **`53.74 ms` mediana (`--version`)** | `55.86 ms` `status --json`, `44.74 MiB` (`46,909,440` B), `0.10%` deriva en 1k req |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Beast Search v0.5.0 Benchmark Comparison" width="100%" />
  </picture>
</p>

<!-- sanitize:comparison-start -->
### When to Pair / How It Compares

Factual positioning across common open-source and hosted workflows:

| Approach | Beast Search (`bs`) | Alternative Workflow |
| :--- | :--- | :--- |
| **URL-to-Markdown & Crawling** | Single local Rust binary, zero per-credit fees, no Docker required | Hosted APIs (e.g., Firecrawl) trade local execution for managed cloud queues |
| **Agent Search & Cited Research** | Zero-key multi-engine search and 4-stage cited research briefs | API-first search tools (e.g., Tavily, Exa, Perplexity) offer managed indexes and LLM synthesis |
| **Protected Page Fetching** | Lightweight TLS impersonation and sandboxed JS | Headless browsers (e.g., Crawl4AI, Playwright) run full Chromium for heavy client-side apps |
| **Self-Hosted Meta-Search** | Built-in engines in one binary, plus optional custom SearXNG support | Hosted SearXNG provides a multi-user web UI and pluggable Python server via Docker |
| **Identity Lookup** | Handles, domains, tech stacks, RDAP, CT, and IOC checks in one command | Dedicated tools (e.g., Sherlock, Maigret, Findomain) focus deeply on single recon tasks |
| **SEO, GEO & AEO Audits** | Public-signal keyword discovery, page audits, and accessibility checks | Commercial suites (e.g., DataForSEO, Ahrefs) add proprietary clickstream and backlink graphs |
| **Agent Skill Security** | Static scanning and tamper-detection pinning before install | Enterprise scanners (e.g., Snyk Agent Scan, SkillSpector) integrate with policy dashboards |
<!-- sanitize:comparison-end -->

---

## Quick Install & Connect Your AI Agent

### 1. Install the CLI

**npm (Node.js ≥ 18):**

```bash
npm install -g @priaansh-gupta/beast-search && bs install
```

**macOS / Linux (Homebrew):**

```bash
brew install priaansh-gupta/search/beast-search
```

**Windows (Scoop):**

```bash
scoop bucket add search https://github.com/priaansh-gupta/search-scoop && scoop install beast-search
```

**Rust prebuilt binary (Cargo Binstall):**

```bash
cargo binstall bs-cli
```

**Python launcher (zero Rust/Node):**

```bash
uvx --from beast-search-cli bs --version
```

**Docker (read-only container):**

```bash
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Connect Your AI Coding IDE

Run `bs install` (or `bs install --dry-run`) to configure installed clients without touching sibling MCP servers. Remove anytime with `bs uninstall`.

<!-- sanitize:comparison-start -->
| IDE / Agent | Setup |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` then `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (interactive multi-select TUI) |
<!-- sanitize:comparison-end -->

### 3. Run the 1-Tool MCP Server (`bs_run`)

```bash
bs mcp                                                                            # stdio: 1 tool (bs_run, 53 actions)
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"  # Streamable HTTP /mcp
```

Every error returns a structured self-healing envelope (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) so both humans and AI agents recover cleanly on the next try.

---

## Architecture

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Beast Search 14-crate pure safe-Rust workspace architecture" width="100%" />
</p>

---

## Feature Catalog & Docs

Every capability ships with a guide inside **[`docs/README.md`](../../docs/README.md)** (`68` Markdown docs):

| Category | Guides | Key Workflows |
| :--- | :---: | :--- |
| **Core Web, Research & Config** | `12` | Web search, stealth fetch, Markdown extraction, site crawl & map, batch DAGs, workflow recipes (`recipes/*.json`), deep research, custom overlays, SDKs |
| **Developer, Security & Design** | `11` | Live docs, git architecture, package audits, skill security, Identity Lookup, SEO/GEO/AEO audits, design systems, UI, fonts, colors, APIs & free tiers |
| **Data, Markets, Commerce & Discovery** | `31` | Shopping & coupons, Lead Finder (`prospects`), legal search (`legal`), Consumer Safety (`safety`), global markets (`markets` #53), jobs, startups, investors, grants, sponsors, universities & scholarships, travel & visas, papers, books, patents, datasets, news, communities, music & SFX, media, maps, and social platforms |
| **Local Files, MCP, Operations & Platform** | `14` | Read-only file intel, watch, AI sessions, 1-tool `bs_run` MCP, unified skill (`1` + `7` refs), installer, benchmarks, self-update, shell, [`auth`](../../docs/auth.md), [`analytics`](../../docs/analytics.md), [`hooks`](../../docs/hooks.md), [`runtime`](../../docs/runtime.md), [`monitoring`](../../docs/monitoring.md) |

---

## SDKs & Packages

| Ecosystem | Package | Best For |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.5.0"` ([guide](../../docs/sdk.md)) | Native typed builders, hooks, SSRF-safe webhooks, or direct crate embedding |
| **Python** | [`beast-search`](../../sdk/python/) (`pip install beast-search`) | Typed AI pipelines and data workflows |
| **Python CLI** | [`beast-search-cli`](../../packaging/pypi-cli/) (`uvx --from beast-search-cli bs`) | SHA-256 verified binary launcher (zero Rust/Node required) |
| **TypeScript** | [`@priaansh-gupta/beast-search-sdk`](../../sdk/ts/) (`npm install @priaansh-gupta/beast-search-sdk`) | Zero-dep ESM SDK for Node.js services, web apps, and agent toolchains |
| **Go** | [`github.com/priaansh-gupta/beast-search/sdk/go`](https://pkg.go.dev/github.com/priaansh-gupta/beast-search/sdk/go@v0.5.0) | Lightweight backend services wrapping the local `bs` CLI |
| **npm CLI** | `@priaansh-gupta/beast-search` | Instant install with automatic SHA-256 binary verification (no Rust toolchain needed) |

---

## Security, Privacy & Licensing

- **Memory & Dependency Safety:** `#![forbid(unsafe_code)]` across all `14` workspace crates and `bs-cli/src/main.rs` (`0` `unsafe {` blocks); `cargo audit` **`0` vulnerabilities**, `cargo deny` exit `0` (see [`SECURITY.md`](../../SECURITY.md)).
- **Fail-Closed Defaults:** `allow_local_roots = []` across every local-path MCP action with per-tool `batch` taint blocking; fail-closed `bs auth` OS keyring (`KEYRING_UNAVAILABLE` unless explicit `--accept-tos --allow-plaintext-auth-file`).
- **SSRF & DNS Pinning:** Rejects non-HTTP(S) schemes, credentials, `localhost`, private/loopback/link-local/CGNAT/ULA IPv4 & IPv6, NAT64, and 6to4; pins validated IPs and re-checks every redirect (`MAX_REDIRECTS = 5`).
- **Offline QuickJS-NG Sandbox:** `16 MiB` heap, `256 KiB` stack, `5s` interrupt; zero filesystem, network, process, or env access.
- **Anti-Spoofing Official Visa Guard:** `bs visas` restricts portals to verified official government domains and avoids hardcoded stale fees.
- **License:** Published under **[`AGPL-3.0-only`](../../LICENSE)**. A **Commercial Dual License** is available for organizations that cannot adopt `AGPL-3.0-only` (see [`CLA.md`](../../CLA.md)).

---

[Contributing](../../CONTRIBUTING.md) · [Code of Conduct](../../CODE_OF_CONDUCT.md) · [Governance](../../GOVERNANCE.md) · [Maintainers](../../MAINTAINERS.md) · [Security Policy](../../SECURITY.md) · [Accessibility](../../ACCESSIBILITY.md) · [Upgrading](../../UPGRADING.md) · [FAQ](../FAQ/es.md) · [Changelog](../../CHANGELOG.md) · [CLA](../../CLA.md) · [LLM Index](../../llms.txt) · [Full LLM Reference](../../llms-full.txt)

# Contributing to Beast Search (`bs`)

Thank you for helping improve Beast Search. Whether you are fixing a bug, adding a search parser, refining Markdown extraction, or tightening docs, this guide explains how the workspace is organized and what every pull request needs.

## Workspace Layout

Beast Search is a **14-crate pure-safe-Rust workspace** (`edition = "2024"`, **MSRV `1.101` / Rust `1.101.0`**, `#![forbid(unsafe_code)]`, `trim-paths = "object"`, `AGPL-3.0-only`):

- `crates/bs-core`: HTTP/TLS impersonation client, SSRF guard, DNS pinning, rate limiting, `ruzstd` Tier-A data packs (`10` packs, `636,640 B`), fail-closed `bs auth` keyring, pure safe-Rust `local_runtime` (`static-embed` on-device semantic indexing + deterministic extraction fallback), `sources/` overlays (`14`), and `compact`.
- `crates/bs-extract`: HTML parser, CSS selector engine, adaptive extraction, density pruning, `jaq` JSON filter, binary doc extraction (PDF/markup), and HTML-to-Markdown converter.
- `crates/bs-challenge`: Sandboxed QuickJS-NG challenge solver, native SHA-256 Anubis PoW solver, and DOM shim.
- `crates/bs-search`: Zero-key concurrent multi-engine web search, URL normalization, tracker scrubbing, and Reciprocal Rank Fusion (`k=60`).
- `crates/bs-crawl`: Bounded-memory spider, `redb` disk-spill frontier store, `robots.txt` parser, `bs map`, and JSONL/CSV/Markdown exporter.
- `crates/bs-research`: Dynamic 4-stage zero-LLM research router (`ResearchIntent`, `FreshnessWindow`, corroboration, `FallbackMeta`), BM25F, MinHash, MMR, and `[1]..[N]` citations.
- `crates/bs-jobs`: 3-tier job search (ATS employers, live feeds, regional/global boards) with CV matching, RFC 4180 CSV export, and delta tracking.
- `crates/bs-osint`: `bs hunter` (`bs osint`) with handle rules, tech fingerprints, RDAP, CT subdomains, confidence/pivot analysis, `site_check`, `vuln`, SARIF export, and IOC mode.
- `crates/bs-social`: Domain & social intelligence (`news` consolidated from legacy `bs-news`, `reddit`, `youtube`, `doomscroll`, `intent`, `communities`, `music`/SFX, `sponsors`, `investors`, `visas`, `academia`, `books`, `papers`, `patents`, `startups`, `media`, `maps`, `shop`, `deals`, `legal`, `safety`, `prospects`, `markets`, `x`, `linkedin`, `insta`, `facebook`, `tiktok`).
- `crates/bs-dev`: `skill-search`, `git`, `docs`, `pkg`, `dataset`, `apis`, `free`, `design`, `ui`, `fonts`, `colors`, and `audit` (SEO/GEO/AEO/CRO/`--a11y`).
- `crates/bs-local`: Read-only cross-platform file search & intel (`--props`, `--all-drives`, `--list-archive`, `--duplicates`, `--scan`, streaming `grep-searcher`), `watch`, and AI coding tool `--sessions` search.
- `crates/bs-mcp`: 1-tool MCP server (`bs_run`, `readOnlyHint: true`, `53` canonical read-only actions, `52` leaf `batch` actions, `markets` #53), spill-file truncation hints, self-healing `ErrorEnvelope`, and `batch` DAG runner.
- `crates/bs-sdk`: Safe typed Rust SDK with builders, hooks, and SSRF-safe webhooks (paired with `sdk/python/`, `sdk/ts/`, and `sdk/go/`).
- `crates/bs-cli`: CLI binary (`bs`), `bs status --json`, `bs auth`, `bs hook`, `bs analytics`, `bs config`, dynamic `bs install` / `bs uninstall` TUIs, `bs update`, `bs bench`, and `bs shell`.

## Development Setup

You need **Rust `1.101.0`+** (`MSRV 1.101`) and native build tools for BoringSSL and QuickJS-NG. See [INSTALLATION.md](INSTALLATION.md#2-building-from-source-cargo-build---release--p-bs-cli) for OS-specific package commands.

```bash
git clone https://github.com/priaansh-gupta/beast-search.git
cd beast-search
cargo build --workspace
```

## Coding & Test Fixture Conventions

- **No unsafe code:** `#![forbid(unsafe_code)]` is enforced across all 14 workspace crates and `bs-cli/src/main.rs`.
- **Zero mandatory API keys:** Core search and default domain features must work out of the box without requiring user API keys.
- **Test fixtures (`testdata/`):** Place static offline test payloads and snapshots under `testdata/` rather than calling live external endpoints from unit tests.
- **Keep files focused:** Source files under `crates/*/src/` stay concise and modular.
- **Avoid panics in library paths:** Propagate errors with `thiserror` instead of `.unwrap()` or `.expect()` outside tests.
- **Respect SSRF and local-root boundaries:** Network paths route through `bs-core` SSRF checks, and local file operations stay read-only and enforce `allow_local_roots = []` plus the sensitive-path denylist.

## Verification Before Opening a PR

CI runs these checks and fails on any warning (`v0.5.0` baseline: **`5,099` Rust tests (`+ 53` doc-tests) + `71` Go/Py/TS tests = `5,170` unique automated tests**, `cargo audit` **`0` vulnerabilities**, `cargo deny` exit `0`):

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace -j 2
```

When changing `assets/bs-features.json`, regenerate the SVG diagram with:

```bash
python assets/generate_features_svg.py
```

## Pull Request Process & CLA

1. Fork the repository and create a branch from `main`.
2. Keep each PR focused on one fix or feature.
3. Add or update unit and integration tests covering your change (using `testdata/` for offline payloads).
4. Update `CHANGELOG.md` for user-visible changes.
5. Open a pull request and complete the checklist in `.github/PULL_REQUEST_TEMPLATE.md`.

By submitting a contribution, you agree to the terms of our **[Contributor License Agreement (`CLA.md`)](CLA.md)** (`AGPL-3.0-only` with commercial dual-license option).

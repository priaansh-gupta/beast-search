# Contributing to Beast Search (`bs`)

Thank you for helping improve Beast Search. Whether you are fixing a bug, adding a search parser, refining Markdown extraction, or tightening docs, this guide explains how the workspace is organized and what every pull request needs.

## Workspace Layout

Beast Search is a **14-crate pure-safe-Rust workspace** (`edition = "2024"`, MSRV `1.98`, `#![forbid(unsafe_code)]`, `AGPL-3.0-only`):

- `crates/bs-core`: HTTP/TLS impersonation client, SSRF guard, DNS pinning, rate limiting, `local_ai.rs` optional off-by-default sidecar hooks, `sources/` overlays, and `compact`.
- `crates/bs-extract`: HTML parser, CSS selector engine, adaptive extraction, density pruning, binary doc extraction, and HTML-to-Markdown converter.
- `crates/bs-challenge`: Sandboxed QuickJS-NG challenge solver, native SHA-256 Anubis PoW solver, and DOM shim.
- `crates/bs-search`: Zero-key concurrent multi-engine web search, URL normalization, tracker scrubbing, and Reciprocal Rank Fusion (`k=60`).
- `crates/bs-crawl`: Bounded-memory spider, `redb` disk-spill frontier store, `robots.txt` parser, `bs map`, and JSONL/CSV/Markdown exporter.
- `crates/bs-research`: Dynamic 4-stage zero-LLM research router (`ResearchIntent`, `FreshnessWindow`, corroboration, `FallbackMeta`), BM25F, MinHash, MMR, and `[1]..[N]` citations.
- `crates/bs-jobs`: 3-tier job search (533 ATS employers / 10 platforms, 8 live feeds, 109 regional/global boards) with CV matching and delta tracking.
- `crates/bs-osint`: `bs hunter` (`bs osint`) with 480 handle rules, 60 tech fingerprints, RDAP, CT subdomains, confidence/pivot analysis, and TweetFeed v1 IOC mode.
- `crates/bs-social`: Domain & social intelligence (`news`, `reddit`, `youtube`, `doomscroll`, `intent`, `communities`, `music`/SFX, `sponsors`, `investors`, `visas`, `academia`, `books`, `papers`, `patents`, `startups`, `media`, `maps`, `x`, `linkedin`, `insta`, `facebook`, `tiktok`).
- `crates/bs-dev`: `skill-search`, `git`, `docs`, `pkg`, `dataset`, `apis`, `free`, `design`, `ui`, `fonts`, `colors`, and `audit` (SEO/GEO/AEO/CRO/`--a11y`).
- `crates/bs-local`: Read-only cross-platform file search & intel (`--props`, `--all-drives`, `--list-archive`, `--duplicates`, `--scan`) and 9 AI coding tool `--sessions` search.
- `crates/bs-mcp`: 4-tier MCP server (`lean`, `discover`, `full`, `custom` — 39 tools), spill-file truncation hints, self-healing `ErrorEnvelope`, and `batch` DAG runner.
- `crates/bs-sdk`: Safe typed Rust SDK with builders, hooks, and SSRF-safe webhooks (paired with `sdk/python/`, `sdk/ts/`, and `sdk/go/`).
- `crates/bs-cli`: CLI binary (`bs`), `bs config`, dynamic `bs install` / `bs uninstall` TUIs, `bs update`, `bs bench`, and `bs shell`.

## Development Setup

You need **Rust 1.98+** and native build tools for BoringSSL and QuickJS-NG. See [INSTALLATION.md](INSTALLATION.md#2-building-from-source-cargo-build---release--p-bs-cli) for OS-specific package commands.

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
- **Respect SSRF and local-root boundaries:** Network paths route through `bs-core` SSRF checks, and local file operations stay read-only and enforce `allow_local_roots` plus the sensitive-path denylist.

## Verification Before Opening a PR

CI runs these checks and fails on any warning (current `v0.2.0` baseline: **`688` passed / `0` failed / `0` ignored**):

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

# Contributing to Beast Search (`bs`)

Thank you for helping improve Beast Search. Whether you are fixing a bug, adding a search parser, refining Markdown extraction, or tightening docs, this guide explains how the workspace is organized and what every pull request needs.

## Workspace Layout

Beast Search is a 10-crate Rust workspace (`edition = "2024"`, MSRV `1.98`):

- `crates/bs-core`: HTTP/TLS impersonation client, SSRF guard, DNS pinning, rate limiting, and request coalescing.
- `crates/bs-extract`: HTML parser, CSS selector engine, adaptive extraction, density pruning, and HTML-to-Markdown converter.
- `crates/bs-challenge`: Sandboxed QuickJS-NG challenge solver and DOM shim.
- `crates/bs-search`: Zero-key concurrent multi-engine web search, URL normalization, and Reciprocal Rank Fusion (RRF).
- `crates/bs-crawl`: Bounded-memory spider, frontier store, `robots.txt` parser, `bs map`, and JSONL/CSV/Markdown exporter.
- `crates/bs-social`: Domain and social intelligence (`news`, `reddit`, `youtube`, `doomscroll`, `intent`, `media`, `papers`, `startups`, `maps`, `x`, `linkedin`, `insta`, `tiktok`).
- `crates/bs-dev`: Repository ingest/diagrams/wiki (`git`), `DESIGN.md` token extraction (`design`), and unified SEO + GEO + AEO audits (`audit`).
- `crates/bs-local`: Smart cross-platform local file search (`ignore`, `nucleo`, `tantivy`, `notify`), automatic OS fast paths (`mdfind`, `plocate`, Windows NTFS probe), and AI `--sessions` search.
- `crates/bs-mcp`: 3-tier MCP server (`lean`, `full`, `custom`) over `stdio` and Streamable HTTP, plus the `batch` DAG runner.
- `crates/bs-cli`: CLI binary (`bs`), `bs config`, multi-select checkbox TUI, `bs install-mcp`, `bs update`, and `bs bench`.

## Development Setup

You need **Rust 1.98+** and native build tools for BoringSSL and QuickJS-NG. See [INSTALLATION.md](INSTALLATION.md#2-building-from-source-cargo-build---release--p-bs-cli) for OS-specific package commands.

```bash
git clone https://github.com/priaansh-gupta/beast-search.git
cd beast-search
cargo build --workspace
```

## Coding Standards

- **No unsafe code**: `#![forbid(unsafe_code)]` is enforced across every workspace crate.
- **Zero API keys**: Core search and default domain features must work out of the box without requiring user API keys.
- **Keep files focused**: Source files under `crates/*/src/` stay concise and modular (target `<= 400` lines per `.rs` file).
- **Avoid panics in library paths**: Propagate errors with `thiserror` instead of `.unwrap()` or `.expect()` outside tests.
- **Respect SSRF and local-root boundaries**: Network paths route through `bs-core` SSRF checks, and local file operations enforce `allow_local_roots` plus the sensitive-path denylist.

## Verification Before Opening a PR

CI runs these checks and fails on any warning:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace -j 2
```

When changing `assets/bs-features.json`, regenerate the SVG diagram with:

```bash
python assets/generate_features_svg.py
```

## Pull Request Process

1. Fork the repository and create a branch from `main`.
2. Keep each PR focused on one fix or feature.
3. Add or update unit and integration tests covering your change.
4. Update `CHANGELOG.md` under `[Unreleased]` for user-visible changes.
5. Open a pull request and complete the checklist in `.github/PULL_REQUEST_TEMPLATE.md`.

# Contributing to Beast Search (`bs`)

Thank you for helping improve Beast Search. Whether you are fixing a bug, adding a search engine parser, improving Markdown extraction, or tightening docs, this guide covers how the workspace is organized and what every pull request needs.

## Workspace Layout

Beast Search is a 7-crate Rust workspace (`edition = "2024"`, MSRV `1.85`):

- `crates/bs-core`: HTTP/TLS impersonation client, SSRF guard, DNS pinning, rate limiting, and request coalescing.
- `crates/bs-extract`: HTML parser, CSS selector engine, adaptive extraction, and HTML-to-Markdown converter.
- `crates/bs-challenge`: Sandboxed QuickJS-NG challenge solver and DOM shim.
- `crates/bs-search`: Concurrent multi-engine web search, URL normalization, and Reciprocal Rank Fusion (RRF).
- `crates/bs-crawl`: Bounded-memory spider, frontier store, `robots.txt` parser, and JSONL/CSV/Markdown exporter.
- `crates/bs-mcp`: Lean and full MCP server over `stdio` and Streamable HTTP.
- `crates/bs-cli`: CLI binary (`bs`), `install-mcp`, and benchmark runner.

## Development Setup

You need **Rust 1.85+** and the native build dependencies for BoringSSL and QuickJS-NG. See [INSTALLATION.md](INSTALLATION.md#2-building-from-source-cargo-build---release--p-bs-cli) for OS-specific package commands.

Clone and build locally:

```bash
git clone https://github.com/priaansh-gupta/beast-search.git
cd beast-search
cargo build --workspace
```

## Coding Standards

- **No unsafe code**: `#![forbid(unsafe_code)]` is enforced across the workspace.
- **Keep files focused**: Source files under `crates/*/src/` stay concise and modular (target `<= 399` lines per `.rs` file).
- **Avoid panics in library paths**: Propagate errors with `thiserror` instead of `.unwrap()` or `.expect()` outside tests.
- **Document public items**: Keep doc comments clear, accurate, and free of hype.
- **Respect SSRF boundaries**: Any new network or crawl path must route through the `bs-core` SSRF and URL validation checks.

## Verification Before Opening a PR

CI runs all four checks below and fails on any warning:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
cargo test --workspace --doc --all-features
```

For MCP or CLI changes, also run the end-to-end check on Windows:

```powershell
pwsh -File tests/bs_e2e_mcp.ps1
```

## Pull Request Process

1. Fork the repository and create a branch from `main`.
2. Keep changes focused on one fix or feature per PR.
3. Add or update unit/integration tests covering your change.
4. Update `CHANGELOG.md` under `[Unreleased]` if your change affects users.
5. Open a pull request and fill out the checklist in `.github/PULL_REQUEST_TEMPLATE.md`.

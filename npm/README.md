<p align="center">
  <img src="assets/bs-banner.svg" alt="Beast Search (bs) - Zero-key Rust web search, stealth fetch, deep research, skill security, and MCP server" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/binary-26.647%20MiB-1a1615.svg" alt="Binary 26.647 MiB" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 unsafe blocks" />
  <img src="https://img.shields.io/badge/MCP-43%20tools-c7964d.svg" alt="43 MCP tools" />
  <a href="https://github.com/priaansh-gupta/beast-search/blob/main/LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="License: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

Single-binary Rust (`26.647 MiB`, `54.16 ms` warm start) web search, stealth Markdown fetch, deep research, shopping & coupons (`bs shop`/`bs deals`), lead finder (`bs prospects`), legal (`bs legal`), consumer safety (`bs safety`), price/page watch (`bs watch`), static skill security scanner, media/music/SFX/news/jobs/investors/visas/communities/sponsors/academia/Identity Lookup intelligence, design & SEO/GEO/AEO/a11y audits, read-only local file intel, and **43**-tool MCP server. **Zero API keys required by default.**

```bash
# Run immediately via npx & open the interactive `bs install` wizard
npx @priaansh-gupta/beast-search

# Or install globally
npm install -g @priaansh-gupta/beast-search
bs install

# Or run MCP directly in your IDE config
npx -y @priaansh-gupta/beast-search mcp
```

## Highlights (`v0.3.0`)

- **Zero-Key Core:** Meta-search (`29/30` accuracy, `0.7565s` med, `20.57 MiB` RSS), stealth fetch (`44/61` bot-protection suite, `1.4579s` med, `41.42 MiB` RSS), deep research, shopping & coupons (`bs shop`/`bs deals`), Lead Finder (`bs prospects`), official legal & regulatory (`bs legal`), consumer safety (`bs safety`), price/page watch (`bs watch`), jobs, investors, visas, communities, music/SFX, events/vendors/sponsors, academia, Identity Lookup (`bs hunter`/`bs osint`), docs, packages, news feeds, design, and SEO/GEO/AEO/`--a11y` audits.
- **Ultra-Lean MCP (`43` tools):** `--mode discover` exposes all **43** tools via meta-router in **`1,022` RPC chars** (`-96.3%` vs `full` `25,680` chars); `--mode lean` is **`1,033` RPC chars** (2 tools); `--mode full --compact-schemas` is **`12,952` RPC chars** (`-49.7%`).
- **Self-Healing `ErrorEnvelope`:** Structured CLI and MCP errors return `code`/`error`, `message`/`why`, `did_you_mean`, `retry_example`/`example`, and `hint`/`suggestion` so agents recover on the first retry.
- **Skill Security:** `bs skill-search` scans agent skills and `mcp.json` statically with zero code execution and SHA-256 rug-pull pinning.
- **Optional Social/Media BYOK:** Configured strictly through host-native masked fields (`mcpb`, Claude Code `userConfig`, Cursor `variables`) or local env vars (`required: false`). Never paste API keys or OTPs in chat.
- **Memory-Safe & Audited:** `#![forbid(unsafe_code)]` across all 14 pure-Rust crates (`688` passed / `0` failed / `0` ignored, `0` `unsafe {` blocks, `0` CVEs via `cargo-audit`).

## Documentation

Full docs, SDKs, FAQ, benchmarks, and release notes live in the repository:

- [README](https://github.com/priaansh-gupta/beast-search#readme)
- [Docs Index (62 Guides)](https://github.com/priaansh-gupta/beast-search/blob/main/docs/README.md)
- [SDK Guide (Rust, Python, TypeScript, Go)](https://github.com/priaansh-gupta/beast-search/blob/main/docs/sdk.md)
- [FAQ](https://github.com/priaansh-gupta/beast-search/blob/main/FAQ.md)
- [Features](https://github.com/priaansh-gupta/beast-search/blob/main/FEATURES.md)
- [Benchmarks](https://github.com/priaansh-gupta/beast-search/blob/main/BENCHMARKS.md)

## License

Licensed under **AGPL-3.0-only** ([`LICENSE`](https://github.com/priaansh-gupta/beast-search/blob/main/LICENSE)). Commercial dual license available; see [`CLA.md`](https://github.com/priaansh-gupta/beast-search/blob/main/CLA.md).

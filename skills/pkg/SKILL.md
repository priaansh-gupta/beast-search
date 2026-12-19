---
name: pkg
description: "Package metadata across 12 registries plus manifest scanning and OSV security advisories."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/pkg` (`bs pkg`)

Look up package versions, licenses, and metadata across 12 registries (`crates`, `npm`, `pypi`, `go`, `maven`, `nuget`, `rubygems`, `packagist`, `hex`, `pub`, `cocoapods`, `homebrew`), or scan local manifests/lockfiles against OSV `v1/querybatch` security advisories.

## When to Use

- Checking the latest stable version, license, or description of a package
- Auditing `Cargo.toml`, `Cargo.lock`, `package.json`, and other manifests for known CVEs
- Verifying dependency health before adding or upgrading a library

## CLI Usage

```bash
# Single package lookup with OSV advisories (enabled by default)
bs pkg serde --ecosystem crates --json
bs pkg zod --ecosystem npm --json

# Scan a dependency manifest or lockfile
bs pkg --manifest Cargo.lock --advisories --json
```

## MCP Usage

- **Full / custom mode:** `pkg(name?, ecosystem?, manifest?, advisories?)`

## Notes

- Zero API keys required.
- Advisories are checked via OSV by default (`--advisories true`).
- Pair with `/docs` for API usage or `/git` for repo architecture inspection.

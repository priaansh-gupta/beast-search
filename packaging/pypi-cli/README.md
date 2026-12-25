# `beast-search-cli`

Zero-dependency Python launcher for **[Beast Search (`bs`)](https://github.com/priaansh-gupta/beast-search)** (`AGPL-3.0-only`).

On first invocation it downloads the matching prebuilt native `bs` binary from GitHub Releases, verifies its **SHA-256** checksum against the published `.sha256` asset, caches it locally, and executes it transparently.

```bash
# Run without installing globally
uvx --from beast-search-cli bs search "rust async"

# Or install via pip / pipx
pip install beast-search-cli
bs --version
```

For the typed Python SDK wrapper (which imports cleanly in Python code), install `beast-search` instead (`sdk/python/`).

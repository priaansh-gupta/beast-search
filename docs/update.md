# Self-Update (`bs update` / `bs upgrade`)

`bs update` (alias `bs upgrade`) checks GitHub Releases for a newer version of `bs`, downloads the matching platform archive, verifies its SHA-256 checksum against the published `.sha256` file, and replaces the current executable safely. Pass `--check` to inspect without installing or `--version <TAG>` to pin a specific release.

## Part 1 — Marketing Overview

Keeping a standalone CLI binary current should not require remembering which package manager installed it or manually downloading archives, verifying checksums, and overwriting files on `PATH`. Unverified curl-to-shell update scripts are also a needless supply-chain risk.

`bs update` handles release checks and cryptographic integrity verification right inside the tool. Before touching your executable, it validates the version tag, enforces strict download and extraction limits, and verifies the archive checksum. If anything mismatches, it aborts immediately and leaves your current installation intact.

**Who uses `bs update`:**
- **Individual developers** staying current without remembering which package manager installed `bs`.
- **Security-conscious teams** requiring verified downloads instead of ad-hoc curl-to-shell scripts.
- **Automation maintainers** auditing whether a newer release is available without modifying production systems.

---

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    A["bs update (CLI)"] --> B{"--version given?"}
    B -- Yes --> C["normalize_and_validate_tag"]
    B -- No --> D["GitHub Releases API (latest)"]
    C --> E["is_newer_version(current, candidate)"]
    D --> E
    E -- "Up to date" --> F["Print already up to date"]
    E -- "Newer & --check" --> G["Print available version"]
    E -- "Newer & install" --> H["Download .sha256 (<=16 KiB) + archive (<=64 MiB)"]
    H --> I{"SHA-256 Match?"}
    I -- No --> J["Abort (SHA-256 mismatch)"]
    I -- Yes --> K["Extract binary (<=128 MiB)"]
    K --> L["replace_executable (atomic)"]
```

### Exact CLI Syntax & Flags

```text
bs update [OPTIONS]
bs upgrade [OPTIONS]
```

| Flag | Default | Description |
| --- | --- | --- |
| `--check` | `false` | Check whether a newer version is available without installing it. |
| `--version <TAG>` | latest release | Install a specific release tag (for example `v0.2.0` or `0.2.0`). |

Common examples:

```bash
# Check if a newer release exists without modifying anything
bs update --check

# Update to the latest verified GitHub Release
bs update

# Alias form
bs upgrade

# Install a specific release tag
bs update --version v0.2.0
```

### Supported Prebuilt Platform Assets

| OS / Arch | Archive | Binary |
| --- | --- | --- |
| `linux/x86_64` | `bs-x86_64-unknown-linux-musl.tar.gz` | `bs` |
| `linux/aarch64` | `bs-aarch64-unknown-linux-musl.tar.gz` | `bs` |
| `macos/aarch64` | `bs-aarch64-apple-darwin.tar.gz` | `bs` |
| `macos/x86_64` | `bs-x86_64-apple-darwin.tar.gz` | `bs` |
| `windows/x86_64` | `bs-x86_64-pc-windows-msvc.zip` | `bs.exe` |

On other targets (such as `windows/aarch64`), `bs update` exits with guidance to run `cargo install bs-cli`.

### `config.toml` Toggles

`bs update` does not read or modify `config.toml`; your configuration and IDE MCP registrations stay intact across binary updates.

### Integrity, Caps & Self-Healing Rules

- **Tag validation:** Accepts only `v<semver>` tags starting with a digit and containing `[A-Za-z0-9._-]` (rejects `..` path traversal).
- **Size caps:** Limits `.sha256` downloads to `16 KiB`, release archives to `64 MiB`, and extracted binaries to `128 MiB`.
- **No stealth spoofing for API/CDN:** Fetches GitHub Releases API and release assets directly (`ImpersonateProfile::None`, `solve_challenges = false`, `allow_fallbacks = false`) with `beast-search/<version>` User-Agent.
- **Self-healing error example:** If a downloaded archive fails verification, `bs update` aborts before replacing the binary:

```text
Error: SHA-256 mismatch for bs-x86_64-pc-windows-msvc.zip: expected <hash>, got <hash>
```

### Honest Zero-Key Boundaries

- Uses the public unauthenticated GitHub Releases API (no GitHub token required).
- Subject to GitHub's standard unauthenticated API rate limit per IP; if you hit HTTP 403/429 on a shared network, pass `--version <TAG>` directly or retry later.
- Only updates when the candidate semver is strictly newer than the running binary.

### FAQ

**Does `bs update` verify downloads before replacing my binary?**
Yes. It downloads the release's `.sha256` checksum file first, computes the SHA-256 digest of the downloaded archive, and aborts without touching your executable if they do not match.

**How do I update only when I'm ready to install?**
Run `bs update --check` first; it prints either `Beast Search is already up to date` or `Update available: v<current> -> <latest>` without downloading the archive.

**What if I installed `bs` via npm or Cargo?**
You can still run `npm install -g @priaansh-gupta/beast-search` or `cargo install bs-cli` instead of `bs update` if you prefer your package manager to track versions.

[Docs Index](README.md)

# Upgrading Beast Search (`bs`)

This guide covers breaking changes, behavioral shifts, and recommended migration steps when upgrading to **Beast Search `v0.5.0`** (Rust `1.101.0`, MSRV `1.101`).

For benchmark deltas and PGO notes, see [`BENCHMARKS.md`](BENCHMARKS.md).

---

## Upgrading to `v0.5.0`

### 1. Single-Tool MCP Interface (`bs_run`)

`v0.5.0` consolidates the MCP server surface into a single read-only tool with zero user-facing MCP server `--mode` or `--tools` flags and no `bs_config` tool:

- **Tool name:** `bs_run`
- **Tool annotations:** `readOnlyHint: true`, `destructiveHint: false`, `idempotentHint: true`
- **Canonical actions:** `53` read-only actions routed through `bs_run` (`52` leaf `batch` actions, including `markets` as action `#53`)

**Action required:**

- Update agent prompts, allowlists, and MCP client configs that pinned individual legacy tool names or passed MCP server `--mode` / `--tools` flags to allow `bs_run`.
- Pass the desired action name and arguments in the `bs_run` payload. Legacy per-command tool listings are no longer advertised in `tools/list`.

### 2. Workspace Layout (`14` Crates) & MSRV `1.101`

The workspace is consolidated into **`14` pure-safe-Rust crates** (`#![forbid(unsafe_code)]`, Edition `2024`, **MSRV `1.101`**, `trim-paths = "object"` in `[profile.release]`):

- Legacy `bs-news` has been merged into **`bs-social::news`**.

**Action required (Rust library consumers only):**

- Upgrade your Rust toolchain to **`1.101.0`+** (`rustup update stable`).
- Replace direct dependencies on `bs-news` with `bs-social` and import news functionality from `bs_social::news`.
- CLI users and MCP clients require no change for this crate consolidation.

### 3. Fail-Closed Local Root Access (`allow_local_roots = []`)

Local filesystem access across every local-path MCP action is strictly fail-closed by default:

- Default configuration: **`allow_local_roots = []`** (no local directories are exposed until explicitly allowlisted).
- Protected actions include `local` (incl. `props`, `scan`, `sessions`), `git` (`ingest`, `diagram`, `wiki`), `skill_search` (`target`, `verify_pin`), `pkg` (`manifest`), `colors` (`from_image`), and `design` (`lint`).

**Action required:**

- If your MCP or automation workflow inspects local directories, explicitly configure permitted directories in `allow_local_roots` in your `bs` config.
- Verify your active configuration with `bs status --json`.

### 4. Fail-Closed Credential Keyring (`bs auth`)

Credential storage and lookup via **`bs auth`** now fail closed (`KEYRING_UNAVAILABLE`) when the OS keyring is unavailable or locked:

- No silent plaintext fallback is performed on keyring errors. An encrypted AEAD `auth.enc` fallback requires explicit `--accept-tos --allow-plaintext-auth-file` opt-in.

**Action required:**

- Run `bs auth` to verify or re-register optional credentials in the system keyring.
- In headless CI or container environments without a keyring daemon, supply optional secrets explicitly via environment variables or host-native masked fields.

### 5. Unified Agent Skill (`1` Skill + `7` Lazy References)

The agent skill bundle is consolidated into **1 unified skill** (`skills/beast-search/SKILL.md`) with **7 lazy-loaded reference files** under `skills/beast-search/references/` to keep context budgets compact.

### 6. On-Device Intelligence (`local_runtime`), New CLI Subcommands & Data Packs

`v0.5.0` adds first-class observability, automation, and honest on-device runtime scoping:

- **`bs status --json`**: Emits structured runtime status (including the 7-field `RuntimeAssetsStatus` schema) for scripting and health checks.
- **`bs hook`**: Manages native Rust lifecycle hook integrations across hook-capable IDEs.
- **`bs analytics`**: Inspects local usage and telemetry summaries stored in `redb`.
- **`local_runtime`**: Pure safe-Rust (`#![forbid(unsafe_code)]`) custom-packed local runtime:
  - `static-embed` (**shipped**): instant CPU semantic indexing engine (`~29 MiB` cached on disk, `~3.7 MiB` packed, integrity-verified SHA-256, zero cloud calls, graceful offline fallback).
  - `compact-extract` (**deterministic fallback**): `compact_extract_ready: false`; structured extraction uses fast pure-Rust deterministic parsers (`JSON-LD`, hydration blobs, HTML tables, DOM density, PDF/markup extractors) with zero neural extraction download.
- **Data packs & overlays:** `10` real `ruzstd` Tier-A packs (`636,640 B` compressed / `15 MiB` cap), **`OVERLAY_NAMES = 14`**, **`PACK_NAMES = 11`**.

---

## Upgrade Checklist

1. **Upgrade the binary** using your original install method (npm, Homebrew, Scoop, Cargo, Python `uvx`, or release archive).
2. **Verify version and health:**
   ```powershell
   bs --version
   bs status --json
   ```
3. **Update MCP allowlists** to permit the single `bs_run` tool (`53` canonical read-only actions, `markets` #53) and remove legacy MCP server `--mode` / `--tools` flags.
4. **Confirm security defaults:** keep `allow_local_roots = []` unless local inspection is required, and verify optional credentials via `bs auth`.
5. **Update Rust imports** (SDK/library embedders only): upgrade to Rust `1.101.0+` and migrate `bs-news` references to `bs_social::news`.

---

License: `AGPL-3.0-only` · Source: [github.com/priaansh-gupta/beast-search](https://github.com/priaansh-gupta/beast-search)

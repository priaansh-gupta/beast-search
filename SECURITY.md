# Security Policy

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `0.5.x` | Yes |
| `0.4.x` | Security fixes only |

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, report security issues privately using GitHub Security Advisories:

- [Open a Private Security Advisory](https://github.com/priaansh-gupta/beast-search/security/advisories/new)

When reporting an issue, please include:

- A clear description of the vulnerability and affected crate or CLI/MCP flag.
- Steps to reproduce or a minimal proof of concept.
- The `bs --version` output and operating system.

You can expect an initial acknowledgment within **72 hours**, followed by an assessment and coordinated disclosure timeline once a fix is verified.

## Audit & Dependency Posture (`v0.5.0`)

- **Memory safety:** `#![forbid(unsafe_code)]` across all **14 workspace crates** and `bs-cli/src/main.rs` (`0` `unsafe {` blocks, `MSRV 1.101` / Rust `1.101.0`, `trim-paths = "object"`).
- **`cargo-audit`:** **`0` vulnerabilities** verified on the `v0.5.0` dependency graph.
- **`cargo-deny`:** Exit **`0`**, license policy enforced for **`AGPL-3.0-only`** compatibility across the dependency graph (see [`LICENSE`](LICENSE)); zero new mandatory C FFI added (`ruzstd`, `ed25519-dalek`, `chacha20poly1305`, `jaq-core`, `quick-xml`, `serde-sarif` are pure Rust).
- **Clone-ledger provenance:** `96` verified 14-column clean-room reference audit entries with pinned commit SHAs and SPDX licenses.

## Remote Runtime Assets & SHA-256 Verification (`static-embed`)

Beast Search ships zero bundled neural model weights in the binary. For on-device semantic indexing (`static-embed`), `bs` fetches unmodified public artifacts into the unified OS cache directory (`BS_CACHE_DIR` → `XDG_CACHE_HOME` → OS cache dir under `beast-search/models/`), checks SHA-256 digests before atomic pointer swaps, and skips network access cleanly when `CI=1`, `--offline`, `--no-fetch-runtime`, or `BS_OFFLINE=1` is set.

- **Detached manifest signatures:** Runtime manifests are verified using pure-Rust `ed25519-dalek` detached signatures (`fail-closed` when a required signature is missing, malformed, or signed by an untrusted/weak key).
- **Pinned `static-embed` artifact URLs (`MIT`, unauthenticated, `gated: false`):**
  - `model.safetensors`: `https://huggingface.co/minishlab/potion-base-8M/resolve/bf8b056651a2c21b8d2565580b8569da283cab23/model.safetensors`
    - Size: `30,236,760` bytes (`28.84 MiB`)
    - SHA-256: `f65d0f325faadc1e121c319e2faa41170d3fa07d8c89abd48ca5358d9a223de2`
  - `vocab.txt`: `https://huggingface.co/minishlab/potion-base-8M/resolve/bf8b056651a2c21b8d2565580b8569da283cab23/vocab.txt`
    - Size: `219,690` bytes (`214.5 KiB`)
- **Structured extraction (`compact-extract`):** No neural extraction model is downloaded in `v0.5.0` (`compact_extract_ready: false`); structured extraction runs pure-Rust deterministic parsers (`JSON-LD`, hydration blobs, HTML tables, DOM density, PDF/markup extractors) with zero external downloads.

## Security Design Scope

Beast Search enforces these boundaries by default:

- **SSRF protection & DNS pinning:** Only `http://` and `https://` targets are allowed. Loopback, private, link-local, CGNAT, ULA, IPv4-mapped IPv6, NAT64, 6to4, and metadata IP ranges are blocked, with DNS resolution pinned prior to connection and re-checked on every redirect (`MAX_REDIRECTS = 5`). Webhook validation shares `bs_core::ssrf::is_public_ip`.
- **Fail-closed `allow_local_roots = []`:** Every local-path MCP action (`local` incl. `props`/`scan`/`sessions`, `git` `ingest`/`diagram`/`wiki`, `skill_search` `{target, verify_pin}`, `pkg.manifest`, `colors.from_image`, and `design.lint`) is denied by default until directories are explicitly allowlisted. Per-tool `batch` taint blocking prevents indirect local-path access. A strict denylist blocks `.git`, `.ssh`, `.env*`, and credential files with symlink-loop and ADS/TOCTOU guards.
- **Fail-closed `bs auth` OS keyring:** Credential storage fails closed with `KEYRING_UNAVAILABLE` if the OS keyring is unavailable or locked. Plaintext fallback is never silent; encrypted `chacha20poly1305` `auth.enc` storage with CSPRNG keys/nonces requires explicit `--accept-tos --allow-plaintext-auth-file` opt-in. Secrets are redacted in `Debug` output.
- **Decompression, XML & archive caps:** Pure-Rust `ruzstd` decodes the `10` bundled Tier-A data packs (`636,640 B` / `15 MiB` cap); HTTP gzip decompression is capped at **`64 MiB`**; streaming `quick-xml` rejects `DocType`, entity expansion, and depth `> 16`; `bs skill-search` caps zip extraction at **`16 MiB`** with strict traversal/drive-letter rejection; `bs colors --from-image` enforces a **`32 MiB`** inflate guard with truncated `FDICT` checks; and `bs update` caps tar/zip extraction at **`128 MiB`** (`.sha256` downloads at **`16 KiB`**) with SHA-256 verification and atomic swaps.
- **Offline QuickJS-NG sandbox:** JavaScript challenges execute inside an isolated QuickJS-NG runtime (`16 MiB` heap, `256 KiB` stack, `5s` timeout) with zero filesystem, network, process, or environment access.
- **1-tool read-only MCP & HTTP hardening:** `bs_run` exposes `53` canonical read-only actions (`readOnlyHint: true`, `destructiveHint: false`, `idempotentHint: true`). `bs mcp --http` requires Bearer authentication and loopback binding by default unless explicitly overridden (`--no-auth`), with `Origin` rejection (`403`), `Host` allowlists, `1 MiB` request cap, rate limiting, and `2 MiB` streaming body cutoff. Oversized outputs write isolated spill files with truncation hints.
- **Official-domain visa guard:** `bs visas` and `bs academia visa` restrict portal records to verified official government domains (anti-spoofing) and omit hardcoded stale fee schedules.
- **Prompt-injection hygiene:** `--wrap-untrusted` neutralizes untrusted delimiter sequences in fetched web content.
- **Licensing:** Distributed under **[`AGPL-3.0-only`](LICENSE)** (commercial dual license available; see [`CLA.md`](CLA.md)).

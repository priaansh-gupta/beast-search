# Security Policy

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `0.2.x` | Yes |
| `0.1.x` | Security fixes only |

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, report security issues privately using GitHub Security Advisories:

- [Open a Private Security Advisory](https://github.com/priaansh-gupta/beast-search/security/advisories/new)

When reporting an issue, please include:

- A clear description of the vulnerability and affected crate or CLI/MCP flag.
- Steps to reproduce or a minimal proof of concept.
- The `bs --version` output and operating system.

You can expect an initial acknowledgment within **72 hours**, followed by an assessment and coordinated disclosure timeline once a fix is verified.

## Audit & Dependency Posture (`v0.2.0`)

- **Memory safety:** `#![forbid(unsafe_code)]` across all **14 workspace crates** and `bs-cli/src/main.rs` (`0` `unsafe {` blocks).
- **`cargo-audit`:** **`0` known CVEs**. *(Note: `fxhash@0.2.1` triggers an unmaintained-crate informational warning via a transitive dependency; it has no known CVE.)*
- **`cargo-deny`:** License policy enforced for **`AGPL-3.0-only`** compatibility across the dependency graph (see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE)).

## Security Design Scope

Beast Search enforces these boundaries by default:

- **SSRF protection & DNS pinning:** Only `http://` and `https://` targets are allowed. Loopback, private, link-local, CGNAT, ULA, IPv4-mapped IPv6, NAT64, 6to4, and metadata IP ranges are blocked, with DNS resolution pinned prior to connection and re-checked on every redirect (`MAX_REDIRECTS = 5`). Webhook validation shares `bs_core::ssrf::is_public_ip`.
- **Decompression & archive caps:** HTTP gzip decompression is capped at **`64 MiB`**, `bs skill-search` caps zip extraction at **`16 MiB`** with strict traversal/drive-letter rejection, `bs colors --from-image` enforces a **`32 MiB`** inflate guard with truncated `FDICT` checks, and `bs update` caps tar/zip extraction at **`128 MiB`** (`.sha256` downloads at **`16 KiB`**) with SHA-256 verification and atomic swaps.
- **Offline QuickJS-NG sandbox:** JavaScript challenges execute inside an isolated QuickJS-NG runtime (`16 MiB` heap, `256 KiB` stack, `5s` timeout) with zero filesystem, network, process, or environment access.
- **HTTP MCP hardening & spill-file isolation:** `bs mcp --http` requires Bearer authentication and loopback binding by default unless explicitly overridden (`--no-auth`), with `Origin` rejection (`403`), `Host` allowlists, `1 MiB` request cap, rate limiting, and `2 MiB` streaming body cutoff. Oversized MCP tool outputs write isolated spill files with truncation hints rather than flooding client context windows.
- **Official-domain visa guard:** `bs visas` and `bs academia visa` restrict portal records to verified official government domains (anti-spoofing) and omit hardcoded stale fee schedules.
- **Read-only `bs local` safety gate:** `bs local` (`bs find`) is strictly read-only and excluded from MCP unless `allow_local_roots` is explicitly configured. A strict denylist blocks `.git`, `.ssh`, `.env*`, and credential files across traversal, fast paths, archives, and live watchers, with symlink-loop and ADS/TOCTOU guards.
- **Optional social-only BYOK & privacy:** Secrets (`required: false`) are accepted only via host-native masked fields (`mcpb`, Claude Code `userConfig`, Cursor `variables`) or local env vars, redacted in `Debug` logs, and sanitized on unset `${...}` templates. Personal browser profiles are never read or automated.
- **Prompt-injection hygiene:** Opt-in `--wrap-untrusted` neutralizes untrusted delimiter sequences in fetched web content.
- **Licensing:** Distributed under **[`AGPL-3.0-only`](LICENSE)** (commercial dual license available; see [`CLA.md`](CLA.md)).

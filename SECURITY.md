# Security Policy

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `0.1.x` | Yes |

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, report security issues privately using GitHub Security Advisories:

- [Open a Private Security Advisory](https://github.com/priaansh-gupta/beast-search/security/advisories/new)

When reporting an issue, please include:

- A clear description of the vulnerability and affected crate or CLI/MCP flag.
- Steps to reproduce or a minimal proof of concept.
- The `bs --version` output and operating system.

You can expect an initial acknowledgment within **72 hours**, followed by an assessment and coordinated disclosure timeline once a fix is verified.

## Security Design Scope

Beast Search enforces these boundaries by default:

- **Memory safety**: `#![forbid(unsafe_code)]` across all 10 workspace crates (`0` unsafe blocks).
- **SSRF protection**: Only `http://` and `https://` targets are allowed. Loopback, private, link-local, CGNAT, ULA, IPv4-mapped IPv6, NAT64, and metadata IP ranges are blocked, with DNS resolution pinned prior to connection and re-checked on every redirect.
- **HTTP MCP authentication**: `bs mcp --http` requires Bearer authentication and loopback binding by default unless explicitly overridden (`--no-auth`), plus `Origin` and `Host` checks and rate limits.
- **Offline challenge sandbox**: JavaScript challenges run inside an isolated QuickJS-NG runtime (`16 MiB` heap, `256 KiB` stack, `5s` timeout) with zero filesystem, network, process, or environment access.
- **Fail-closed local search**: `bs local` is excluded from MCP unless `allow_local_roots` is explicitly configured. A strict denylist blocks `.git`, `.ssh`, `.env*`, and credential files across traversal, fast paths, and live watchers.

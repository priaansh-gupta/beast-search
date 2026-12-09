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

Beast Search enforces the following boundaries by default:

- **Memory safety**: `#![forbid(unsafe_code)]` across all workspace crates.
- **SSRF protection**: Only `http://` and `https://` targets are allowed. Loopback, private, link-local, and metadata IP ranges are blocked, with DNS resolution pinned prior to connection.
- **HTTP MCP authentication**: `bs mcp --http` requires Bearer authentication and loopback binding by default unless explicitly overridden (`--no-auth`).
- **Offline challenge sandbox**: JavaScript challenges run inside an isolated QuickJS-NG runtime with strict memory and execution limits.

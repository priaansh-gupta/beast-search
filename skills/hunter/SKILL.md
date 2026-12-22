---
name: hunter
description: "Handle lookup across 480+ sites, RDAP, CT subdomains, and tech-stack fingerprinting."
license: "AGPL-3.0-only"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — Identity Lookup (`/hunter`, `bs hunter`, alias `bs osint`)

Passive reconnaissance and domain/identity lookup: username checks across 480 declarative site signatures, IANA RDAP domain registration records, Certificate Transparency subdomain discovery (`crt.sh` with CertSpotter and HackerTarget fallbacks), and Wappalyzer-compatible technology stack fingerprinting.

## When to Use

- Checking username/handle availability or public presence (`--handle`)
- Inspecting domain ownership and registration metadata (`--rdap`)
- Enumerating passive subdomains from CT logs (`--subdomains`)
- Fingerprinting frameworks, CDNs, and server stacks without a browser (`--tech`)

## CLI Usage

```bash
# Username handle lookup (alias: bs osint)
bs hunter octocat --handle --limit 50 --json

# Domain RDAP registration lookup
bs hunter example.com --rdap --json

# Passive CT subdomain enumeration
bs hunter example.com --subdomains --json

# Technology stack fingerprinting
bs hunter https://example.com --tech --json
```

## MCP Usage

- **Full / custom mode:** `hunter` / `osint` (supports target + mode flags)

## Notes

- Primary command is `bs hunter`; `bs osint` remains a backwards-compatible alias.
- Zero API keys required; strictly passive and non-destructive.
- Respect privacy, terms of service, and authorized-scope boundaries.

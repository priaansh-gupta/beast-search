---
name: sources
description: "Manage 14 fail-safe source overlays and OPML 2.0 feed imports without recompiling."
license: "AGPL-3.0-only"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/sources` (`bs config sources`)

## 1. Scope
- **Use when:** Adding custom RSS/Atom feeds, OPML 2.0 subscriptions, community lists, ATS employers, or registry overlays without editing Rust source code.
- **Do NOT use when:** Modifying embedded built-in catalogs or bypassing SSRF checks (overlays are still SSRF-validated).

## 2. Intent Decision Table

| Intent | CLI | MCP |
| :--- | :--- | :--- |
| List overlay domains | `bs config sources list` | CLI-only configuration |
| Scaffold starter overlay dir | `bs config sources init` | CLI-only configuration |
| Validate overlay TOML/JSON | `bs config sources validate` | CLI-only configuration |
| Import OPML 2.0 feeds | `bs config sources import-opml <file.opml>` | CLI-only configuration |
| Export feeds as OPML 2.0 | `bs config sources export-opml <out.opml>` | CLI-only configuration |

## 3. Canonical `--json` Commands

```bash
bs config sources list --json
bs config sources init
bs config sources validate --json
bs config sources import-opml feeds.opml
bs config sources export-opml backup.opml
```

## 4. Error-Recovery Table

| Symptom | Exact Fix |
| :--- | :--- |
| Overlay validation error | Run `bs config sources validate` to locate the exact malformed file/field |
| Non-public `xmlUrl` skipped | Overlays accept public `http://`/`https://` URLs only (SSRF guard) |
| Duplicate feed entries | Automatically deduplicated against the built-in 258 RSS/Atom feeds |
| Missing overlay directory | Run `bs config sources init` to scaffold safely |

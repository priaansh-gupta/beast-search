---
name: files
description: "Read-only local file search, properties, MIME spoof checks, archives, duplicates, and threat scans."
license: "AGPL-3.0-only"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/files` (`bs find` / `bs files`)

## 1. Scope
- **Use when:** Searching local files, inspecting metadata/SHA-256/magic-byte MIME spoof detection (`--props`), enumerating drives (`--all-drives`), listing archive entries without extraction (`--list-archive`), finding size-bucketed duplicates (`--duplicates`), or running local read-only threat/YARA-like signature scans (`--scan`).
- **Do NOT use when:** Expecting silent file deletion, quarantine, or uploading local files to cloud scanners (100% read-only by default).

## 2. Intent Decision Table

| Intent | CLI | MCP |
| :--- | :--- | :--- |
| Search local files | `bs find "<query>" [--all-drives] --json` | `local(query, path?)` |
| Rich properties & spoof check | `bs find --props <path> --json` | `local(action: "props", path)` |
| Read-only archive listing | `bs find --list-archive <file> --json` | `local(action: "list_archive", path)` |
| Size-bucketed duplicate finder | `bs find --duplicates <dir> --json` | `local(action: "duplicates", path)` |
| Local threat & signature scan | `bs find --scan <path> --json` | `local(action: "scan", path)` |

## 3. Canonical `--json` Commands

```bash
bs find "invoice" --all-drives --limit 20 --json
bs find --props ./sample.pdf --json
bs find --list-archive ./bundle.zip --json
bs find --duplicates ./Downloads --json
bs find --scan ./Downloads/installer.bin --json
```

## 4. Error-Recovery Table

| Symptom | Exact Fix |
| :--- | :--- |
| Extension mismatch warning | `check_extension_spoof` flagged magic bytes vs extension; inspect before opening |
| Suspicious archive entry flag | Entry contains `zip-slip`, absolute path, or null byte; do NOT extract blindly |
| Custom rules not applied | Check rule directory permissions; pure-Rust YARA-like parser skips invalid syntax |
| AV scanner listed, not run | Read-only existence check only; Beast Search never auto-executes or uploads files |

# Local Files & Analytics Reference

Actions: `local` (alias `files`; CLI `bs find` / `bs files`), `analytics`.

## 1. Local File Intelligence (`local`, fail-closed)
- **Fail-closed default**: `allow_local_roots = []`. Any `local` call outside configured allowed roots fails closed with `LOCAL_ROOT_DENIED`.
- **Policy profile**: `BS_POLICY_PROFILE=read-only` excludes `local` (and `analytics`, `watch`) from the `bs_run` action enum and enforces `ACTION_DENIED_BY_POLICY` at runtime.
- **100% read-only**: Beast Search never deletes, quarantines, auto-executes, or uploads local files to cloud scanners.
- **Capabilities**:
  - Search local files (`bs find "<query>" [--all-drives]`)
  - Rich metadata, SHA-256, and magic-byte MIME spoof detection (`--props`; flags `check_extension_spoof`)
  - Read-only archive listing without extraction (`--list-archive`; flags `zip-slip`, absolute paths, or null bytes — do NOT extract blindly)
  - Size-bucketed duplicate finder (`--duplicates`)
  - Local read-only threat / YARA-like signature scan (`--scan`; invalid custom rule syntax is skipped)
- **CLI**:
  ```bash
  bs find "invoice" --all-drives --limit 20 --json
  bs find --props ./sample.pdf --json
  bs find --list-archive ./bundle.zip --json
  bs find --duplicates ./Downloads --json
  bs find --scan ./Downloads/installer.bin --json
  ```
- **MCP**: `{"action":"local","query":"invoice","params_json":{"path":"..."}}` (requires host config to explicitly populate `allow_local_roots`).

## 2. Analytics (`analytics`, read-only over MCP)
- Exposes read-only usage/telemetry summaries over MCP when permitted by startup policy.
- Excluded automatically under `BS_POLICY_PROFILE=read-only` (`ACTION_DENIED_BY_POLICY`).
- Never mutates or exposes user credentials, API keys, or external cookies.

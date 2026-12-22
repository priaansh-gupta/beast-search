# Local File Search, Read-Only File Intel & AI Session Search (`bs local`)

`bs local` (aliases `bs find` / `bs files`) searches local project files by fuzzy path, Tantivy BM25 content, or hybrid ranking, watches approved directories for live events, queries local AI coding session logs across nine providers, and provides **100% read-only file intelligence** (`--props`, `--all-drives`, `--list-archive`, `--duplicates`, `--scan`, `--check-scanners`). It enforces a fail-closed `allow_local_roots` allowlist and blocks sensitive paths like `.git`, `.ssh`, `.env*`, and credential files.

## Part 1 — Marketing Overview

Finding a specific note, config key, disguised executable, or forgotten debugging session on a busy workstation should not require indexing your home directory into a cloud service or running a heavyweight background daemon. Developers and researchers regularly lose time jumping between editor search boxes, terminal greps, archive viewers, and scattered AI chat histories.

`bs local` is a local read-only file intel, MIME spoof, and duplicate scanner packaged inside a single zero-key Rust binary. By default, local access is switched off and **fail-closed** in `config.toml` until you explicitly approve directories via `--allow-local-root` (or `--root` / `--path`) or in your config file. Once approved, it combines fast path matching, BM25 content ranking, archive inspection without disk extraction, SHA-256 duplicate finding, and pure-Rust threat scanning—with zero silent destructive actions.

It replaces scattered desktop indexers, ad-hoc `find`/`grep` pipelines, and manual digging through hidden JSONL session folders when you want to recall what an AI assistant tried last week.

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    A["bs local / find / files (CLI / MCP)"] --> B{"Sub-mode"}
    B -- "--sessions" --> C["Session Discovery (9 providers)"]
    C --> D["Sensitive Path Filter"]
    D --> E["Fuzzy / Snippet Ranker (<=8 MiB/file)"]
    B -- "intel flags" --> INTEL["Read-Only Intel (bs-local::intel)"]
    INTEL --> IP["--props (SHA-256 + MIME spoof)"]
    INTEL --> IA["--all-drives / --list-archive / --duplicates"]
    INTEL --> IS["--scan (YARA-like + git badge) / --check-scanners"]
    B -- "search / --watch" --> F["SecurityPolicy (fail-closed allow_local_roots)"]
    F --> G{"Denied (.git/.ssh/keys)?"}
    G -- Yes --> H["LocalError::SensitivePathDenied"]
    G -- No --> I{"--watch?"}
    I -- Yes --> J["LocalWatcher (live events)"]
    I -- No --> K["Fuzzy / Tantivy BM25 / Hybrid"]
    E --> O["Text or JSON Output"]
    IP --> O
    IA --> O
    IS --> O
    J --> O
    K --> O
```

### Exact CLI Syntax & Flags

```text
bs local [OPTIONS] [QUERY]
```

| Flag / Arg | Default | Description |
| --- | --- | --- |
| `[QUERY]` | required unless `--watch` or `--sessions` | Search query string. |
| `--sessions` | `false` | Search local AI coding session logs (`claude`, `claude-desktop`, `codex`, `cursor`, `antigravity`, `pi`, `prime-agent`, `aistudio`, `gemini-cli`). |
| `--allow-local-root <PATH>` | `config.toml` | Repeatable allowed root directory (aliases: `--root`, `--path`). |
| `--watch` | `false` | Stream live filesystem events from allowed roots until `Ctrl+C`. |
| `--mode <MODE>` | `hybrid` | Search mode: `fuzzy` (`path`), `bm25` (`content`), or `hybrid`. |
| `--limit <N>` | `25` | Maximum number of results returned. |
| `--props <PATH>` | none | Read-only rich properties: ISO-8601 UTC timestamps, flags, SHA-256 (`<=64 MiB`), UTF-8 preview (`2 KiB`), and magic-byte MIME spoof detection. |
| `--all-drives` | `false` | Enumerate mounted drives across the host. |
| `--list-archive <PATH>` | none | Read-only archive listing for `.zip`, `.tar`, and `.tar.gz` (zero extraction; flags `zip-slip`, absolute paths, drive prefixes, null bytes). |
| `--duplicates` | `false` | Size-bucketed duplicate finder; computes streaming SHA-256 only on size collisions. |
| `--scan <PATH>` | none | Pure-Rust heuristic/signature threat scan with YARA-like rules and git status badge (**never uploads or executes files**). |
| `--check-scanners` | `false` | Read-only existence check for installed local AV scanners (never executed). |
| `--json` | `false` | Emit structured JSON instead of formatted text lines. |

Common examples:

```bash
# Hybrid path + BM25 content search inside the current repo
bs local "Cargo.toml" --root . --json

# BM25 content-only search across two approved roots
bs local "SlidingWindowCounter" --allow-local-root ./crates --allow-local-root ./docs --mode bm25

# Fuzzy path lookup
bs local "install_mcp" --root ./crates --mode fuzzy --limit 10

# Search local AI coding session logs across supported providers
bs local "mcp_mode" --sessions --json

# Watch approved roots for live file changes (JSONL events)
bs local --watch --root ./crates --json
```

### MCP Tool Call & Output

Tool name: `local` (available in `--mode full`, `--mode discover`, or `--mode custom --tools local`). It uses the `allow_local_roots` list from `config.toml`.

Example `tools/call` request:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "local",
    "arguments": {
      "query": "SlidingWindowCounter",
      "mode": "hybrid",
      "limit": 5
    }
  }
}
```

Example JSON output structure (from `bs local --json`):

```json
{
  "path_hits": [
    {
      "path": "./crates/bs-mcp/src/http.rs",
      "score": 82
    }
  ],
  "content_hits": [
    {
      "path": "./crates/bs-mcp/src/http.rs",
      "score": 6.42,
      "snippet": "pub struct SlidingWindowCounter",
      "modified_unix": 1734758400
    }
  ],
  "warnings": []
}
```

### `config.toml` Toggles

By default, `features.local.*` values are `false` for least privilege and privacy:

```toml
allow_local_roots = []

[features.local]
enabled = false
watch = false
ai_sessions = false
```

Update them with `bs config set`:

```bash
bs config set allow_local_roots "/path/to/repo"
bs config set features.local.enabled true
bs config set features.local.watch true
bs config set features.local.ai_sessions true
```

### Caching, Bounds & Security Rules

- **Fail-closed roots:** If `allow_local_roots` is empty and no `--allow-local-root` / `--root` / `--path` is passed, `SecurityPolicy` rejects general file search with `RootNotAllowed`.
- **Sensitive-path denylist:** Unconditionally blocks directory components `.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure`; exact filenames `.netrc`, `.npmrc`, `.pypirc`, `.htpasswd`, `credentials`, `credentials.json`, `secrets.json`, `secrets.yaml`, `secrets.yml`, `id_rsa`, `id_ed25519`, `id_ecdsa`, `id_dsa`, `authorized_keys`, `known_hosts`; and extensions `.pem`, `.key`, `.p12`, `.pfx`, `.kdbx`.
- **Symlink escape protection:** Canonicalizes paths before containment checks and normalizes Windows drive-letter casing, verbatim (`\\?\`), and UNC prefixes.
- **Indexing bounds:** Tantivy BM25 skips binary files and caps indexed files at `2 MiB` (`DEFAULT_MAX_INDEX_FILE_BYTES`). Query length is capped at `2,048` characters.
- **Session log bounds:** `--sessions` scans up to `20,000` files, max directory depth `12`, and `8 MiB` per file, retaining up to `500` non-fatal warnings.
- **Self-healing error example:** Running `bs local` without a query, `--sessions`, or `--watch` returns a clear corrective error:

```text
Error: bs local requires <query> or --sessions / --watch
```

### Honest Zero-Key Boundaries

- `bs local` runs 100% locally with zero API keys and zero network calls.
- It does not perform OCR on scanned PDFs or images unless an optional external `local_ai` backend is explicitly configured (`local_ai.tier` defaults to `off`).
- Binary files, files over `2 MiB`, and sensitive dotfiles are skipped rather than indexed.

### FAQ

**Does `bs local` scan my whole home directory by default?**
No. `features.local.enabled` defaults to `false` and `allow_local_roots` defaults to empty, so you must explicitly pass `--root` / `--allow-local-root` or save roots in `config.toml`.

**Which AI coding assistants does `--sessions` search?**
It discovers local logs from Claude Code (`~/.claude/projects`), Claude Desktop, OpenAI Codex (`~/.codex/sessions`), Cursor, Antigravity (`~/.gemini/antigravity/brain`), Pi, Prime Agent, Google AI Studio, and Gemini CLI.

**Can I run `bs local` inside MCP?**
Yes, but only after adding allowed directories to `allow_local_roots` in `config.toml` and enabling the `local` tool in `full`, `discover`, or `custom` mode.

## Read-Only File Intelligence (`bs find` / `bs files`)

In addition to fuzzy/BM25 search, `--watch`, and `--sessions`, `bs-local::intel` provides **100% read-only** file intelligence with zero silent destructive actions:

- **Rich Properties (`--props`):** Timestamps (ISO-8601 UTC), file flags, streaming SHA-256 (bounded at `64 MiB`), UTF-8 quick-look preview (`2 KiB`), and **magic-byte MIME spoof detection** (`check_extension_spoof` flags disguised PE/ELF/script executables).
- **Multi-Drive Enumeration (`--all-drives`):** Lists mounted drives across the host.
- **Archive-as-Folder Listing (`--list-archive`):** Read-only listing for `.zip`, `.tar`, and `.tar.gz` (zero disk extraction; flags `zip-slip`, absolute paths, Windows drive prefixes, and null bytes).
- **Duplicate Finder (`--duplicates`):** Size-bucketed first, streaming SHA-256 only on size collisions.
- **Local Threat & Signature Scan (`--scan` & `--check-scanners`):** Pure-Rust threat/signature scanner with custom YARA-like rules, git status badges, and read-only existence check for installed local AV scanners (**never uploads or auto-executes files**).
- **Safety Gate:** Any future mutating action requires an explicit `FileActionPlan` + double-confirm `ActionConfirmToken`.

```bash
# Inspect file metadata, SHA-256, and magic-byte MIME spoof check
bs local --props ./suspicious.pdf --json

# List mounted drives (read-only)
bs local --all-drives --json

# Inspect an archive without extracting to disk
bs local --list-archive ./bundle.tar.gz

# Find duplicate files under an approved root
bs local --duplicates --root ./docs --json

# Pure-Rust heuristic / YARA-like scan + check installed local AV binaries
bs local --scan ./download.bin --json
bs local --check-scanners
```

Back to [Docs Index](README.md).

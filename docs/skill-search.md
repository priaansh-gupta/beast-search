# Skill Search & Static Security Inspector (`bs skill-search`)

`bs skill-search` (alias `bs skill`) discovers AI agent skills and runs a 100% static, zero-execution security scan with SHA-256 rug-pull pinning. It checks local folders, `.zip` archives, and `mcp.json` configs before you trust or install them.

Back to [Docs Index](README.md) · [Hunter](hunter.md) · [APIs](apis.md)

## Part 1 — Marketing Overview

AI agent skills and MCP servers are powerful, which also makes them a tempting supply-chain target. A single markdown file or tool manifest can hide prompt-injection instructions, invisible Unicode characters, credential-stealing commands, or silently mutated updates after you install it.

`bs skill-search` acts as an open source agent skill security scanner for MCP tool poisoning and prompt injection. It inspects skill files strictly as text—never executing scripts—and returns a clear `0..=100` risk score, a `safe` / `caution` / `do_not_install` verdict, and exact `file:line` evidence. Save a SHA-256 pin snapshot once, then re-verify later to catch silent drift ("rug pulls").

Security engineers reviewing third-party agent extensions, AI platform leads curating internal skill registries, and individual developers installing community skills use `bs skill-search` to keep their agent environments safe without cloud sandboxes or paid scanning accounts.

**Key highlights:**
- **Zero code execution:** Every file, archive entry, and manifest is parsed strictly as data.
- **Rug-pull protection:** FIPS 180-4 SHA-256 pinning (`--pin` / `--verify-pin`) flags unexpected edits.
- **Discovery + inspection in one command:** Search public registries or audit local paths and `.zip` bundles (`AGPL-3.0-only`).

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    T["Target: keyword, repo, URL,<br/>dir, .zip (<=16 MiB), mcp.json"] --> P["parse_target"]
    P -->|"query / registry"| D["Discovery<br/>(skills.sh, GitHub, MCP Registry)"]
    D --> Rank["BM25F + Popularity + Recency"]
    P -->|"local / archive / manifest"| I["Static Inspector<br/>(Zero Code Execution)"]
    I --> C1["PI-001..003 & UNI-001..004<br/>Prompt Injection & Unicode"]
    I --> C2["EXFIL-001..003 & EXEC-001..005<br/>Secret Exfil & Dangerous Exec"]
    I --> C3["MCP-001..004 & SUP-001..003<br/>Tool Poisoning & Supply Chain"]
    C1 --> V["Score 0..=100 + Verdict + file:line"]
    C2 --> V
    C3 --> V
    I --> Pin["SHA-256 Snapshot<br/>(--pin / --verify-pin)"]
    Rank --> Out["Plain Text or --json"]
    V --> Out
    Pin --> Out
```

### CLI Syntax & Flags

```bash
bs skill-search <TARGET> [OPTIONS]
bs skill <TARGET> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<TARGET>` | required | Keyword query, `owner/repo`, URL, local directory, `.zip` archive, or `mcp.json`. |
| `--pin <PATH>` | none | Save a deterministic SHA-256 pin snapshot JSON file. |
| `--verify-pin <PATH>` | none | Compare current files and tool schemas against a saved pin snapshot. |
| `--limit <N>` | `10` | Maximum discovery results when searching by keyword. |
| `--json` | `false` | Emit structured JSON output including findings and `file:line` spans. |

### Examples

```bash
# Discover skills from public registries with offline fallback
bs skill-search "rust testing" --limit 10

# Inspect a local skill directory statically
bs skill-search ./my-skill

# Inspect a .zip archive or mcp.json file with JSON output
bs skill-search ./skill-bundle.zip --json
bs skill-search ./mcp.json --json

# Save a SHA-256 pin snapshot and verify later for drift
bs skill-search ./my-skill --pin my-skill.pin.json
bs skill-search ./my-skill --verify-pin my-skill.pin.json
```

### Static Check Categories

| Rule Group | What It Detects |
| :--- | :--- |
| `PI-001..003` | Override phrases, hidden HTML comments, YAML frontmatter anomalies |
| `UNI-001..004` | Zero-width characters, bidi/RTL overrides, Unicode tags, mixed-script homoglyphs |
| `EXFIL-001..003` | Sensitive paths (`.env`, `~/.ssh`, `mcp.json`) or token patterns paired with outbound sinks |
| `EXEC-001..005` | `curl \| sh`, `powershell -enc`, `eval`/`exec`/`shell=True`, obfuscated base64/hex payloads |
| `MCP-001..004` | MCP tool poisoning and read-only description-vs-code mismatches |
| `SUP-001..003` | Damerau-Levenshtein typosquatting and SPDX license policy checks |

### Verdicts

| Verdict | Meaning |
| :--- | :--- |
| `safe` | Low risk score; no critical security patterns found. |
| `caution` | Moderate risk findings; review cited `file:line` evidence before installing. |
| `do_not_install` | High-risk prompt injection, exfiltration, execution, or poisoning patterns detected. |

### MCP Tool

Tool name: `skill_search` (available in `full` — 39 tools, `custom`, and `discover` — 2 tools modes).

**Request:**

```json
{
  "name": "skill_search",
  "arguments": {
    "target": "./my-skill"
  }
}
```

**Sample Output (abbreviated):**

```json
{
  "verdict": "safe",
  "risk_score": 0,
  "findings": [],
  "files_scanned": 4
}
```

### Safety Guarantees, Rate Limits & Self-Healing `ErrorEnvelope`

- **Zero code execution:** Scanned scripts and manifests are parsed strictly as text or zip entries.
- **Zip-bomb & traversal guards:** `inspect_skill_zip` enforces a `16 MiB` limit (`MAX_SCAN_ZIP_BYTES`) before reading, and `inspect_skill_zip_bytes` rejects leading `/`, any `..` segment, and Windows drive letters (`C:...`).
- **Deterministic pinning:** Uses FIPS 180-4 SHA-256 (`bs_core::sha256_hex`) across `SKILL.md`, script files, and MCP `tools/list` schema JSON.
- **Self-Healing `ErrorEnvelope`:** Invalid targets, oversized zips, or mistyped flags return an `ErrorEnvelope` with `did_you_mean`, `retry_example`, and `hint`.

### Rust API (`bs_dev::skill_search`)

- `parse_target(raw: &str) -> SkillTarget`
- `discover_skills(fetcher: Option<&dyn Fetcher>, query: &str, opts: &DiscoveryOptions) -> DiscoveryResult`
- `inspect_skill_files`, `inspect_skill_dir`, `inspect_skill_zip`, `inspect_skill_zip_bytes`, `inspect_mcp_json_file`
- `compute_verdict(findings: &[SecurityFinding]) -> (u8, Verdict)`
- `save_pin_file`, `load_pin_file`, `compare_snapshots`

### FAQs

**Does `bs skill-search` run scripts inside the scanned skill?**
No. It is 100% static and zero-execution.

**Can it scan an `mcp.json` file without installing the server?**
Yes. Pass the path to `mcp.json` directly to check tool descriptions, arguments, and poisoning patterns.

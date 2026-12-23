# Package Metadata, OSV Advisories & Upgrade Planning (`bs pkg`)

`bs pkg` is a zero-key **`open source dependency upgrade plan osv cli`** that queries package metadata across 12 language registries, checks local dependency manifests against the Open Source Vulnerabilities (OSV) database, classifies semver deltas (`--latest`), audits manifests (`--check-manifest`), and generates upgrade plans (`--upgrade-plan`).

Back to [Docs Index](README.md) · [Docs Lookup](docs.md) · [Git Intelligence](git.md)

## Part 1 — Marketing Overview

Before adding or bumping a library, developers usually open three browser tabs: one for the registry page to check the latest version and license, one for maintenance signals, and another to see if any known security advisories affect that version. Repeating that across an entire dependency manifest is tedious and easy to skip during a deadline.

`bs pkg` brings those checks into a single fast command. Inspect one package across 12 major language ecosystems, or point it at a local dependency file to audit every listed library for known vulnerabilities, version impact, and inferred changelog links in one pass.

**Who uses `bs pkg`:**
- **Software developers** checking the latest version, license, and maintenance signals before adding a dependency.
- **Security reviewers & DevOps engineers** auditing local manifests against public vulnerability advisories without uploading private files.
- **Solo builders & AI agents** generating clean upgrade plans with zero OAuth logins or per-seat billing.

---

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs pkg / MCP: pkg"] --> Mode{"Mode"}
    Mode -->|"--latest <pkg...>"| Lat["Latest Version & Semver Delta Classifier"]
    Mode -->|"--check-manifest <path>"| Chk["Manifest Parser + Latest Registry + OSV Audit"]
    Mode -->|"--upgrade-plan <path>"| Plan["Semver Impact + Advisory Warnings + Changelog URLs"]
    Mode -->|"--manifest <path>"| Parser["Manifest Parser (Cargo.toml, package.json, etc.)"]
    Mode -->|"package name"| Reg["Registry Client (12 Ecosystems)"]
    Parser --> OSV["OSV Advisory Query (--advisories=true)"]
    Reg --> OSV
    Lat --> Out["Metadata / Plan (Text or --json)"]
    Chk --> Out
    Plan --> Out
    OSV --> Out
```

### CLI Syntax & Flags

```text
bs pkg [name] [OPTIONS]
```

| Flag | Default | Purpose |
| :--- | :--- | :--- |
| `[name]` | required unless manifest/flag | Package name to look up. |
| `--ecosystem <name>` | `crates` | Registry: `crates`, `npm`, `pypi`, `go`, `maven`, `nuget`, `rubygems`, `packagist`, `hex`, `pub`, `cocoapods`, or `homebrew`. |
| `--manifest <path>` | none | Path to a dependency manifest or lockfile (`Cargo.toml`, `package.json`, etc.). |
| `--latest <pkg...>` | none | Check latest published versions with semver delta classification. |
| `--check-manifest <path>` | none | Audit a local manifest against latest registry versions and OSV advisories. |
| `--upgrade-plan <path>` | none | Generate an upgrade plan with semver impact, advisory warnings, and inferred changelog URLs. |
| `--advisories <bool>` | `true` | Query OSV security advisories (`--advisories false` to skip). |
| `--json` | `false` | Emit structured JSON output. |

Global compaction flags (`--text-only`, `--max-chars <N>`, `--budget-tokens <N>`, `--wrap-untrusted`) apply.

### Ecosystem Aliases

- Rust: `crates`, `crates.io`, `cargo`, `rust`
- JavaScript: `npm`, `js`, `node`
- Python: `pypi`, `pip`, `python`
- Go: `go`, `golang`
- Java: `maven`, `mvn`, `java`
- .NET: `nuget`, `dotnet`, `csharp`
- Ruby: `rubygems`, `ruby`, `gem`
- PHP: `packagist`, `composer`, `php`
- Elixir: `hex`, `elixir`
- Dart/Flutter: `pub`, `dart`, `flutter`
- Swift: `cocoapods`, `pods`, `swift`
- macOS/Linux CLI: `homebrew`, `brew`

### Examples

```bash
bs pkg serde --ecosystem crates --json
bs pkg --manifest Cargo.toml --advisories true
bs pkg --latest tokio serde --ecosystem crates --json
bs pkg --check-manifest package.json --json
bs pkg --upgrade-plan Cargo.toml --json
```

### MCP Tool

Tool name: `pkg` (available in `full`, `custom`, and `discover` modes; part of the **43-tool** `full` catalog).

**Request:**

```json
{
  "name": "pkg",
  "arguments": {
    "name": "serde",
    "ecosystem": "crates",
    "advisories": true
  }
}
```

**Sample Response (abbreviated):**

```json
{
  "name": "serde",
  "ecosystem": "crates",
  "version": "1.0.217",
  "license": "MIT OR Apache-2.0",
  "advisories": []
}
```

To scan a local manifest via MCP, omit `name` and pass `"manifest": "./Cargo.toml"`.

### `config.toml` Toggles

```toml
mcp_mode = "custom"
enabled_tools = ["search", "fetch", "pkg"]

[output]
json = false
lean = true
```

### Caching, Rate Limits & Self-Healing Errors

- Each registry query hits the official public JSON API directly with zero API keys.
- Pass `--advisories false` for fast manifest parsing without OSV lookups.
- Missing required inputs return a structured `ErrorEnvelope`:

```json
{
  "error": "config",
  "message": "bs pkg requires <name> or --manifest <path>",
  "retry_example": "bs pkg tokio --ecosystem crates",
  "hint": "Run `bs pkg tokio --ecosystem crates` or `bs pkg --manifest Cargo.toml`."
}
```

### Zero-Key Boundaries

- All 12 registries and the OSV advisory API are queried anonymously with zero API keys.
- Your manifest file stays local; only public package names and versions are sent to OSV when `--advisories` is enabled.
- Transitive vulnerability reachability analysis, automated PR remediation, and private bearer-token registries are outside scope.

### FAQs

**Can I disable OSV advisory checks for a faster metadata lookup?**
Yes. Pass `--advisories false`.

**Does `bs pkg` upload my manifest file anywhere?**
No. It parses the manifest locally and only queries public package metadata and OSV advisories.

[Docs Index](README.md)

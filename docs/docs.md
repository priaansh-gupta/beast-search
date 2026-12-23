# Live Library Documentation Lookup (`bs docs`)

`bs docs` is a zero-key documentation lookup and **`llms.txt` generator and reader CLI** that fetches live library docs across `docsrs`, `mdn`, `pypi`, `npm`, `go`, and `rfc`, diffs cached versions (`--diff`), queries Stack Overflow (`--stackoverflow`), and returns ranked, code-fence-safe Markdown chunks.

Back to [Docs Index](README.md) · [Packages](pkg.md) · [Git Intelligence](git.md)

## Part 1 — Marketing Overview

AI coding assistants often guess outdated library signatures from memory, and hopping between browser tabs to copy current documentation breaks focus. Hosted documentation services solve part of that problem, but they add external accounts, API keys, and extra latency.

Beast Search queries authoritative documentation sources directly from your machine. Look up a library, technical standard, or docs page—optionally pinning a version or topic—and get back the most relevant sections with intact code examples, version comparisons, and community-verified answers.

Who it's for:

- **Software developers** checking current APIs, standards, and upgrade differences without leaving their workflow.
- **AI coding agents** verifying real signatures before writing code instead of guessing stale patterns.
- **Technical writers & reviewers** comparing documentation across versions cleanly and fast.

---

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs docs / MCP: docs"] --> Mode{"Mode"}
    Mode -->|"--llms"| LLMS["Check /llms-full.txt then /llms.txt (DocsCache)"]
    Mode -->|"--diff <pkg>@<v1>..<v2>"| DIFF["Diff Cached Docs Across Two Versions"]
    Mode -->|"--stackoverflow <query>"| SO["Stack Exchange API v2.3 + Accepted Answers"]
    Mode -->|"default"| RES["Ecosystem Resolver (docsrs/mdn/pypi/npm/go/rfc/URL)"]
    LLMS --> FETCH["bs-core Fetch (http/https scheme check)"]
    RES --> FETCH
    FETCH --> RANK["BM25 Rank Code-Fence-Safe Chunks"]
    DIFF --> OUT["Top N Chunks or Diff (Text or --json)"]
    SO --> OUT
    RANK --> OUT
```

### CLI Syntax & Flags

```bash
bs docs <TARGET> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<TARGET>` | required | Library name, RFC id, or direct documentation URL. |
| `--query <STR>` | none | Optional topic query used to rank documentation chunks. |
| `--version <VER>` | latest | Optional package or documentation version pin. |
| `--ecosystem <ECO>` | auto | Explicit ecosystem: `docsrs`, `mdn`, `pypi`, `npm`, `go`, or `rfc`. |
| `--llms` | `false` | Try `/llms-full.txt` then `/llms.txt` via `DocsCache`, verifying `http`/`https` schemes before joining paths. |
| `--diff <pkg>@<v1>..<v2>` | none | Diff cached documentation across two versions. |
| `--stackoverflow <QUERY>` | none | Query the zero-key Stack Exchange API v2.3 and attach accepted answers. |
| `--limit <N>` | `8` | Maximum ranked chunks to return. |
| `--json` | `false` | Emit structured JSON instead of formatted text. |

Global compaction flags (`--text-only`, `--max-chars <N>`, `--budget-tokens <N>`, `--wrap-untrusted`) apply.

### Examples

```bash
bs docs tokio --ecosystem docsrs --query "select"
bs docs rfc9110 --ecosystem rfc --query "caching"
bs docs https://docs.rs/serde/latest/serde/ --llms --json
bs docs --diff tokio@1.40..1.44
bs docs --stackoverflow "rust lifetime elision" --limit 5 --json
```

Ecosystem aliases supported in MCP: `docs.rs`/`rust`, `web`, `python`, `js`/`node`, `golang`.

### MCP Tool

Tool name: `docs` (available in `full`, `discover`, and `custom` modes; part of the **39-tool** `full` catalog).

**Request:**

```json
{
  "name": "docs",
  "arguments": {
    "target": "tokio",
    "ecosystem": "docsrs",
    "query": "Mutex",
    "version": "latest",
    "refresh": false,
    "cache_only": false,
    "max_tokens": 2000
  }
}
```

**Sample Output:**

```markdown
## tokio::sync::Mutex
Source: https://docs.rs/tokio/latest/tokio/sync/struct.Mutex.html

An asynchronous `Mutex`-like type that can be held across `.await` points.
```

### `config.toml` Toggles

```toml
[features.docs]
enabled = true  # Enable bs docs
llms_txt = true # Prefer /llms.txt indexing when available
```

### Caching, Rate Limits & Self-Healing Errors

- In MCP, `docs` supports `refresh: true` to bypass cached docs, `cache_only: true` to read strictly offline from `DocsCache`, and `max_tokens` to cap output size.
- Returned chunks are split on safe boundaries so fenced code blocks are never sliced in half.
- Passing an unknown ecosystem returns a self-healing `ErrorEnvelope`:

```json
{
  "error": "unknown ecosystem 'perl'",
  "did_you_mean": "pypi",
  "retry_example": "bs docs serde --ecosystem docsrs --query \"Serialize\"",
  "hint": "Use one of: docsrs, mdn, pypi, npm, go, rfc, or pass a full URL."
}
```

### Honest Zero-Key Boundaries

- Requires no API keys or hosted indexing account.
- Coverage is strongest for public documentation ecosystems and sites publishing `/llms.txt` or `/llms-full.txt`.
- Private internal documentation behind SSO or corporate VPNs is not accessible unless served on a reachable URL you control.

### FAQs

**Does `bs docs` work offline?**
In MCP, passing `"cache_only": true` reads strictly from previously cached docs without hitting the network.

**Which ecosystems are supported?**
`docsrs` (Rust), `mdn` (Web), `pypi` (Python), `npm` (JavaScript/Node), `go` (Go), and `rfc` (IETF RFCs), plus any direct documentation URL.

[Docs Index](README.md)

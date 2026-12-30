# Git Intelligence (`bs git`)

`bs git` is a zero-key multi-forge **Git Intelligence** CLI and **`codebase pagerank architecture map rust cli`**. It turns public repositories or local directories into LLM-ready digests (`--ingest`, `--compress`), Mermaid module diagrams (`--diagram`), module wikis (`--wiki`), 4-layer Personalized PageRank architecture maps (`--arch`), and pure-Rust system design ADRs with capacity sizing (`--advise`).

Back to [Docs Index](README.md) · [Docs Lookup](docs.md) · [Packages](pkg.md)

## Part 1 — Marketing Overview

Reading an unfamiliar codebase usually takes an hour of clicking through folders, opening nested files, and guessing which module imports what. When you want an AI assistant to explain a library, map its architecture, or draft a design decision record, pasting files by hand wastes context and misses the bigger picture.

Beast Search turns any local or public repository into a crisp digest in seconds. Generate a ranked map of key symbols and layers, or draft a practical architecture decision record complete with storage, caching, scaling trade-offs, and a visual diagram.

Who it's for:

- **Engineers** onboarding onto unfamiliar libraries and open-source projects without slow manual exploration.
- **Architects & tech leads** drafting clear architecture records and system trade-offs rapidly.
- **AI coding agents** navigating large repositories compactly instead of stuffing entire files into context.

---

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    Input["Target (owner/repo, Multi-Forge URL, Local Path, or Query)"] --> Dispatch["CLI: bs git / MCP: git"]
    Dispatch -->|"ingest / diagram / wiki"| Loader["Repo Source Loader (Archive or Local FS)"]
    Dispatch -->|"--arch"| PPR["4-Layer Personalized PageRank (alpha=0.85, 25 iters)"]
    Dispatch -->|"--advise"| Adv["Pure-Rust System Design Advisor (ADR + Sizing + Mermaid)"]
    Dispatch -->|"--search / --awesome"| Reg["Registry Search (GitHub, crates.io, npm, PyPI)"]
    Loader --> Parse["AST / Import Scanner & Filter"]
    Parse --> OutDigest["LLM Digest (--compress)"]
    Parse --> OutDiag["Mermaid Module Diagram"]
    Parse --> OutWiki["Module Wiki & llms.txt"]
    PPR --> OutArch["Skeletonized Symbol Map (--budget-tokens)"]
    Adv --> OutAdv["1-Page ADR + CAP/PACELC + flowchart LR"]
    Reg --> OutList["Ranked Results (Text or --json)"]
```

### CLI Syntax & Flags

```text
bs git <target> [target_arg] [OPTIONS]
```

| Flag | Default | Purpose |
| :--- | :--- | :--- |
| `<target>` | required | Repo slug (`owner/repo`), URL (multi-forge), local path, or action alias (`search`, `ingest`, `diagram`, `wiki`). |
| `[target_arg]` | none | Target argument when using an action alias (e.g., `bs git search tokio`). |
| `--ingest` | default mode | Ingest repository into an LLM-ready digest. |
| `--compress` | `false` | Strip comments and blank lines to shrink digest size. |
| `--diagram` | `false` | Generate a Mermaid module/import architecture diagram. |
| `--wiki` | `false` | Generate a module wiki and `llms.txt` index. |
| `--reverse` | `false` | Build a ready-to-paste rebuild prompt from the repo digest (`gitreverse`). For GitHub repos, also returns `gitreverse_url`. |
| `--history <file>` | none | Show commit history for one file in a local repo or public GitHub repo (`githistory`). Defaults to 20 commits (max 100). For GitHub repos, also returns `githistory_url`. |
| `--arch` | `false` | Build a 4-layer Personalized PageRank symbol map (`alpha=0.85`, 25 power iterations over import/def/ref edges) with skeletonized fitting and token-cap tail shedding. |
| `--budget-tokens <N>` | none | Cap token budget (especially useful with `--arch` and `--ingest`). |
| `--advise` | `false` | Emit a 1-page ADR with storage/API/cache/queue trade-offs, CAP/PACELC posture, failure modes, QPS/storage/egress capacity sizing, and a Mermaid `flowchart LR` diagram. |
| `--search <ecosystem>` | none | Search package registry (`github`, `crates`, `npm`, or `pypi`). |
| `--awesome` | `false` | Search curated `awesome-*` repositories. |
| `--branch <ref>` | default branch | Optional branch or git ref. |
| `--subpath <dir>` | repo root | Optional subpath filter inside the repository. |
| `--limit <n>` | `10` | Maximum search results. |
| `--json` | `false` | Emit structured JSON output. |

### Examples

```bash
bs git BurntSushi/ripgrep
bs git ingest BurntSushi/ripgrep --compress --subpath crates/regex
bs git diagram https://github.com/tokio-rs/tokio --branch tokio-1.x
bs git wiki ./my-local-repo
bs git BurntSushi/ripgrep --reverse
bs git ./my-local-repo --history src/main.rs --limit 20
bs git BurntSushi/ripgrep --history Cargo.toml --branch master --limit 10
bs git ./my-local-repo --arch --budget-tokens 4000
bs git "multi-tenant webhook queue 10k qps" --advise
bs git search "async runtime" --search crates --limit 5
bs git --awesome rust
```

### MCP Tool

Tool name: `git` (available in `full`, `custom`, and `discover` modes; part of the **39-tool** `full` catalog).

**Request:**

```json
{
  "name": "git",
  "arguments": {
    "action": "diagram",
    "target": "BurntSushi/ripgrep",
    "compress": true,
    "limit": 10
  }
}
```

**Sample Response (abbreviated):**

```json
{
  "target": "BurntSushi/ripgrep",
  "action": "diagram",
  "format": "mermaid",
  "content": "flowchart TD\n  rg[\"crates/core\"] --> grep[\"crates/grep\"]"
}
```

### `config.toml` Toggles

```toml
mcp_mode = "custom"
enabled_tools = ["search", "fetch", "git"]

[output]
json = false
lean = true
ansi = true
```

### Caching, Rate Limits & Self-Healing Errors

- Public forge endpoints enforce anonymous rate limits per IP. Use `--subpath` and `--compress` to keep remote reads small, and pass a local directory path whenever you already have a checkout on disk.
- Unknown actions or malformed targets emit an `ErrorEnvelope`:

```json
{
  "error": "config",
  "message": "Invalid target or unsupported ecosystem",
  "retry_example": "bs git search tokio --search crates --limit 5",
  "hint": "Pass owner/repo, a valid http(s) URL, a local path, or use --search github|crates|npm|pypi."
}
```

### Rebuild Prompts and File History

`--reverse` reads the repo summary, folder tree, README, and key files from the ingest step. It writes a clear rebuild prompt that explains what the app does, its main stack, folder layout, key features, and core data flow. It needs no extra API key. For GitHub `owner/repo` targets, the JSON output also includes `gitreverse_url` pointing to `https://gitreverse.com/<owner>/<repo>`.

`--history <file>` lists commits that changed a single file, newest first. Use `--limit <n>` to control how many commits to return (default `20`, max `100`) and `--branch <ref>` to pick a branch, tag, or commit SHA (default `main` for GitHub repos, `HEAD` for local repos). For local folders, Beast Search runs `git log --follow` safely with no shell parsing and blocks paths that start with `-` or use `..`. For GitHub repos, it reads the public GitHub commits API and adds `githistory_url` pointing to `https://github.githistory.xyz/<owner>/<repo>/blob/<ref>/<path>`.

### Zero-Key Boundaries

- Works without API keys for public repositories and public registry searches (`github`, `crates`, `npm`, `pypi`).
- Private repositories are never accessed remotely; inspect them locally by passing a filesystem path.
- Heavy anonymous API traffic can trigger temporary HTTP 403/429 rate limits until the upstream reset window passes.

### FAQs

**Can I run `bs git` on a private local repository?**
Yes. Pass the local directory path, such as `bs git ./private-service --arch --budget-tokens 4000`. Everything stays local.

**Does `--compress` alter code behavior or identifiers?**
No. It strips comments and redundant blank lines to lower token usage while leaving structural syntax intact.

[Docs Index](README.md)

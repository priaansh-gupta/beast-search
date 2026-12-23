# Beast Search `config`: Persistent `config.toml` and Control Center

`bs config` views, updates, lists, and resets Beast Search's persistent `config.toml` file. It runs as an interactive Control Center in a terminal or as scriptable dot-key commands (`get`, `set`, `list`, `show`, `reset`) in automation.

## Part 1 — Marketing Overview

Managing dozens of settings through scattered environment variables or endless command flags gets messy fast. Teams also need clear control—disabling noisy sources, keeping local file access locked down until explicitly approved, and choosing which tools an AI assistant can see.

Beast Search keeps every preference in one readable, backed-up configuration file with an interactive Control Center and scriptable shortcuts. Every change saves safely with an automatic backup so rolling back a bad edit takes seconds, and privacy-sensitive features stay switched off by default until you opt in.

Who it's for:

- **Developers & power users** tailoring default sources, output style, and active tools from one place.
- **Security-conscious teams** keeping local file access and high-friction sources fail-closed by default.
- **AI workflow builders** trimming exposed tool sets to keep assistant context lean and focused.

---

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    CMD["bs config (TUI or get/set/list/show/reset)"] --> CFG["BsConfig (50+ dot-keys)"]
    CFG --> VAL["Validation (tool allowlist + SSRF webhook check)"]
    VAL --> AI["local_ai tier (off by default, zero weights)"]
    VAL --> ATOM["Atomic write + config.toml.bak backup"]
    AI --> ATOM
    ATOM --> PATH["OS config dir / beast-search / config.toml"]
    PATH --> RT["bs CLI & bs mcp runtime"]
```

### Config File Locations

- **Windows:** `%APPDATA%\beast-search\config.toml` (falls back to `XDG_CONFIG_HOME` or `%USERPROFILE%\.config`)
- **macOS:** `$XDG_CONFIG_HOME/beast-search/config.toml` or `~/Library/Application Support/beast-search/config.toml`
- **Linux:** `$XDG_CONFIG_HOME/beast-search/config.toml` or `~/.config/beast-search/config.toml`

### CLI Syntax & Flags

```bash
bs config [show | get <KEY> | set <KEY> <VALUE> | list | reset] \
  [--mode <lean|full|custom>] [--tools <LIST>] \
  [--allow-local-root <PATH>] [--show] [--reset]
```

| Action / Flag | Description |
| --- | --- |
| *(no args in TTY)* | Opens the interactive Control Center menu. |
| `show` / `--show` | Prints the active `config.toml` and its file path. |
| `list` | Prints all dot-keys and current values (`key = value`). |
| `get <KEY>` | Reads one dot-key value (aliases: `mode`, `tools`, `roots`). |
| `set <KEY> <VALUE>` | Validates and writes one dot-key atomically (with `.bak`). |
| `reset` / `--reset` | Restores defaults atomically (saving previous file as `.bak`). |
| `--mode <MODE>` | Sets `mcp_mode` (`lean`, `full`, or `custom`). |
| `--tools <CSV>` | Comma-separated enabled MCP tool names (implies `custom`). |
| `--allow-local-root <PATH>` | Repeatable allowed directory for `bs local`. |

### Complete `config.toml` Reference

```toml
mcp_mode = "lean"                  # lean | full | custom
enabled_tools = ["search", "fetch"]
allow_local_roots = []

[features.search]
enabled = true
batch = true
safe_search = false

[features.fetch]
enabled = true
extract = true
map = true
crawl = true
offline_challenges = true

[features.docs]
enabled = true
llms_txt = true

[features.research]
enabled = true
papers = true
dataset = true
books = true

[features.jobs]
enabled = true
ats = true
feeds = true
regional = true

[features.social]
enabled = true
news = true
reddit = true
youtube = true
x = false
linkedin = false
insta = false
tiktok = false
doomscroll = true
intent = true

[features.audit]
enabled = true
seo = true
geo = true
aeo = true

[features.hunter]
enabled = true
handles = true
rdap = true
subdomains = true
tech = true
ioc = true

[features.local]
enabled = false                    # Off by default for privacy
watch = false
ai_sessions = false

[features.design]
enabled = true
ui = true
colors = true
fonts = true
media = true
apis = true
free = true

[output]
json = false
lean = true
ansi = true

[hooks]
# Public http/https only; loopback, private, link-local, metadata IPs blocked.
# webhook_url = "https://hooks.example.com/events"

first_run_seen = false
# remind_after_sessions = 5

[local_ai]
tier = "off"                       # off | low | medium | high (default: off)
# extract_model_path = ""          # optional compact_extract sidecar path
# vision_model_path = ""           # optional vision_model sidecar path
ocr_fallback = false               # optional ocr_mobile fallback flag
```

> **Local AI sidecar note (`crates/bs-core/src/local_ai.rs`):** Optional sidecar hooks support `compact_extract` (extract/embed/route), `ocr_mobile` (dedicated ONNX OCR), and `vision_model` (vision OCR & scene captioning on `high`) via JSON-over-stdio (`LocalAiConfig`: `tier`, `ocr_bin`, `extract_bin`, `embed_bin`, `models_dir` defaulting to `~/.beast-search/models`, `timeout_ms = 15000`). **Zero bundled weights, zero automatic downloads, zero C FFI.** When disabled or absent, calls degrade gracefully to pure-Rust `bs-extract` / `BM25F` (`LocalAiOutcome::Fallback`).

### Scriptable Examples & Self-Healing Errors

```bash
bs config set features.local.enabled true
bs config set allow_local_roots "/path/to/notes,/path/to/docs"
bs config set hooks.webhook_url "https://hooks.example.com/bs"
bs config list
```

Webhook URLs are SSRF-validated on save: non-`http(s)` schemes, embedded credentials (`user:pass@`), `localhost`, `.local`, `.internal`, cloud metadata hosts, private/loopback/link-local/CGNAT IPs, IPv4-mapped IPv6, and hex/octal/integer IPv4 notations are rejected.

Example self-healing error envelope:

```json
{
  "error": "unknown config action 'shwo'",
  "why": "Expected one of: show, get, set, list, or reset.",
  "suggestion": "did you mean 'show'?",
  "example": "bs config show"
}
```

### Honest Zero-Key Boundaries

No API keys are stored in `config.toml`, and `bs config` requires no account or network call. Legacy minimal `config.toml` files containing only `mcp_mode`, `enabled_tools`, and `allow_local_roots` remain backwards compatible via serde defaults.

### FAQs

**Does changing `config.toml` back up my previous settings?**
Yes. Every atomic save and reset writes the previous file to `config.toml.bak`.

**Why are `features.local.enabled` and `features.social.x` false by default?**
To protect local privacy (least privilege) and avoid noisy or login-gated social sources until you explicitly opt in.

**What values does `bs config set` accept for booleans?**
`true`/`false`, `on`/`off`, `yes`/`no`, or `1`/`0`.

Back to [Docs Index](README.md).

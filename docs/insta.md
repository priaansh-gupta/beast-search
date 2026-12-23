# Instagram Public Search (`bs insta`)

Beast Search (`bs insta`) discovers public Instagram profiles and posts from the CLI or MCP `social` tool. It tries zero-key public lookups first and supports optional user-supplied `--cookie-file` or `--cdp-url` fallbacks when Instagram requires a signed-in browser session.

Back to [Docs Index](README.md) · [Facebook](facebook.md) · [TikTok](tiktok.md) · [X](x.md)

## Part 1 — Marketing Overview

Brand teams, creators, and researchers often need to locate a public Instagram account or verify a recent public campaign post without getting pulled into a mobile app or paying for a social-analytics platform.

Beast Search runs a focused lookup for public profiles and posts with zero unnecessary overhead, and stays switched off by default until you choose to enable it.

Who it's for:

- **Brand & marketing teams** verifying public accounts and recent campaign posts quickly.
- **Creators & community managers** finding relevant public profiles without app distractions.
- **Researchers** performing occasional public social checks without full analytics subscriptions.

---

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["CLI: bs insta / MCP: social (platform=insta)"] --> Parse["Query / URL Parser"]
    Parse --> Pub["Zero-Key Public Lookup<br/>(domain-validated site: dorks)"]
    Pub --> Check{"Auth Wall?"}
    Check -- "No" --> Out["Plain Text or --json"]
    Check -- "Yes (optional BYOK)" --> Auth["--cookie-file / --cdp-url<br/>(never touches personal profiles)"]
    Auth --> Out
```

### CLI Syntax & Flags

```bash
bs insta <QUERY> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Search query or public Instagram URL. |
| `--limit <N>` | `10` | Maximum results. |
| `--cookie-file <PATH>` | none | Optional user-supplied cookie file (Netscape `cookies.txt`, JSON, or `name=value; ...`). |
| `--cdp-url <URL>` | none | Optional external Chromium WebSocket/HTTP CDP endpoint. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`) also apply.

### Examples

```bash
bs insta "specialty coffee tokyo" --limit 5
bs insta "https://www.instagram.com/rustlang/" --json
```

### MCP Tool

Tool name: `social` with `platform: "insta"` (available in `full` — 39 tools, `custom`, and `discover` — 2 tools modes).

**Request:**

```json
{
  "name": "social",
  "arguments": {
    "platform": "insta",
    "query": "specialty coffee tokyo",
    "limit": 5
  }
}
```

**Sample Output (truncated):**

```json
[
  {
    "platform": "insta",
    "title": "Public Instagram Profile",
    "url": "https://www.instagram.com/examplecoffee/",
    "snippet": "Public bio and post preview."
  }
]
```

### `config.toml` Toggles (Customizability)

`features.social.insta` defaults to `false`:

```toml
[features.social]
enabled = true
insta = false
```

```bash
bs config set features.social.insta true
```

### Privacy, BYOK, Rate Limits & Self-Healing `ErrorEnvelope`

- **Personal Profile Isolation:** `bs` **never** reads or touches your personal browser profiles automatically.
- **Host-Native Masked BYOK Fields:** Store optional tokens in host-native masked config fields (`user_config`, `userConfig`, `variables`) rather than plain text prompts.
- **Rate Limits:** Instagram limits unauthenticated requests tightly; keep calls occasional and pass `--cookie-file` or `--cdp-url` only when using your own session.
- **Self-Healing `ErrorEnvelope`:** Typo suggestions return fuzzy hints:

```text
error: unrecognized subcommand 'instagram'
hint: did you mean 'bs insta'?
```

### Honest Zero-Key Boundaries

- Only publicly accessible profile and post discovery is supported.
- Private accounts, Stories, DMs, and full high-resolution media downloads are not available zero-key.
- Auth diagnostics (`auth_required`) are returned explicitly when Instagram blocks anonymous requests.

### FAQs

**Can `bs insta` access private accounts?**
No. It only inspects public results (or what your own authorized `--cookie-file`/`--cdp-url` session can already view).

**What MCP tool name should I use?**
Call `social` with `"platform": "insta"`.

**Why does `bs insta` default to off in `config.toml`?**
Instagram frequently serves login walls to anonymous clients, so it stays opt-in.

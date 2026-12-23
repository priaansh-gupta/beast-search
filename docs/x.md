# X / Twitter Public Search (`bs x`)

Beast Search (`bs x`) searches public X (formerly Twitter) posts and `@handle` profiles from the CLI or MCP `social` tool. It tries zero-key public lookups first—including FxTwitter and syndication embed fallbacks—and accepts an optional user-supplied `--cookie-file` or `--cdp-url` when X requires a signed-in session.

Back to [Docs Index](README.md) · [Communities](communities.md) · [Doomscroll](doomscroll.md) · [LinkedIn](linkedin.md)

## Part 1 — Marketing Overview

Tracking breaking announcements, developer threads, or product launches on X is difficult since API pricing climbed out of reach for individuals and small teams. Meanwhile, browsing manually pulls you into algorithmic feeds full of distractions.

`bs x` keeps lookups focused on a specific topic, public account, or post link. It stays intentionally disabled by default so standard search setups remain quiet until you opt in.

**Who uses `bs x`:**
- **Founders** monitoring public brand mentions and launch reactions without algorithmic distractions.
- **Journalists** checking public statements and announcements directly from a terminal.
- **Researchers** following niche technical accounts without costly social API subscriptions.

---

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["CLI: bs x / MCP: social (platform=x)"] --> Parse["Query / @handle / URL Parser"]
    Parse --> Pub["Zero-Key Public Lookup<br/>(FxTwitter, syndication embeds,<br/>domain-validated site: dorks)"]
    Pub --> Check{"Auth Wall?"}
    Check -- "No" --> Out["Plain Text or --json"]
    Check -- "Yes (optional BYOK)" --> Auth["--cookie-file / --cdp-url<br/>(never touches personal profiles)"]
    Auth --> Out
```

### CLI Syntax & Flags

```bash
bs x <QUERY> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Search query, `@handle`, or public `x.com` / `twitter.com` URL. |
| `--limit <N>` | `10` | Maximum results. |
| `--cookie-file <PATH>` | none | Optional user-supplied cookie file (Netscape `cookies.txt`, JSON, or `name=value; ...`). |
| `--cdp-url <URL>` | none | Optional external Chromium WebSocket/HTTP CDP endpoint. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`) also apply.

### Examples

```bash
bs x "rustlang" --limit 5
bs x "@rustlang" --json
bs x "https://x.com/rustlang/status/1234567890"
```

### MCP Tool

Tool name: `social` with `platform: "x"` (available in `full` — 43 tools, `custom`, and `discover` — 2 tools modes).

**Request:**

```json
{
  "name": "social",
  "arguments": {
    "platform": "x",
    "query": "@rustlang",
    "text_only": true,
    "limit": 5
  }
}
```

**Sample Output (truncated):**

```json
[
  {
    "platform": "x",
    "author": "@rustlang",
    "text": "Announcing the latest stable Rust release.",
    "url": "https://x.com/rustlang/status/1234567890"
  }
]
```

### `config.toml` Toggles (Customizability)

`features.social.x` defaults to `false` to keep noise low:

```toml
[features.social]
enabled = true
x = false
```

```bash
bs config set features.social.x true
```

### Privacy, BYOK, Rate Limits & Self-Healing `ErrorEnvelope`

- **Personal Profile Isolation:** `bs` **never** reads or touches your personal browser profiles automatically.
- **Host-Native Masked BYOK Fields:** When connecting MCP hosts that support credential prompts, store optional tokens in host-native masked config fields (`user_config`, `userConfig`, `variables`) rather than plain text files.
- **Rate Limits:** X heavily throttles anonymous traffic. Avoid tight polling loops; provide `--cookie-file` or `--cdp-url` only for legitimate personal session access.
- **Self-Healing `ErrorEnvelope`:** When an unauthenticated wall is hit, Beast Search returns explicit `auth_required` diagnostics explaining that `--cookie-file` or `--cdp-url` can be supplied rather than silently returning fake empty results.

### Honest Zero-Key Boundaries

- X restricts unauthenticated search and full timeline access more strictly than open RSS or API platforms.
- Protected accounts, DMs, and algorithmic feeds are never accessed.
- Full thread/search coverage may require your own browser session via `--cookie-file` or `--cdp-url`.

### FAQs

**Why is `features.social.x` off by default?**
To keep noise and auth-wall warnings out of default configurations unless you explicitly want X lookups.

**What MCP tool name should I call for X?**
Call `social` with `"platform": "x"`.

**Can I pass a cookie file in Netscape format?**
Yes. `--cookie-file` accepts Netscape `cookies.txt`, JSON cookie arrays, or raw `name=value; ...` strings.

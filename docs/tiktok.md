# TikTok Public Search (`bs tiktok`)

Beast Search (`bs tiktok`) discovers public TikTok videos and creators from the CLI or MCP `social` tool. It runs zero-key public lookups first and accepts optional user-supplied `--cookie-file` or `--cdp-url` flags if TikTok gates a request behind a login or browser check.

Back to [Docs Index](README.md) · [Instagram](insta.md) · [YouTube](youtube.md) · [X](x.md)

## Part 1 — Marketing Overview

Creators, marketers, and trend analysts often need to check what public videos exist around a topic or product without opening a mobile app or paying for a creator-intelligence suite.

`bs tiktok` returns focused, scriptable discovery results for a keyword or public TikTok link. It stays disabled by default so standard configurations remain quiet until you opt in.

**Who uses `bs tiktok`:**
- **Creators & marketers** checking what public videos exist around a topic or product.
- **Trend analysts** collecting public creator links and video metadata without opening a mobile app.
- **Automation builders** replacing fragile one-off scripts with clean, predictable output.

> **Regional availability note:** TikTok is **ISP-blocked in India**. From networks in India, direct TikTok requests fail at the network layer, and Beast Search falls back gracefully to publicly indexed metadata where available without attempting to bypass network restrictions.

---

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["CLI: bs tiktok / MCP: social (platform=tiktok)"] --> Parse["Query / URL Parser"]
    Parse --> Pub["Zero-Key Public Lookup<br/>(domain-validated site: dorks)"]
    Pub --> Net{"ISP Block (e.g. India)<br/>or Auth Wall?"}
    Net -- "No" --> Out["Plain Text or --json"]
    Net -- "ISP-blocked" --> Warn["Return warnings[] + indexed fallback<br/>(no bypass attempts)"]
    Net -- "Auth wall (optional BYOK)" --> Auth["--cookie-file / --cdp-url<br/>(never touches personal profiles)"]
    Warn --> Out
    Auth --> Out
```

### CLI Syntax & Flags

```bash
bs tiktok <QUERY> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Search query or public TikTok URL. |
| `--limit <N>` | `10` | Maximum results. |
| `--cookie-file <PATH>` | none | Optional user-supplied cookie file (Netscape `cookies.txt`, JSON, or `name=value; ...`). |
| `--cdp-url <URL>` | none | Optional external Chromium WebSocket/HTTP CDP endpoint. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`) also apply.

### Examples

```bash
bs tiktok "mechanical keyboard builds" --limit 5
bs tiktok "https://www.tiktok.com/@example/video/1234567890" --json
```

### MCP Tool

Tool name: `social` with `platform: "tiktok"` (available in `full` — 43 tools, `custom`, and `discover` — 2 tools modes).

**Request:**

```json
{
  "name": "social",
  "arguments": {
    "platform": "tiktok",
    "query": "mechanical keyboard builds",
    "limit": 5
  }
}
```

**Sample Output (truncated):**

```json
[
  {
    "platform": "tiktok",
    "title": "Custom 65% keyboard build",
    "url": "https://www.tiktok.com/@example/video/1234567890",
    "snippet": "Public video description."
  }
]
```

### `config.toml` Toggles (Customizability)

`features.social.tiktok` defaults to `false`:

```toml
[features.social]
enabled = true
tiktok = false
```

```bash
bs config set features.social.tiktok true
```

### Privacy, BYOK, Rate Limits & Self-Healing `ErrorEnvelope`

- **Personal Profile Isolation:** `bs` **never** reads or touches your personal browser profiles automatically.
- **Host-Native Masked BYOK Fields:** Store optional tokens in host-native masked config fields (`user_config`, `userConfig`, `variables`) rather than plain text prompts.
- **Regional Restrictions:** TikTok is **ISP-blocked in India**; Beast Search does not bypass regional network blocks and surfaces clear fallback diagnostics.
- **Rate Limits:** TikTok applies strict anonymous throttling. Keep queries infrequent and use `--cookie-file` or `--cdp-url` only with your own session when needed.
- **Self-Healing `ErrorEnvelope`:** Typo suggestions return fuzzy hints:

```text
error: unrecognized subcommand 'tictok'
hint: did you mean 'bs tiktok'?
```

### Honest Zero-Key Boundaries

- Only public video and creator discovery metadata is returned.
- Video streams are not downloaded, and private accounts or comments behind auth walls are not bypassed.
- Explicit `auth_required` diagnostics are emitted when TikTok blocks anonymous requests.

### FAQs

**Does `bs tiktok` download MP4 video files?**
No. It returns public metadata, snippets, and links.

**Why does `bs tiktok` fail directly on Indian networks?**
TikTok is **ISP-blocked in India**. `bs tiktok` reports the block honestly and relies on publicly indexed metadata fallbacks when available.

**Which MCP tool routes TikTok queries?**
Call `social` with `"platform": "tiktok"`.

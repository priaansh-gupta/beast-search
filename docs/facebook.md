# Facebook Public Search (`bs facebook`)

Beast Search (`bs facebook`) searches public Facebook pages and posts directly from the CLI. It uses zero-key public lookups first and accepts optional user-supplied `--cookie-file` or `--cdp-url` flags when Facebook prompts for login.

Back to [Docs Index](README.md) · [Communities](communities.md) · [Instagram](insta.md) · [X](x.md)

## Part 1 — Marketing Overview

Local businesses, community groups, and event organizers often publish their hours, announcements, and links only on a public Facebook page. Opening those pages in a desktop browser usually triggers login overlays and tracking redirects.

Beast Search gives you a focused lookup for public pages and posts without spinning up a heavy browser automation script or paying for a third-party social-scraping service.

Who it's for:

- **Small-business researchers** checking public hours, links, and local updates quickly.
- **Local journalists** reviewing public community announcements and organization posts.
- **Developers** verifying public business metadata without heavyweight browser setups.

---

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["CLI: bs facebook<br/>(or MCP: search scope=facebook.com)"] --> Parse["Query / URL Parser"]
    Parse --> Pub["Zero-Key Public Lookup<br/>(domain-validated site: dorks)"]
    Pub --> Check{"Auth Wall?"}
    Check -- "No" --> Out["Plain Text or --json"]
    Check -- "Yes (optional BYOK)" --> Auth["--cookie-file / --cdp-url<br/>(never touches personal profiles)"]
    Auth --> Out
```

### CLI Syntax & Flags

```bash
bs facebook <QUERY> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Search query or public Facebook URL. |
| `--limit <N>` | `10` | Maximum results. |
| `--cookie-file <PATH>` | none | Optional user-supplied cookie file (Netscape `cookies.txt`, JSON, or `name=value; ...`). |
| `--cdp-url <URL>` | none | Optional external Chromium WebSocket/HTTP CDP endpoint. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`) also apply.

### Examples

```bash
bs facebook "bakery austin texas" --limit 5
bs facebook "https://www.facebook.com/examplepage/" --json
```

### MCP Tool

In `v0.2.0`, `facebook` is exposed as a CLI command (`bs facebook`) rather than a dedicated platform value in the MCP `social` tool (which supports `x`, `linkedin`, `insta`, and `tiktok`). From MCP, use `search` with `scope: "facebook.com"` for public discovery, or invoke `bs facebook` via shell.

```json
{
  "name": "search",
  "arguments": {
    "query": "bakery austin texas",
    "scope": "facebook.com",
    "limit": 5
  }
}
```

### `config.toml` Toggles (Customizability)

There is no separate `features.social.facebook` key in `config.toml`. It is governed by the master social toggle:

```toml
[features.social]
enabled = true
```

### Privacy, BYOK, Rate Limits & Self-Healing `ErrorEnvelope`

- **Personal Profile Isolation:** `bs` **never** reads or touches your personal browser profiles automatically.
- **Host-Native Masked BYOK Fields:** Store optional tokens in host-native masked config fields (`user_config`, `userConfig`, `variables`) rather than plain text prompts.
- **Rate Limits:** Facebook places strict limits on anonymous requests; keep lookups sporadic and targeted.
- **Self-Healing `ErrorEnvelope`:** Typo suggestions return fuzzy hints:

```text
error: unrecognized subcommand 'facebok'
hint: did you mean 'bs facebook'?
```

### Honest Zero-Key Boundaries

- Only public pages and indexed posts are available without authentication.
- Private groups, personal timelines, Marketplace messaging, and Messenger data are not accessible.
- Auth walls return explicit `auth_required` diagnostics mentioning `--cookie-file` and `--cdp-url`.

### FAQs

**Is `facebook` available in the MCP `social` tool?**
Not in `v0.2.0`; MCP `social` covers `x`, `linkedin`, `insta`, and `tiktok`. Use `bs facebook` on the CLI or MCP `search` with `scope: "facebook.com"`.

**Can I pass my own session cookies?**
Yes. `--cookie-file` accepts Netscape `cookies.txt`, JSON, or `name=value; ...` format.

**Does `config.toml` have a `features.social.facebook` toggle?**
No. Use the master `features.social.enabled` toggle.

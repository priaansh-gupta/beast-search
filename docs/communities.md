# Events & Communities (`bs communities`)

Beast Search **Events & Communities** (`bs communities`) discovers public communities across **Discord, Meta Threads, WhatsApp Channels, Reddit, Facebook Groups, X Communities/Lists, Lemmy, Matrix, Slack, and independent forums** with zero mandatory API keys.

Back to [Docs Index](README.md) · [Reddit](reddit.md) · [Intent](intent.md) · [Custom Sources](sources.md)

## Part 1 — Marketing Overview

Finding the right niche community—whether it is a chat group for builders, a local founders circle, a federated forum, or a public broadcast channel—usually means bouncing between cluttered directory sites filled with expired links and pop-ups.

Beast Search gathers public, zero-key community discovery into one fast lookup. It searches curated open community lists and public federated directories so you can find active groups by topic without handing over cookies, logins, or paid scraping subscriptions.

Who it's for:

- **Founders & product builders** researching where their audience already asks questions and shares feedback.
- **Developer-relations & open-source maintainers** discovering relevant groups, meetups, and discussion spaces.
- **Marketers & community managers** mapping public hubs while staying strictly inside open, unauthenticated spaces.

---

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["CLI: bs communities / MCP: communities"] --> Router["Platform Router<br/>(--platform / --persona)"]
    Router --> Discord["Discord<br/>(awesome-lists + invite API<br/>120 ms polite delay)"]
    Router --> Threads["Meta Threads<br/>(dorks + WebFinger + oEmbed)"]
    Router --> WA["WhatsApp Channels<br/>(dorks + SSR OG, 300 KiB cap)"]
    Router --> Social["Reddit, FB Groups,<br/>X Communities / Lists<br/>(public dorks only)"]
    Router --> Fed["Lemmy, Matrix,<br/>Slack & Forums"]
    Router --> Overlay["sources/communities.toml|.json<br/>(fail-safe overlay)"]
    Discord --> Guard["SSRF Check, Redirect Guard<br/>& Turnstile Exclusion Filter"]
    Threads --> Guard
    WA --> Guard
    Social --> Guard
    Fed --> Guard
    Overlay --> Guard
    Guard --> Out["Plain Text or --json<br/>(with warnings[])"]
```

### Honest Zero-Key Platform Coverage

- **Discord:** Discovers servers from curated raw GitHub awesome-lists (`awesome-discord-communities`, `awesome-communities`), search dorks, and polite Discord invite API hydration (member/online counts with `120 ms` delay between requests, capped per run).
- **Meta Threads:** Search dorks, WebFinger, and oEmbed public lookups.
- **WhatsApp Channels:** Public channel search dorks and single-URL SSR Open Graph extraction (`300 KiB` cap).
- **Reddit, Facebook Groups & X Communities/Lists:** Public search dorks without cookie scrapers or login-wall bypasses.
- **Lemmy, Matrix, Slack & Forums:** Public federated/directory search discovery.

### Explicitly Excluded Hosts (Turnstile & Privacy Boundary)

`bs communities` **never** queries Turnstile-gated directories (`disboard.org`, `top.gg`, `discordservers.com`, `discord.com/servers`) and **never** enumerates private `chat.whatsapp.com` group invite links.

### CLI Syntax & Flags

```bash
bs communities "<QUERY>" [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Topic, language, city, or niche keyword. |
| `--platform <NAME>` | all | Restrict to `discord`, `threads`, `whatsapp`, `reddit`, `facebook`, `x`, `forum`, `lemmy`, `matrix`, or `slack`. Repeatable. |
| `--persona <ROLE>` | none | Optional audience/persona hint (for example `developer`, `founder`). |
| `--limit <N>` | `10` | Maximum hits returned (`1..=100`). |
| `--json` | `false` | Emit structured JSON output including `warnings[]`. |

### Examples

```bash
bs communities "rust programming" --platform discord --limit 10
bs communities "indie hackers" --platform reddit --limit 10 --json
bs communities "ai engineering" --platform threads --limit 5 --json
bs communities "local founders" --persona founder --limit 10 --json
```

### MCP Tool

Tool name: `communities` (available in `full` — **39 tools**, `custom`, and `discover` — **2 tools** modes).

**Request:**

```json
{
  "name": "communities",
  "arguments": {
    "query": "rust programming",
    "platforms": ["discord"],
    "limit": 10
  }
}
```

**Sample Output (abbreviated):**

```json
{
  "results": [
    {
      "platform": "discord",
      "name": "Rust Community",
      "url": "https://discord.gg/example",
      "members": 12000
    }
  ],
  "warnings": []
}
```

### Fail-Safe Overlay Support (`sources/`) — Customizability

Add custom communities without recompiling by placing `communities.toml` or `communities.json` (with a `[[communities]]` array) in your `sources/` directory (see [sources.md](sources.md)). Missing or malformed overlay entries emit warnings and never crash discovery.

### Rate Limits, Safety & Self-Healing `ErrorEnvelope`

- **SSRF & Redirect Safety:** All outbound HTTP fetches enforce SSRF validation and redirect re-validation.
- **Rate Limits:** Respects polite delays (`120 ms` between Discord invite hydrations, capped per run).
- **Self-Healing `ErrorEnvelope`:** Unknown platform names or missing query flags emit structured `ErrorEnvelope` diagnostics with `did_you_mean`, `retry_example`, and `hint`.
- **BYOK & Auth Notes:** Works immediately with zero API keys, cookies, or personal browser profiles.

### FAQs

**Does `bs communities` bypass Cloudflare Turnstile directories?**
No. Turnstile-gated sites (`disboard.org`, `top.gg`, `discordservers.com`, `discord.com/servers`) are explicitly excluded by policy.

**Can I add private team directories without modifying Beast Search?**
Yes, via a local `sources/communities.toml` or `sources/communities.json` overlay file.

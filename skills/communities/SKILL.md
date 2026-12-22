---
name: communities
description: "Zero-key community discovery across Discord, Threads, WhatsApp, Reddit, Facebook, and X."
license: "AGPL-3.0-only"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/communities` (`bs communities`)

## 1. Scope
- **Use when:** Finding public Discord servers, Meta Threads profiles, WhatsApp Channels, Reddit subreddits, Facebook Groups, X Communities/Lists, Lemmy, Matrix, or Slack communities with zero API keys.
- **Do NOT use when:** Scraping private `chat.whatsapp.com` invite pools or Turnstile-gated directories (Disboard, Top.gg).

## 2. Intent Decision Table

| Intent | CLI | MCP |
| :--- | :--- | :--- |
| Cross-platform community search | `bs communities "<query>" --json` | `communities(query, limit?)` |
| Filter to one platform | `bs communities "<query>" --platform discord --json` | `communities(query, platform?)` |
| Persona-tailored discovery | `bs communities "<query>" --persona developer --json` | `communities(query, persona?)` |
| Cap returned hits | `bs communities "<query>" --limit 10 --json` | `communities(query, limit: 10)` |

## 3. Canonical `--json` Commands

```bash
bs communities "rust programming" --platform discord --limit 10 --json
bs communities "indie hackers" --platform reddit --limit 10 --json
bs communities "machine learning" --platform threads --limit 5 --json
bs communities "local startups" --persona founder --limit 10 --json
```

## 4. Error-Recovery Table

| Symptom | Exact Fix |
| :--- | :--- |
| Unknown platform error | Use one of `discord`, `threads`, `whatsapp`, `reddit`, `facebook`, `x`, `forum`, `lemmy`, `matrix`, `slack` |
| Zero hits returned | Remove `--platform` filter or broaden query keywords |
| Login-walled/gated notice | Expected under zero-key mode; inspect `warnings[]` for skipped hosts |
| Custom community missing | Add an entry in fail-safe `sources/communities.toml` overlay (`bs config sources`) |

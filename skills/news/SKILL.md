---
name: news
description: "Global and local news, RSS channels, tech feeds, and Forex Factory calendar."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/news` (`bs news`)

Search breaking tech, global, and local country headlines across 196 direct RSS channels in 32 countries, Google News RSS (`--country`, `--topic`, `--local`), Hacker News, Lobsters, Product Hunt, Dev.to, custom RSS/Atom feeds, and **Forex Factory** economic calendar events.

## When to Use

- Monitoring breaking tech or industry news by keyword
- Fetching country-specific or topic-filtered local headlines
- Tracking macro economic releases and market-moving calendar events via Forex Factory feeds/queries
- Reading custom RSS/Atom feeds in one normalized JSON stream

## CLI Usage

```bash
# Tech and global news search
bs news "rust" --limit 10 --json

# Local country or topic-filtered Google News RSS
bs news "ai regulation" --country US --topic technology --json
bs news "markets" --local --json

# Filter specific sources or add custom RSS/Atom feeds
bs news "release" --source hn,lobsters,devto --limit 15 --json
bs news "macro" --feed https://nfs.faireconomy.media/ff_calendar_thisweek.xml --json
```

## MCP Usage

- **Full / custom mode:** `news(query, sources?, feed_urls?, country?, topic?, local?, limit?)`

## Notes

- Zero API keys required.
- Forex Factory economic calendar lookups belong under `/news` (use `--feed` with the weekly calendar RSS/XML or query market topics alongside `bs news` / `bs fetch`).
- Supported `--source` values: `hn`, `lobsters`, `producthunt`, `devto`, `hashnode`, `google`.
- Supported `--topic` values: `world`, `nation`, `business`, `technology`, `entertainment`, `sports`, `science`, `health`.

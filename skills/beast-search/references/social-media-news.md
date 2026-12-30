# Social, News & Media Reference

Actions: `news`, `reddit`, `youtube`, `social`, `doomscroll`, `intent`, `communities`, `media`, `music`.

## 1. News & Economic Calendar (`news`)
- Aggregates 196 direct RSS channels across 32 countries, Google News RSS (`--country`, `--topic`, `--local`), Hacker News, Lobsters, Product Hunt, Dev.to, Hashnode, custom RSS/Atom feeds (`--feed`), and **Forex Factory** economic calendar events.
- Supported `--source`: `hn`, `lobsters`, `producthunt`, `devto`, `hashnode`, `google`.
- Supported `--topic`: `world`, `nation`, `business`, `technology`, `entertainment`, `sports`, `science`, `health`.
  ```bash
  bs news "ai regulation" --country US --topic technology --json
  bs news "release" --source hn,lobsters,devto --limit 15 --json
  bs news "macro" --feed https://nfs.faireconomy.media/ff_calendar_thisweek.xml --json
  ```

## 2. Social & Communities (`reddit`, `youtube`, `social`, `doomscroll`, `intent`, `communities`)
- **`social`** aliases: `x`, `twitter`, `linkedin`, `insta`, `instagram`, `tiktok`, `fb`, `facebook` all normalize to `social`.
- **`doomscroll`**: Always pass a non-empty `query`; omit/reject blank whitespace queries before calling.
- **`reddit` / `youtube` / `intent`**: Zero-key public discovery; inspect `warnings[]` when an upstream host is login-gated or throttled.
- **`communities`**: Discovers public groups across `discord`, `threads`, `whatsapp`, `reddit`, `facebook`, `x`, `forum`, `lemmy`, `matrix`, `slack`. Supports `--platform` and `--persona`.
  - Do NOT scrape private `chat.whatsapp.com` invite pools or Turnstile-gated directories (Disboard, Top.gg).
  - Add custom entries via fail-safe `sources/communities.toml` (`bs config sources`).
  ```bash
  bs communities "rust programming" --platform discord --limit 10 --json
  bs communities "local startups" --persona founder --limit 10 --json
  ```
- **Gated social warning**: Never bypass login walls or CAPTCHAs. Optional user opt-in cookies/env vars are documented in [auth-safety.md](auth-safety.md).

## 3. Open Media (`media`)
- Searches openly licensed images, photos, audio, and SFX via Openverse (`freesound`, `jamendo`, `wikimedia_audio`), with optional `FREESOUND_API_KEY` and discovery links to BBC Sound Effects, Mixkit, Pixabay, and Open Audio Search.
- Anonymous Openverse Audio tier is `~20/min`, `200/day`.
- **Licensing**: Filter `--license cc0` for commercial use and verify attribution URLs. **BBC Sound Effects (`RemArc`)** are personal, educational, and research use only — NOT cleared for commercial products.
  ```bash
  bs media "minimal desk" --kind image --license cc0 --category photograph --json
  bs media "ui click" --kind audio --category sound_effect --limit 10 --json
  ```

## 4. Music, Lyrics, Radio & SFX (`music`)
- Covers `track`, `album`, `artist`, `lyrics` (LRCLIB exact `/api/get` with `--artist`), `radio` (Radio Browser), `cover` (Cover Art Archive CC0 art), and `sfx` (BBC/Mixkit/Pixabay/Open Audio), plus opt-in `--source itunes`.
- **Policy exclusions**: Deezer (sunsetting Jan 2027) and FMA (defunct) are excluded by policy; omit `--source` to use the open backbone.
- MusicBrainz enforces a `1.1s` governor (`1 req/s`). Reduce `--limit` for faster calls.
  ```bash
  bs music "bohemian rhapsody" --kind lyrics --artist "Queen" --json
  bs music "jazz" --kind radio --limit 10 --json
  bs music "rain thunder" --kind sfx --limit 5 --json
  ```

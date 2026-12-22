---
name: music
description: "Zero-key CC0 music, lyrics, radio, cover art, and sound effects (Openverse, BBC, Freesound)."
license: "AGPL-3.0-only"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/music` (`bs music`)

## 1. Scope
- **Use when:** Searching tracks, albums, artists, synced/plain lyrics, live radio streams, CC0 cover art, or sound effects (`--kind sfx`) via MusicBrainz, Cover Art Archive, ListenBrainz, LRCLIB, Radio Browser, Wikidata, Openverse Audio (`freesound`, `jamendo`, `wikimedia_audio`), BBC Sound Effects, Mixkit/Pixabay discovery, and optional `FREESOUND_API_KEY`.
- **Do NOT use when:** Expecting Deezer (sunsetting Jan 2027) or FMA (defunct), both excluded by policy.

## 2. Intent Decision Table

| Intent | CLI | MCP |
| :--- | :--- | :--- |
| Search tracks/albums/artists | `bs music "<query>" --kind track --json` | `music(query, kind?, limit?)` |
| Find synced/plain lyrics | `bs music "<title>" --kind lyrics --artist "<name>" --json` | `music(query, kind: "lyrics", artist?)` |
| Find public-domain radio streams | `bs music "<genre>" --kind radio --json` | `music(query, kind: "radio")` |
| Fetch CC0 cover artwork | `bs music "<album>" --kind cover --json` | `music(query, kind: "cover")` |
| Search sound effects (SFX) | `bs music "<query>" --kind sfx --json` | `music(query, kind: "sfx")` |
| Opt-in iTunes metadata | `bs music "<query>" --source itunes --json` | `music(query, source: "itunes")` |

## 3. Canonical `--json` Commands

```bash
bs music "ambient drone" --kind track --limit 5 --json
bs music "bohemian rhapsody" --kind lyrics --artist "Queen" --json
bs music "jazz" --kind radio --limit 10 --json
bs music "radiohead ok computer" --kind cover --json
bs music "rain thunder" --kind sfx --limit 5 --json
bs music "lofi beats" --source itunes --limit 5 --json
```

## 4. Error-Recovery Table

| Symptom | Exact Fix |
| :--- | :--- |
| Deezer or FMA rejected | Both are excluded; omit `--source` to use the CC0/open backbone |
| Invalid `--kind` error | Use `track`, `album`, `artist`, `lyrics`, `radio`, `cover`, or `sfx` |
| BBC SFX licensing warning | RemArc license is personal/educational/research-only — NOT cleared for commercial use |
| Openverse Audio rate limit | Anonymous tier is `~20/min`, `200/day`; set optional `FREESOUND_API_KEY` for higher limits |
| Sparse lyrics result | Add `--artist "<name>"` to hit LRCLIB exact `/api/get` |
| Rate-limit delay on MusicBrainz | Expected `1.1s` governor for 1 req/s policy; reduce `--limit` |

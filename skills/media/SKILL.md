---
name: media
description: "Unified CC images, audio, and SFX via Openverse, BBC, Mixkit, Pixabay, and Freesound."
license: "AGPL-3.0-only"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/media` (`bs media`)

## 1. Scope
- **Use when:** Searching openly licensed images, photographs, music, and sound effects via Openverse (`freesound`, `jamendo`, `wikimedia_audio`) with optional `FREESOUND_API_KEY` and SFX discovery links (BBC Sound Effects, Mixkit, Pixabay, Open Audio Search).
- **Do NOT use when:** Using BBC Sound Effects (`RemArc`) assets in commercial products (personal, educational, and research use only).

## 2. Intent Decision Table

| Intent | CLI | MCP |
| :--- | :--- | :--- |
| Search images and audio | `bs media "<query>" --limit 10 --json` | `media(query, kind?, license?, limit?)` |
| CC0 photographs only | `bs media "<query>" --kind image --license cc0 --json` | `media(query, kind: "image", license: "cc0")` |
| Audio & sound effects | `bs media "<query>" --kind audio --category sound_effect --json` | `media(query, kind: "audio", category: "sound_effect")` |
| Dedicated SFX + BBC/Mixkit links | `bs music "<query>" --kind sfx --json` | `music(query, kind: "sfx")` |

## 3. Canonical `--json` Commands

```bash
bs media "ambient rain" --limit 10 --json
bs media "minimal desk" --kind image --license cc0 --category photograph --json
bs media "ui click" --kind audio --category sound_effect --limit 10 --json
bs music "footsteps" --kind sfx --limit 5 --json
```

## 4. Error-Recovery Table

| Symptom | Exact Fix |
| :--- | :--- |
| Openverse Audio throttled | Anonymous tier is `~20/min`, `200/day`; retry later or set `FREESOUND_API_KEY` |
| Commercial license required | Filter `--license cc0` or check `license` metadata; skip BBC `RemArc` hits |
| Missing SFX discovery links | Use `bs music "<query>" --kind sfx --json` for BBC/Mixkit/Pixabay/Open Audio |
| Attribution missing | Verify returned license URL before publishing assets |

# Music, Lyrics, Cover Art, Radio & Sound Effects (`bs music`)

Beast Search (`bs music`) provides zero-key search for **tracks, albums, artists, synced/plain lyrics, live radio streams, CC0 cover artwork, and sound effects (`--kind sfx`)** backed by open-license and public-domain registries.

Back to [Docs Index](README.md) · [Media](media.md) · [Books](books.md)

## Part 1 — Marketing Overview

Looking up track credits, synced lyrics, high-resolution cover art, a live radio stream, or a clean ambient sound effect normally means hopping across five sites—several of which lock information behind paid tiers or fading endpoints.

Beast Search brings open music and audio discovery into one zero-key lookup. Combine artist and release metadata, cover art, listening trends, synced lyrics, live radio streams, and open-license sound effects—with clear license notices right alongside every result.

Who it's for:

- **Game developers & creators** sourcing ambient sound effects and audio with transparent licensing.
- **Podcasters & researchers** verifying track credits, release history, and cover art quickly.
- **Music enthusiasts & builders** exploring live radio, trends, and synced lyrics with zero API keys.

---

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["CLI: bs music / MCP: music"] --> Kind{"--kind Dispatch"}
    Kind -->|"track | album | artist"| MB["MusicBrainz<br/>(1.1s 1 req/s governor)"]
    Kind -->|"track | artist"| LB["ListenBrainz & Wikidata"]
    Kind -->|"cover"| CAA["Cover Art Archive (CC0)"]
    Kind -->|"lyrics"| LRC["LRCLIB<br/>(/api/get exact + /api/search fuzzy)"]
    Kind -->|"radio"| RB["Radio Browser<br/>(shuffled mirror pool)"]
    Kind -->|"sfx"| SFX["Openverse Audio<br/>(freesound, jamendo, wikimedia_audio)<br/>+ BBC RemArc (non-commercial warn)<br/>+ Mixkit / Pixabay / Open Audio Search"]
    Kind -. "opt-in only" .-> IT["iTunes Search<br/>(--source itunes)"]
    MB --> Out["Plain Text or --json<br/>(+ attributions[] & warnings[])"]
    LB --> Out
    CAA --> Out
    LRC --> Out
    RB --> Out
    SFX --> Out
    IT --> Out
```

### Zero-Key CC0 & Open-Data Backbone

| Registry | License / Policy | What It Provides |
| :--- | :--- | :--- |
| **MusicBrainz** | CC0 metadata | Track, album, and artist search (Lucene escaping, **`1.1s`** 1 req/s governor, contactable `User-Agent`). |
| **Cover Art Archive** | CC0 artwork | Front/back release cover art and thumbnails. |
| **ListenBrainz** | Open read API | Popular recordings and similar artists. |
| **LRCLIB** | Open lyrics API | Exact `/api/get` and fuzzy `/api/search` plain + synced `.lrc` lyrics. |
| **Radio Browser** | Public Domain | Live radio station directory with shuffled mirror pool and stream URLs. |
| **Wikidata** | CC0 1.0 | Entity lookups for artists and works. |
| **Openverse Audio** | CC0 / CC-BY | Open-licensed audio & SFX (`freesound`, `jamendo`, `wikimedia_audio`; anonymous `~20/min`, `200/day`). |
| **BBC Sound Effects** | **RemArc (non-commercial)** | Discovery link with explicit **personal/educational/research-only** warning (**NOT** cleared for commercial use). |
| **Mixkit / Pixabay / Open Audio Search** | Royalty-free / transcript-indexed | Zero-key SFX and podcast/radio discovery links. |

### Excluded, Opt-In & Optional BYOK Providers

- **Excluded by policy:** **Deezer** (public API sunsetting January 2027) and **Free Music Archive / FMA** (defunct API) are explicitly rejected with clear diagnostics.
- **Opt-in only:** **iTunes Search API** is disabled by default and runs only when `--source itunes` is explicitly requested, attaching the required Apple attribution notice.
- **Optional BYOK:** `FREESOUND_API_KEY`, `JAMENDO_CLIENT_ID`, and `AUDIODB_KEY` are never required and are consulted only when explicitly requested or configured.

### CLI Syntax & Flags

```bash
bs music "<QUERY>" [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Track title, album, artist, genre, or keyword. |
| `--kind <KIND>` | `track` | One of `track`, `album`, `artist`, `lyrics`, `radio`, `cover`, or `sfx` (aliases: `sound`, `sound_effect`, `ambient`, `foley`). |
| `--source <NAME>` | auto | Optional provider filter (for example `itunes` for opt-in Apple metadata). |
| `--artist <NAME>` | none | Optional artist filter (improves exact LRCLIB lyrics matching). |
| `--limit <N>` | `10` | Maximum results returned (`1..=50`). |
| `--json` | `false` | Emit structured JSON output including `attributions[]` and `warnings[]`. |

### Examples

```bash
bs music "ambient drone" --kind track --limit 5
bs music "bohemian rhapsody" --kind lyrics --artist "Queen" --json
bs music "jazz" --kind radio --limit 10 --json
bs music "ok computer" --kind cover --json
bs music "rain thunder" --kind sfx --limit 5 --json
bs music "lofi beats" --source itunes --limit 5 --json
```

### MCP Tool

Tool name: `music` (available in `full` — **39 tools**, `custom`, and `discover` — **2 tools** modes).

**Request:**

```json
{
  "name": "music",
  "arguments": {
    "query": "rain thunder",
    "kind": "sfx",
    "limit": 5
  }
}
```

**Sample Output (abbreviated):**

```json
{
  "results": [
    {
      "title": "Rain and Thunder",
      "source": "openverse_audio",
      "license": "cc0",
      "url": "https://freesound.org/example"
    }
  ],
  "attributions": [],
  "warnings": [
    "BBC Sound Effects links are RemArc non-commercial (personal/educational/research use only)."
  ]
}
```

### Rate Limits, Safety & Self-Healing `ErrorEnvelope`

- **Rate Limits:** Respects MusicBrainz's **`1.1s`** 1 req/s governor and Openverse's anonymous quota (`~20/min`, `200/day`).
- **SSRF & DNS Pinning:** All outbound requests enforce SSRF validation and DNS pinning.
- **Self-Healing `ErrorEnvelope`:** Requesting an excluded provider (`deezer`, `fma`) or missing an optional BYOK key (`FREESOUND_API_KEY`) emits structured `ErrorEnvelope` diagnostics with clear hints.
- **Attribution Hygiene:** Attributions and license warnings are printed to `stderr` (and included in `--json` output).

### FAQs

**Can I use BBC Sound Effects results in a commercial game or video?**
No. BBC Sound Effects links are under the **RemArc non-commercial license** (personal, educational, and research use only). Filter to CC0/CC-BY Openverse Audio hits or configure optional `FREESOUND_API_KEY` for commercial projects.

**Why is MusicBrainz slightly slower than cached lookups?**
Because `bs music` enforces MusicBrainz's `1.1s` (1 req/s) politeness governor automatically.

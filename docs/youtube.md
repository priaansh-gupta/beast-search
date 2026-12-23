# YouTube Search, RSS & Transcripts (`bs youtube`)

Beast Search (`bs youtube`) searches public YouTube videos via zero-key `ytInitialData`, reads channel Atom RSS feeds, lists all public caption tracks (`--list-tracks`), and extracts video transcripts with timestamped quote search—no YouTube Data API key and no local video download.

Back to [Docs Index](README.md) · [Doomscroll](doomscroll.md) · [Reddit](reddit.md) · [News](news.md)

## Part 1 — Marketing Overview

A great technical talk or product walkthrough is often buried inside a 90-minute video. Scrubbing through a timeline in a browser is slow, and quota-limited APIs run out fast on automated research tasks.

`bs youtube` handles four jobs in one zero-key command: search videos by keyword, monitor any channel's public feed, inspect available subtitle languages, and pull full transcripts directly from a video link. Search inside a transcript to jump straight to the exact timestamp where a phrase is spoken.

**Who uses `bs youtube`:**
- **Engineers & learners** pulling key moments from long conference talks without scrubbing timelines.
- **Content teams** researching competitor videos, topics, and available subtitle tracks quickly.
- **AI agents & researchers** grounding answers in timestamped video transcripts without paid transcript APIs.

---

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["CLI: bs youtube / MCP: youtube"] --> Mode{"Mode Dispatch"}
    Mode --> Search["Zero-Key Search<br/>(ytInitialData)"]
    Mode --> RSS["Channel Atom RSS<br/>(--rss, UC...)"]
    Mode --> Tracks["Track Listing<br/>(--list-tracks)"]
    Mode --> Trans["Transcript Extraction<br/>(--transcript, manual > ASR)"]
    Trans --> Quote["Timestamped Quote Filter<br/>(--quote)"]
    Trans -. "optional, off by default" .-> STT["compact_stt Sidecar Hook<br/>(7 EU langs, CPU-only, no weights)"]
    Search --> Out["Plain Text or --json"]
    RSS --> Out
    Tracks --> Out
    Quote --> Out
    STT --> Out
```

### CLI Syntax & Flags

```bash
bs youtube <QUERY> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Search query, channel ID (with `--rss`), or video URL/ID (with `--transcript` / `--list-tracks`). |
| `--transcript` | `false` | Extract video captions/transcript. |
| `--list-tracks` | `false` | List all public timedtext/subtitle caption tracks across every language with zero downloads. |
| `--rss` | `false` | Watch a YouTube channel Atom RSS feed by channel ID (`UC...`). |
| `--lang <CODE>` | none | Preferred transcript language code (for example `en`). |
| `--quote <TEXT>` | none | Search for timestamped quotes inside the transcript. |
| `--stt-sidecar` | `false` | Optional metadata-only `compact_stt` CPU sidecar hook for 7 EU languages (off by default). |
| `--limit <N>` | `10` | Maximum results. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`) also apply.

### Caption Track Selection & Optional `compact_stt` Hook

- **Selection order:** Exact language (manual over ASR) → regional prefix (`en-US` → `en-GB`, manual over ASR) → any manual track → first available track.
- **Optional `compact_stt` CPU sidecar hook:** Metadata-only CPU transcription fallback hook covering **7 European languages** (`en`, `es`, `fr`, `de`, `it`, `pt`, `nl`). It is **off by default** and bundles **zero model weights or C FFI**.

### Examples

```bash
bs youtube "rust async runtime internals" --limit 5
bs youtube "UC_x5XG1OV2P6uZZ5FSM9Ttw" --rss --limit 10
bs youtube "https://www.youtube.com/watch?v=dQw4w9WgXcQ" --list-tracks --json
bs youtube "dQw4w9WgXcQ" --transcript --lang en --quote "never gonna" --json
```

### MCP Tool

Tool name: `youtube` (available in `full` — 43 tools, `custom`, and `discover` — 2 tools modes).

**Request:**

```json
{
  "name": "youtube",
  "arguments": {
    "video": "dQw4w9WgXcQ",
    "quote": "never gonna"
  }
}
```

**Sample Output (truncated):**

```json
{
  "video_id": "dQw4w9WgXcQ",
  "language": "en",
  "matches": [
    {
      "timestamp": "00:43",
      "text": "Never gonna give you up"
    }
  ]
}
```

### `config.toml` Toggles (Customizability)

```toml
[features.social]
enabled = true
youtube = true
```

```bash
bs config set features.social.youtube false
```

### Rate Limits, Caching & Self-Healing `ErrorEnvelope`

- **Caching & Concurrency:** MCP calls share `WorkLimiter` (4 concurrent executions). Related web pages fetched later use `PageCache` (16 pages, 4 MiB max, 5-minute TTL).
- **Rate Limits:** Public caption endpoints can throttle rapid bursts from shared IPs; keep batch transcript lookups modest.
- **Self-Healing `ErrorEnvelope`:** Mistyped subcommands return fuzzy suggestions:

```text
error: unrecognized subcommand 'youtub'
hint: did you mean 'bs youtube'?
```

### Honest Zero-Key Boundaries

- Only videos with public captions (manual or auto-generated) return transcripts in default zero-key mode.
- Private, members-only, age-restricted, or caption-disabled videos cannot be transcribed without external audio processing.
- Default `bs youtube` never downloads video/audio media streams.

### FAQs

**Does `bs youtube` need a YouTube Data API key?**
No. Search (`ytInitialData`), channel RSS feeds, `--list-tracks`, and caption extraction all run zero-key.

**Can I inspect all available subtitle languages before fetching a transcript?**
Yes. Run `bs youtube <VIDEO_ID> --list-tracks --json`.

**Is the optional `compact_stt` hook enabled by default?**
No. It is strictly off by default and bundles zero weights or C FFI.

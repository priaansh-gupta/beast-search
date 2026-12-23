# Open Media Search (`bs media`)

Beast Search (`bs media`) searches Creative Commons and open-source images, audio, video, icons, animated GIFs, and 3D assets across Openverse, Wikimedia Commons, Internet Archive, Iconify, NASA, Met Museum CC0, Art Institute of Chicago, and Poly Haven—with zero API keys.

Back to [Docs Index](README.md) · [Music & SFX](music.md) · [APIs](apis.md)

## Part 1 — Marketing Overview

Finding a legally reusable photo, sound effect, archival clip, vector icon, or free 3D model usually means wading through stock-asset sites packed with watermarks, upsells, and unclear licenses. Checking eight open-media repositories manually slows down design and content workflows.

Beast Search searches them all from one command. Filter by media type and open license, then get direct asset links and clear attribution details right away—no watermarks, no paid stock subscriptions.

Who it's for:

- **Designers & content creators** finding watermark-free photos, icons, and clips with clear licenses.
- **Game developers & video editors** sourcing free sound effects, archival footage, and 3D models quickly.
- **AI assistants** retrieving properly attributed open media for apps and presentations.

---

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["CLI: bs media / MCP: media"] --> FanOut["Concurrent Media Fan-Out"]
    FanOut --> Core["Zero-Key Defaults:<br/>Openverse · Wikimedia · Archive · Iconify"]
    FanOut --> Open["Zero-Key Collections:<br/>NASA · Met CC0 · Art Institute · Poly Haven"]
    FanOut --> Opt["Optional BYOK (off by default):<br/>Unsplash · Pexels · Pixabay · Freesound<br/>Tenor · Giphy · Sketchfab"]
    Core --> Filter["Kind (image|audio|video|icon|gif|3d)<br/>& License (cc0|by|by-sa) Filter"]
    Open --> Filter
    Opt --> Filter
    Filter --> Out["Plain Text or --json<br/>(+ attributions[])"]
```

### CLI Syntax & Flags

```bash
bs media <QUERY> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Search keywords. |
| `--kind <KIND>` | `all` | Media kind (`all`, `both`, `image`, `audio`, `video`, `icon`, `gif`, `3d`). |
| `--source <LIST>` | all zero-key defaults | Filter sources (`openverse`, `wikimedia`, `archive`, `iconify`, `nasa`, `met`, `artinstitute`, `polyhaven`, or opt-in BYOK providers). Repeatable or comma-separated. |
| `--license <LIC>` | none | Optional CC license filter (`cc0`, `by`, `by-sa`). |
| `--category <CAT>` | none | Optional category (`photograph`, `sound_effect`, `music`). |
| `--limit <N>` | `10` | Maximum items. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`) also apply.

### Zero-Key Default Sources vs. Optional BYOK

- **Zero-key defaults:** `openverse`, `wikimedia` (including animated GIFs and 3D STL/GLB/OBJ), `archive` (including GIF collections), `iconify`, `nasa` (Image/Video/Audio Library), `met` (Met Museum CC0 Open Access), `artinstitute` (Art Institute of Chicago IIIF), and `polyhaven` (CC0 HDRIs, textures, and 3D models).
- **Optional BYOK providers (excluded from defaults):** `unsplash`, `pexels`, `pixabay`, `freesound`, `tenor`, `giphy`, and `sketchfab` require `UNSPLASH_ACCESS_KEY`, `PEXELS_API_KEY`, `PIXABAY_API_KEY`, `FREESOUND_API_KEY`, `TENOR_API_KEY`, `GIPHY_API_KEY`, or `SKETCHFAB_API_TOKEN` respectively and emit `AuthRequired` when requested without a key.
- **Audio & SFX pairing:** For dedicated SFX search, tracks, lyrics, radio, and cover art, see [`bs music --kind sfx`](music.md).

### Examples

```bash
bs media "mountain sunrise" --kind image --license cc0 --limit 8
bs media "notification chime" --kind audio --category sound_effect --json
bs media "arrow right" --kind icon --source iconify --limit 10
bs media "wooden table" --kind 3d --source polyhaven --limit 5 --json
```

### MCP Tool

Tool name: `media` (available in `full` — 39 tools, `custom`, and `discover` — 2 tools modes).

**Request:**

```json
{
  "name": "media",
  "arguments": {
    "query": "mountain sunrise",
    "kind": "image",
    "sources": ["openverse", "wikimedia"],
    "limit": 8
  }
}
```

**Sample Output (truncated):**

```json
[
  {
    "title": "Mountain Sunrise",
    "kind": "image",
    "source": "openverse",
    "license": "cc0",
    "url": "https://commons.wikimedia.org/wiki/File:Example_Sunrise.jpg"
  }
]
```

### `config.toml` Toggles (Customizability)

```toml
[features.design]
enabled = true
media = true
```

```bash
bs config set features.design.media false
```

### Rate Limits, Caching & Self-Healing `ErrorEnvelope`

- **Caching & Concurrency:** MCP calls share `WorkLimiter` (4 concurrent executions). Landing pages read afterward via `fetch` use `PageCache` (16 pages, 4 MiB max, 5-minute TTL).
- **Rate Limits:** Openverse anonymous API quotas allow modest bursts (`~20/min`, `200/day`); narrow with `--source` when running repeated lookups.
- **Self-Healing `ErrorEnvelope`:** Mistyped subcommands return fuzzy suggestions, and unconfigured BYOK providers emit explicit `auth_required` diagnostics:

```text
error: unrecognized subcommand 'meda'
hint: did you mean 'bs media'?
```

### Honest Zero-Key Boundaries

- Only openly licensed media metadata is returned by default.
- Commercial stock libraries without open licenses are not queried.
- Always verify attribution requirements on individual asset pages before commercial publication (for example `cc0` vs `by` vs `by-sa`).

### FAQs

**How do I search only for SVG icons?**
Pass `--kind icon --source iconify`.

**Can I restrict results to public-domain CC0 assets?**
Yes. Pass `--license cc0`.

**Does `bs media` download image, audio, or 3D binaries?**
No. It returns metadata, license labels, and direct links.

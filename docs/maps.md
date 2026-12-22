# Places & Maps Search (`bs maps`)

Beast Search (`bs maps`) searches places, addresses, and points of interest using **OpenStreetMap Nominatim and Overpass** by default (zero API keys), with an optional Google Maps fallback. It also accepts raw Overpass QL queries for structured geospatial lookups.

Back to [Docs Index](README.md) · [APIs](apis.md) · [Jobs](jobs.md)

## Part 1 — Marketing Overview

Looking up an address, finding nearby cafes, or querying structured amenities usually means paying for Google Places API credits or manually clicking around a browser map. For most location lookups, OpenStreetMap already holds rich, open, zero-key data.

`bs maps` defaults to OpenStreetMap (`--osm`), combining Nominatim geocoding with Overpass POI queries. Power users can send raw Overpass QL directly via `--overpass-ql`, and anyone needing Google Maps coverage can opt into `--google`.

Developers prototyping location features, travelers building itineraries, and local researchers use `bs maps` to replace metered mapping APIs for everyday geocoding and POI discovery.

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["CLI: bs maps / MCP: maps"] --> Mode{"Provider Selection"}
    Mode -- "--osm (default)" --> OSM["OpenStreetMap<br/>Nominatim & Overpass"]
    Mode -- "--overpass-ql" --> OQL["Raw Overpass QL Endpoint"]
    Mode -- "--google" --> GM["Google Maps Fallback<br/>(optional --cookie-file / --cdp-url)"]
    OSM --> Out["Plain Text or --json"]
    OQL --> Out
    GM --> Out
```

### CLI Syntax & Flags

```bash
bs maps <QUERY> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Place name, address, or amenity keyword. |
| `--osm` | `true` | Use OpenStreetMap Nominatim/Overpass (default). |
| `--google` | `false` | Use Google Maps fallback instead of OSM. |
| `--overpass-ql <QL>` | none | Optional raw Overpass QL query. |
| `--limit <N>` | `10` | Maximum results. |
| `--cookie-file <PATH>` | none | Optional user-supplied cookie file (Netscape `cookies.txt`, JSON, or `name=value; ...`) for `--google`. |
| `--cdp-url <URL>` | none | Optional external Chromium WebSocket/HTTP CDP endpoint for `--google`. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`) also apply.

### Examples

```bash
bs maps "coffee shop berlin mitte" --limit 5
bs maps "Eiffel Tower, Paris" --json
bs maps "nodes" --overpass-ql '[out:json];node["amenity"="cafe"](52.52,13.38,52.53,13.40);out;'
bs maps "ramen shibuya" --google --limit 5
```

### MCP Tool

Tool name: `maps` (available in `full` — 39 tools, `custom`, and `discover` — 2 tools modes).

**Request:**

```json
{
  "name": "maps",
  "arguments": {
    "query": "coffee shop berlin mitte",
    "limit": 5
  }
}
```

**Sample Output (truncated):**

```json
[
  {
    "name": "Example Cafe",
    "lat": 52.5245,
    "lon": 13.4012,
    "source": "osm",
    "address": "Berlin, Germany"
  }
]
```

### `config.toml` Toggles (Customizability)

`bs maps` has no dedicated sub-toggle in `config.toml`. Standard output preferences apply:

```toml
[output]
json = false
lean = true
ansi = true
```

### Rate Limits, Privacy & Self-Healing `ErrorEnvelope`

- **Caching & Concurrency:** MCP calls share `WorkLimiter` (4 concurrent executions). Venue websites read afterward via `fetch` use `PageCache` (16 pages, 4 MiB max, 5-minute TTL).
- **Rate Limits:** OpenStreetMap Nominatim strictly enforces polite usage (roughly 1 request per second on public instances). Avoid tight loops against Nominatim.
- **Privacy Guarantee:** `bs` never reads personal browser profiles. `--cookie-file` and `--cdp-url` apply strictly when supplied explicitly for `--google`.
- **Self-Healing `ErrorEnvelope`:** Note that `bs map` (singular) is a separate command for website URL discovery:

```text
error: unrecognized subcommand 'mapz'
hint: did you mean 'bs maps'?
```

### Honest Zero-Key Boundaries

- OpenStreetMap Nominatim and Overpass are zero-key and community-maintained; coverage of niche business hours or reviews may lag commercial maps.
- `--google` is a best-effort fallback and may require `--cookie-file` or `--cdp-url` depending on regional blocks.
- Turn-by-turn routing and live traffic tiles are outside `bs maps` scope.

### FAQs

**What is the difference between `bs maps` and `bs map`?**
`bs maps` searches physical places via OpenStreetMap/Google Maps. `bs map` discovers URLs on a website via `/llms.txt`, `/robots.txt`, sitemaps, and links.

**Do I need a Google Maps API key?**
No. OpenStreetMap (`--osm`) is the default and requires zero keys.

**Can I run raw Overpass QL queries?**
Yes. Pass `--overpass-ql '<query>'` with a placeholder query argument.

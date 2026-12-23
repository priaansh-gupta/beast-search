# Curated Free & Public API Directory (`bs apis`)

`bs apis` searches an embedded directory of **125+ curated free and public APIs**. Filter by keyword, category, zero-auth requirement, HTTPS support, and CORS policy completely offline—or add `--check` to run live SSRF-safe HTTP/TLS/latency probes.

Back to [Docs Index](README.md) · [Hunter](hunter.md) · [Maps](maps.md) · [Media](media.md)

## Part 1 — Marketing Overview

When prototyping an app, building a hackathon project, or testing a client, finding a reliable public API takes longer than it should. Many API listings mix outdated links, surprise paywalls, and browser-hostile endpoints that break the moment you call them from frontend code.

Beast Search keeps a clean, structured directory right on your machine so you can filter for browser-friendly endpoints with zero authentication and get back working metadata instantly. Whenever you want to confirm an endpoint is still alive before coding against it, an optional live check tests reachability and response speed safely.

Who it's for:

- **Frontend developers** picking browser-ready public APIs without hitting unexpected access errors.
- **Students & hackathon teams** discovering reliable, zero-key data sources in seconds.
- **Prototyping engineers** verifying live endpoint health without signing up for aggregator portals.

---

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["CLI: bs apis / MCP: apis"] --> Filter["Attribute Filters<br/>(--category, --no-auth, --https, --cors)"]
    Filter --> Index["125+ Embedded Public API Directory<br/>(offline, openWorldHint: false)"]
    Index --> Limit["Cap (--limit, 1..=125)"]
    Limit --> Check{"--check?"}
    Check -- "No (offline)" --> Out["Plain Text or --json"]
    Check -- "Yes (live probe)" --> Probe["SSRF-Safe Probe<br/>(validate_url, HEAD -> GET on 405,<br/>HTTP / TLS / latency)"]
    Probe --> Out
```

### CLI Syntax & Flags

```bash
bs apis [QUERY] [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `[QUERY]` | none | Free-text search query. |
| `--category <CAT>` | none | Category filter. |
| `--no-auth` | `false` | Filter to zero-auth APIs (`auth == "none"`). |
| `--https` | `false` | Filter to HTTPS-only APIs. |
| `--cors <VAL>` | none | Filter by CORS support (`yes`, `no`, or `unknown`). |
| `--check` | `false` | Run live SSRF-safe HTTP/TLS/latency probes (`HEAD` → `GET` fallback on HTTP `405`). |
| `--limit <N>` | `25` | Maximum results (clamped to `1..=125`). |
| `--json` | `false` | Emit structured JSON output. |

### Examples

```bash
bs apis weather --no-auth --https --cors yes --limit 5
bs apis currency --no-auth --check --limit 5 --json
bs apis --category "Open Data" --limit 10
```

### MCP Tool

Tool name: `apis` (available in `full` — 39 tools, `custom`, and `discover` — 2 tools modes). Runs offline by default (`openWorldHint: false`).

**Request:**

```json
{
  "name": "apis",
  "arguments": {
    "query": "weather",
    "no_auth": true,
    "https": true,
    "cors": "yes",
    "limit": 5
  }
}
```

**Sample Response (abbreviated):**

```json
{
  "apis": [
    {
      "name": "Open-Meteo",
      "category": "Weather",
      "auth": "none",
      "cors": "yes",
      "https": true,
      "description": "Free weather forecast API",
      "url": "https://open-meteo.com/"
    }
  ]
}
```

### `config.toml` Toggles (Customizability)

```toml
[features.design]
enabled = true
apis = true
```

```bash
bs config set features.design.apis true
```

### Caching, Rate Limits, Safety & Self-Healing `ErrorEnvelope`

- **Offline Default:** The directory is embedded inside the binary, so default queries run offline with zero rate limits.
- **SSRF-Safe `--check`:** Live health probes use `bs_core::ssrf::validate_url`, bounded timeouts, and `HEAD` → `GET` fallback on HTTP `405`.
- **Self-Healing `ErrorEnvelope`:** Invalid `--cors` values or mistyped flags return structured `ErrorEnvelope` hints. If strict filters match zero APIs, `bs apis` returns an empty list; widen by dropping `--cors yes` or `--no-auth`.
- **BYOK & Auth Notes:** Completely zero-key.

### Honest Zero-Key Boundaries

- Completely offline and zero-key unless `--check` is explicitly passed.
- Metadata is curated and static within the installed binary version; run `bs update --check` periodically to pick up catalog refreshes, and verify upstream API terms before production use.

### FAQs

**Can I find APIs that work directly from browser JavaScript?**
Yes. Pass `--https --cors yes --no-auth`.

**Does `bs apis` make live health checks by default?**
No. Default queries search the embedded directory offline. Pass `--check` to probe live HTTP/TLS status and latency.

**How many APIs are included?**
125+ curated public APIs with category, auth, HTTPS, and CORS attributes.

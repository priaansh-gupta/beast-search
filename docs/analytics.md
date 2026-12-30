# Local Analytics (`bs analytics`)

`bs analytics` manages a local, privacy-preserving NDJSON event spool (`analytics_spool.ndjson`) inside the Beast Search configuration directory. Read-only operations never create files or directories when the spool is absent.

## Actions

| Action | Purpose | Creates files if spool is missing? |
| --- | --- | --- |
| `record` | Append an event record to `analytics_spool.ndjson`. | Yes |
| `query` | Filter and return the most recent matching events (default limit `100`). | No |
| `summary` | Aggregate counts by event name and domain plus earliest/latest timestamps. | No |
| `prune` | Remove events older than `older_than_secs` (default 90 days / `7776000` s). | No |

## Event Record Format

Each line in `analytics_spool.ndjson` is a JSON object:

```json
{
  "ts_epoch_s": 1735689600,
  "day_utc": "2025-01-01",
  "event": "search",
  "domain": "web",
  "detail_hash": "<64-char lowercase hex HMAC-SHA256>"
}
```

- **`detail_hash` (daily-salted HMAC-SHA256):** Optional sensitive or free-form `detail` strings are never stored verbatim. They are hashed with a UTC day-scoped salt (`beast-search:analytics:daily-salt:v1:<YYYY-MM-DD>`), so identical inputs produce different hashes across UTC calendar days.
- **Atomic pruning:** When `prune` removes old entries, the updated spool is written atomically with backup via `atomic_write_with_backup`.

## Optional Read-Only Umami Stats Integration

Beast Search supports an optional `GET`-only stats fetch against a self-hosted or public Umami instance configured via environment variables:

| Variable | Description |
| --- | --- |
| `BEAST_UMAMI_URL` | Base `http://` or `https://` URL for the Umami instance. Must pass public-IP SSRF validation. |
| `BEAST_UMAMI_TOKEN` | Optional bearer token sent in the `Authorization` header. |

Security invariants:

- Private, loopback, link-local, and metadata URLs (such as `127.0.0.1`, `localhost`, `10.0.0.0/8`, and `169.254.169.254`) are rejected before any request is sent.
- `BEAST_UMAMI_TOKEN` is redacted in `Debug` output as `[REDACTED]` and is never included in logs or error messages.
- Requests are strictly `GET`-only with fallbacks, challenge solving, and Markdown negotiation disabled (`timeout_ms = 15000`).

## Related Documentation

- [Configuration](config.md)
- [Safety & Security](safety.md)
- [Observability & Monitoring](monitoring.md)

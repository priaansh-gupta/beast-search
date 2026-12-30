# Local Runtime & Status (`bs status --json`)

Beast Search (`v0.5.0`) includes a pure safe-Rust `local_runtime` subsystem providing bounded execution guards, on-device `static-embed` semantic indexing (`~29 MiB` cached on disk, `~3.7 MiB` packed in memory, integrity-verified with SHA-256, zero cloud calls), deterministic structured extraction fallback (`< 1 ms`, zero neural extraction download), and verified asset caching.

## Runtime Guards & Constants

| Constant | Value | Purpose |
| --- | --- | --- |
| `MAX_CONTEXT_TOKENS` | `2048` | Hard upper bound on context length and KV cache token positions. |
| `INFERENCE_TIMEOUT_MS` | `5000` | Default wall-clock deadline (5 s) for a single local runtime invocation. |
| `MAX_CONCURRENT_INFERENCES` | `2` | Process-wide semaphore cap on concurrent local runtime invocations. |
| `EMBED_DIM` | `256` | Dimensionality of packed static semantic embedding vectors (`130` bytes/entry with half-precision scale). |
| `DEFAULT_FALLBACK_VOCAB` | `4096` | Entry count for the deterministic zero-asset fallback embedding table. |
| `DEFAULT_ASSET_MAX_BYTES` | `64 MiB` | Default per-asset download byte cap. |
| `DEFAULT_MANIFEST_MAX_BYTES` | `256 KiB` | Default runtime manifest byte cap. |

### Key Capabilities

- **On-device semantic indexing (`static-embed`):** Pure safe-Rust tokenizer and packed semantic embedding table (`~29 MiB` downloaded on install/update, `~3.7 MiB` packed in memory, integrity-verified via SHA-256) with an automatic offline fallback when cached assets are absent.
- **Deterministic structured extraction:** Extracts title, key facts (up to 8), numeric lines (up to 8), and deduplicated HTTP(S) URLs (up to 16) within the context token cap alongside `JSON-LD`, hydration blobs, HTML tables, and DOM density extractors (`mode: "deterministic_fallback"`). Every payload passes through untrusted-data boundary framing before leaving the module. No neural extraction download is performed in `v0.5.0`.

## Runtime Asset Cache & Verification

Runtime assets are stored under `<models_dir>/<asset>/<sha256>/<filename>` with an atomically swapped `<models_dir>/<asset>/current.json` pointer.

### Cache Directory Precedence

1. `$BS_CACHE_DIR/models`
2. `$XDG_CACHE_HOME/beast-search/models`
3. Windows: `%LOCALAPPDATA%\beast-search\models`
4. macOS: `~/Library/Caches/beast-search/models`
5. Linux/other: `~/.cache/beast-search/models`

Downloads reuse `bs-core`'s SSRF-safe fetcher, streaming byte caps, SHA-256 digest verification, sibling `.fetch.lock` coordination, and retried atomic renames. Detached manifest signatures are supported via `ManifestVerifier` with fail-closed behavior (`FailClosedVerifier`) when required.

Fetching is skipped automatically when `--no-fetch-runtime`, `--offline`, `BS_OFFLINE=1`, or a truthy `CI` environment variable is set. The stderr fetch notice is suppressed on `--quiet`, `--json`, `CI`, or non-TTY stderr.

## Checking Status (`bs status --json`)

`bs status --json` performs a strictly read-only probe of the resolved cache directory (creating or modifying zero files) and returns JSON conforming to [`schema/runtime_assets_status_v050.json`](../schema/runtime_assets_status_v050.json):

```json
{
  "ready": false,
  "version": "",
  "bytes": 0,
  "cache_dir": "/home/user/.cache/beast-search/models",
  "compact_extract_ready": false,
  "static_embed_ready": false,
  "last_error": null
}
```

| Field | Type | Description |
| --- | --- | --- |
| `ready` | `boolean` | `true` when required cached assets are present and `last_error` is `null`. |
| `version` | `string` | Installed runtime manifest version string (`""` if not yet fetched). |
| `bytes` | `integer` | Total on-disk size in bytes of cached assets (depth-bounded scan). |
| `cache_dir` | `string` | Resolved platform cache directory. |
| `compact_extract_ready` | `boolean` | Always `false` in `v0.5.0` (schema field retained for compatibility; structured extraction runs deterministically with zero neural extraction download). |
| `static_embed_ready` | `boolean` | `true` when the `static-embed` semantic indexing asset is verified and present. |
| `last_error` | `string \| null` | Most recent manifest read or parse error, or `null` when healthy. |

## Related Documentation

- [Configuration](config.md)
- [Observability & Monitoring](monitoring.md)
- [Safety & Security](safety.md)

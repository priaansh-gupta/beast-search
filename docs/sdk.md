# Beast Search `bs-sdk`: Safe Rust SDK & Webhook Hooks

`bs-sdk` is a pure safe Rust (`#![forbid(unsafe_code)]`) SDK crate for invoking the `bs` binary programmatically. It provides binary auto-resolution, typed command builders, self-healing `ErrorEnvelope` decoding, pluggable lifecycle hooks, and SSRF-safe webhook delivery.

## Part 1 — Marketing Overview

Embedding a CLI tool inside a Rust service or agent runtime usually means hand-rolling `std::process::Command` arguments, guessing executable paths across Windows and Unix, and scraping ad-hoc stderr text when something fails.

`bs-sdk` packages those details behind a small, pure safe Rust API (`#![forbid(unsafe_code)]`, `0` CVEs). It auto-resolves the `bs` binary (`26.647 MiB`), builds validated CLI flags through typed option structs, parses self-healing `ErrorEnvelope` diagnostics, and lets you attach lifecycle hooks or SSRF-safe outbound webhooks. It also exposes `LocalAiTier` and `LocalAiStatus` helpers for optional local AI sidecar hooks (`compact_extract`, `ocr_mobile`, `vision_model` — **off by default**, zero bundled weights, pure-Rust fallback).

Rust tool builders, internal platform teams, and agent orchestrators use `bs-sdk` to integrate Beast Search without pulling the full scraper dependency tree into their own crates, licensed under `AGPL-3.0-only` (commercial dual licensing via `CLA.md`).

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    APP["Rust Application"] --> CLIENT["BeastClient (bs-sdk, #![forbid(unsafe_code)])"]
    CLIENT --> RES["resolve_binary (explicit > BS_BIN > PATH > cache)"]
    CLIENT --> HOOKS["SdkHook (before_call / after_call / on_error)"]
    HOOKS --> WH["WebhookHook (bs_core::ssrf validated)"]
    CLIENT --> RUN["CommandRunner (StdProcessRunner or mock)"]
    RUN --> BIN["bs / bs.exe subprocess"]
    BIN --> ERR["ErrorEnvelope parser (schema 1.0.0)"]
    BIN -. "optional local_ai (off by default)" .-> AI["compact_extract / ocr_mobile / vision_model"]
```

### Binary Resolution Precedence

`resolve_binary` locates `bs` (Unix) or `bs.exe` (Windows) in this order:
1. Explicit path passed to the client.
2. `BS_BIN` environment variable (`BS_BIN_ENV`).
3. Directories on `PATH`.
4. Default OS cache directories (`default_cache_dirs`).

If none match, it returns `BeastSdkError::BinaryNotFound { searched }`.

### Typed Builders & Exports

`bs_sdk` exports typed argument builders and option structs matching `bs` CLI commands:
- `SearchOptions` / `build_search_args`
- `FetchOptions` / `build_fetch_args`
- `ExtractOptions` / `build_extract_args`
- `DocsOptions` / `build_docs_args`
- `ResearchOptions` / `build_research_args`
- `PapersOptions` / `build_papers_args`
- `JobsOptions` / `build_jobs_args`
- `GitOptions` / `build_git_args`
- `PkgOptions` / `build_pkg_args`
- `AuditOptions` / `build_audit_args`
- `HunterOptions` / `build_hunter_args`
- `LocalOptions` / `build_local_args`
- `ColorsOptions` / `build_colors_args`
- Plus `LocalAiTier` and `LocalAiStatus` helpers.

### Usage Example (Rust)

```rust
use bs_sdk::{BeastClient, SearchOptions, build_search_args};

let args = build_search_args(
    "rust async select",
    &SearchOptions {
        limit: Some(5),
        json: true,
    },
);
assert_eq!(args, vec!["search", "rust async select", "--limit", "5", "--json"]);

let client = BeastClient::auto()?;
// Invoke typed helpers or attach SdkHook implementations before execute().
```

### Lifecycle Hooks & SSRF-Safe Webhooks

`HookEvent` uses frozen schema version `SCHEMA_VERSION = "1.0.0"` and emits three stages:
- `before_call`: return `Err(reason)` from `SdkHook::before_call` to abort execution with `BeastSdkError::HookAborted`.
- `after_call`: receives `elapsed_ms` and `exit_code`.
- `on_error`: receives `exit_code` (when available) and the decoded `ErrorEnvelope`.

`WebhookHook` validates destination URLs with `bs_core::ssrf::validate_url` before posting JSON via a pluggable `WebhookTransport`. Use `DryRunTransport` in unit tests to record `RecordedWebhookPost` payloads without network access.

Example `HookEvent` JSON payload (`on_error`):

```json
{
  "schema_version": "1.0.0",
  "event": "on_error",
  "command": "search",
  "args": ["search", ""],
  "exit_code": 1,
  "error": {
    "error": "empty search query",
    "why": "search requires a non-empty query string.",
    "suggestion": "Pass a keyword or phrase after `bs search`.",
    "example": "bs search \"rust async runtime\" --limit 5"
  }
}
```

### `config.toml` Toggles

`bs-sdk` honors the target `bs` binary's `config.toml` automatically. You can also configure outbound webhook URLs in `config.toml`:

```toml
[hooks]
webhook_url = "https://hooks.example.com/events"
```

### Caching, Rate Limits & Self-Healing Errors

- `bs-sdk` imposes no extra cache or rate-limit layer of its own; caching and concurrency limits execute inside the `bs` subprocess.
- `ErrorEnvelope::parse_from_output` inspects exact JSON or the last `{...}` line of command output to recover structured `{ error, why, suggestion, example }` diagnostics.

### Optional Local AI Sidecar Helpers (`Vision, OCR & Embeddings`)

`bs-sdk` re-exports `LocalAiTier` (`Off` by default, `Low`, `Medium`, `High`) and `LocalAiStatus` to inspect whether optional sidecar hooks (`compact_extract` extract/embed/route, `ocr_mobile` ONNX, `vision_model` at `High`) are configured. Sidecars use pure-Rust JSON-over-stdio with **zero bundled weights**, **zero C FFI**, and **graceful pure-Rust fallback** to `bs-extract` / `BM25F` whenever disabled or missing.

### Honest Zero-Key Boundaries

`bs-sdk` requires no API keys and uses `#![forbid(unsafe_code)]`. It shells out to the `bs` executable rather than linking `bs-core`'s network stack directly into your crate, which keeps compile times small but requires `bs` to be installed or resolvable via `BS_BIN`.

### FAQs

**Does `bs-sdk` allow `unsafe` code?**
No. The crate enforces `#![forbid(unsafe_code)]`.

**How do I test `bs-sdk` calls and webhooks without hitting the network?**
Implement `CommandRunner` for a mock runner and pass `DryRunTransport` to `WebhookHook`.

**What contract version do `HookEvent` payloads follow?**
`SCHEMA_VERSION = "1.0.0"`.

Back to [Docs Index](README.md).

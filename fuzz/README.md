# Beast Search Fuzz Targets (`cargo-fuzz`)

Isolated `cargo-fuzz` workspace (`AGPL-3.0-only`) excluded from the root Cargo workspace via its own `[workspace]` table so `cargo test --workspace` on stable Rust is unaffected.

## Targets

| Target | Real APIs Fuzzed |
| --- | --- |
| `url_norm` | `bs_core::url_norm::{canonicalize_url, normalize_url_strip_tracking, host_key, same_host}` |
| `ssrf_guard` | `bs_core::ssrf::{validate_url, validate_public_http_url, resolve_and_validate_redirect, parse_ip_str, is_public_ip, redact_url}` |
| `money_parse` | `bs_extract::commerce::{parse_money, compute_landed_price, Money}` |
| `html_extract` | `bs_extract::BeastExtractor::extract_into`, `bs_extract::commerce::extract_json_ld_products` |
| `opml_stream` | `bs_social::news_feeds::{parse_opml_bounded, MAX_FEEDS_PER_QUERY}` |
| `batch_dag` | `bs_mcp::batch::{parse_batch_request, BatchRequest, project_json_output}` |
| `clearurls_regex` | `bs_core::url_norm::{canonicalize_url, is_crawl_trap, strip_tracking_params_bounded, MAX_BOUNDED_URL_LEN}` |

## Prerequisites

- Rust `nightly` toolchain (libFuzzer requires `-Z sanitizer=address`)
- `cargo install cargo-fuzz`
- On Linux: `build-essential cmake clang libclang-dev nasm perl pkg-config` (for `bs-core`'s BoringSSL dependency)

## Running Locally

```bash
# Build all targets (smoke check)
cargo +nightly fuzz build --fuzz-dir fuzz

# Run a single target for 30 seconds
cargo +nightly fuzz run --fuzz-dir fuzz url_norm -- -max_total_time=30
cargo +nightly fuzz run --fuzz-dir fuzz ssrf_guard -- -max_total_time=30
cargo +nightly fuzz run --fuzz-dir fuzz money_parse -- -max_total_time=30
cargo +nightly fuzz run --fuzz-dir fuzz html_extract -- -max_total_time=30
cargo +nightly fuzz run --fuzz-dir fuzz opml_stream -- -max_total_time=30
cargo +nightly fuzz run --fuzz-dir fuzz batch_dag -- -max_total_time=30
cargo +nightly fuzz run --fuzz-dir fuzz clearurls_regex -- -max_total_time=30
```

On Windows, run fuzz targets in WSL2/Linux or rely on the weekly `.github/workflows/security-deep.yml` job.

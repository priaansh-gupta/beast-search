# `bs-extract` Benchmarks

Zero-extra-dependency deterministic benchmarks (`harness = false`) using `std::time::Instant`.

## Available Benchmarks

- `bs_5000` (`bs_5000.rs`) — parses `testdata/bs_5000_nodes.html` and runs `.item` CSS selection across 5,000 nodes.
- `extract_perf` (`extract_perf.rs`) — benchmarks `BeastExtractor::extract_into` (Markdown), `parse_money`, and `extract_json_ld_products` on deterministic inline fixtures.

## Running

```bash
cargo bench -p bs-extract --bench bs_5000
cargo bench -p bs-extract --bench extract_perf
```

To run quick sanity checks in debug mode:

```bash
cargo test -p bs-extract --benches
```

## Optional Heap Profiling (`dhat-rs`)

No `dhat` dependency is enabled by default to keep build times and dependency weight minimal.
To profile allocations locally on a benchmark binary, temporarily add `dhat = "0.3"` under `[dev-dependencies]` and wrap `main()` with `let _profiler = dhat::Profiler::new_heap();`, then inspect the generated `dhat-heap.json` with the DHAT viewer.

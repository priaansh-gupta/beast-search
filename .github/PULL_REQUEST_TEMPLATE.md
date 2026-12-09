## Summary

<!-- Briefly describe what this PR changes and why. -->

## Type of Change

- [ ] Bug fix
- [ ] New feature
- [ ] Documentation or tests
- [ ] Maintenance / dependency update

## Verification Checklist

- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo clippy --workspace --all-targets --all-features -- -D warnings` passes with zero warnings
- [ ] `cargo test --workspace --all-targets --all-features` passes
- [ ] `cargo test --workspace --doc --all-features` passes
- [ ] `#![forbid(unsafe_code)]` preserved and no new `.unwrap()`/`.expect()` in library paths
- [ ] Updated `CHANGELOG.md` under `[Unreleased]` (if user-facing)

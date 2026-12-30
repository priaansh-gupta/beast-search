# Governance

This document describes how **Beast Search (`bs`)** is governed, how decisions are made, and how contributors can participate in the project.

For the current list of maintainers and roles, see [`MAINTAINERS.md`](MAINTAINERS.md).

---

## 1. Project Model

Beast Search is a **maintainer-led** open-source project distributed under **[`AGPL-3.0-only`](LICENSE)** (see [`CLA.md`](CLA.md) for contribution licensing terms).

The Lead Maintainer holds final responsibility for:

- Release approval, versioning, and changelog accuracy.
- Security posture, including fail-closed defaults (`allow_local_roots = []`, fail-closed `bs auth` keyring) and `#![forbid(unsafe_code)]` (`MSRV 1.101` / Rust `1.101.0`, `trim-paths = "object"`).
- Architectural direction across the **14-crate** Rust workspace and the single-tool MCP surface (`bs_run`).
- Repository access, branch protection, and community moderation.

---

## 2. Decision-Making Process

- **Day-to-day changes** (bug fixes, documentation updates, tests, small enhancements) are proposed via Pull Request and merged once review and CI checks pass.
- **Architectural or breaking changes** (changes to CLI flags, MCP `bs_run` action schemas, crate boundaries, overlay/pack sets, or security defaults) require discussion in a GitHub Issue or PR prior to merging and must be documented in [`UPGRADING.md`](UPGRADING.md).
- **Security decisions** follow [`SECURITY.md`](SECURITY.md). Vulnerabilities are handled privately via GitHub Security Advisories rather than public issues.

Consensus among reviewers is preferred. When reviewers disagree on scope, API design, or trade-offs, the Lead Maintainer makes the final decision and documents the rationale in the relevant issue or PR.

---

## 3. Roles

| Role | Responsibilities |
| :--- | :--- |
| **Lead Maintainer** | Overall project stewardship, release sign-off, security triage, and final arbitration. |
| **Contributors** | Submitting issues, bug reports, benchmarks, documentation improvements, and pull requests under [`CLA.md`](CLA.md). |

---

## 4. Technical Invariants

All accepted changes are expected to preserve these core project invariants:

1. **Pure safe Rust:** `#![forbid(unsafe_code)]` across all 14 workspace crates and `bs-cli/src/main.rs` (`MSRV 1.101`, Edition `2024`, `trim-paths = "object"`).
2. **Fail-closed security:** `allow_local_roots = []` by default across every local-path MCP action, fail-closed `bs auth` keyring behavior, SSRF/DNS-pinning guards, and sandboxed challenge execution.
3. **Minimal MCP footprint:** `1`-tool MCP interface (`bs_run` with `readOnlyHint: true`, `destructiveHint: false`, `idempotentHint: true`) routing the canonical action registry (`53` actions as of `v0.5.0`, `markets` #53).
4. **Empirical verification:** Performance and footprint claims are backed by reproducible measurements in [`BENCHMARKS.md`](BENCHMARKS.md); release gates verify `5,099` Rust tests (`+ 53` doc-tests) + `71` Go/Python/TS tests (`5,170` total), `cargo audit` (`0` vulnerabilities), `cargo deny` exit `0`, and `96` verified clone-ledger entries.

---

## 5. Amending This Document

Changes to this governance document are proposed via Pull Request and require approval from the Lead Maintainer.

---

License: `AGPL-3.0-only` · Source: [github.com/priaansh-gupta/beast-search](https://github.com/priaansh-gupta/beast-search)

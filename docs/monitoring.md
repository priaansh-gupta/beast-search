# Source Overlay Monitoring & Canary Workflow

Beast Search layers **14 user overlay domains** and **11 declarative zero-key registry packs** behind fail-safe validation, public-IP SSRF checks, and automated weekly health monitoring.

## Source Overlay Layout & Limits

Precedence order (lowest to highest):

1. Embedded defaults
2. `<sources_dir>/<name>.json`
3. `<sources_dir>/<name>.toml`
4. CLI / environment overrides

The overlay directory is resolved from `BS_SOURCES_DIR` or the platform config directory (`beast-search/sources`).

| Guard | Limit |
| --- | --- |
| Max overlay file size | `2 MiB` |
| Max entries per overlay file | `5,000` |
| URL policy | Public `http://` or `https://` only (validated via SSRF guard) |
| Secrets policy | Environment variable names only (`api_key_env`), never raw secrets |

Malformed entries, syntax errors, non-public URLs, and invalid `api_key_env` names produce structured diagnostics and are skipped at runtime so healthy built-in sources continue working.

### The 14 Overlay Names

`news`, `jobs`, `forums`, `startups`, `media`, `papers`, `datasets`, `books`, `ui`, `fonts`, `colors`, `apis`, `free`, `skills`

### The 11 Declarative Pack Names

`ats`, `feeds`, `markets`, `trade`, `startup-directories`, `privacy_grades`, `threat_feeds`, `finance`, `leads`, `legal`, `safety`

## Local Verification Commands

```bash
# List active overlay files, entry counts, and load warnings
bs config sources list

# Strictly validate one or all overlay files (exits non-zero on error diagnostics)
bs config sources validate
bs config sources validate news

# Initialize a commented starter template
bs config sources init news

# Import or export OPML 2.0 feed lists
bs config sources import-opml feeds.opml
bs config sources export-opml backup.opml
```

## Pack License & Pin Verification

The automated Source Canary check validates `sources/pack_manifest.toml` offline to ensure every Tier-A pack:

- Uses an approved public-domain SPDX identifier (`CC0-1.0`, `Unlicense`, or `US-Gov-PD`).
- Pins its upstream repository to a commit SHA (`owner/repo@<sha>`).

## Weekly Non-Blocking Source Canary

[`.github/workflows/source-canary.yml`](../.github/workflows/source-canary.yml) runs every Monday at `04:23 UTC` and on manual `workflow_dispatch`:

1. **Manifest & license check:** Validates SPDX licenses and commit pins in `sources/pack_manifest.toml` inline in the workflow.
2. **Non-blocking live probes:** Performs lightweight HTTP reachability checks against representative public endpoints with `continue-on-error: true` so transient upstream outages or rate limits are surfaced in workflow logs without blocking CI or releases.

## Related Documentation

- [Custom Source Overlays & OPML 2.0](sources.md)
- [Local Analytics](analytics.md)
- [Local Runtime & Status](runtime.md)

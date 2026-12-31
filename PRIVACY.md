# Privacy Policy

Beast Search (`bs`) is a local-first, open-source search CLI and MCP server.

## Data Collection & Telemetry

- **Zero telemetry:** Beast Search does not collect, send, or sell analytics, crash reports, usage metrics, or personal data to any developer-operated server.
- **No account or API key required:** Core search, fetch, and research workflows run without creating an account, signing in, or providing third-party API keys.

## Outbound Network Requests

- Outbound requests go directly from your machine to the search engines, feeds, and URLs needed for the command you run (for example, DuckDuckGo, Bing, Wikipedia, GitHub, or a URL passed to `fetch`).
- When you run `bs update` (or `bs update --check`), Beast Search contacts `api.github.com` and `github.com` Releases to check for and download updates.
- In `bs research` default mode (when `--sources` is not specified), auto-routed verticals may query relevant public sources (such as `services.nvd.nist.gov` for CVE queries).
- Beast Search does not route queries through a developer-operated proxy.

## Local Storage, Cache & Configuration

- Cache files, configuration (`config.toml`), local `redb` stores (for example, `bs analytics`, `bs watch` snapshots, and `bs audit --graph-db`), optional `static-embed` runtime assets, and optional session/history data are stored locally on your device.
- Optional API credentials configured by you via `bs auth` are stored in your operating system keyring or local environment (or an opt-in AEAD-encrypted `auth.enc` fallback only when explicitly enabled), and are never transmitted to Beast Search maintainers.

## Local File Access

- Local file search is **disabled by default** and only accesses directories explicitly allowlisted by you via `allow_local_roots`.

## Contact

Questions, security reports, or privacy concerns can be submitted via GitHub Issues:
https://github.com/priaansh-gupta/beast-search/issues

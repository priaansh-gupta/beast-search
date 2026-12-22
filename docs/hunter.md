# Identity Lookup (`bs hunter` / `bs osint`)

**Identity Lookup** (`bs hunter`, alias `bs osint`) checks username availability across **480 handle rules**, runs **IANA RDAP** domain lookups, discovers passive subdomains via certificate transparency (`crt.sh`), fingerprints website stacks using **60 tech fingerprints** without a browser, and queries the zero-key **TweetFeed Threat-Intel IOC** feed.

Back to [Docs Index](README.md) · [Skill Search](skill-search.md) · [Jobs](jobs.md) · [APIs](apis.md)

## Part 1 — Marketing Overview

Checking whether a brand handle is taken, confirming who registered a suspicious domain, or verifying whether an indicator appears in recent threat feeds usually means juggling five separate web tools. Many of those sites hide results behind rate limits, CAPTCHAs, or monthly security subscriptions.

Identity Lookup packs those passive reconnaissance checks into a single binary Rust OSINT username and domain recon CLI. Security analysts use it to triage phishing domains and check indicators of compromise (IOCs). Founders use it to check handle availability before announcing a product name. Developers use it to inspect a public site's technology stack or domain expiry via RDAP in seconds.

It replaces scattered web-based WHOIS forms, standalone username checkers, and entry-level paid threat-intel lookup portals—without launching a browser, installing Python packages, or managing API keys.

**Who uses Identity Lookup:**
- **Security analysts & SOC teams** triaging suspicious URLs, IPs, domains, and file hashes against IOC mode.
- **Founders & brand teams** checking username availability across hundreds of public platforms.
- **Developers & engineers** inspecting public HTTP headers, tech stacks, certificate subdomains, and RDAP expiry dates.

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["Target: handle, domain, URL, IP, or hash"] --> R["Identity Lookup Router<br/>(bs hunter / bs osint / MCP: osint)"]
    R -->|"--handle"| H["480 Handle Rules<br/>(declarative site signatures)"]
    R -->|"--rdap"| RD["IANA RDAP Lookup"]
    R -->|"--subdomains"| CT["crt.sh Certificate Transparency"]
    R -->|"--tech"| TF["60 Tech Fingerprints<br/>(HTTP headers & HTML, no browser)"]
    R -->|"--ioc / --check-*"| IO["IOC Mode<br/>(TweetFeed Threat-Intel Feed)"]
    H --> Norm["SSRF-Safe Merge & --limit"]
    RD --> Norm
    CT --> Norm
    TF --> Norm
    IO --> Norm
    Norm --> Out["Plain Text or --json"]
```

### CLI Syntax & Flags

```text
bs hunter [target] [OPTIONS]
bs osint [target] [OPTIONS]
```

| Flag | Default | Purpose |
| :--- | :--- | :--- |
| `[target]` | optional for `--ioc` / `--check-*` | Username handle, domain name, or URL. |
| `--handle` | `false` | Check username handle across **480 handle rules**. |
| `--rdap` | `false` | Run IANA RDAP domain registration lookup. |
| `--subdomains` | `false` | Enumerate passive subdomains via `crt.sh` certificate transparency. |
| `--tech` | `false` | Run **60 tech fingerprints** at `target` (no headless browser). |
| `--ioc` | `false` | Query the zero-key TweetFeed Threat-Intel IOC feed. |
| `--ioc-window <win>` | `today` | Window for `--ioc`: `today`, `week`, `month`, or `year`. |
| `--ioc-type <type>` | all | Filter IOCs by `url`, `domain`, `ip`, `sha256`, or `md5`. |
| `--check-url <url>` | none | Check a URL or domain against the IOC feed. |
| `--check-ip <ip>` | none | Check an IP address against the IOC feed. |
| `--check-hash <hash>` | none | Check an MD5, SHA-1, SHA-256, or SHA-512 hash against the IOC feed. |
| `--limit <n>` | none | Maximum sites to probe for `--handle` or rows for `--ioc`. |
| `--json` | `false` | Emit structured JSON output. |

### Examples

```bash
bs hunter octocat --handle --limit 50 --json
bs hunter example.com --rdap
bs hunter example.com --subdomains --json
bs hunter https://example.com --tech
bs hunter --ioc --ioc-window week --ioc-type domain --limit 20
bs hunter --check-ip 203.0.113.10 --json
```

### MCP Tool

Tool name: `osint` (alias `hunter`), available in `full` (41 tools), `custom`, and `discover` (2 tools) modes.

**Request:**

```json
{
  "name": "osint",
  "arguments": {
    "action": "rdap",
    "target": "example.com"
  }
}
```

**Sample Response (abbreviated):**

```json
{
  "domain": "example.com",
  "status": ["clientDeleteProhibited", "clientTransferProhibited"],
  "events": {
    "registration": "1995-08-14T04:00:00Z",
    "expiration": "2027-08-13T04:00:00Z"
  }
}
```

To check an indicator over MCP, pass `"action": "check_ip"`, `"check_url"`, or `"check_hash"` with `"target"` set to the indicator value.

### `config.toml` Toggles (Customizability)

```toml
[features.hunter]
enabled = true
handles = true
rdap = true
subdomains = true
tech = true
ioc = true
```

```bash
bs config set features.hunter.subdomains false
```

### Rate Limits, Safety & Self-Healing `ErrorEnvelope`

- **Rate Limits:** Public `crt.sh` certificate transparency logs can respond slowly under global load. Use `--limit` on `--handle` for fast sanity checks and to stay polite to target hosts.
- **SSRF Protection:** Outbound HTTP lookups enforce URL validation and redirect re-validation so local/private network targets are rejected.
- **Self-Healing `ErrorEnvelope`:** When a required target is omitted for a handle or domain mode, `bs` emits an actionable envelope with `hint` and `retry_example`:

```json
{
  "error": "config",
  "message": "Missing target for hunter lookup",
  "hint": "Provide a handle/domain target or use --ioc / --check-url / --check-ip / --check-hash."
}
```

- **BYOK & Auth Notes:** Zero API keys, cookies, or personal browser profiles are required.

### Honest Zero-Key Boundaries

- Only passive, public, zero-key endpoints are queried (public profile URLs, IANA RDAP, `crt.sh`, target HTTP headers/HTML, and TweetFeed).
- No active port scanning, credential stuffing, brute forcing, or private WHOIS deanonymization.
- TweetFeed IOC matches reflect community-reported indicators; a missing match does not guarantee an artifact is benign.

### FAQs

**Is `bs hunter` the same command as `bs osint`?**
Yes. `osint` is a visible alias for `hunter`, and both accept the exact same flags.

**Does `--tech` launch a headless browser?**
No. It applies 60 tech fingerprints to server headers, scripts, and HTML markers over standard HTTP requests.

**Which hash formats does `--check-hash` accept?**
MD5, SHA-1, SHA-256, and SHA-512.

# Identity Lookup (`bs hunter` / `bs osint`)

**Identity Lookup** (`bs hunter`, alias `bs osint`) checks username availability across **480 handle rules**, runs **IANA RDAP** domain lookups, discovers passive subdomains via certificate transparency (`crt.sh`), fingerprints website stacks using **60 tech fingerprints** without a browser, and queries the zero-key **TweetFeed Threat-Intel IOC** feed.

Back to [Docs Index](README.md) · [Skill Search](skill-search.md) · [Jobs](jobs.md) · [APIs](apis.md)

## Part 1 — Marketing Overview

Checking whether a brand handle is taken, confirming who registered a suspicious domain, or verifying whether an indicator appears in recent threat feeds usually means juggling five separate web tools. Many of those sites hide results behind rate limits, verification prompts, or monthly security subscriptions.

Beast Search packs those passive reconnaissance checks into one fast, zero-key lookup. Check handle availability across hundreds of public platforms, inspect domain registration details and certificate subdomains, identify a public site's technology stack, and review fresh threat-intel indicators—all without launching a browser or managing API keys.

Who it's for:

- **Security analysts & SOC teams** triaging suspicious domains, addresses, and file hashes quickly.
- **Founders & brand teams** checking username availability before announcing a new product or project.
- **Developers & engineers** inspecting public site stacks, subdomains, and domain expiry dates in seconds.

---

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

### Security `v2` Passive/Static Capabilities (`v0.4.0`)

All Security `v2` additions are **strictly passive and static** (zero active exploitation, zero brute-forcing):

- **Passive Web Check (`bs hunter --site`):** Scores security headers (A–F), TLS certificates, DoH DNS posture, and blocklists (URLHaus / PhishTank).
- **static secret-Style Secret Rules:** Static regex and entropy patterns for catching leaked tokens and credentials in text or diffs.
- **OWASP Cheat Sheet Links:** Deterministic remediation links mapped to static findings.
- **Kill-Chain Taxonomy:** Passive phase tagging aligned with defensive frameworks.
- **Read-Only Triage Report Schema:** Structured JSON summary for SOC and engineering handoffs.
- **OSINT Entity-Link Graph JSON:** Normalized node/edge graph export (`entity-link`-style) connecting handles, domains, IPs, and certificates.
- **PR Diff-Gating:** Static check mode for gating pull request diffs without running untrusted code.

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

# Travel, Visas & Maps Companion (`bs visas`)

Beast Search (`bs visas`) looks up **official government visa portals** across **15 jurisdictions** and **8 visa types** with a strict `is_official_gov_url` anti-spoofing guard, zero hardcoded stale fees, and honest `has_pathway: false` reporting.

Back to [Docs Index](README.md) · [Universities & Scholarships](academia.md) · [Maps](maps.md)

## Part 1 — Marketing Overview

Searching for visa rules online is surprisingly risky. Lookalike commercial sites often rank above real embassies, imitate official layouts, and charge unnecessary fees or publish outdated income thresholds and closed programs.

`bs visas` solves that problem by returning direct, verified links to **15 official government immigration portals** across **8 visa categories** (tourist, business, digital nomad, startup, investor, work, student, and transit). If a country does not offer a standalone pathway—or if a program has closed—it tells you honestly instead of steering you to third-party brokers.

**Who uses `bs visas`:**
- **Remote workers & expats** comparing digital-nomad and relocation pathways directly from government portals.
- **Founders & travelers** checking startup, business, tourist, and transit requirements without lookalike broker sites.
- **Students & advisors** verifying official study visa links alongside university and map lookups.

---

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs visas / MCP: visas"] --> Lookup["Jurisdiction (15) & Visa Type (8) Matrix"]
    Lookup --> Guard["is_official_gov_url Anti-Spoofing Guard"]
    Guard --> Pathway{"Standalone pathway active?"}
    Pathway -->|"No / Closed"| FalseFlag["Emit honest has_pathway: false + note"]
    Pathway -->|"Yes"| Live{"--live & GB?"}
    Live -->|"Yes"| GovUK["GOV.UK Content API JSON (deduped, captcha_blocked stop)"]
    Live -->|"No"| Out["Official URL Output (Text or --json)"]
    GovUK --> Out
    FalseFlag --> Out
```

### Supported Jurisdictions (15 Official Portals)

`US` (`.gov`), `GB` (`.gov.uk` + live GOV.UK Content API JSON), `CA` (`.gc.ca`/`.ca`), `AU` (`.gov.au`), `EU` (`.europa.eu`), `EE` (`.gov.ee`/`.ee`), `ES` (`.gob.es`), `PT` (`.gov.pt`), `DE` (`.de`), `FR` (`.gouv.fr`), `AE` (`.ae`/`.gov.ae`), `MY` (`.my`/`.gov.my`), `JP` (`.go.jp`), `SG` (`.gov.sg`), and `IN` (`.gov.in`).

### Supported Visa Types (8)

- `tourist`, `business`, `digital-nomad`, `startup`, `investor`, `work`, `student`, `transit`
- Countries without a standalone pathway (or with closed programs such as UK Tier 1 Investor or AU Subclass 188) return an honest `has_pathway: false` flag rather than misleading third-party links.
- Canada Start-Up Visa (`CA`) includes an explicit intake-status note.

### CLI Syntax & Flags

```bash
bs visas [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `--country <ISO2>` | all | Two-letter jurisdiction code (`US`, `GB`, `CA`, `AU`, `EU`, `EE`, `ES`, `PT`, `DE`, `FR`, `AE`, `MY`, `JP`, `SG`, `IN`). |
| `--type <VISA_TYPE>` | all | One of `tourist`, `business`, `digital-nomad`, `startup`, `investor`, `work`, `student`, `transit`. |
| `--live` | `false` | Fetch live summary JSON where supported (e.g., GOV.UK Content API for `GB`). |
| `--json` | `false` | Emit structured JSON output. |

Global compaction flags (`--text-only`, `--max-chars <N>`, `--budget-tokens <N>`, `--wrap-untrusted`) apply.

### Examples

```bash
bs visas --country GB --type startup --live --json
bs visas --country ES --type digital-nomad --json
bs visas --country CA --type startup --json
bs visas --country JP --type tourist --json
bs visas --country US --json
```

For student-only lookups, [`bs academia visa --country <ISO2>`](academia.md) remains available.

### MCP Tool

Tool name: `visas` (available in `full`, `custom`, and `discover` modes; part of the **43-tool** `full` catalog).

**Request:**

```json
{
  "name": "visas",
  "arguments": {
    "country": "GB",
    "type": "startup",
    "live": true
  }
}
```

**Sample Response (abbreviated):**

```json
{
  "country": "GB",
  "visa_type": "startup",
  "has_pathway": true,
  "official_url": "https://www.gov.uk/innovator-founder-visa",
  "fees_note": "Verify current fees directly on official_url; never hardcoded."
}
```

### Anti-Spoofing, Rate Limits & Self-Healing Errors

- **Strict URL Guard (`is_official_gov_url`):** Requires `https://`, dot-boundary suffix match against approved government TLDs, and rejects userinfo (`@`), non-443 ports, backslashes, control characters, IP literals, and lookalike domains.
- **Zero Hardcoded Stale Fees:** Fees, income thresholds, and processing times change frequently and are **never hardcoded** — always verify directly on the returned `official_url`.
- **Live GOV.UK Checks:** Deduplicates shared endpoints and stops cleanly on `captcha_blocked` without attempting any bypass.
- **Self-Healing Errors:** Passing an unsupported country or visa type returns an `ErrorEnvelope` with valid options and a `retry_example`.

```json
{
  "error": "unsupported visa type 'nomad'",
  "did_you_mean": "digital-nomad",
  "retry_example": "bs visas --country ES --type digital-nomad --json",
  "hint": "Valid types: tourist, business, digital-nomad, startup, investor, work, student, transit."
}
```

### Disclaimer

Informational lookup only; not legal immigration advice.

[Docs Index](README.md)

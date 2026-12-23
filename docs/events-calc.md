# Event Planning Calculators (`bs-social::events_calc` — Internal Helper)

> **Note:** `events_calc` is an internal `bs-social` helper module used for event planning and search workflows. The standalone `bs events-calc` CLI subcommand has been removed to keep the CLI surface focused.

Beast Search includes pure, deterministic calculators for sizing event venues, splitting event budgets with exact cent-level math, and generating ready-to-send venue or vendor Requests for Proposal (RFPs)—all offline and instant.

Back to [Docs Index](README.md) · [Events & Communities](communities.md) · [Sponsors](sponsors.md)

## Part 1 — Marketing Overview

Planning an event often starts with messy spreadsheets: guessing how big a room you need for a seated dinner, wrestling with rounded percentages that never quite add up to the total budget, and rewriting the same outreach brief from scratch for every venue.

Beast Search replaces that guesswork with three fast, dependable calculators. Enter your guest count to get recommended floor space and table counts with built-in safety walkways, split any total budget with an automatic contingency reserve that always sums to the exact penny, and generate a clean, ready-to-send proposal request for venues or vendors.

Who it's for:

- **Event organizers & meetup hosts** checking room capacity and table requirements before touring venues.
- **Corporate & community teams** drafting balanced event budgets with clear per-guest costs and contingency reserves.
- **Wedding & independent planners** generating structured Request for Proposal briefs to compare venue and vendor quotes apples-to-apples.

---

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    CLI["CLI: bs events-calc"] --> Act{"Subcommand"}
    Act -- "layout" --> L["calculate_venue_layout<br/>(sqft/sqm, egress buffer, tables)"]
    Act -- "budget" --> B["calculate_event_budget<br/>(integer cents, contingency, largest-remainder)"]
    Act -- "rfp" --> R["generate_rfp_markdown<br/>(venue or vendor RFP)"]
    L & B & R --> Out["Formatted Text/Markdown or --json"]
```

All three calculators are pure, offline functions with zero network calls and zero API keys.

### Exact CLI Syntax & Flags

```text
bs events-calc <layout|budget|rfp> [OPTIONS]
```

#### 1. `bs events-calc layout` — Venue Capacity & Floor-Area Sizer

| Flag | Default | Description |
| --- | --- | --- |
| `--guests <N>` | required | Expected number of guests (`>= 1`). |
| `--style <STYLE>` | `banquet` | Seating style: `banquet`, `theater`, `classroom`, `cocktail`, `u_shape`. |
| `--egress-pct <N>` | `15` | Safety egress buffer percentage added to base area (`0..=50`). |
| `--stage` | `false` | Reserve additional front-of-room stage/AV space. |
| `--guests-per-table <N>` | style default | Optional override for guests per table. |
| `--json` | `false` | Emit structured JSON. |

Default planning allowances before egress buffer:

| Style | Sq Ft / Guest | Default Guests / Table | Table Type |
| --- | --- | --- | --- |
| `banquet` | `12` | `8` | 60-inch round banquet tables |
| `theater` | `7` | `0` | none (row seating) |
| `classroom` | `18` | `3` | 6-ft rectangular classroom tables |
| `cocktail` | `9` | `6` | high-top cocktail tables |
| `u_shape` | `25` | `2` | 6-ft rectangular U-shape tables |

#### 2. `bs events-calc budget` — Exact Integer-Cent Budget Splitter

| Flag | Default | Description |
| --- | --- | --- |
| `--type <TYPE>` | `corporate` | Event type: `wedding`, `corporate`, or `community`. |
| `--total-cents <N>` | required | Total budget in integer minor units (e.g. `2500000` for `$25,000.00`). |
| `--guests <N>` | none | Optional guest count for per-guest cost reporting. |
| `--contingency-pct <N>` | `10` | Contingency reserve percentage (`0..=40`). |
| `--currency <ISO>` | `USD` | ISO-4217 currency code. |
| `--json` | `false` | Emit structured JSON. |

Uses integer-cent arithmetic with largest-remainder rounding so the sum of every category line item plus `contingency_cents` **always** equals `total_budget_cents`.

#### 3. `bs events-calc rfp` — Venue & Vendor RFP Generator

| Flag | Default | Description |
| --- | --- | --- |
| `--kind <KIND>` | `venue` | RFP target: `venue` or `vendor`. |
| `--event-name <TEXT>` | required | Event title. |
| `--type <TYPE>` | `corporate` | Event type: `wedding`, `corporate`, or `community`. |
| `--organization <TEXT>` | required | Host organization name. |
| `--dates <TEXT>` | required | Target event dates or date window. |
| `--location <TEXT>` | required | City, region, or venue address. |
| `--guests <N>` | required | Estimated guest count. |
| `--budget-cents <N>` | none | Optional target budget in integer minor units. |
| `--currency <ISO>` | `USD` | ISO-4217 currency code. |
| `--deadline <TEXT>` | required | Proposal submission deadline. |
| `--contact <TEXT>` | required | Contact email or submission instructions. |
| `--json` | `false` | Emit structured JSON. |

### Common Examples

```bash
# Size a banquet dinner for 120 guests with stage space
bs events-calc layout --guests 120 --style banquet --stage

# Split a $25,000 corporate event budget with 10% contingency
bs events-calc budget --type corporate --total-cents 2500000 --guests 150 --json

# Generate a venue RFP in Markdown
bs events-calc rfp \
  --kind venue \
  --event-name "Autumn Community Summit" \
  --type community \
  --organization "Open Civic Group" \
  --dates "Oct 16-17, 2026" \
  --location "Portland, OR" \
  --guests 200 \
  --budget-cents 1800000 \
  --deadline "Aug 1, 2026" \
  --contact "events@example.org"
```

### Rust Module & Types

Implemented in `crates/bs-social/src/events_calc.rs` (`#![forbid(unsafe_code)]`, `AGPL-3.0-only`):

- **Constants:** `SQFT_TO_SQM` (`0.092_903_04`), `DEFAULT_EGRESS_BUFFER_PCT` (`15`), `DEFAULT_CONTINGENCY_PCT` (`10`).
- **Types:** `VenueLayoutStyle`, `VenueLayoutRequest`, `EventType`, `BudgetSplitRequest`, `RfpKind`, `RfpRequest`.
- **Functions:** `calculate_venue_layout`, `calculate_event_budget`, `generate_rfp_markdown`, `format_cents`.

### Honest Boundaries

- Floor-area figures are standard planning heuristics; always verify final occupancy limits and fire-code egress rules with the venue and local fire marshal.
- Budget splits use integer minor units (`total_cents`) to avoid floating-point rounding drift and do not fetch live vendor quotes or tax rates.

[Docs Index](README.md)

# Global Consumer Safety, Recalls, Drug Info & Food Scores (`bs safety`)

Back to [Docs Index](README.md) · [Shopping](shop.md) · [News](news.md) · [Recipes](recipes.md)

## Part 1 — Marketing Overview

Checking whether a baby product was recalled, reviewing a vehicle's safety history, looking up official drug pricing benchmarks, or scoring a packaged grocery item's ingredients usually sends you across half a dozen cluttered government portals.

`bs safety` brings trusted public-interest safety databases together in one zero-key command. Search recalls for food, drugs, medical devices, consumer products, and vehicles; inspect official drug labels and generic pricing; review public consumer financial complaints; and generate transparent 0–100 nutrition-and-additive food scores from Open Food Facts.

**Who uses `bs safety`:**
- **Parents & everyday consumers** checking food, toy, stroller, and medication recalls before buying or using a product.
- **Car buyers & household researchers** verifying vehicle recall campaigns and public consumer financial complaints.
- **Analysts & AI assistants** pulling structured public safety records and drug-label metadata without paid health-data subscriptions.

---

## Part 2 — Technical Reference

### Mandatory Disclaimer

> **Not medical, legal, or financial advice.** `bs safety` surfaces informational records directly from public government and open-data sources. Always verify recall status, medication safety, dosing, and financial decisions with official agencies, licensed healthcare professionals, or qualified advisors. Every `SafetyReport` and Markdown render includes `SAFETY_DISCLAIMER`.

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs safety / MCP: safety"] --> Cat{"--category"}
    Cat --> FDA["openFDA<br/>(food/drug/device recall)"]
    Cat --> DM["DailyMed v2 & RxNorm<br/>(drug-label / rxnorm)"]
    Cat --> CPSC["CPSC Recalls<br/>(product-recall)"]
    Cat --> NHTSA["NHTSA Recalls<br/>(vehicle-recall + --year)"]
    Cat --> CFPB["CFPB Complaints<br/>(financial-complaint)"]
    Cat --> NADAC["Medicaid NADAC<br/>(drug-pricing)"]
    Cat --> OFF["Open Food Facts<br/>(Yuka-style 0-100 food-score)"]
    FDA --> Rep["SafetyReport + SAFETY_DISCLAIMER"]
    DM --> Rep
    CPSC --> Rep
    NHTSA --> Rep
    CFPB --> Rep
    NADAC --> Rep
    OFF --> Rep
```

### CLI Syntax & Flags

```bash
bs safety [<QUERY>] [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | optional with `--list-sources` | Product, drug, company, vehicle (`make model`), or barcode. |
| `--category <CAT>` | `food-recall` | One of: `food-recall`, `drug-recall`, `device-recall`, `drug-label`, `rxnorm`, `product-recall`, `vehicle-recall`, `financial-complaint`, `drug-pricing`, `food-score`. |
| `--country <CC>` | none | Optional country filter (`US`, `CA`, `GB`/`UK`, `EU`, `IN`, `SG`, `JP`, `HK`, `AU`, `ZA`, `GLOBAL`). |
| `--region <REGION>` | none | Optional world region filter (`global`, `americas`, `europe`, `asia`, `oceania`, `africa`). |
| `--year <YYYY>` | none | Optional vehicle model year (used with `vehicle-recall`). |
| `--limit <N>` | `15` | Maximum records returned (max `50`). |
| `--list-sources` | `false` | List registered zero-key global consumer safety sources and exit. |
| `--text-only` | `false` | Trim summaries for compact context output. |
| `--json` | `false` | Emit structured JSON (`SafetyReport` or source list). |

### Global Consumer Safety Source Registry (`sources/safety.toml`)

All **26** sources across every continent are registered in `sources/safety.toml` and live-dispatched by `search_safety` (listable via `bs safety --list-sources --region <R> --country <CC>`):

- **Americas:** US (openFDA, DailyMed, RxNorm, CPSC, NHTSA, CFPB, Medicaid NADAC), Canada (Health Canada Recalls & Safety Alerts JSON API).
- **Europe:** UK FSA Food Alerts JSON API, UK MHRA Atom, EU Safety Gate (RAPEX), EU RASFF, EMA RSS.
- **Asia:** India (FSSAI, CDSCO), Singapore SFA, Japan CAA/MHLW, Hong Kong CFS.
- **Oceania:** ACCC Product Safety Australia, TGA, FSANZ (also used for `NZ`).
- **Africa & Global:** South Africa SAHPRA, WHO Medical Product Alerts, Open Food Facts.

### Global Country Normalization, Live RSS Dispatch & Edge Cases

- `normalize_safety_country` trims whitespace/punctuation and maps aliases case-insensitively (`UK`/`England`/`United Kingdom` → `GB`, `U.S.`/`United States` → `US`, `Hong_Kong` → `HK`, `European Union` → `EU`); `region_for_country` maps each code to its `SafetyRegion`.
- `search_safety` dispatches live JSON APIs for **US**, **Canada (`CA`)**, and **UK food recalls (`GB`)**, plus live RSS/Atom feed parsing (`parse_safety_feed_xml`) across **Europe, Asia, Oceania, Africa, and Global WHO**.
- Leave `<QUERY>` blank when browsing alerts for a specific `--country` or `--region` to return the latest notices up to `--limit`.
- **Partial-failure resilience:** if one regional feed returns HTTP errors, timeouts, or non-XML HTML, it records a warning in `warnings[]` without blocking healthy feeds.
- **Unknown country codes:** return an empty `SafetyReport` with `SAFETY_DISCLAIMER` and an actionable warning listing supported codes (never panics or hits unrelated countries).

### Supported Data Sources (All Zero-Key)

| Category | Source | Purpose |
| :--- | :--- | :--- |
| `food-recall` | openFDA Enforcement API | FDA food enforcement and recall notices. |
| `drug-recall` | openFDA Enforcement API | FDA pharmaceutical recall notices. |
| `device-recall` | openFDA Enforcement API | FDA medical device recall notices. |
| `drug-label` | DailyMed v2 SPL API | Official structured product labeling (SPL). |
| `rxnorm` | NLM RxNorm API | Standardized clinical drug names and identifiers. |
| `product-recall` | CPSC Recalls API | Consumer product safety recalls (toys, appliances, strollers). |
| `vehicle-recall` | NHTSA Recalls API | Vehicle safety recall campaigns (filterable by `--year`). |
| `financial-complaint` | CFPB Complaints API | Public consumer financial complaint records. |
| `drug-pricing` | Medicaid NADAC | National Average Drug Acquisition Cost benchmark prices. |
| `food-score` | Open Food Facts | Yuka-style transparent 0–100 score (`FoodScoreBreakdown` + `yuka_grade`). |

### Yuka-Style Food Scoring (`food-score`)

For packaged food lookups and barcodes, `calculate_yuka_score` computes a transparent `0–100` score and grade (`yuka_grade`) using Open Food Facts nutritional profile (Nutri-Score), additives count, and organic status, returning a full `FoodScoreBreakdown` alongside the headline score.

### Examples

```bash
# Check FDA food recalls
bs safety "baby formula" --category food-recall --limit 10

# Check CPSC consumer product recalls
bs safety "stroller" --category product-recall --limit 10 --text-only

# Check NHTSA vehicle recalls for a specific model year
bs safety "Toyota Camry" --category vehicle-recall --year 2022 --json

# Check CFPB consumer financial complaints
bs safety "Example Bank" --category financial-complaint --limit 10 --json

# Check Medicaid NADAC drug acquisition pricing
bs safety "ibuprofen" --category drug-pricing --limit 5

# Score a packaged food product barcode (0-100)
bs safety "3017620422003" --category food-score --json
```

### MCP Tool

Tool name: `safety` (registered in `full` mode — 43 tools, `custom`, and `discover` — 2 tools).

**Input Schema:**

```json
{
  "name": "safety",
  "arguments": {
    "query": "baby formula",
    "category": "food-recall",
    "limit": 10,
    "text_only": true
  }
}
```

Optional properties: `category` (enum of all 10 categories, default `"food-recall"`), `model_year` (`number`), `limit` (`number`, default `15`, max `50`), `text_only` (`boolean`). Annotated `readOnlyHint: true`, `openWorldHint: true`.

### `--json` Output Fields & Error Handling

`SafetyReport` includes:
- `records[]` (`SafetyRecord` items with source metadata and links) or `food_score` (`FoodSafetyScore` + `FoodScoreBreakdown`).
- `warnings[]`: non-fatal upstream warnings.
- `disclaimer`: mandatory `SAFETY_DISCLAIMER` notice (non-medical / non-financial).

Unknown categories return an error listing valid options. Partial upstream outages are captured in `warnings[]` without crashing.

### Module Reference

Implemented in `crates/bs-social/src/safety.rs` (`#![forbid(unsafe_code)]`, `AGPL-3.0-only`).

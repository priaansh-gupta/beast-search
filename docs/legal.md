# Public Legal & Case-Law Discovery (`bs legal`)

Beast Search helps you discover official legislation, federal regulations, court decisions, and government journals across seven major jurisdictions—with zero mandatory API keys and clear links straight to the authoritative government source.

Back to [Docs Index](README.md) · [APIs](apis.md) · [Sources](sources.md)

> **Important:** Informational reference only. This output is **NOT legal advice** and does not create an attorney-client relationship. Always verify current statutory text, regulations, and case law on the linked official government portal.

## Part 1 — Marketing Overview

Tracking regulatory changes, proposed bills, or landmark court decisions usually means hopping across a dozen government portals, deciphering inconsistent search forms, or paying for expensive legal research subscriptions just to find a public document.

Beast Search brings fifteen official public government and intergovernmental sources into one unified lookup. In seconds, you get matching laws, regulations, judgments, and daily official journal notices across the United States, United Kingdom, European Union, Germany, Canada, Australia, and Japan—complete with direct links to the official text.

Who it's for:

- **Compliance & policy teams** monitoring new federal rules, proposed regulations, and daily official journal notices across multiple countries.
- **Researchers & journalists** locating primary legislation and court rulings without paywalls or tedious portal hopping.
- **Founders & product builders** checking public regulatory updates before launching in a new jurisdiction.

---

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    CLI["CLI: bs legal"] --> Q["LegalQuery<br/>(query, country, kind, limit)"]
    Q --> Filter{"Jurisdiction & Kind Filter"}
    Filter --> US["US: Federal Register, eCFR, GovInfo RSS"]
    Filter --> GB["GB: Find Case Law, legislation.gov.uk"]
    Filter --> EU["EU: EUR-Lex SPARQL & OJ RSS, ECHR HUDOC"]
    Filter --> DE["DE: Gesetze / Rechtsprechung im Internet"]
    Filter --> CA["CA: SCC RSS, Justice Laws XML"]
    Filter --> AU["AU: Federal Register of Legislation RSS"]
    Filter --> JP["JP: e-Gov Law API v2 (JSON)"]
    US & GB & EU & DE & CA & AU & JP --> Out["LegalReport<br/>(mandatory LEGAL_DISCLAIMER)"]
```

### Mandatory Non-Legal-Advice Disclaimer

Every `LegalReport` returned by `bs legal` (both Markdown and `--json` output) embeds the constant `LEGAL_DISCLAIMER`:

> `Informational reference only. This output is NOT legal advice and does not create an attorney-client relationship. Always verify current statutory text, regulations, and case law on the linked official government portal.`

### Supported Jurisdictions & Official Sources (15 Zero-Key Endpoints)

Declared in `sources/legal.toml` (`schema_version = 1`, `domain = "legal"`):

| Jurisdiction | Source | Kind | Format | Endpoint |
| --- | --- | --- | --- | --- |
| `US` | US Federal Register | `regulation` | `json` | `https://www.federalregister.gov/api/v1/documents.json` |
| `US` | US Electronic Code of Federal Regulations (eCFR) | `regulation` | `json` | `https://www.ecfr.gov/api/search/v1/results` |
| `US` | US GovInfo Congressional Bills RSS | `legislation` | `rss` | `https://www.govinfo.gov/rss/bills.xml` |
| `US` | US GovInfo Federal Register RSS | `regulation` | `rss` | `https://www.govinfo.gov/rss/fr.xml` |
| `GB` | UK Find Case Law (The National Archives) | `case-law` | `atom` | `https://caselaw.nationalarchives.gov.uk/atom.xml` |
| `GB` | UK legislation.gov.uk | `legislation` | `atom` | `https://www.legislation.gov.uk/new/data.feed` |
| `EU` | EU EUR-Lex SPARQL Endpoint | `legislation` | `sparql-json` | `https://publications.europa.eu/webapi/rdf/sparql` |
| `EU` | EU EUR-Lex Official Journal RSS | `official-journal` | `rss` | `https://eur-lex.europa.eu/oj/daily-view/rss.xml` |
| `EU` | European Court of Human Rights (HUDOC) RSS | `case-law` | `rss` | `https://hudoc.echr.coe.int/eng/rss` |
| `DE` | DE Gesetze im Internet | `legislation` | `rss` | `https://www.gesetze-im-internet.de/aktuell.xml` |
| `DE` | DE Rechtsprechung im Internet | `case-law` | `rss` | `https://www.rechtsprechung-im-internet.de/jportal/docs/bsjrs/index.xml` |
| `CA` | CA Supreme Court of Canada RSS | `case-law` | `rss` | `https://www.scc-csc.ca/case-dossier/cms-sgd/rss-eng.aspx` |
| `CA` | CA Justice Laws Consolidated Acts | `legislation` | `xml` | `https://laws-lois.justice.gc.ca/eng/XML/Legis.xml` |
| `AU` | AU Federal Register of Legislation RSS | `legislation` | `rss` | `https://www.legislation.gov.au/RSS/WhatsNew.xml` |
| `JP` | JP e-Gov Law API v2 | `legislation` | `json` | `https://laws.e-gov.go.jp/api/2/laws` |

### Exact CLI Syntax & Flags

```text
bs legal [QUERY] [OPTIONS]
```

| Flag | Default | Description |
| --- | --- | --- |
| `[QUERY]` | required unless `--list-sources` | Search keyword or phrase. |
| `--country <CODE>` | all jurisdictions | Filter to `us`, `gb`, `eu`, `de`, `ca`, `au`, or `jp`. |
| `--kind <KIND>` | all kinds | Filter to `legislation`, `regulation`, `case-law`, or `official-journal`. |
| `--limit <N>` | `15` | Maximum legal documents returned (`1..=50`). |
| `--list-sources` | `false` | List configured zero-key official legal sources and exit without network calls. |
| `--json` | `false` | Emit structured JSON (`LegalReport` or `Vec<LegalSourceEntry>`). |

Common examples:

```bash
# List all 15 zero-key official legal sources
bs legal --list-sources

# Filter sources to a single jurisdiction
bs legal --country eu --list-sources

# Search US federal regulations on artificial intelligence
bs legal "artificial intelligence" --country us --kind regulation --limit 10

# Search Japanese legislation via e-Gov Law API v2
bs legal "privacy" --country jp --json

# Search UK court judgments and legislation
bs legal "data protection" --country gb --limit 10
```

### Rust Module & Types

Implemented in `crates/bs-social/src/legal.rs` (`#![forbid(unsafe_code)]`, `AGPL-3.0-only`, exposed via `SocialService::legal`):

- **Enums:** `LegalJurisdiction` (`Us`, `Gb`, `Eu`, `De`, `Ca`, `Au`, `Jp`), `LegalSourceKind` (`Legislation`, `Regulation`, `CaseLaw`, `OfficialJournal`).
- **Structs:** `LegalSourceEntry`, `LegalQuery`, `LegalDocument`, `LegalReport` (with `format_markdown()`).
- **Constants:** `LEGAL_DISCLAIMER`, `DEFAULT_LEGAL_LIMIT` (`15`), `MAX_LEGAL_LIMIT` (`50`), `LEGAL_SOURCE_REGISTRY`, and per-source URL constants.
- **Helpers:** `list_legal_sources`, `build_federal_register_url`, `parse_federal_register_json`, `build_ecfr_search_url`, `build_ecfr_titles_url`, `parse_ecfr_search_json`, `build_egov_jp_url`, `parse_egov_jp_json`, `build_eurlex_sparql_query`, `parse_eurlex_sparql_json`, `parse_legal_feed_xml`, `search_legal`.

### Safety, Privacy & Error Handling

- **Zero mandatory API keys:** Every source is a public government or intergovernmental endpoint with `auth = "none"`.
- **Zero personal-data scraping:** No login walls, no personal profiles, and no CAPTCHA bypasses.
- **Graceful warnings:** Partial upstream failures are recorded in `report.warnings` while surviving jurisdictions still return results.
- **Validation errors:** Omitting both `<QUERY>` and `--list-sources` exits with `bs legal requires <query> or --list-sources`; unknown `--country` or `--kind` values return a descriptive error listing valid options.

### Honest Zero-Key Boundaries

- Public RSS/Atom feeds return recent publications rather than full historical archives.
- Always treat output as discovery metadata and verify binding statutory text, amendments, and judicial citations directly on the linked official portal.
- This command is informational only and never substitutes for qualified legal counsel.

[Docs Index](README.md)

# Beast Search BYO Preset Catalog

This directory holds `byo_presets.json`, a standalone catalog of **100 verified API-key bring-your-own-key presets**.

- Zero extra bytes are embedded in `bs.exe`.
- Every entry strictly requires an API key (`auth != "none"`, `auth_ref` set, HTTPS `url` and `docs_url`).
- Zero-key public sources live directly in `sources/*.toml` (290 live-verified endpoints across 12 packs), not in this catalog.

## Categories

- `search-scraping`: 22 presets
- `dev-security`: 18 presets
- `finance-markets`: 16 presets
- `leads-jobs`: 14 presets
- `legal-geo-travel`: 12 presets
- `social-news`: 10 presets
- `ai-utilities`: 8 presets

Total: **100 presets**.

## Adding a Source

Configure credentials with `bs auth set source:<id>` and add custom sources with `bs source add <id> --url <url>` (both `bs source` and `bs sources` work).

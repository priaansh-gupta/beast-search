# Business & Life Reference

Actions: `jobs`, `startups`, `investors`, `sponsors`, `maps`, `visas`, `shop`, `deals`, `watch`, `prospects`, `safety`, `legal`, `markets`.

## 1. Careers, Startups, Investors & Sponsors
- **`jobs`**: 3-tier zero-key search spanning 533 verified global employers across 10 ATS platforms (Greenhouse, Lever, Ashby, Workday, SmartRecruiters, Workable, Recruitee, Personio, Teamtailor, Breezy), 7+ free live feeds (RemoteOK, Remotive, Arbeitnow, Jobicy, Himalayas, WeWorkRemotely RSS, HN "Who's Hiring", LinkedIn guest), and 109 regional/global boards. RRF deduplication prefers ATS > Feed > Dork.
  - `--region`: `global`, `india`, `europe`, `apac`, `americas`, `mena`, `africa`.
  ```bash
  bs jobs "rust engineer" --remote --limit 15 --json
  bs jobs --company stripe --query "backend" --json
  bs jobs "platform" --region europe --feeds-only --json
  ```
- **`startups`**: Discovers launches, funding, funded companies, curated launch directories (`CC BY 4.0`), and delegates to sponsors/investors. Valid `--mode`: `launches`, `funding`, `funded`, `launch`, `sponsors`, `investors`.
  ```bash
  bs startups "ai agent" --batch W24 --json
  bs startups "seed round rust" --mode funding --limit 8 --json
  ```
- **`investors`**: Public investor discovery via SEC EDGAR `Form D` / `Form C` (with `110ms` rate governor `<= 10 req/s`), IARD/SEC `Form ADV` links in `directory_links[]`, and open directories (OpenVC, Colaeb, FindFunding.vc, FishTank, NFX Signal). Do NOT expect private cap tables or LP lists.
  ```bash
  bs investors "ai developer tools" --stage seed --limit 10 --json
  bs investors "robotics" --source sec_form_d --limit 5 --json
  ```
- **`sponsors`**: Finds public sponsors and IRS Form 990 foundation grants via OpenCollective GraphQL v2, GitHub Sponsors HTML (`--handle`), event JSON-LD (`--url`), and ProPublica Nonprofit Explorer v2. If direct hits are empty, run returned `press_queries[]` via `search`.
  ```bash
  bs sponsors "babel" --handle babel --limit 10 --json
  bs sponsors "kubecon" --url https://events.linuxfoundation.org/ --limit 10 --json
  ```

## 2. Travel, Visas & Maps
- **`visas`**: Official government portals across 15 jurisdictions: `US`, `GB`, `CA`, `AU`, `EU`, `EE`, `ES`, `PT`, `DE`, `FR`, `AE`, `MY`, `JP`, `SG`, `IN`.
  - Types: `tourist`, `business`, `digital-nomad`, `startup`, `investor`, `work`, `student`, `transit`.
  - `has_pathway: false` is an honest signal that no standalone pathway exists or the program is closed.
  - `captcha_blocked` on `--live` (e.g., GOV.UK JSON) means open `official_url` directly. Anti-spoofing rejects non-official lookalike URLs. Informational only, not legal advice.
  ```bash
  bs visas --country GB --type startup --live --json
  bs visas --country ES --type digital-nomad --json
  ```
- **`maps`**: Public location and place lookup.

## 3. Commerce, Trust, Legal & Markets
- **`shop`**: Zero-key product lookup (`--kind product|barcode|flights|trains`).
- **`deals`**: Deals and coupons with blocklist and provenance tracking (`--category tech|games|student|...`).
- **`watch`**: Price and page change monitoring (`watch_status`/`watch_price`/`watch_page`). Excluded under `BS_POLICY_PROFILE=read-only`.
- **`prospects`**: Ethical public prospect lookup (no private credentialed scraping).
- **`safety`**: Public safety advisories and recalls.
- **`legal`**: Public legal search. Results are informational only, not legal advice.
- **`markets`**: Public market lookups (canonical `bs_run` action #53). For macro economic calendar events, use `news` with Forex Factory feeds.

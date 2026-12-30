# Dev, Design & Audit Reference

Actions: `git`, `docs`, `pkg`, `dataset`, `apis`, `free`, `ui`, `fonts`, `colors`, `design`, `audit` (alias `seo`).

## 1. Developer & Data Actions
- **`git`**: Turns any GitHub repo, Git URL, or local repo into a compact LLM digest, Mermaid module/import diagram (`--diagram`), module wiki with `llms.txt` (`--wiki`), or searches code registries and curated `awesome-*` lists (`--awesome`). Positional aliases: `ingest`, `diagram`, `wiki`, `search`.
  ```bash
  bs git owner/repo ingest --diagram --wiki --json
  bs git https://github.com/owner/repo --ingest --compress --subpath src --json
  bs git search "rust mcp" --limit 10 --json
  bs git --awesome "rust" --limit 10 --json
  ```
- **`docs`**: Live ranked docs chunks across 6 ecosystems (`docsrs`, `mdn`, `pypi`, `npm`, `go`, `rfc`) plus `/llms.txt` indexes, with MDX/RST cleanup and code-fence-safe chunking.
  ```bash
  bs docs tokio --query "spawn" --limit 5 --json
  bs docs requests --ecosystem pypi --version 2.32.3 --query "Session" --json
  bs docs rfc9110 --query "status codes" --json
  ```
- **`pkg`**: Package metadata across 12 registries (`crates`, `npm`, `pypi`, `go`, `maven`, `nuget`, `rubygems`, `packagist`, `hex`, `pub`, `cocoapods`, `homebrew`) plus local manifest/lockfile scanning against OSV `v1/querybatch` advisories (enabled by default).
  ```bash
  bs pkg serde --ecosystem crates --json
  bs pkg --manifest Cargo.lock --advisories --json
  ```
- **`dataset`**: Concurrent search across 6 zero-key catalogs: `huggingface`, `zenodo`, `openml`, `worldbank`, `owid`, `datagov` (Data.gov uses `DEMO_KEY` with rate-limit header tracking).
  ```bash
  bs dataset "climate time series" --limit 5 --json
  bs dataset "speech" --source huggingface,zenodo --limit 5 --json
  ```
- **`apis`**: Offline embedded directory of free/public no-auth & freemium APIs across 25+ categories. Filter by `--category`, `--auth`, `--https`, `--cors`.
  ```bash
  bs apis --category finance --auth none --json
  bs apis "geocoding" --https --cors --json
  ```
- **`free`**: Offline embedded directory of free tiers and credits across 5 categories: `dev`, `students`, `startups`, `opensource`, `designers`. Verify current vendor terms before committing.
  ```bash
  bs free "postgres" --json
  bs free --category students --json
  ```

## 2. Design & Typography Actions
- **`ui`**: Offline catalog of 156+ OSS UI/icon/motion/chart/template libraries (500+ entries), 50 named theme presets, and 20+ CRO frameworks.
  ```bash
  bs ui "data table" --framework react --json
  bs ui --theme brutalist --json
  bs ui --cro cialdini --json
  ```
- **`fonts`**: Offline catalog of 80+ open-source fonts (Google Fonts, Fontshare, Bunny Fonts, Open Foundry) with variable-font flags, licenses, pairings (`--pair`), CDN URLs, and Tailwind snippets.
  ```bash
  bs fonts "grotesk" --category sans-serif --json
  bs fonts --pair "Inter" --json
  ```
- **`colors`**: Pure-Rust deterministic offline color math: HEX/RGB/HSL/OKLCH conversion, WCAG 2.1 AA/AAA contrast, OKLab `diff`/`mix`, color harmonies, 11-step shade scales (`50`–`950`), and 16+ palettes.
  ```bash
  bs colors convert "#c74d33" --json
  bs colors contrast "#111827" "#f9fafb" --json
  bs colors diff "#c74d33" "#c7964d" --json
  bs colors mix "#c74d33" "#839794" --ratio 0.5 --json
  bs colors harmony "#c74d33" --scheme triadic --json
  bs colors lightness "#c74d33" --json
  bs colors palette --json
  ```
- **`design`**: Extracts a `DESIGN.md` token spec (colors, typography, spacing, borders, up to 3 same-origin linked `.css` sheets) from a public URL. No headless browser required by default; optional `--cdp-url`, `--width`, `--height`.
  ```bash
  bs design https://example.com/ --width 390 --height 844 --json
  ```

## 3. Visibility Audit (`audit`, alias `seo`)
- Runs 125+ SEO rules, internal link-graph PageRank (`redb`, `--max-graph-pages`), GEO (`/llms.txt` & AI bot directives), AEO (Schema/JSON-LD & `--keywords`), and CRO recommendations (`--cro`).
  ```bash
  bs audit https://example.com/ --json
  bs audit https://example.com/ --keywords --json
  bs audit https://example.com/ --max-graph-pages 20 --json
  bs audit https://example.com/ --cro --json
  ```

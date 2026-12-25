# Foire aux questions — Beast Search (`bs`)

Référence directe pour les développeurs, équipes et agents IA utilisant Beast Search (`bs`) `v0.4.0`.

Retour à [README.md](../README/fr.md) · [Index des docs](../../docs/README.md) · [Fonctionnalités](../../FEATURES.md) · [Benchmarks](../../BENCHMARKS.md) · [Installation](../../INSTALLATION.md)

---

## 1. Installation et exécution

### Comment installer Beast Search (`bs`) avec `npx`, `npm`, `cargo` ou Docker ?

Lancez `npx @priaansh-gupta/beast-search` (Node.js 18+) pour démarrer immédiatement et ouvrir l'assistant interactif `bs install`. Vous pouvez aussi installer globalement avec `npm install -g @priaansh-gupta/beast-search`, compiler avec `cargo install bs-cli` (Rust 1.98+), télécharger une archive statique depuis GitHub Releases ou exécuter `ghcr.io/priaansh-gupta/beast-search:latest`. Voir [INSTALLATION.md](../../INSTALLATION.md).

### `bs` nécessite-t-il Python, Node.js, Deno, Docker ou Chromium à l'exécution ?

Non. Le binaire compilé `bs` est autonome et s'appuie sur l'empreinte TLS BoringSSL et un sandbox QuickJS-NG isolé hors ligne plutôt que sur un navigateur headless.

### Quelle est la taille du binaire release et sa vitesse de démarrage à chaud ?

Le binaire Fat-LTO allégé `bs.exe` (`v0.4.0`) pèse `27.774 MiB` (`29,123,072` octets) avec un démarrage à chaud médian de `93.57 ms` (`86.45`–`130.43 ms`).

### Quels IDE IA et clients MCP `bs install` configure-t-il automatiquement ?

Il détecte et configure Google Antigravity, Claude Code, Claude Desktop, OpenAI Codex CLI, Cursor, OpenCode, VS Code Copilot, Gemini CLI, Windsurf, Cline et Zed.

### Comment prévisualiser les modifications avec `bs install --dry-run` et désinstaller proprement ?

`bs install --dry-run` affiche les entrées MCP exactes sans modifier aucun fichier. `bs uninstall` supprime uniquement l'entrée `beast-search` sans toucher aux autres serveurs MCP.

### Comment exécuter le conteneur GHCR minimal en lecture seule et vérifier les mises à jour ?

Lancez `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp` (ajoutez `--mode discover` pour les 45 outils). Utilisez `bs update --check` pour vérifier la dernière release et `bs update` pour l'installer.

---

## 2. Promesse sans clé et BYOK optionnel

### Quelles commandes fonctionnent gratuitement sans clé API ?

Méta-recherche web, stealth fetch, extraction, crawl, cartographie, recherche approfondie en 4 étapes, `Shopping & Coupons` (`bs shop`, `bs deals`), scan de sécurité des skills, `jobs`, `Identity Lookup` (`bs hunter`/`bs osint`), docs développeur, alertes de paquets, `Papers, Books & Patents` (OA légal), datasets, `Universities & Scholarships`, `Travel, Visas & Maps`, `Startups, Investors & Grants`, `Events, Vendors & Sponsors`, 258 flux d'actualités, `Media, Music & Sound`, `Fonts & Colors`, specs design, audits `SEO`/`GEO`/`AEO`/`a11y` et inspection locale en lecture seule.

### Quand des jetons BYOK optionnels sont-ils nécessaires ?

Jamais pour la recherche de base. Uniquement pour des accès authentifiés plus profonds sur les réseaux sociaux stricts (X, LinkedIn, Instagram, TikTok, Reddit OAuth) ou des sources médias commerciales optionnelles. Utilisez les champs masqués natifs (`user_config`, `userConfig`, `variables`) ou des variables d'environnement locales. Les modèles `${...}` non définis retombent en mode anonyme et les secrets sont masqués en `[REDACTED]` dans les logs `Debug`.

---

## 3. Modes MCP, budgets de contexte et `ErrorEnvelope`

- `--mode lean` *(défaut)* : `search` et `fetch` (`2` outils, `1,033` car. RPC, `~247` tokens).
- `--mode discover` : méta-routeur dynamique sur les **45** outils (`search_tools` + `call_tool`, `1,022` car. RPC, `~235` tokens — **`-96.3%`** vs `full`).
- `--mode full --compact-schemas` : les **45** outils avec schémas compressés (`12,952` car. RPC, **`-49.7%`**).
- `--mode full` : les **45** outils complets (`25,680` car. RPC).
- `--mode custom --tools <list>` : liste blanche personnalisée.

Pour Streamable HTTP : `BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080` (corps limité à `1 MiB`, `120` req/`60s` par IP, vérification `Host`/`Origin` et Bearer auth). Les réponses volumineuses sont déversées dans un fichier local (`MAX_SPILL_FILE_BYTES = 8 MiB`). Chaque erreur renvoie une `ErrorEnvelope` (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`). Les drapeaux globaux `--text-only`, `--max-chars`, `--budget-tokens` et `--wrap-untrusted` économisent des tokens et protègent contre les injections de prompt.

---

## 4. Recherche web et Fetch anti-bot

- **`bs search` :** DuckDuckGo (fallback Lite), Bing, Yahoo, Startpage, Mojeek, Wikipedia et `BS_SEARXNG_URL` optionnel, fusionnés via RRF (`k=60`). Benchmark `v0.4.0` vérifié : **`29 / 30` (`96.67%`)**, `0.7565 s` médiane, `20.57 MiB` RSS.
- **`bs fetch` :** Profils TLS/HTTP2 BoringSSL, solveur SHA-256 PoW hors ligne et sandbox QuickJS-NG (`16 MiB` tas / `256 KiB` pile / `5 s`). Benchmark `v0.4.0` vérifié : **`44 / 61` (`72.13%`)** (Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, In-house `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`).
- **Parse HTML (`bs_5000`) :** `1.1084 ms` moy. (**`34.0×`** plus rapide que Python `37.70 ms`).
- **Crawl, Map & SSRF :** `bs crawl` (`redb` + `robots.txt`), `bs map` (`/llms.txt` + sitemaps), épinglage DNS et `MAX_REDIRECTS = 5`.

---

## 5. Recherche approfondie, sidecars IA optionnels et sécurité des skills

- **`bs research` :** routeur Rust déterministe en 4 étapes sans LLM (`ResearchIntent`, `FreshnessWindow` `24h..5y`, `score_with_confidence`, `FallbackMeta`, MinHash, MMR et citations `[1]..[N]`).
- **`local_ai` optionnel :** `off` par défaut, aucun poids de modèle embarqué.
- **`bs skill-search` :** analyse statique sans exécution (`PI`, `UNI`, `EXFIL`, `EXEC`, `MCP`, `SUP`), score `0..=100` et épinglage SHA-256 `--pin` / `--verify-pin`.

---

## 6. Emploi, `Identity Lookup`, académie, visas et commerce

- **`bs jobs` :** 533 employeurs sur 10 API ATS, 8 flux distants, 109 sites régionaux et LinkedIn Guest Jobs sans cookie.
- **`bs hunter` (`bs osint`) :** **480 signatures**, **60 empreintes Wappalyzer**, CT passif, IANA RDAP et TweetFeed v1 IOC.
- **`bs academia` & `bs visas` :** 10 portails étudiants officiels, 15 portails gouvernementaux officiels, 8 types de visas et protection anti-usurpation.
- **`bs papers`, `bs books`, `bs maps` :** accès ouvert légal et OpenStreetMap Nominatim/Overpass.
- **`bs startups`, `bs investors`, `bs sponsors`, `bs free`, `bs shop`, `bs deals` :** SEC EDGAR (`110 ms`), OpenCollective, GitHub Sponsors, ProPublica 990, arithmétique fixe `Money` et blocage des fermes de coupons SEO.

---

## 7. Actualités, médias, réseaux sociaux et outils dev

- **`bs news` :** **258** flux RSS/Atom vérifiés sur **32 pays**, import OPML 2.0 et calendrier Forex Factory.
- **`bs media`, `bs music`, `bs communities`, `bs youtube`, `bs reddit` :** Wikimedia, Openverse, NASA, Iconify, Poly Haven, MusicBrainz, LRCLIB, avertissements BBC RemArc et sous-titres multilingues.
- **`bs git`, `bs docs`, `bs pkg`, `bs design`, `bs ui`, `bs fonts`, `bs colors`, `bs audit` :** Personalized PageRank 4 couches (`alpha=0.85`), 12 registres, 156 bibliothèques UI, 1,700+ polices Fontsource, garde PNG `32 MiB` et 125+ règles SEO/GEO/AEO/a11y.

---

## 8. Fichiers locaux, licence et comparatif

- **`bs local` :** 100% lecture seule et fail-closed dans MCP (`.git`, `.ssh`, `.env*`, clés bloquées). `--sessions` recherche dans **9 outils IA**.
- **Licence & SDKs :** **`AGPL-3.0-only`** ([LICENSE](../../LICENSE)) ; double licence commerciale disponible ([CLA.md](../../CLA.md)). SDKs : Rust (`bs-sdk`), Python (`sdk/python/`), TypeScript (`sdk/ts/`), Go (`sdk/go/`).
- **Sécurité :** `#![forbid(unsafe_code)]` dans les 15 crates Rust, `0` bloc `unsafe {`, `0` CVE (`cargo-audit`).
- **Comparatif :** Face à Firecrawl, Tavily, Exa, Perplexity, Crawl4AI, Playwright, SearXNG, Sherlock/Maigret/Findomain, DataForSEO/Ahrefs et Snyk/SkillSpector, Beast Search réunit ces capacités dans un seul binaire Rust de `27.774 MiB` sans clé API.

<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs) — Recherche web Rust sans clé API, stealth fetch, recherche approfondie, shopping et coupons, recherche d'identité et serveur MCP" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.3.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/binary-26.92%20MiB-1D1B1A.svg" alt="Binary 26.92 MiB" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 unsafe blocks" />
  <img src="https://img.shields.io/badge/MCP-43%20tools-c7964d.svg" alt="MCP 43 tools" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-62%20guides-839794.svg" alt="62 guides" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="License: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Arrêtez de payer des API au crédit ou de lancer des gigaoctets de Chrome headless juste pour chercher sur le web.**
**Un seul binaire Rust de 26.92 MiB vous offre plus de 32 flux de recherche, d'analyse, de shopping et de renseignement sans clé API — prêt comme plugin d'agent IA, CLI autonome et SDK multilingue.**

Sans Python, Node.js, Deno, Docker ni Chromium.

```bash
npx @priaansh-gupta/beast-search   # Lancer immédiatement et démarrer `bs install` interactif
```

**[Installation rapide](#installation-rapide-et-connexion-à-votre-agent-ia)** · **[Fonctionnalités](../../FEATURES.md)** · **[Documentation (62 guides)](../../docs/README.md)** · **[Benchmarks](../../BENCHMARKS.md)** · **[FAQ](../faq/fr.md)** · **[SDKs](#sdks-et-paquets)** · **[Sécurité et licence](#sécurité-confidentialité-et-licence)**

---

## Matrice de fonctionnalités

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Matrice de 32 fonctionnalités de Beast Search (16 à gauche, 16 à droite)" width="100%" />
</p>

| Web, IA, Dev & Design | Écosystèmes, découverte & quotidien |
| :--- | :--- |
| **Recherche web** — Résultats propres et classés sur plusieurs moteurs sans clé API | **Startups, investisseurs & subventions** — Suivez lancements, levées de fonds, déclarations d'investisseurs et financements non dilutifs |
| **Stealth Fetch** — Lisez des pages modernes protégées sans empreinte mémoire lourde | **Événements, prestataires & sponsors** — Trouvez lieux, prestataires locaux, communautés publiques et sponsors passés |
| **Extraction intelligente** — Transformez pages encombrées, PDF, docs et feuilles en Markdown clair | **Shopping & coupons** — Comparez des produits dans le monde entier, prix convertis et vraies offres |
| **Crawl & cartographie** — Découvrez structure, sitemaps et pages clés d'un site en quelques secondes | **APIs & offres gratuites** — Parcourez des API publiques sélectionnées et composez une stack gratuite |
| **Recherche approfondie** — Briefs structurés et sourcés construits à partir de résultats recoupés | **Personnalisation** — Ajoutez vos propres flux, annuaires et préférences sans altérer les sources par défaut |
| **Workflows par lots** — Enchaînez des dizaines d'étapes pour exécuter une recherche complexe d'un coup | **Emploi** — Recherchez employeurs vérifiés, flux en direct et sites régionaux avec ciblage pertinent |
| **Vision, OCR & Embeddings**\* — Extensions locales optionnelles pour lire les images et économiser des tokens | **Recherche d'identité** — Vérifiez pseudos publics, domaines, stacks techniques et empreintes en ligne |
| **Recherche de skills** — Découvrez des skills d'agent et scannez les risques avant installation | **Universités & bourses** — Comparez écoles, bourses, concours et programmes d'échange mondiaux |
| **Documentation live** — Récupérez la doc à jour des frameworks et bibliothèques sans approximations | **Articles, livres & brevets** — Recherchez publications en libre accès légal, domaine public et brevets |
| **Jeux de données ouverts** — Trouvez des datasets publics propres pour recherche, analyse et ML | **Actualités & tendances** — Suivez actualités mondiales/locales, calendriers économiques et sujets émergents |
| **Paquets & sécurité** — Auditez les dépendances, repérez les vulnérabilités et planifiez vos mises à jour | **Médias, musique & son** — Trouvez images, vidéos, icônes, morceaux, paroles, radios et effets libres |
| **Intelligence Git** — Comprenez vite un dépôt inconnu grâce aux cartes d'architecture et diffs | **Reddit & Discord** — Identifiez vraies discussions, irritants et serveurs publics actifs |
| **SEO, GEO & AEO** — Repérez écarts de classement, préparation IA, mots-clés et accessibilité | **X & Threads** — Suivez conversations publiques, mises à jour et échanges sur les microblogs |
| **Design Systems** — Capturez couleurs, espacements et tokens de sites réels en specs prêtes | **YouTube, IG & Facebook** — Recherchez vidéos, sous-titres, transcriptions et profils publics |
| **UI & thèmes** — Choisissez parmi des bibliothèques de composants, thèmes et modèles de conversion | **Voyage, visas & cartes** — Accédez aux portails officiels de visas et lieux locaux |
| **Polices & couleurs** — Explorez polices libres, échelles fluides et palettes accessibles | **Recherche de fichiers** — Inspectez vos fichiers locaux en lecture seule : doublons, métadonnées, menaces et chats IA |

*\*Les crochets optionnels **Vision, OCR & Embeddings** sont désactivés par défaut, n'embarquent aucun poids de modèle et se replient proprement s'ils ne sont pas configurés.*

---

## Benchmarks

Toutes les mesures proviennent de la version vérifiée **`v0.3.0`**. Détail des 61 sites et commandes reproductibles : [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Métrique | Résultat vérifié `v0.3.0` | Détail |
| :--- | :--- | :--- |
| **Taille du binaire** | **`26.916 MiB`** (`28,223,488` B) | Exécutable unique allégé (`bs 0.2.0`) |
| **Démarrage à chaud** | **`61.28 ms`** médiane | 3 exécutions à chaud (`59.64`–`90.36 ms`) |
| **Recherche live (30 requêtes)** | **`29 / 30` (`96.67%`)** | `0.7565 s` méd, `1.3159 s` p95, `20.57 MiB` RSS |
| **Fetch protégé anti-bot (61 sites)** | **`44 / 61` (`72.13%`)** | `1.4579 s` méd, `5.1848 s` p95, `41.42 MiB` RSS |
| **Parse HTML (`bs_5000`)** | **`1.0099 ms`** moy. | **`37.3×`** plus rapide que la base Python (`37.70 ms`) |
| **MCP `discover` (2 outils)** | **`1,022` car. RPC** | `~235` tokens (**`-96.5%`** vs catalogue complet) |
| **MCP `lean` (2 outils)** | **`1,033` car. RPC** | `~247` tokens (mode léger par défaut) |
| **MCP `full --compact-schemas` (43)** | **`13,598` car. JSON** | `~3,400` tokens (`-49.6%` vs catalogue complet) |
| **MCP `full` (43 outils)** | **`26,993` car. JSON** | `~6,748` tokens (référence) |
| **Tests & sécurité** | **`710` réussis / `0` échoués / `0` ignorés** | `0` bloc `unsafe`, `0` CVE connue |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Comparaison des benchmarks Beast Search v0.3.0" width="100%" />
  </picture>
</p>

### Comparaison

Positionnement factuel face aux alternatives open-source et hébergées courantes :

| Approche | Beast Search (`bs`) | Alternative |
| :--- | :--- | :--- |
| **URL vers Markdown & Crawl** | Binaire Rust local unique, sans frais au crédit ni Docker | Les API hébergées (ex. Firecrawl) privilégient des files cloud managées |
| **Recherche agent & citations** | Méta-recherche sans clé et briefs cités en 4 étapes | Les outils API-first (ex. Tavily, Exa, Perplexity) offrent index managés et synthèse LLM |
| **Fetch de pages protégées** | Empreinte TLS légère et JS sandboxé (`41.42 MiB` Peak RSS) | Les navigateurs headless (ex. Crawl4AI, Playwright) lancent Chromium complet |
| **Méta-recherche auto-hébergée** | Moteurs intégrés en un binaire + support SearXNG optionnel | SearXNG propose une interface web multi-utilisateurs et un serveur Python via Docker |
| **Recherche d'identité** | Pseudos, domaines, stacks, RDAP, CT et IOC en une commande | Les outils dédiés (ex. Sherlock, Maigret, Findomain) ciblent une tâche unique |
| **Audits SEO, GEO & AEO** | Mots-clés par signaux publics, audits de page et accessibilité | Les suites commerciales (ex. DataForSEO, Ahrefs) ajoutent des index de backlinks propriétaires |
| **Sécurité des skills** | Analyse statique et épinglage anti-altération avant installation | Les scanners entreprise (ex. Snyk Agent Scan, SkillSpector) s'intègrent aux tableaux de gouvernance |

---

## Installation rapide et connexion à votre agent IA

### 1. Installer le CLI

```bash
# Lancer immédiatement via npx (Node.js >= 18) ou installer globalement
npm install -g @priaansh-gupta/beast-search
bs install

# Ou installer depuis crates.io (Rust 1.98+)
cargo install bs-cli
bs install

# Ou exécuter le conteneur minimal en lecture seule
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Connecter votre IDE IA

Lancez `bs install` (ou `bs install --dry-run`) pour configurer les clients détectés sans modifier les autres serveurs MCP. Suppression simple via `bs uninstall`.

| IDE / Agent | Configuration |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` puis `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (TUI interactive multi-sélection) |

### 3. Choisir votre mode MCP

```bash
bs mcp --mode lean                         # Défaut : search + fetch (2 outils)
bs mcp --mode discover                     # Méta-routeur sur les 43 outils (2 outils, -96.5% car.)
bs mcp --mode full --compact-schemas       # Les 43 outils compressés (-49.6% car.)
bs mcp --mode full                         # Catalogue complet de 43 outils
bs mcp --mode custom --tools search,fetch,research,git
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

Chaque erreur renvoie une enveloppe structurée auto-réparatrice (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) permettant aux humains comme aux agents de reprendre proprement dès la tentative suivante.

---

## Architecture

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Architecture workspace Rust 14 crates de Beast Search" width="100%" />
</p>

---

## Catalogue & Documentation

Chaque fonctionnalité dispose de sa propre **présentation**, **référence technique**, **diagramme Mermaid** et d'exemples CLI/MCP dans **[`docs/README.md`](../../docs/README.md)** (`62` guides) :

| Catégorie | Guides | Flux clés |
| :--- | :---: | :--- |
| **Web, recherche & config** | `12` | Recherche web, stealth fetch, extraction Markdown, crawl & carte, DAG par lots, recettes de workflow (`recipes/*.json`), recherche approfondie, surcharges, SDKs |
| **Développement, sécurité & design** | `11` | Docs live, architecture git, audits de paquets, sécurité des skills, identité, audits SEO/GEO/AEO, design systems, UI, polices, couleurs, APIs & offres gratuites |
| **Données, commerce & découverte** | `30` | Shopping & coupons, prospects publics (`prospects`), recherche juridique (`legal`), rappels & sécurité alimentaire (`safety`), calculateurs d'événements (`events-calc`), emploi, startups, investisseurs, subventions, sponsors, universités & bourses, voyage & visas, articles, livres, brevets, datasets, actualités, communautés, musique & SFX, médias, cartes et réseaux sociaux |
| **Fichiers locaux, MCP & Ops** | `9` | Lecture seule locale, suivi de prix et changements (`watch`), historique de sessions IA, modes MCP, skills d'agent, installateur, benchmarks, mise à jour, shell interactif |

---

## SDKs et paquets

Intégrez Beast Search directement dans vos applications, agents ou pipelines CI — même binaire, clients typés, zéro verrouillage fournisseur :

| Écosystème | Paquet | Idéal pour |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.3.0"` ([guide](../../docs/sdk.md)) | Builders typés natifs, hooks, webhooks protégés SSRF ou intégration directe |
| **Python** | [`sdk/python/`](../../sdk/python/) (`beast-search`) | Pipelines IA, flux de données et configuration sidecar locale optionnelle |
| **TypeScript** | [`sdk/ts/`](../../sdk/ts/) (`@priaansh-gupta/beast-search-sdk`) | Services Node.js, apps web et outils d'agents (ESM & CJS) |
| **Go** | [`sdk/go/`](../../sdk/go/) | Services backend légers encapsulant le CLI local `bs` |
| **npm CLI** | `@priaansh-gupta/beast-search` | Installation immédiate avec vérification SHA-256 automatique (sans Rust) |

---

## Sécurité, confidentialité et licence

- **Sécurité mémoire & dépendances :** `#![forbid(unsafe_code)]` dans les 14 crates du workspace et `bs-cli/src/main.rs` (`0` bloc `unsafe {`) ; `cargo-audit` signale **`0` CVE** (voir [`SECURITY.md`](../../SECURITY.md) pour la note transitive).
- **SSRF & épinglage DNS :** Rejette schémas non HTTP(S), identifiants, `localhost`, IPv4/IPv6 privés/loopback/link-local/CGNAT/ULA, NAT64 et 6to4 ; épingle l'IP validée et revérifie chaque redirection (`MAX_REDIRECTS = 5`).
- **Sandbox QuickJS-NG hors ligne :** Tas `16 MiB`, pile `256 KiB`, interruption `5s` ; aucun accès fichiers, réseau, processus ou environnement.
- **Protection anti-usurpation visas officiels :** `bs visas` limite les portails aux domaines gouvernementaux officiels vérifiés et évite les tarifs figés obsolètes.
- **`bs local` en lecture seule :** Fail-closed dans MCP sauf si `allow_local_roots` est configuré ; bloque `.git`, `.ssh`, `.env*` et identifiants.
- **BYOK optionnel réservé au social :** Les secrets sont masqués dans les logs `Debug`, les modèles `${...}` absents basculent en mode anonyme et les profils navigateur personnels ne sont jamais lus.
- **Licence :** Publié sous **[`AGPL-3.0-only`](../../LICENSE)**. Une **double licence commerciale** est disponible pour les organisations ne pouvant adopter `AGPL-3.0-only` (voir [`CLA.md`](../../CLA.md)). Attributions tierces `CC BY 4.0` dans [`NOTICE`](../../NOTICE).

---

[Contribuer](../../CONTRIBUTING.md) · [Code de conduite](../../CODE_OF_CONDUCT.md) · [Politique de sécurité](../../SECURITY.md) · [Accessibilité](../../ACCESSIBILITY.md) · [FAQ](../faq/fr.md) · [Changelog](../../CHANGELOG.md) · [CLA](../../CLA.md) · [Index LLM](../../llms.txt) · [Référence LLM complète](../../llms-full.txt)

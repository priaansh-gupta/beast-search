# Serveur MCP Beast Search (`bs mcp`)

`bs mcp` expose Beast Search en tant que serveur Model Context Protocol (MCP) via `stdio` (par défaut) ou Streamable HTTP (`/mcp`). Il prend en charge quatre modes d'exposition (`lean`, `discover`, `full` et `custom`) sur **39 outils** afin que les assistants de code restent dans des budgets de contexte serrés tout en gardant chaque capacité web, dev, recherche et locale accessible.

## Partie 1 — Présentation produit

Charger des dizaines de définitions d'outils verbeuses dans chaque conversation consomme la fenêtre de contexte d'un assistant IA avant même votre première question. Les équipes finissent par désactiver des outils utiles juste pour libérer de la place pour leur vrai travail.

Beast Search élimine l'inflation d'outils grâce à des niveaux d'exposition flexibles réunis dans un seul serveur local léger. Gardez votre assistant ultra-léger avec seulement deux outils de découverte dynamique, concentrez-vous sur la recherche et la lecture essentielles, ou activez l'accès compact ou complet dès qu'un workflow l'exige — avec des messages d'erreur autoréparateurs et une troncature automatique des résultats volumineux.

À qui il s'adresse :

- **Développeurs** qui gardent leurs assistants de code rapides et précis sans gaspiller de prompt sur des schémas inutilisés.
- **Équipes et auto-hébergeurs** qui remplacent des ponts API cloud multi-conteneurs par un serveur d'outils local unique.
- **Créateurs d'agents** qui découvrent et invoquent des outils de recherche web spécialisés à la demande.

---

## Partie 2 — Référence technique

### Diagramme d'architecture

```mermaid
flowchart LR
    A["Hôte MCP (IDE / Agent)"] --> B{"Transport"}
    B -- "stdio (défaut)" --> C["serve_stdio"]
    B -- "--http (/mcp)" --> D["serve_http (axum)"]
    D --> E["Auth / Host / Origin + Rate Limiter (120/60s)"]
    C --> F["McpServer (4 modes d'exposition)"]
    E --> F
    F -- "lean (1,033 chars)" --> G["search + fetch"]
    F -- "discover (1,022 chars, -96.3%)" --> H["search_tools + call_tool"]
    F -- "full (39 outils, 25,680 / 12,952 compact)" --> I["Les 39 outils"]
    F -- "custom" --> J["--tools / config.toml"]
    G --> K["Work Semaphore (4) + PageCache (16 / 4 MiB / TTL 5m)"]
    H --> K
    I --> K
    J --> K
    K --> L["Crates outils + garde spill-file (<=8 MiB/fichier)"]
    L --> M["ErrorEnvelope autoréparatrice en cas d'erreur"]
```

### Syntaxe CLI exacte et options

```text
bs mcp [OPTIONS]
```

| Flag | Défaut | Description |
| --- | --- | --- |
| `--http` | `false` | Sert via Streamable HTTP (`POST /mcp`) au lieu de `stdio`. |
| `--host <HOST>` | `127.0.0.1` | Hôte d'écoute pour `--http`. |
| `--port <PORT>` | `8080` | Port d'écoute pour `--http`. |
| `--auth-token <TOKEN>` | env `BEAST_MCP_AUTH_TOKEN` | Jeton Bearer partagé pour `--http`. |
| `--allowed-host <HOST>` | aucun | Valeurs d'en-tête `Host` autorisées pour la protection DNS-rebinding (répétable). |
| `--no-auth` | `false` | Autorise `--http` non authentifié sur les interfaces non-loopback. |
| `--mode <MODE>` | `lean` | Profil d'outils : `lean`, `discover`, `full` ou `custom`. |
| `--compact-schemas` | `false` | Supprime la prose verbeuse et les annotations de `tools/list` et des schémas de découverte paresseuse. |
| `--tools <LIST>` | aucun | Outils MCP activés séparés par des virgules (utilisé avec `bs_run` (1-tool MCP, `53` actions)). |
| `--extended-params` | `false` | Expose `format` et `css_selector` sur `fetch` en mode `lean`. |
| `--wrap-untrusted` | `false` | Enveloppe les réponses d'outils externes non fiables dans des balises explicites contre l'injection de prompt. |
| `--no-fallbacks` | `false` | Désactive les user-agents de repli d'aperçu de lien en cas de blocage. |
| `--cdp-url <WS_URL>` | aucun | Endpoint WebSocket CDP Chromium externe optionnel (`ws://...`). |

Les options globales de compactage s'appliquent également à `bs mcp` : `--text-only`, `--max-chars <N>` et `--budget-tokens <N>`.

Exemples courants :

```bash
# Default stdio server in lean mode (search + fetch)
bs mcp

# 2-tool progressive-discovery router with compact schemas
bs mcp --compact-schemas

# Custom subset over stdio
bs mcp

# Streamable HTTP with Bearer auth and Host allowlist
BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080
```

### Modes MCP et JSON prêt à copier

En mode `discover`, `tools/list` expose uniquement `call_tool` et `search_tools`.

Exemple de requête `search_tools` :

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "search_tools",
    "arguments": {
      "query": "docs",
      "category": "dev",
      "include_schema": true,
      "limit": 5
    }
  }
}
```

Exemple de requête `call_tool` :

```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "method": "tools/call",
  "params": {
    "name": "call_tool",
    "arguments": {
      "name": "fetch",
      "arguments": {
        "url": "https://example.com"
      }
    }
  }
}
```

Extrait standard de configuration manuelle `mcpServers` :

```json
{
  "mcpServers": {
    "beast-search": {
      "command": "/usr/local/bin/bs",
      "args": ["mcp", "--mode", "discover"]
    }
  }
}
```

### Interrupteurs `config.toml`

Lorsque `bs_run` (1-tool MCP, `53` actions) est exécuté sans `--tools`, `bs mcp` charge `enabled_tools` depuis `config.toml`. Il lit également `allow_local_roots` pour l'outil `local`.

```toml
mcp_mode = "lean"
enabled_tools = ["search", "fetch"]
allow_local_roots = []
```

### Cache, limites de débit et règles de sécurité

- **PageCache (`bs-mcp`) :** Cache LRU en mémoire indexé par `(url, format, outline, prune, no_links, max_chars)`. Conserve jusqu'à `16` pages (`KEPT_PAGES`), max `4 MiB` au total (`MAX_CACHE_BYTES`), avec un TTL de `5 minutes` (`PAGE_TTL = 300s`).
- **Découpage de `fetch` :** Renvoie jusqu'à `40,000` caractères par bloc `fetch` (`PAGE_CHARACTERS`). Passez `offset` pour paginer.
- **Concurrence de travail :** Limitée à `4` invocations d'outils simultanées (`WORK_CONCURRENCY`).
- **Limites du transport HTTP (`--http`) :** `POST /mcp` plafonne les corps de requête à `1 MiB` (`MAX_BODY`), applique une limite à fenêtre glissante de `120` requêtes par `60` secondes et par IP client, valide les en-têtes `Origin` et `Host` contre le DNS rebinding et exige l'authentification Bearer sur les interfaces non-loopback sauf si `--no-auth` est explicitement passé.
- **Frontière contre l'injection de prompt :** Passez `--wrap-untrusted` pour délimiter le contenu externe renvoyé au modèle.
- **Exemple d'erreur autoréparatrice :** Passer une URL CDP invalide échoue avant le démarrage du serveur avec une erreur de validation explicite, et appeler un outil inconnu en mode `discover` invite à consulter `search_tools`.

### Limites honnêtes sans clé

- Zéro clé API ni navigateur headless externe requis pour les outils principaux `search`, `fetch`, `docs`, `research`, `pkg`, `dataset`, `jobs`, `books`, `ui`, `fonts`, `colors`, `apis` et `free`.
- Les sources sociales restreintes (telles que X, LinkedIn, Instagram, TikTok ou les endpoints Reddit limités) renvoient des avertissements explicites au lieu de réussir silencieusement avec une sortie vide.
- `--cdp-url` est optionnel et ne se connecte qu'à un navigateur déjà en cours d'exécution si vous choisissez d'en fournir un.

### FAQ

**Avec quel mode MCP devrais-je commencer ?**
Utilisez `lean` si vous n'avez besoin que de recherche et d'extraction web avec un coût de contexte minimal, ou `discover` si vous voulez que tous les domaines soient accessibles via deux outils de routage (`search_tools` et `call_tool`).

**`--http` nécessite-t-il une authentification ?**
Les écoutes loopback (`127.0.0.1`) fonctionnent pour les clients locaux. Pour les écoutes non-loopback, définissez `--auth-token` (ou `BEAST_MCP_AUTH_TOKEN`) ; une écoute distante non authentifiée est rejetée sauf si vous passez `--no-auth`.

**Comment réduire la consommation de tokens des définitions d'outils ?**
Combinez `bs_run` (1-tool MCP, `53` actions) avec `--compact-schemas`, qui conserve `name`, `inputSchema.type`, `required`, `enum` et les types de propriétés imbriqués tout en retirant la prose verbeuse et les annotations.

## Niveaux de schémas vérifiés `v0.2.0` et autoréparation

| Mode MCP | Outils | Caractères RPC | JSON des outils | Tokens est. | Gain vs `full` |
| --- | --- | --- | --- | --- | --- |
| **`discover`** | `2` (`search_tools`, `call_tool`) | **`1,022`** | `941` | `~235` | **`-96.3%`** |
| **`lean`** | `2` (`search`, `fetch`) | **`1,033`** | `989` | `~247` | — (sous le plafond `1,100` chars) |
| **`full --compact-schemas`** | **`39`** | **`12,952`** | `12,871` | `~3,218` | **`-49.7%`** |
| **`full`** | **`39`** | **`25,680`** | `25,599` | `~6,400` | référence |

- **Garde de troncature spill-file :** Les sorties d'outils trop volumineuses sont compactées sur place et enregistrées dans un fichier spill local (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`) avec l'indication `[Truncated — Full output saved: <path>]`.
- **`ErrorEnvelope` autoréparatrice :** Les erreurs d'outils émettent des diagnostics structurés (`blocked_captcha`, `rate_limited`, `upstream_timeout`, `not_found`, `network_error`, `invalid_query`) avec `did_you_mean`, `retry_example` et `hint` afin que les agents puissent se corriger en un seul tour.
- **Indice d'intégration non bloquant :** Lorsque `first_run_seen == false` et que `remind_after_sessions` n'est pas défini, `mcp` expose un indice compact à 4 options (Lean sans clé par défaut, personnaliser mode/fonctionnalités, note BYOK optionnelle pour le social uniquement, rappeler plus tard) sans bloquer `stdio` ni demander de clés/OTP dans le chat.

[Index de la documentation](../../../docs/README.md)

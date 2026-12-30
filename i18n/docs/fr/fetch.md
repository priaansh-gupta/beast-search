# Beast Search `fetch` : Extraction furtive de pages web en Markdown

`bs fetch` télécharge une page web avec usurpation TLS de navigateur, résout hors ligne les défis anti-bot via QuickJS si nécessaire, et convertit le HTML en Markdown propre, en texte brut ou en HTML brut. Il s'exécute localement dans un seul binaire, sans installer Chromium headless.

## Partie 1 — Présentation produit

Lire une page web moderne depuis un simple script échoue constamment. Les sites affichent des pages de vérification anti-bot, noient les articles dans le bruit de navigation ou vous obligent à lancer un navigateur lourd juste pour lire quelques paragraphes de documentation.

Beast Search récupère un Markdown propre et lisible directement depuis la documentation, les blogs et les forums publics — en négociant automatiquement les formats allégés, en supprimant le bruit de navigation et en traitant rapidement les vérifications de page courantes sans lancer de navigateur lourd ni facturer de frais cloud à la page.

À qui il s'adresse :

- **Rédacteurs et chercheurs** qui transforment des articles web encombrés en notes propres et lisibles en quelques secondes.
- **Ingénieurs** qui récupèrent une documentation à jour sans le coût d'une automatisation navigateur lente.
- **Assistants IA** qui lisent des pages web de manière compacte tout en préservant l'espace de leur fenêtre de contexte.

---

## Partie 2 — Référence technique

### Diagramme d'architecture

```mermaid
flowchart LR
    URL["URL cible (http / https)"] --> SSRF["Garde SSRF (bs-core)"]
    SSRF --> TLS["Fetch TLS furtif (safari/chrome/firefox/edge)"]
    TLS --> CHK{"Défi anti-bot ?"}
    CHK -- "Oui" --> QJS["Solveur QuickJS hors ligne (bs-challenge)"]
    CHK -- "Non" --> EXT["bs-extract (HTML vers md/text/html)"]
    QJS --> EXT
    EXT --> AI{"Sidecar local_ai optionnel ?"}
    AI -- "Désactivé (défaut) / absent" --> CACHE["PageCache (16 pages, 4 MiB, TTL 5m)"]
    AI -- "Configuré" --> SC["compact_extract / ocr_mobile / vision_model"]
    SC --> CACHE
    CACHE --> OUT["Sortie découpée (40,000 chars/bloc)"]
```

### Syntaxe CLI et options

```bash
bs fetch <URL> [--format <md|text|html>] [-s|--css <SELECTOR>] \
  [--impersonate <safari|chrome|firefox|edge|random|none>] \
  [--no-fallbacks] [--no-challenges] [--timeout <MS>] \
  [--raw] [--outline] [--no-links] [--json]
```

| Flag | Défaut | Description |
| --- | --- | --- |
| `<URL>` | requis | URL cible `http://` ou `https://`. |
| `--format <FMT>` | `md` | Format de sortie (`md`, `markdown`, `text` ou `html`). |
| `-s`, `--css <SEL>` | aucun | Sélecteur CSS optionnel pour extraire les éléments correspondants. |
| `--impersonate <PROF>` | `safari` | Usurpation TLS de navigateur (`safari`, `chrome`, `firefox`, `edge`, `random`, `none`). |
| `--no-fallbacks` | `false` | Désactive les user-agents de repli d'aperçu de lien en cas de blocage. |
| `--no-challenges` | `false` | Désactive la résolution hors ligne des défis anti-bot QuickJS. |
| `--timeout <MS>` | `30000` | Délai d'expiration total en millisecondes. |
| `--raw` | `false` | Désactive la négociation Markdown et l'élagage du contenu. |
| `--outline` | `false` | Ajoute un plan des titres H1-H3 avec leurs décalages en caractères. |
| `--no-links` | `false` | Supprime les cibles des hyperliens tout en conservant le texte d'ancrage. |
| `--json` | `false` | Émet du JSON structuré au lieu de texte formaté. |

### Formes d'entrée

- URLs HTTP/HTTPS complètes : `bs fetch https://example.com/docs`
- Extraction ciblée avec CSS : `bs fetch https://example.com -s "article main"`
- Navigation dans les longues pages en MCP : passez l'`offset` indiqué à la fin du bloc précédent pour lire la tranche suivante de `40,000` caractères depuis le cache sans re-télécharger la page.

### Outil MCP et exemple JSON

`fetch` est disponible dans les modes MCP `lean`, `discover`, `full` et `custom`. En mode `lean`, seuls `url` et `offset` sont exposés sauf si `--extended-params` est activé (ce qui ajoute `format` et `css_selector`). Dans les modes `full` et `custom`, `raw`, `outline`, `no_links` et `max_chars` sont également exposés.

```json
{
  "name": "fetch",
  "arguments": {
    "url": "https://example.com/guide",
    "offset": 0,
    "format": "markdown",
    "outline": true
  }
}
```

Exemple de sortie :

```markdown
# Example Guide
Source: https://example.com/guide

## Outline
- H1 Example Guide (offset 0)
- H2 Installation (offset 142)

## Installation
Install the single binary and run `bs --help`.
```

### Interrupteurs `config.toml`

```toml
[features.fetch]
enabled = true            # Enable bs fetch
extract = true            # Enable bs extract
map = true                # Enable bs map
crawl = true              # Enable bs crawl
offline_challenges = true # Enable offline QuickJS challenge solving
```

### Cache, limites de débit et erreurs autoréparatrices

- L'outil MCP `fetch` stocke les pages extraites dans un cache LRU en mémoire borné en octets (`KEPT_PAGES = 16`, `MAX_CACHE_BYTES = 4 MiB`, `PAGE_TTL = 5 minutes`).
- Les clés de cache incluent `url`, `format`, `outline`, `prune`, `no_links` et `max_chars`. Les requêtes avec `css_selector` contournent le cache.
- Les réponses sont renvoyées par blocs de `40,000` caractères maximum (`PAGE_CHARACTERS = 40_000`) avec un pointeur `offset` pour la suite.
- L'exécution concurrente des outils MCP est limitée à 4 invocations simultanées (`WORK_CONCURRENCY = 4`).

Exemple d'enveloppe d'erreur autoréparatrice (`--json`) :

```json
{
  "error": "unsupported --impersonate 'opera'",
  "why": "The requested TLS impersonation profile is not recognized.",
  "suggestion": "Choose one of: safari, chrome, firefox, edge, random, none.",
  "example": "bs fetch https://example.com --impersonate chrome"
}
```

### Hooks optionnels de sidecar IA locale (`Vision, OCR & Embeddings`)

`bs-core` inclut des hooks sidecar en Rust pur sans FFI C (`local_ai`) pour les workflows optionnels de **Vision, OCR et Embeddings** :

- **`compact_extract`** — découpage en couches par niveau (`low` : 2–4 couches, `medium` : 10–16 couches, `high` : 20 couches) pour l'extraction, les embeddings denses et le routage.
- **`ocr_mobile`** — pack OCR mobile ONNX (ou OCR rapide/léger sur `low`).
- **`vision_model`** — OCR par vision et légendage de scène (activé sur `high`).

L'IA locale est réglée par défaut sur `tier = "off"` avec **zéro poids de modèle embarqué**, **zéro téléchargement automatique** et **zéro FFI C**. Si elle est désactivée ou si un binaire sidecar configuré est absent, Beast Search renvoie `LocalAiOutcome::Fallback` et poursuit sans erreur sur le pipeline Rust pur `bs-extract` / `BM25F`. Voir [Configuration](../../../docs/config.md) pour les clés de configuration.

### Limites honnêtes sans clé

`bs fetch` n'exécute pas d'applications web monopages (SPA) complètes dans un vrai moteur de navigateur et ne contourne ni les CAPTCHAs interactifs ni les connexions derrière paywall. Lorsqu'un site exige un runtime DOM complet ou une session connectée, passez un endpoint CDP externe optionnel en MCP (`bs mcp --cdp-url ws://...`) ou exportez vos cookies explicitement lorsque c'est pris en charge.

### FAQ

**`bs fetch` installe-t-il Chromium ou Playwright ?**
Non. Il utilise l'usurpation TLS native en Rust et un solveur de défis anti-bot QuickJS embarqué hors ligne.

**Comment lire une page très longue en MCP sans saturer le contexte ?**
Appelez `fetch` avec `offset: 0`. Chaque réponse est plafonnée à 40 000 caractères et fournit le prochain `offset` pour lire la suite depuis le cache LRU de 5 minutes.

**Que change `--raw` ?**
Il ignore la négociation de contenu Markdown et l'élagage heuristique, et renvoie la sortie d'extraction brute.

Retour à l'[Index de la documentation](../../../docs/README.md).

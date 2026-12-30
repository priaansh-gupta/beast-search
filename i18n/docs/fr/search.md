# Beast Search `search` et `search-batch` : Méta-recherche Web sans Clé

`bs search` exécute une requête de méta-recherche simultanée sur des moteurs de recherche publics et renvoie des titres, URLs et extraits dédupliqués sans aucune clé API. `bs search-batch` exécute jusqu'à cinq requêtes à la suite et renvoie les résultats dédupliqués par requête en un seul appel.

## Partie 1 — Présentation produit

Trouver des liens web fiables depuis un terminal ou un assistant IA implique généralement de s'inscrire à une API de recherche payante, de surveiller des quotas mensuels et de faire tourner ses identifiants. Dès qu'un moteur limite les requêtes ou renvoie peu de résultats, les scripts échouent et les workflows d'agents s'arrêtent.

`bs search` est un outil de recherche web open source conçu pour un accès sans clé API dans un seul binaire rapide. Vous posez votre question une fois, et Beast Search interroge plusieurs moteurs publics en parallèle, fusionne les liens en double et renvoie un texte propre ou une sortie structurée avec une grande précision et une faible latence.

**À qui s'adresse `bs search` :**
- **Développeurs** qui consultent la documentation à jour, les notes de version et les références de bibliothèques directement depuis le terminal.
- **Chercheurs et analystes** qui explorent rapidement plusieurs angles grâce à la recherche par lot sans multiplier les onglets de navigateur.
- **Agents IA et automatisations** qui ancrent leurs réponses sur des liens web récents et dédupliqués, sans quotas d'API payantes.

---

## Partie 2 — Référence technique

### Diagramme d'architecture

```mermaid
flowchart LR
    Q["Requête / Requêtes (1..=5)"] --> CLI["bs search / search-batch"]
    Q --> MCP["Outil MCP : search / search_batch"]
    CLI --> ENG["MetaSearchEngine (moteurs concurrents)"]
    MCP --> ENG
    ENG --> COOLDOWN["Cooldown et garde de réessai par moteur"]
    COOLDOWN --> DEDUP["Déduplication et classement RRF"]
    DEDUP --> FMT["Texte (extraits de 500 chars) ou JSON"]
```

### Syntaxe CLI et options

`bs search` :

```bash
bs search <QUERY> [--limit <1..=20>] [--json]
```

| Flag | Défaut | Description |
| --- | --- | --- |
| `<QUERY>` | requis | Chaîne de requête de recherche. |
| `--limit <N>` | `8` | Nombre maximal de résultats (`1..=20`). |
| `--json` | `false` | Émet du JSON structuré au lieu de texte brut. |

`bs search-batch` :

```bash
bs search-batch <QUERY_1> [QUERY_2 ... QUERY_5] [--limit <1..=20>] [--json]
```

| Flag | Défaut | Description |
| --- | --- | --- |
| `<QUERIES>` | requis | Une à cinq requêtes de recherche (`1..=5`). |
| `--limit <N>` | `8` | Nombre maximal de résultats par requête (`1..=20`). |
| `--json` | `false` | Émet du JSON structuré au lieu de texte brut. |

Les options globales de compactage (`--text-only`, `--max-chars`, `--budget-tokens`) s'appliquent également à la sortie texte brut.

### Formes d'entrée

- Mots-clés standard : `bs search "tokio select cancel safety"`
- Filtrage par domaine avec la syntaxe standard : `bs search "async trait site:docs.rs"`
- Paramètre MCP `scope` : lorsque `scope` ressemble à un nom d'hôte (par exemple `docs.rs`), Beast Search ajoute automatiquement `site:docs.rs` à la requête.
- La syntaxe bang non prise en charge (`!!`) est rejetée immédiatement avec une erreur claire au lieu d'envoyer des requêtes invalides.

### Outils MCP et exemples JSON

`search` est activé dans tous les modes MCP (`lean`, `discover`, `full`, `custom`). `search_batch` est disponible dans les modes `full`, `discover`, ou lorsqu'il est listé en mode `custom`.

Appel à `search` :

```json
{
  "name": "search",
  "arguments": {
    "query": "rust clap derive subcommand",
    "limit": 5,
    "scope": "docs.rs"
  }
}
```

Exemple de sortie (texte brut renvoyé par l'outil MCP) :

```text
1. clap - Rust
   https://docs.rs/clap/latest/clap/
   A simple to use, efficient, and full-featured Command Line Argument Parser.

2. Subcommand in clap - Rust
   https://docs.rs/clap/latest/clap/trait.Subcommand.html
   Parse a sub-command into a user-defined enum.
```

Appel à `search_batch` :

```json
{
  "name": "search_batch",
  "arguments": {
    "queries": ["rust serde_json value", "rust toml crate docs"],
    "limit": 5
  }
}
```

### Interrupteurs `config.toml`

```toml
[features.search]
enabled = true      # Enable bs search
batch = true        # Enable bs search-batch
safe_search = false # Prefer safe-search filtering when supported by engines
```

Mettre à jour via la CLI :

```bash
bs config set features.search.safe_search true
```

### Cache, limites de débit et erreurs autoréparatrices

- Les requêtes sont bornées à `1..=20` résultats (`DEFAULT_LIMIT = 8`, `MAX_LIMIT = 20`), et `search_batch` accepte au maximum `5` requêtes par appel (`MAX_BATCH_QUERIES = 5`).
- Les extraits sont compressés et tronqués à `500` caractères (`MAX_SNIPPET = 500`) pour garder des sorties prévisibles dans les fenêtres de contexte IA.
- Si un moteur amont échoue, les autres continuent ; si tous renvoient vide, Beast Search indique quels moteurs ont échoué et pourquoi.

Exemple d'enveloppe d'erreur autoréparatrice (`--json`) :

```json
{
  "error": "empty search query",
  "why": "search requires a non-empty query string.",
  "suggestion": "Pass a keyword or phrase after `bs search`.",
  "example": "bs search \"rust async runtime\" --limit 5"
}
```

### Limites honnêtes sans clé

Comme `bs search` interroge des endpoints publics sans clé API, certains moteurs peuvent occasionnellement limiter les IP partagées ou renvoyer zéro résultat pour des requêtes trop restrictives. Utilisez `bs search-batch` avec parcimonie (jusqu'à 5 requêtes) et associez-le à `bs fetch` pour lire directement les pages faisant autorité.

### FAQ

**`bs search` a-t-il besoin d'une clé API Google, Bing ou Brave ?**
Non. Il interroge des moteurs publics en parallèle sans aucune clé API ni inscription.

**Combien de requêtes puis-je lancer dans `bs search-batch` ?**
Jusqu'à 5 requêtes par commande, avec 1 à 20 résultats renvoyés par requête.

**Comment restreindre les résultats à un seul site web ?**
Utilisez `site:example.com` dans votre requête CLI, ou passez `"scope": "example.com"` à l'outil MCP `search`.

Retour à l'[Index de la documentation](../../../docs/README.md).

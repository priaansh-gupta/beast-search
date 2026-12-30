# Beast Search `crawl` : Crawler de site borné avec reprise par point de contrôle

`bs crawl` parcourt un site web à partir d'une URL de départ avec mémoire bornée, workers concurrents, régulation automatique de débit et points de contrôle `redb` optionnels pour pause et reprise. Il exporte les pages découvertes en JSONL, CSV ou Markdown.

## Partie 1 — Présentation produit

Archiver un site de documentation ou une base de connaissances page par page est lent, et les scripts récursifs naïfs saturent vite la mémoire ou surchargent les serveurs cibles. Lorsqu'un crawl s'arrête à mi-chemin de centaines de pages, tout recommencer fait perdre du temps et de la bande passante.

Beast Search vous offre un crawling de site contrôlé et borné directement sur votre machine. Définissez une profondeur maximale, un plafond de pages et un nombre de workers ; les requêtes restent espacées poliment dans vos domaines autorisés et s'exportent proprement pour la lecture ou l'indexation — avec sauvegarde intégrée permettant de mettre en pause et de reprendre sans re-télécharger les pages déjà traitées.

À qui il s'adresse :

- **Équipes documentation** qui créent un miroir structuré de bases de connaissances et vérifient la couverture des pages.
- **Ingénieurs recherche et IA** qui construisent des corpus locaux de récupération sans déployer de cluster de conteneurs.
- **Chercheurs et analystes** qui archivent proprement des sections ciblées d'un site sans facturation cloud à la page.

---

## Partie 2 — Référence technique

### Diagramme d'architecture

```mermaid
flowchart LR
    SEED["URL de départ"] --> Q["File frontière bornée"]
    Q --> ROB["Filtre robots.txt et domaines autorisés"]
    ROB --> W["Workers concurrents (défaut 4)"]
    W --> FETCH["bs-core fetch furtif + AutoThrottle"]
    FETCH --> EXT["bs-extract (sélecteur CSS optionnel)"]
    FETCH --> DB["Point de contrôle redb optionnel (--crawldir)"]
    DB -. "reprise" .-> Q
    EXT --> OUT["Export (.jsonl / .csv / .md)"]
```

### Syntaxe CLI et options

```bash
bs crawl <URL> [--depth <N>] [--max-pages <N>] [--concurrency <N>] \
  [--out <PATH>] [--format <jsonl|csv|md>] [--crawldir <DIR>] \
  [--robots] [--allowed-domain <DOMAIN>] [-s|--css-selector <SELECTOR>] [--json]
```

| Flag | Défaut | Description |
| --- | --- | --- |
| `<URL>` | requis | URL de départ du crawl. |
| `--depth <N>` | `2` | Profondeur maximale de liens depuis l'URL de départ. |
| `--max-pages <N>` | `500` | Nombre maximal total de pages à récupérer. |
| `--concurrency <N>` | `4` | Nombre de workers de crawl concurrents. |
| `--out <PATH>` | aucun | Chemin du fichier de sortie (`.jsonl`, `.csv` ou `.md`). |
| `--format <FMT>` | déduit | Format de sortie explicite (`jsonl`, `csv` ou `md`). |
| `--crawldir <DIR>` | aucun | Dossier de point de contrôle pour l'état pause/reprise `redb`. |
| `--robots` | `false` | Respecte les directives `robots.txt`. |
| `--allowed-domain <DOM>` | hôte initial | Restreint le crawl aux domaines autorisés (répétable). |
| `-s`, `--css-selector <SEL>` | aucun | Sélecteur CSS optionnel ciblant l'extraction de chaque page. |
| `--json` | `false` | Émet les statistiques récapitulatives du crawl en JSON. |

### Statut de l'outil MCP

Le crawling de site est volontairement une commande CLI (`bs crawl`) plutôt qu'un outil MCP afin que les crawls longs ne bloquent pas les sessions IA interactives. Pour des workflows multi-pages rapides et bornés en MCP, combinez `map` avec `fetch_batch` (jusqu'à 8 URLs) ou `batch` (jusqu'à 32 étapes DAG).

### Interrupteurs `config.toml`

```toml
[features.fetch]
enabled = true
crawl = true
```

### Cache, limites de débit et erreurs autoréparatrices

- L'état du crawl n'est persisté que lorsque `--crawldir` est fourni, via une base de données `redb` embarquée dans ce dossier.
- AutoThrottle adapte la cadence entre les requêtes pour éviter de surcharger l'hôte cible.
- `--allowed-domain` empêche le crawl de dériver vers des sites externes, et `--robots` applique les règles `robots.txt` du site.

Exemple d'enveloppe d'erreur autoréparatrice (`--json`) :

```json
{
  "error": "invalid URL",
  "why": "crawl requires a valid http:// or https:// seed URL.",
  "suggestion": "Provide a full seed URL starting with https:// or http://.",
  "example": "bs crawl https://example.com --depth 2 --max-pages 50 --out site.jsonl"
}
```

### Limites honnêtes sans clé

`bs crawl` ne nécessite aucune clé API ni serveur de base de données externe. Il analyse les liens HTML plutôt que d'exécuter des routeurs JavaScript côté client ; les applications monopages purement JavaScript peuvent donc révéler moins de routes sauf si elles sont listées dans un sitemap.

### FAQ

**Comment reprendre un crawl interrompu ?**
Passez le même dossier `--crawldir <DIR>` lors de l'exécution suivante. Beast Search lit les URLs déjà terminées depuis le point de contrôle `redb` et continue avec la file restante.

**Quels formats d'export sont pris en charge ?**
`jsonl`, `csv` et `md`, déduits de l'extension de `--out` ou définis explicitement via `--format`.

**Pourquoi `crawl` n'est-il pas exposé comme outil MCP ?**
Parcourir des centaines de pages peut prendre plusieurs minutes. Dans les sessions MCP, utilisez `map` pour découvrir les URLs et `fetch_batch` pour lire les pages précises dont vous avez besoin.

Retour à l'[Index de la documentation](../../../docs/README.md).

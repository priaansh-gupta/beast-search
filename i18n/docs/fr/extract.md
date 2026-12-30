# Beast Search `extract` : Requêtes HTTP et extraction ciblée vers fichier

`bs extract` envoie une requête HTTP `get`, `post`, `put` ou `delete` avec en-têtes, corps ou cookies personnalisés et enregistre le contenu extrait dans un fichier. L'extension du fichier de sortie (`.md`, `.txt`, `.html` ou `.json`) détermine automatiquement le format de sortie.

## Partie 1 — Présentation produit

Les workflows d'automatisation exigent souvent plus qu'une simple lecture de page web. Vous devez parfois envoyer une requête personnalisée avec un corps JSON, joindre des en-têtes ou un cookie de session, isoler une section précise d'une page et enregistrer le résultat nettoyé directement sur le disque.

Beast Search combine une gestion flexible des requêtes et une extraction structurée ultra-rapide dans un seul outil. Au lieu d'enchaîner des scripts shell fragiles et des parseurs improvisés, vous lancez la requête, isolez exactement le contenu voulu et écrivez une sortie proprement formatée directement dans un fichier.

À qui il s'adresse :

- **Ingénieurs en automatisation** qui capturent des instantanés propres et testent des endpoints autorisés de façon fiable.
- **Analystes de données** qui extraient du contenu structuré depuis des pages web sans expressions régulières fragiles.
- **Pipelines CI** qui archivent rapidement des fixtures web reproductibles sans dépendance runtime supplémentaire.

---

## Partie 2 — Référence technique

### Diagramme d'architecture

```mermaid
flowchart LR
    REQ["Méthode + URL + En-têtes/Corps/Cookies"] --> SSRF["Garde SSRF (bs-core)"]
    SSRF --> HTTP["Client HTTP furtif (--impersonate)"]
    HTTP --> SEL["bs-extract (main_only / CSS / regex)"]
    SEL --> AI{"Sidecar local_ai optionnel ?"}
    AI -- "Désactivé (défaut) / absent" --> FMT["Format par extension (.md/.txt/.html/.json)"]
    AI -- "Configuré" --> SC["compact_extract / ocr_mobile / vision_model"]
    SC --> FMT
    FMT --> FILE["Fichier de sortie sur disque"]
```

### Syntaxe CLI et options

```bash
bs extract <get|post|put|delete> <URL> <OUT_FILE> \
  [-s|--css-selector <SELECTOR>] [--main-only <true|false>] \
  [-H|--header "Key: Value"] [-d|--data <BODY>] [-j|--json <JSON_BODY>] \
  [--cookies "k=v; ..."] [--impersonate <PROFILE>] [--timeout <SECS>]
```

| Flag | Défaut | Description |
| --- | --- | --- |
| `<METHOD>` | requis | Méthode HTTP : `get`, `post`, `put` ou `delete`. |
| `<URL>` | requis | URL cible `http://` ou `https://`. |
| `<OUT_FILE>` | requis | Chemin du fichier de sortie. L'extension (`.md`, `.txt`, `.html`, `.json`) choisit le format. |
| `-s`, `--css-selector <SEL>` | aucun | Filtre par sélecteur CSS optionnel. |
| `--main-only <BOOL>` | `true` | Ne conserve que le contenu principal/article dominant. |
| `-H`, `--header <HDR>` | aucun | En-tête de requête `"Key: Value"` supplémentaire (répétable). |
| `-d`, `--data <STR>` | aucun | Corps de requête texte pour `post` ou `put`. |
| `-j`, `--json <JSON>` | aucun | Corps de requête JSON pour `post` ou `put`. |
| `--cookies <STR>` | aucun | En-tête de cookies (`"name1=val1; name2=val2"`). |
| `--impersonate <PROF>` | `safari` | Profil d'usurpation TLS de navigateur. |
| `--timeout <SECS>` | `30` | Délai d'expiration de la requête en secondes. |

Note : `bs extract` utilise des secondes pour `--timeout`, tandis que `bs fetch` utilise des millisecondes.

### Outil MCP et exemple JSON

En MCP (modes `full`, `discover` ou `custom`), l'outil `extract` exécute une requête GET et prend en charge les sélecteurs CSS et les expressions régulières directement en mémoire (en renvoyant du texte au lieu d'écrire un fichier).

```json
{
  "name": "extract",
  "arguments": {
    "url": "https://example.com/pricing",
    "format": "markdown",
    "css_selector": "main table",
    "main_content_only": true
  }
}
```

Exemple de sortie (avec `regex`) :

```text
Starter: $0/month
Pro: $19/month
```

Paramètres MCP `extract` supplémentaires : `regex`, `raw`, `outline`, `no_links` et `max_chars`.

### Interrupteurs `config.toml`

```toml
[features.fetch]
enabled = true
extract = true
```

### Cache, limites de débit et erreurs autoréparatrices

- `bs extract` et l'outil MCP `extract` exécutent toujours des requêtes en direct sans lire `PageCache`, car les en-têtes, méthodes, sélecteurs ou regex peuvent varier à chaque appel.
- La protection SSRF bloque les requêtes ciblant les adresses loopback, privées, link-local ou de métadonnées cloud.

Exemple d'enveloppe d'erreur autoréparatrice :

```json
{
  "error": "invalid URL",
  "why": "extract requires a valid http:// or https:// URL.",
  "suggestion": "Include the scheme and hostname before the output file path.",
  "example": "bs extract get https://example.com page.md"
}
```

### Hooks optionnels de sidecar IA locale (`Vision, OCR & Embeddings`)

Pour les équipes qui choisissent des sidecars locaux d'extraction web par modèle de vision, `bs-core` expose des hooks Rust purs JSON-sur-stdio pour :

- **`compact_extract`** (extraction / embedding / routage)
- **`ocr_mobile`** (OCR dédié)
- **`vision_model`** (OCR par vision et légendage de scène à `tier = "high"`)

Tous les hooks sont sur **`off`** par défaut avec zéro poids de modèle embarqué, zéro FFI C et zéro téléchargement automatique. Les sidecars absents ou désactivés émettent `LocalAiOutcome::Fallback` et retombent proprement sur `bs-extract` / `BM25F` en Rust pur. Voir [Configuration](../../../docs/config.md).

### Limites honnêtes sans clé

`bs extract` ne nécessite aucune clé API pour les endpoints publics. Il n'exécute pas les frameworks JavaScript côté client pour hydrater des pages HTML vides et ne contourne pas les murs de connexion sauf si vous fournissez vos propres en-têtes ou cookies autorisés.

### FAQ

**Comment `bs extract` choisit-il le format de sauvegarde ?**
À partir de l'extension de `<OUT_FILE>` : `.md`, `.txt`, `.html` ou `.json`.

**Puis-je envoyer une requête POST avec du JSON depuis la CLI ?**
Oui : `bs extract post https://httpbin.org/post out.json -j '{"hello":"world"}'`.

**L'outil MCP `extract` écrit-il des fichiers sur le disque ?**
Non. L'outil MCP renvoie directement le texte extrait à l'appelant et prend en charge `regex` en plus de `css_selector`.

Retour à l'[Index de la documentation](../../../docs/README.md).

# Intelligence Git (`bs git`)

`bs git` est une CLI d'**Intelligence Git** multi-forges sans clé et **`codebase pagerank architecture map rust cli`**. Elle transforme des dépôts publics ou des répertoires locaux en résumés prêts pour LLM (`--ingest`, `--compress`), diagrammes de modules Mermaid (`--diagram`), wikis de modules (`--wiki`), cartes d'architecture Personalized PageRank à 4 couches (`--arch`) et ADR de conception système en Rust pur avec dimensionnement de capacité (`--advise`).

Retour à l'[Index de la documentation](../../../docs/README.md) · [Recherche de documentation](../../../docs/docs.md) · [Paquets](../../../docs/pkg.md)

## Partie 1 — Présentation produit

Comprendre une base de code inconnue prend généralement une heure à parcourir des dossiers, ouvrir des fichiers imbriqués et deviner quel module importe quel autre. Quand vous demandez à un assistant IA d'expliquer une bibliothèque, de cartographier son architecture ou de rédiger un compte rendu de décision d'architecture, coller des fichiers à la main gaspille le contexte et fait manquer la vue d'ensemble.

Beast Search transforme n'importe quel dépôt local ou public en une synthèse claire en quelques secondes. Générez une carte classée des symboles et couches clés, ou rédigez un document de décision d'architecture concret avec compromis de stockage, de cache, de mise à l'échelle et diagramme visuel.

À qui il s'adresse :

- **Ingénieurs** qui découvrent rapidement des bibliothèques et projets open source inconnus sans exploration manuelle fastidieuse.
- **Architectes et responsables techniques** qui rédigent vite des ADR clairs et des compromis système.
- **Agents de code IA** qui naviguent de grands dépôts de façon compacte au lieu de saturer leur contexte.

---

## Partie 2 — Référence technique

### Architecture

```mermaid
flowchart LR
    Input["Cible (owner/repo, URL multi-forges, chemin local ou requête)"] --> Dispatch["CLI : bs git / MCP : git"]
    Dispatch -->|"ingest / diagram / wiki"| Loader["Chargeur de sources dépôt (archive ou FS local)"]
    Dispatch -->|"--arch"| PPR["Personalized PageRank 4 couches (alpha=0.85, 25 itérations)"]
    Dispatch -->|"--advise"| Adv["Conseiller d'architecture Rust pur (ADR + dimensionnement + Mermaid)"]
    Dispatch -->|"--search / --awesome"| Reg["Recherche de registres (GitHub, crates.io, npm, PyPI)"]
    Loader --> Parse["Scanner AST / imports et filtre"]
    Parse --> OutDigest["Résumé LLM (--compress)"]
    Parse --> OutDiag["Diagramme de modules Mermaid"]
    Parse --> OutWiki["Wiki de modules et llms.txt"]
    PPR --> OutArch["Carte de symboles squelettisée (--budget-tokens)"]
    Adv --> OutAdv["ADR 1 page + CAP/PACELC + flowchart LR"]
    Reg --> OutList["Résultats classés (texte ou --json)"]
```

### Syntaxe CLI et options

```text
bs git <target> [target_arg] [OPTIONS]
```

| Flag | Défaut | Objectif |
| :--- | :--- | :--- |
| `<target>` | requis | Slug de dépôt (`owner/repo`), URL (multi-forges), chemin local ou alias d'action (`search`, `ingest`, `diagram`, `wiki`). |
| `[target_arg]` | aucun | Argument cible lors de l'utilisation d'un alias d'action (ex. `bs git search tokio`). |
| `--ingest` | mode par défaut | Ingère le dépôt dans une synthèse prête pour LLM. |
| `--compress` | `false` | Supprime les commentaires et lignes vides pour réduire la taille de la synthèse. |
| `--diagram` | `false` | Génère un diagramme d'architecture de modules/imports Mermaid. |
| `--wiki` | `false` | Génère un wiki de modules et un index `llms.txt`. |
| `--arch` | `false` | Construit une carte de symboles Personalized PageRank à 4 couches (`alpha=0.85`, 25 itérations sur les arêtes import/def/ref) avec ajustement squelettisé et élagage selon le plafond de tokens. |
| `--budget-tokens <N>` | aucun | Plafonne le budget de tokens (particulièrement utile avec `--arch` et `--ingest`). |
| `--advise` | `false` | Produit un ADR d'une page avec compromis stockage/API/cache/file, posture CAP/PACELC, modes de panne, dimensionnement QPS/stockage/egress et diagramme Mermaid `flowchart LR`. |
| `--search <ecosystem>` | aucun | Recherche dans un registre de paquets (`github`, `crates`, `npm` ou `pypi`). |
| `--awesome` | `false` | Recherche les dépôts `awesome-*` sélectionnés. |
| `--branch <ref>` | branche par défaut | Branche ou référence git optionnelle. |
| `--subpath <dir>` | racine du dépôt | Filtre de sous-chemin optionnel à l'intérieur du dépôt. |
| `--limit <n>` | `10` | Nombre maximal de résultats de recherche. |
| `--json` | `false` | Émet une sortie JSON structurée. |

### Exemples

```bash
bs git BurntSushi/ripgrep
bs git ingest BurntSushi/ripgrep --compress --subpath crates/regex
bs git diagram https://github.com/tokio-rs/tokio --branch tokio-1.x
bs git wiki ./my-local-repo
bs git ./my-local-repo --arch --budget-tokens 4000
bs git "multi-tenant webhook queue 10k qps" --advise
bs git search "async runtime" --search crates --limit 5
bs git --awesome rust
```

### Outil MCP

Nom de l'outil : `git` (disponible dans les modes `full`, `custom` et `discover` ; fait partie du catalogue `full` de **39 outils**).

**Requête :**

```json
{
  "name": "git",
  "arguments": {
    "action": "diagram",
    "target": "BurntSushi/ripgrep",
    "compress": true,
    "limit": 10
  }
}
```

**Exemple de réponse (abrégé) :**

```json
{
  "target": "BurntSushi/ripgrep",
  "action": "diagram",
  "format": "mermaid",
  "content": "flowchart TD\n  rg[\"crates/core\"] --> grep[\"crates/grep\"]"
}
```

### Interrupteurs `config.toml`

```toml
mcp_mode = "custom"
enabled_tools = ["search", "fetch", "git"]

[output]
json = false
lean = true
ansi = true
```

### Cache, limites de débit et erreurs autoréparatrices

- Les endpoints publics des forges appliquent des limites de débit anonymes par IP. Utilisez `--subpath` et `--compress` pour limiter les lectures distantes, et passez un chemin local dès que vous disposez déjà d'une copie sur disque.
- Les actions inconnues ou cibles malformées émettent une `ErrorEnvelope` :

```json
{
  "error": "config",
  "message": "Invalid target or unsupported ecosystem",
  "retry_example": "bs git search tokio --search crates --limit 5",
  "hint": "Pass owner/repo, a valid http(s) URL, a local path, or use --search github|crates|npm|pypi."
}
```

### Limites sans clé

- Fonctionne sans clé API pour les dépôts publics et les recherches de registres publics (`github`, `crates`, `npm`, `pypi`).
- Les dépôts privés ne sont jamais consultés à distance ; inspectez-les localement en passant un chemin du système de fichiers.
- Un trafic API anonyme important peut déclencher des limites HTTP 403/429 temporaires jusqu'à la fenêtre de réinitialisation amont.

### FAQ

**Puis-je exécuter `bs git` sur un dépôt local privé ?**
Oui. Passez le chemin du répertoire local, par exemple `bs git ./private-service --arch --budget-tokens 4000`. Tout reste en local.

**`--compress` modifie-t-il le comportement du code ou les identifiants ?**
Non. Il supprime les commentaires et les lignes vides superflues pour réduire la consommation de tokens tout en préservant la syntaxe structurelle.

[Index de la documentation](../../../docs/README.md)

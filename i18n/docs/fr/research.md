# Beast Search `research` : Recherche approfondie multi-angles sans LLM

`bs research` exécute une recherche récursive multi-angles sur le web et les API académiques, classe les sources avec la fusion de rang réciproque (RRF) orientée diversité de domaines, compresse le contexte avec BM25 et produit des citations en ligne `[1]..[N]` sans appeler d'API LLM.

## Partie 1 — Présentation produit

Les outils de recherche approfondie vous enferment généralement dans des abonnements mensuels ou consomment d'importants budgets de tokens LLM simplement pour rassembler et dédupliquer des sources. La plupart du temps, vous disposez déjà d'un assistant compétent ou de votre propre jugement ; ce qu'il vous faut vraiment, c'est un dossier de preuves classé, prêt à citer et issu de domaines variés.

`bs research` est un outil open source de recherche approfondie avec citations et sans clé API. Il élargit votre question selon plusieurs angles, consulte éventuellement des index académiques gratuits, équilibre les résultats entre différents domaines et ajuste les extraits à votre budget de lecture ou d'assistant. Chaque passage comporte une citation en ligne propre.

**À qui s'adresse `bs research` :**
- **Ingénieurs et responsables techniques** qui rassemblent des synthèses vérifiables et multi-sources avant leurs décisions d'architecture.
- **Analystes et étudiants** qui réunissent des sources web et scientifiques équilibrées avec des citations prêtes à coller.
- **Agents IA et workflows** qui séparent la collecte locale rapide des sources de la synthèse finale sans enfermement dans un abonnement opaque.

---

## Partie 2 — Référence technique

### Diagramme d'architecture

```mermaid
flowchart LR
    Q["Requête de recherche (profondeur 1..=3)"] --> ROUTER["Expansion sans LLM et filtre d'intention/période"]
    ROUTER --> WEB["Méta-recherche (bs-search)"]
    ROUTER --> ACAD["Fan-out académique (arXiv, Europe PMC, OpenAlex)"]
    WEB --> RRF["RRF à diversité de domaines (--per-domain)"]
    ACAD --> RRF
    RRF --> BM25["Compression de passages BM25 (--budget-tokens)"]
    BM25 --> OUT["Dossier de preuves avec citations [1]..[N]"]
```

### Syntaxe CLI et options

```bash
bs research <QUERY> [--depth <1..=3>] [--per-domain <N>] \
  [--no-academic] [--json] [--budget-tokens <N>]
```

| Flag | Défaut | Description |
| --- | --- | --- |
| `<QUERY>` | requis | Question ou sujet de recherche. |
| `--depth <N>` | `1` | Profondeur d'expansion récursive (`1..=3`). |
| `--per-domain <N>` | `2` | Nombre maximal de sources citées conservées par domaine. |
| `--no-academic` | `false` | Désactive le fan-out vers les articles académiques (arXiv, Europe PMC, OpenAlex). |
| `--budget-tokens <N>` | `8000` | Option globale de compactage contrôlant le budget de tokens de compression. |
| `--json` | `false` | Émet du JSON structuré au lieu de Markdown formaté. |

### Outil MCP et exemple JSON

`research` est disponible dans les modes MCP `full`, `discover` et `custom`.

```json
{
  "name": "research",
  "arguments": {
    "query": "WebAssembly component model WASI 0.2 adoption",
    "depth": 2,
    "budget_tokens": 6000,
    "per_domain": 2,
    "academic": true,
    "window": "1y"
  }
}
```

Filtres MCP de dates et de sources supplémentaires : `window` (`24h`, `7d`, `30d`, `1y`), `from` (`YYYY-MM-DD`), `to` (`YYYY-MM-DD`), `ago` (`7d`, `2w`, `3m`), `span` (`2024..2025`) et `sources`.

Exemple de sortie (abrégé) :

```markdown
## Evidence Pack: WebAssembly component model WASI 0.2 adoption

WASI 0.2 stabilized the component model interfaces for CLI and HTTP workloads [1].
Tooling across Rust and Go now targets preview2 components directly [2].

### Sources
[1] WASI 0.2 Release Notes — https://wasi.dev/
[2] Component Model Book — https://component-model.bytecodealliance.org/
```

### Interrupteurs `config.toml`

```toml
[features.research]
enabled = true  # Enable bs research
papers = true   # Enable bs papers
dataset = true  # Enable bs dataset
books = true    # Enable bs books
```

### Cache, limites de débit et erreurs autoréparatrices

- La profondeur de récursion est strictement bornée à `1..=3` pour éviter les emballements.
- `--per-domain` (défaut `2`) empêche une ferme SEO ou un wiki unique de monopoliser la bibliographie.
- `--budget-tokens` (défaut `8000`) limite la taille de la sortie compressée avant son entrée dans une fenêtre de contexte LLM.

Exemple d'enveloppe d'erreur autoréparatrice (`--json`) :

```json
{
  "error": "empty query",
  "why": "research requires a non-empty question or topic.",
  "suggestion": "Provide a research topic after `bs research`.",
  "example": "bs research \"QUIC congestion control\" --depth 2 --per-domain 2"
}
```

### Limites honnêtes sans clé

`bs research` n'utilise aucun LLM et aucune API de recherche payante. Il produit des extraits classés et cités plutôt qu'une rédaction générée par un modèle. Associez sa sortie à votre assistant local ou modèle IA pour rédiger la synthèse finale et vérifiez les faits critiques directement sur les URLs primaires `[1]..[N]`.

### FAQ

**`bs research` nécessite-t-il une clé LLM API ?**
Non. Il effectue localement l'expansion de requêtes sans LLM, le classement RRF et la compression BM25.

**Quelles sources académiques interroge-t-il par défaut ?**
arXiv, Europe PMC et OpenAlex. Passez `--no-academic` (ou `"academic": false` en MCP) pour désactiver le fan-out académique.

**Comment limiter le nombre de résultats provenant du même site web ?**
Utilisez `--per-domain 2` (ou `1` pour une diversité maximale de domaines).

Retour à l'[Index de la documentation](../../../docs/README.md).

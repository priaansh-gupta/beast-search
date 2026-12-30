# Recherche de fichiers locaux, renseignement en lecture seule et sessions IA (`bs local`)

`bs local` (alias `bs find` / `bs files`) recherche des fichiers locaux par chemin flou (fuzzy), contenu BM25 Tantivy ou classement hybride, surveille des répertoires approuvés en direct, interroge les journaux de sessions locales d'assistants de code IA sur neuf fournisseurs et fournit une **intelligence de fichiers 100 % en lecture seule** (`--props`, `--all-drives`, `--list-archive`, `--duplicates`, `--scan`, `--check-scanners`). Il applique une liste blanche `allow_local_roots` fail-closed et bloque les chemins sensibles tels que `.git`, `.ssh`, `.env*` et les fichiers d'identifiants.

## Partie 1 — Présentation produit

Retrouver une note précise, un paramètre, un fichier déguisé ou une ancienne session de débogage sur un ordinateur chargé ne devrait pas exiger d'envoyer votre dossier personnel dans le cloud ni de faire tourner un indexeur lourd en arrière-plan.

Beast Search offre une intelligence de fichiers locaux rapide et en lecture seule qui reste totalement verrouillée tant que vous n'approuvez pas explicitement les dossiers accessibles. Une fois activée, vous pouvez rechercher noms et contenus, inspecter des archives sans les extraire, repérer les doublons, lancer des vérifications de sécurité et retrouver vos anciennes sessions IA — sans aucune action destructive.

À qui il s'adresse :

- **Développeurs** qui recherchent code, notes et anciennes sessions IA sans indexation cloud.
- **Utilisateurs soucieux de sécurité** qui repèrent localement doublons, types de fichiers masqués et contenus suspects.
- **Chercheurs et utilisateurs avancés** qui gardent leurs archives locales consultables tout en restant strictement en lecture seule.

---

## Partie 2 — Référence technique

### Diagramme d'architecture

```mermaid
flowchart LR
    A["bs local / find / files (CLI / MCP)"] --> B{"Sous-mode"}
    B -- "--sessions" --> C["Découverte de sessions (9 fournisseurs)"]
    C --> D["Filtre de chemins sensibles"]
    D --> E["Classement Fuzzy / Extrait (<=8 MiB/fichier)"]
    B -- "intel flags" --> INTEL["Intel lecture seule (bs-local::intel)"]
    INTEL --> IP["--props (SHA-256 + détection spoof MIME)"]
    INTEL --> IA["--all-drives / --list-archive / --duplicates"]
    INTEL --> IS["--scan (règles YARA + badge git) / --check-scanners"]
    B -- "search / --watch" --> F["SecurityPolicy (allow_local_roots fail-closed)"]
    F --> G{"Refusé (.git/.ssh/keys) ?"}
    G -- Oui --> H["LocalError::SensitivePathDenied"]
    G -- Non --> I{"--watch ?"}
    I -- Oui --> J["LocalWatcher (événements en direct)"]
    I -- Non --> K["Fuzzy / Tantivy BM25 / Hybride"]
    E --> O["Sortie texte ou JSON"]
    IP --> O
    IA --> O
    IS --> O
    J --> O
    K --> O
```

### Syntaxe CLI exacte et options

```text
bs local [OPTIONS] [QUERY]
```

| Flag / Arg | Défaut | Description |
| --- | --- | --- |
| `[QUERY]` | requis sauf `--watch` ou `--sessions` | Chaîne de requête de recherche. |
| `--sessions` | `false` | Recherche dans les journaux de sessions locales IA (`claude`, `claude-desktop`, `codex`, `cursor`, `antigravity`, `pi`, `prime-agent`, `aistudio`, `gemini-cli`). |
| `--allow-local-root <PATH>` | `config.toml` | Répertoire racine autorisé répétable (alias : `--root`, `--path`). |
| `--watch` | `false` | Diffuse les événements système de fichiers en direct depuis les racines autorisées jusqu'à `Ctrl+C`. |
| `--mode <MODE>` | `hybrid` | Mode de recherche : `fuzzy` (`path`), `bm25` (`content`) ou `hybrid`. |
| `--limit <N>` | `25` | Nombre maximal de résultats renvoyés. |
| `--props <PATH>` | aucun | Propriétés riches en lecture seule : horodatages ISO-8601 UTC, drapeaux, SHA-256 (`<=64 MiB`), aperçu UTF-8 (`2 KiB`) et détection de spoof MIME par octets magiques. |
| `--all-drives` | `false` | Énumère les lecteurs montés sur l'hôte. |
| `--list-archive <PATH>` | aucun | Liste en lecture seule pour `.zip`, `.tar` et `.tar.gz` (zéro extraction ; signale `zip-slip`, chemins absolus, préfixes de lecteur et octets nuls). |
| `--duplicates` | `false` | Détecteur de doublons regroupés par taille ; calcule le SHA-256 en streaming uniquement sur les collisions de taille. |
| `--scan <PATH>` | aucun | Analyse heuristique/signature en Rust pur avec règles de type YARA et badge de statut git (**ne téléverse ni n'exécute jamais les fichiers**). |
| `--check-scanners` | `false` | Vérification de présence en lecture seule des scanners antivirus locaux installés (jamais exécutés). |
| `--json` | `false` | Émet du JSON structuré au lieu de lignes de texte formatées. |

Exemples courants :

```bash
# Hybrid path + BM25 content search inside the current repo
bs local "Cargo.toml" --root . --json

# BM25 content-only search across two approved roots
bs local "SlidingWindowCounter" --allow-local-root ./crates --allow-local-root ./docs --mode bm25

# Fuzzy path lookup
bs local "install_mcp" --root ./crates --mode fuzzy --limit 10

# Search local AI coding session logs across supported providers
bs local "mcp_mode" --sessions --json

# Watch approved roots for live file changes (JSONL events)
bs local --watch --root ./crates --json
```

### Appel d'outil MCP et sortie

Nom de l'outil : `local` (disponible en `bs_run` (1-tool MCP, `53` actions), `bs_run` (1-tool MCP, `53` actions) ou ``bs_run` --tools local`). Il utilise la liste `allow_local_roots` de `config.toml`.

Exemple de requête `tools/call` :

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "local",
    "arguments": {
      "query": "SlidingWindowCounter",
      "mode": "hybrid",
      "limit": 5
    }
  }
}
```

Exemple de structure JSON (issue de `bs local --json`) :

```json
{
  "path_hits": [
    {
      "path": "./crates/bs-mcp/src/http.rs",
      "score": 82
    }
  ],
  "content_hits": [
    {
      "path": "./crates/bs-mcp/src/http.rs",
      "score": 6.42,
      "snippet": "pub struct SlidingWindowCounter",
      "modified_unix": 1734758400
    }
  ],
  "warnings": []
}
```

### Interrupteurs `config.toml`

Par défaut, les valeurs `features.local.*` sont à `false` pour respecter le principe du moindre privilège et la confidentialité :

```toml
allow_local_roots = []

[features.local]
enabled = false
watch = false
ai_sessions = false
```

Mettez-les à jour avec `bs config set` :

```bash
bs config set allow_local_roots "/path/to/repo"
bs config set features.local.enabled true
bs config set features.local.watch true
bs config set features.local.ai_sessions true
```

### Cache, bornes et règles de sécurité

- **Racines fail-closed :** Si `allow_local_roots` est vide et qu'aucun `--allow-local-root` / `--root` / `--path` n'est fourni, `SecurityPolicy` rejette la recherche générale avec `RootNotAllowed`.
- **Liste noire de chemins sensibles :** Bloque inconditionnellement les composants `.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure` ; les fichiers exacts `.netrc`, `.npmrc`, `.pypirc`, `.htpasswd`, `credentials`, `credentials.json`, `secrets.json`, `secrets.yaml`, `secrets.yml`, `id_rsa`, `id_ed25519`, `id_ecdsa`, `id_dsa`, `authorized_keys`, `known_hosts` ; et les extensions `.pem`, `.key`, `.p12`, `.pfx`, `.kdbx`.
- **Protection contre l'évasion par lien symbolique :** Canonicalise les chemins avant les vérifications de confinement et normalise la casse des lettres de lecteur Windows, les préfixes verbatim (`\\?\`) et UNC.
- **Bornes d'indexation :** Tantivy BM25 ignore les fichiers binaires et plafonne les fichiers indexés à `2 MiB` (`DEFAULT_MAX_INDEX_FILE_BYTES`). La longueur de requête est limitée à `2,048` caractères.
- **Bornes des journaux de sessions :** `--sessions` parcourt jusqu'à `20,000` fichiers, profondeur maximale `12` et `8 MiB` par fichier, en conservant jusqu'à `500` avertissements non bloquants.
- **Exemple d'erreur autoréparatrice :** Lancer `bs local` sans requête, `--sessions` ni `--watch` renvoie une erreur corrective claire :

```text
Error: bs local requires <query> or --sessions / --watch
```

### Limites honnêtes sans clé

- `bs local` fonctionne à 100 % en local sans aucune clé API ni appel réseau.
- Il n'effectue pas d'OCR sur les PDF scannés ou les images sauf si un backend externe optionnel `local_ai` est explicitement configuré (`local_ai.tier` est sur `off` par défaut).
- Les fichiers binaires, les fichiers de plus de `2 MiB` et les fichiers cachés sensibles sont ignorés plutôt qu'indexés.

### FAQ

**`bs local` analyse-t-il tout mon dossier personnel par défaut ?**
Non. `features.local.enabled` est à `false` et `allow_local_roots` est vide par défaut ; vous devez explicitement passer `--root` / `--allow-local-root` ou enregistrer des racines dans `config.toml`.

**Quels assistants de code IA `--sessions` recherche-t-il ?**
<!-- sanitize:comparison-start -->
Il découvre les journaux locaux de Claude Code (`~/.claude/projects`), Claude Desktop, OpenAI Codex (`~/.codex/sessions`), Cursor, Antigravity (`~/.gemini/antigravity/brain`), Pi, Prime Agent, Google AI Studio et Gemini CLI.
<!-- sanitize:comparison-end -->

**Puis-je exécuter `bs local` dans MCP ?**
Oui, mais uniquement après avoir ajouté les répertoires autorisés dans `allow_local_roots` de `config.toml` et activé l'outil `local` en mode `full`, `discover` ou `custom`.

## Intelligence de fichiers en lecture seule (`bs find` / `bs files`)

En plus de la recherche fuzzy/BM25, de `--watch` et de `--sessions`, `bs-local::intel` fournit une intelligence de fichiers **100 % en lecture seule** sans aucune action destructive silencieuse :

- **Propriétés riches (`--props`) :** Horodatages (ISO-8601 UTC), drapeaux de fichier, SHA-256 en streaming (limité à `64 MiB`), aperçu UTF-8 (`2 KiB`) et **détection de spoof MIME par octets magiques** (`check_extension_spoof` signale les exécutables PE/ELF/scripts déguisés).
- **Énumération multi-lecteurs (`--all-drives`) :** Liste les lecteurs montés sur l'hôte.
- **Exploration d'archive comme dossier (`--list-archive`) :** Liste en lecture seule pour `.zip`, `.tar` et `.tar.gz` (zéro extraction disque ; signale `zip-slip`, chemins absolus, préfixes de lecteur Windows et octets nuls).
- **Détecteur de doublons (`--duplicates`) :** Regroupement par taille d'abord, puis SHA-256 en streaming uniquement sur les collisions de taille.
- **Analyse locale des menaces et signatures (`--scan` et `--check-scanners`) :** Scanner Rust pur avec règles personnalisées de type YARA, badges de statut git et vérification de présence en lecture seule des scanners AV locaux installés (**ne téléverse ni n'exécute jamais automatiquement les fichiers**).
- **Garde de sécurité :** Toute future action modificatrice exige un `FileActionPlan` explicite + une double confirmation `ActionConfirmToken`.

```bash
# Inspect file metadata, SHA-256, and magic-byte MIME spoof check
bs local --props ./suspicious.pdf --json

# List mounted drives (read-only)
bs local --all-drives --json

# Inspect an archive without extracting to disk
bs local --list-archive ./bundle.tar.gz

# Find duplicate files under an approved root
bs local --duplicates --root ./docs --json

# Pure-Rust heuristic / YARA-like scan + check installed local AV binaries
bs local --scan ./download.bin --json
bs local --check-scanners
```

Retour à l'[Index de la documentation](../../../docs/README.md).

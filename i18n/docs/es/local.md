# Búsqueda de Archivos Locales, Inteligencia de Solo Lectura y Sesiones de IA (`bs local`)

`bs local` (alias `bs find` / `bs files`) busca archivos locales del proyecto por ruta difusa, contenido BM25 de Tantivy o ranking híbrido, vigila directorios aprobados en busca de eventos en vivo, consulta registros locales de sesiones de programación con IA en nueve proveedores y ofrece **inteligencia de archivos 100% de solo lectura** (`--props`, `--all-drives`, `--list-archive`, `--duplicates`, `--scan`, `--check-scanners`). Aplica una lista blanca `allow_local_roots` de fallo cerrado y bloquea rutas sensibles como `.git`, `.ssh`, `.env*` y archivos de credenciales.

## Parte 1 — Resumen de producto

Encontrar una nota específica, una clave de configuración, un ejecutable disfrazado o una sesión de depuración olvidada en una estación de trabajo ocupada no debería requerir indexar tu carpeta personal en un servicio en la nube ni ejecutar un demonio pesado en segundo plano. Desarrolladores e investigadores pierden tiempo saltando entre buscadores del editor, greps en terminal, visores de archivos comprimidos e historiales dispersos de chats con IA.

`bs local` es un escáner local de solo lectura de inteligencia de archivos, suplantación MIME y duplicados empaquetado en un único binario Rust sin claves. Por defecto, el acceso local está apagado y en **fallo cerrado** en `config.toml` hasta que apruebes directorios explícitamente con `--allow-local-root` (o `--root` / `--path`) o en tu archivo de configuración. Una vez aprobado, combina coincidencia rápida de rutas, ranking de contenido BM25, inspección de archivos comprimidos sin extraerlos a disco, detección de duplicados SHA-256 y escaneo de amenazas en Rust puro — con cero acciones destructivas silenciosas.

Reemplaza indexadores de escritorio dispersos, tuberías improvisadas de `find`/`grep` y la búsqueda manual en carpetas ocultas de sesiones JSONL cuando quieres recordar qué intentó un asistente de IA la semana pasada.

## Parte 2 — Referencia técnica

### Diagrama de arquitectura

```mermaid
flowchart LR
    A["bs local / find / files (CLI / MCP)"] --> B{"Submodo"}
    B -- "--sessions" --> C["Descubrimiento de sesiones (9 proveedores)"]
    C --> D["Filtro de rutas sensibles"]
    D --> E["Ranker difuso / fragmentos (<=8 MiB/archivo)"]
    B -- "flags intel" --> INTEL["Intel de solo lectura (bs-local::intel)"]
    INTEL --> IP["--props (SHA-256 + MIME falso)"]
    INTEL --> IA["--all-drives / --list-archive / --duplicates"]
    INTEL --> IS["--scan (tipo YARA + insignia git) / --check-scanners"]
    B -- "search / --watch" --> F["SecurityPolicy (allow_local_roots fallo cerrado)"]
    F --> G{"¿Denegado (.git/.ssh/keys)?"}
    G -- Sí --> H["LocalError::SensitivePathDenied"]
    G -- No --> I{"¿--watch?"}
    I -- Sí --> J["LocalWatcher (eventos en vivo)"]
    I -- No --> K["Difuso / Tantivy BM25 / Híbrido"]
    E --> O["Salida texto o JSON"]
    IP --> O
    IA --> O
    IS --> O
    J --> O
    K --> O
```

### Sintaxis exacta de CLI y flags

```text
bs local [OPTIONS] [QUERY]
```

| Flag / Arg | Predeterminado | Descripción |
| --- | --- | --- |
| `[QUERY]` | requerido salvo `--watch` o `--sessions` | Cadena de consulta de búsqueda. |
| `--sessions` | `false` | Busca en registros locales de sesiones de IA (`claude`, `claude-desktop`, `codex`, `cursor`, `antigravity`, `pi`, `prime-agent`, `aistudio`, `gemini-cli`). |
| `--allow-local-root <PATH>` | `config.toml` | Directorio raíz permitido repetible (alias: `--root`, `--path`). |
| `--watch` | `false` | Transmite eventos del sistema de archivos en vivo desde las raíces permitidas hasta `Ctrl+C`. |
| `--mode <MODE>` | `hybrid` | Modo de búsqueda: `fuzzy` (`path`), `bm25` (`content`) o `hybrid`. |
| `--limit <N>` | `25` | Número máximo de resultados devueltos. |
| `--props <PATH>` | ninguno | Propiedades completas de solo lectura: marcas UTC ISO-8601, flags, SHA-256 (`<=64 MiB`), vista previa UTF-8 (`2 KiB`) y detección de MIME falso por bytes mágicos. |
| `--all-drives` | `false` | Enumera las unidades montadas en el equipo. |
| `--list-archive <PATH>` | ninguno | Listado de solo lectura de archivos `.zip`, `.tar` y `.tar.gz` (cero extracción; marca `zip-slip`, rutas absolutas, prefijos de unidad y bytes nulos). |
| `--duplicates` | `false` | Buscador de duplicados agrupado por tamaño; calcula SHA-256 en streaming solo en colisiones de tamaño. |
| `--scan <PATH>` | ninguno | Escaneo heurístico/de firmas en Rust puro con reglas tipo YARA e insignia de estado git (**nunca sube ni ejecuta archivos**). |
| `--check-scanners` | `false` | Comprobación de solo lectura de existencia de antivirus locales instalados (nunca los ejecuta). |
| `--json` | `false` | Emite JSON estructurado en lugar de líneas de texto formateadas. |

Ejemplos comunes:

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

### Llamada a herramienta MCP y salida

Nombre de la herramienta: `local` (disponible en `bs_run` (1-tool MCP, `53` actions), `bs_run` (1-tool MCP, `53` actions) o ``bs_run` --tools local`). Usa la lista `allow_local_roots` de `config.toml`.

Ejemplo de solicitud `tools/call`:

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

Estructura de salida JSON de ejemplo (de `bs local --json`):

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

### Interruptores de `config.toml`

Por defecto, los valores de `features.local.*` están en `false` por principio de mínimo privilegio y privacidad:

```toml
allow_local_roots = []

[features.local]
enabled = false
watch = false
ai_sessions = false
```

Actualízalos con `bs config set`:

```bash
bs config set allow_local_roots "/path/to/repo"
bs config set features.local.enabled true
bs config set features.local.watch true
bs config set features.local.ai_sessions true
```

### Caché, límites y reglas de seguridad

- **Raíces de fallo cerrado:** si `allow_local_roots` está vacío y no se pasa `--allow-local-root` / `--root` / `--path`, `SecurityPolicy` rechaza la búsqueda general de archivos con `RootNotAllowed`.
- **Lista negra de rutas sensibles:** bloquea incondicionalmente componentes de directorio `.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure`; nombres exactos `.netrc`, `.npmrc`, `.pypirc`, `.htpasswd`, `credentials`, `credentials.json`, `secrets.json`, `secrets.yaml`, `secrets.yml`, `id_rsa`, `id_ed25519`, `id_ecdsa`, `id_dsa`, `authorized_keys`, `known_hosts`; y extensiones `.pem`, `.key`, `.p12`, `.pfx`, `.kdbx`.
- **Protección contra escape por symlink:** canonicaliza las rutas antes de comprobar contención y normaliza mayúsculas/minúsculas de letras de unidad en Windows, prefijos literales (`\\?\`) y rutas UNC.
- **Límites de indexación:** Tantivy BM25 omite archivos binarios y limita los archivos indexados a `2 MiB` (`DEFAULT_MAX_INDEX_FILE_BYTES`). La longitud de la consulta está limitada a `2,048` caracteres.
- **Límites de registros de sesión:** `--sessions` escanea hasta `20,000` archivos, profundidad máxima de directorio `12` y `8 MiB` por archivo, conservando hasta `500` advertencias no fatales.
- **Ejemplo de error autorreparable:** ejecutar `bs local` sin consulta, `--sessions` o `--watch` devuelve un error correctivo claro:

```text
Error: bs local requires <query> or --sessions / --watch
```

### Límites honestos sin claves

- `bs local` se ejecuta 100% localmente con cero claves API y cero llamadas de red.
- No realiza OCR sobre PDFs escaneados ni imágenes salvo que se configure explícitamente un backend externo opcional `local_ai` (`local_ai.tier` está por defecto en `off`).
- Los archivos binarios, archivos mayores a `2 MiB` y archivos ocultos sensibles se omiten en lugar de indexarse.

### Preguntas frecuentes

**¿`bs local` escanea toda mi carpeta personal por defecto?**
No. `features.local.enabled` está en `false` por defecto y `allow_local_roots` está vacío, así que debes pasar explícitamente `--root` / `--allow-local-root` o guardar raíces en `config.toml`.

**¿En qué asistentes de programación con IA busca `--sessions`?**
<!-- sanitize:comparison-start -->
Descubre registros locales de Claude Code (`~/.claude/projects`), Claude Desktop, OpenAI Codex (`~/.codex/sessions`), Cursor, Antigravity (`~/.gemini/antigravity/brain`), Pi, Prime Agent, Google AI Studio y Gemini CLI.
<!-- sanitize:comparison-end -->

**¿Puedo ejecutar `bs local` dentro de MCP?**
Sí, pero solo después de añadir directorios permitidos a `allow_local_roots` en `config.toml` y habilitar la herramienta `local` en modo `full`, `discover` o `custom`.

## Inteligencia de archivos de solo lectura (`bs find` / `bs files`)

Además de la búsqueda difusa/BM25, `--watch` y `--sessions`, `bs-local::intel` ofrece inteligencia de archivos **100% de solo lectura** con cero acciones destructivas silenciosas:

- **Propiedades detalladas (`--props`):** marcas de tiempo (ISO-8601 UTC), atributos de archivo, SHA-256 en streaming (limitado a `64 MiB`), vista previa rápida UTF-8 (`2 KiB`) y **detección de MIME falso por bytes mágicos** (`check_extension_spoof` señala ejecutables PE/ELF/script disfrazados).
- **Enumeración de unidades (`--all-drives`):** lista las unidades montadas en el equipo.
- **Listado de archivos comprimidos como carpetas (`--list-archive`):** listado de solo lectura para `.zip`, `.tar` y `.tar.gz` (cero extracción en disco; detecta `zip-slip`, rutas absolutas, prefijos de unidad de Windows y bytes nulos).
- **Buscador de duplicados (`--duplicates`):** primero agrupa por tamaño y calcula SHA-256 en streaming solo ante colisiones de tamaño.
- **Escaneo local de amenazas y firmas (`--scan` y `--check-scanners`):** escáner heurístico/de firmas en Rust puro con reglas tipo YARA, insignias de estado git y comprobación de solo lectura de antivirus locales instalados (**nunca sube ni autoejecuta archivos**).
- **Compuerta de seguridad:** cualquier acción futura que modifique archivos requiere un `FileActionPlan` explícito + un `ActionConfirmToken` de doble confirmación.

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

Volver al [Índice de Documentación](README.md).

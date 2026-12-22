# Beast Search `search` y `search-batch`: Metabúsqueda Web sin Claves

`bs search` ejecuta una consulta de metabúsqueda concurrente en motores de búsqueda públicos y devuelve títulos, URLs y fragmentos deduplicados sin requerir claves API. `bs search-batch` ejecuta hasta cinco consultas en secuencia y devuelve resultados deduplicados por consulta en una sola llamada.

## Parte 1 — Resumen de producto

Encontrar enlaces web confiables desde una terminal o dentro de un asistente de IA suele implicar registrarse en una API de búsqueda de pago, vigilar cuotas mensuales y rotar credenciales. Cuando un solo motor limita solicitudes o devuelve pocos resultados, los scripts fallan y los flujos de agentes se detienen.

`bs search` es un servidor MCP y CLI de búsqueda web de código abierto construido en torno al acceso sin claves API en un solo binario de Rust (`26.647 MiB`, `54.16 ms` de inicio en caliente). Haces una pregunta una vez y Beast Search consulta múltiples motores públicos en paralelo, deduplica URLs repetidas y devuelve texto compacto o JSON estructurado. En los benchmarks en vivo de `v0.2.0` (`bs bench --search`), alcanzó **`29 / 30` (`96.67%`)** de precisión en dominios autorizados con `0.7565 s` de latencia mediana y `20.57 MiB` de RSS.

Desarrolladores, investigadores y agentes de IA usan `bs search` para respaldar sus respuestas con páginas web actuales antes de descargar el contenido completo con `bs fetch`. Cuando necesitas explorar varios ángulos relacionados a la vez, `bs search-batch` ejecuta hasta cinco consultas en un solo comando para ahorrar viajes de ida y vuelta. Reemplaza envoltorios de búsqueda de un solo proveedor para consultas técnicas diarias, descubrimiento de documentación y automatización ligera bajo `AGPL-3.0-only` (con doble licencia comercial disponible mediante `CLA.md`).

## Parte 2 — Referencia técnica

### Diagrama de arquitectura

```mermaid
flowchart LR
    Q["Consulta / Consultas (1..=5)"] --> CLI["bs search / search-batch"]
    Q --> MCP["Herramienta MCP: search / search_batch"]
    CLI --> ENG["MetaSearchEngine (motores concurrentes)"]
    MCP --> ENG
    ENG --> COOLDOWN["Enfriamiento y guardia de reintentos por motor"]
    COOLDOWN --> DEDUP["Deduplicación y ranking RRF"]
    DEDUP --> FMT["Texto (fragmentos de 500 chars) o JSON"]
```

### Sintaxis de CLI y flags

`bs search`:

```bash
bs search <QUERY> [--limit <1..=20>] [--json]
```

| Flag | Predeterminado | Descripción |
| --- | --- | --- |
| `<QUERY>` | requerido | Cadena de consulta de búsqueda. |
| `--limit <N>` | `8` | Número máximo de resultados (`1..=20`). |
| `--json` | `false` | Emite JSON estructurado en lugar de texto plano. |

`bs search-batch`:

```bash
bs search-batch <QUERY_1> [QUERY_2 ... QUERY_5] [--limit <1..=20>] [--json]
```

| Flag | Predeterminado | Descripción |
| --- | --- | --- |
| `<QUERIES>` | requerido | De una a cinco consultas de búsqueda (`1..=5`). |
| `--limit <N>` | `8` | Número máximo de resultados por consulta (`1..=20`). |
| `--json` | `false` | Emite JSON estructurado en lugar de texto plano. |

Los flags globales de compactación (`--text-only`, `--max-chars`, `--budget-tokens`) también aplican a la salida de texto plano.

### Formas de entrada

- Palabras clave estándar: `bs search "tokio select cancel safety"`
- Alcance por dominio con sintaxis estándar: `bs search "async trait site:docs.rs"`
- Parámetro MCP `scope`: cuando `scope` parece un nombre de host (por ejemplo `docs.rs`), Beast Search añade automáticamente `site:docs.rs` a la consulta.
- La sintaxis de bangs no soportada (`!!`) se rechaza de forma temprana con un error claro en lugar de enviar consultas rotas.

### Herramientas MCP y ejemplos JSON

`search` está habilitada en todos los modos MCP (`lean`, `discover`, `full`, `custom`). `search_batch` está disponible en los modos `full`, `discover`, o cuando se lista en modo `custom`.

Llamada a `search`:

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

Salida de ejemplo (texto plano devuelto por la herramienta MCP):

```text
1. clap - Rust
   https://docs.rs/clap/latest/clap/
   A simple to use, efficient, and full-featured Command Line Argument Parser.

2. Subcommand in clap - Rust
   https://docs.rs/clap/latest/clap/trait.Subcommand.html
   Parse a sub-command into a user-defined enum.
```

Llamada a `search_batch`:

```json
{
  "name": "search_batch",
  "arguments": {
    "queries": ["rust serde_json value", "rust toml crate docs"],
    "limit": 5
  }
}
```

### Interruptores de `config.toml`

```toml
[features.search]
enabled = true      # Enable bs search
batch = true        # Enable bs search-batch
safe_search = false # Prefer safe-search filtering when supported by engines
```

Actualizar vía CLI:

```bash
bs config set features.search.safe_search true
```

### Caché, límites de tasa y errores autorreparables

- Las consultas están acotadas a `1..=20` resultados (`DEFAULT_LIMIT = 8`, `MAX_LIMIT = 20`), y `search_batch` acepta como máximo `5` consultas por llamada (`MAX_BATCH_QUERIES = 5`).
- Los fragmentos se contraen y truncan a `500` caracteres (`MAX_SNIPPET = 500`) para mantener salidas predecibles en ventanas de contexto de IA.
- Si un motor falla, los demás continúan; si todos los motores devuelven vacío, Beast Search informa cuáles fallaron y por qué.

Ejemplo de envoltorio de error autorreparable (`--json`):

```json
{
  "error": "empty search query",
  "why": "search requires a non-empty query string.",
  "suggestion": "Pass a keyword or phrase after `bs search`.",
  "example": "bs search \"rust async runtime\" --limit 5"
}
```

### Límites honestos sin claves

Como `bs search` consulta endpoints públicos sin claves API, los motores individuales pueden limitar ocasionalmente IPs compartidas o devolver cero resultados para consultas demasiado estrictas. Usa `bs search-batch` con moderación (hasta 5 consultas) y combínalo con `bs fetch` para leer páginas autorizadas directamente.

### Preguntas frecuentes

**¿`bs search` necesita una clave API de Google, Bing o Brave?**
No. Consulta motores públicos en paralelo con cero claves API ni pasos de registro.

**¿Cuántas consultas puedo ejecutar en `bs search-batch`?**
Hasta 5 consultas por comando, con 1 a 20 resultados devueltos por consulta.

**¿Cómo restrinjo los resultados a un solo sitio web?**
Usa `site:example.com` en tu consulta CLI, o pasa `"scope": "example.com"` en la herramienta MCP `search`.

Volver al [Índice de Documentación](README.md).

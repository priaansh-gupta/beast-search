# Beast Search `fetch`: Descargador Sigiloso de Páginas Web a Markdown

`bs fetch` descarga una página web con suplantación TLS similar a la de un navegador, ejecuta resolución sin conexión de desafíos de bots mediante QuickJS cuando es necesario y convierte HTML en Markdown limpio, texto plano o HTML sin procesar. Funciona localmente en un solo binario sin instalar Chromium headless.

## Parte 1 — Resumen de producto

Leer una página web moderna desde un cliente HTTP simple falla constantemente. Los sitios devuelven pantallas de verificación antibots, envuelven los artículos en menús de navegación o te obligan a levantar un pesado navegador headless solo para leer unos pocos párrafos de documentación.

`bs fetch` es una alternativa ligera a los navegadores headless con suplantación TLS nativa en Rust. Empaquetado en un único binario de `26.647 MiB` (`54.16 ms` de inicio en caliente), negocia respuestas en Markdown cuando los servidores lo admiten, poda menús y relleno, y ejecuta comprobaciones de JavaScript compatibles sin conexión en un entorno QuickJS aislado. En benchmarks en vivo de `v0.2.0` (`bs bench --bots`), superó **`44 / 61` (`72.13%`)** de sitios protegidos contra bots con `1.4579 s` de latencia mediana y `41.42 MiB` de RSS.

Escritores, ingenieros y agentes de IA lo usan para extraer Markdown limpio de documentación, blogs y foros públicos sin instalar Chromium ni pagar por página en servicios en la nube. Para páginas escaneadas o ricas en imágenes, es posible conectar hooks sidecar opcionales de OCR y visión con IA local (`compact_extract`, `ocr_mobile`, `vision_model`), estrictamente desactivados por defecto, sin pesos empaquetados y con respaldo automático en Rust puro.

## Parte 2 — Referencia técnica

### Diagrama de arquitectura

```mermaid
flowchart LR
    URL["URL objetivo (http / https)"] --> SSRF["Guardia SSRF (bs-core)"]
    SSRF --> TLS["Fetch TLS sigiloso (safari/chrome/firefox/edge)"]
    TLS --> CHK{"¿Desafío antibots?"}
    CHK -- "Sí" --> QJS["Solucionador QuickJS sin conexión (bs-challenge)"]
    CHK -- "No" --> EXT["bs-extract (HTML a md/text/html)"]
    QJS --> EXT
    EXT --> AI{"¿Sidecar local_ai opcional?"}
    AI -- "Apagado (defecto) / ausente" --> CACHE["PageCache (16 páginas, 4 MiB, TTL 5m)"]
    AI -- "Configurado" --> SC["compact_extract / ocr_mobile / vision_model"]
    SC --> CACHE
    CACHE --> OUT["Salida en bloques (40,000 chars/bloque)"]
```

### Sintaxis de CLI y flags

```bash
bs fetch <URL> [--format <md|text|html>] [-s|--css <SELECTOR>] \
  [--impersonate <safari|chrome|firefox|edge|random|none>] \
  [--no-fallbacks] [--no-challenges] [--timeout <MS>] \
  [--raw] [--outline] [--no-links] [--json]
```

| Flag | Predeterminado | Descripción |
| --- | --- | --- |
| `<URL>` | requerido | URL objetivo `http://` o `https://`. |
| `--format <FMT>` | `md` | Formato de salida (`md`, `markdown`, `text` o `html`). |
| `-s`, `--css <SEL>` | ninguno | Selector CSS opcional para extraer elementos coincidentes. |
| `--impersonate <PROF>` | `safari` | Perfil de suplantación TLS de navegador (`safari`, `chrome`, `firefox`, `edge`, `random`, `none`). |
| `--no-fallbacks` | `false` | Desactiva los user-agents alternativos de vista previa de enlaces cuando se bloquea. |
| `--no-challenges` | `false` | Desactiva la resolución sin conexión de desafíos antibots con QuickJS. |
| `--timeout <MS>` | `30000` | Tiempo máximo total de espera en milisegundos. |
| `--raw` | `false` | Desactiva la negociación Markdown y la poda de contenido. |
| `--outline` | `false` | Antepone un esquema de encabezados H1-H3 con desplazamientos de caracteres. |
| `--no-links` | `false` | Elimina los destinos de hipervínculos manteniendo el texto del enlace. |
| `--json` | `false` | Emite JSON estructurado en lugar de texto formateado. |

### Formas de entrada

- URLs completas HTTP/HTTPS: `bs fetch https://example.com/docs`
- Extracción dirigida con CSS: `bs fetch https://example.com -s "article main"`
- Navegación de páginas largas en MCP: pasa `offset` desde el final del bloque anterior para leer la siguiente porción de `40,000` caracteres desde la caché sin volver a descargar.

### Herramienta MCP y ejemplo JSON

`fetch` está disponible en los modos MCP `lean`, `discover`, `full` y `custom`. En modo `lean`, solo se exponen `url` y `offset` salvo que se active `--extended-params` (que añade `format` y `css_selector`). En los modos `full` y `custom`, también se exponen `raw`, `outline`, `no_links` y `max_chars`.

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

Salida de ejemplo:

```markdown
# Example Guide
Source: https://example.com/guide

## Outline
- H1 Example Guide (offset 0)
- H2 Installation (offset 142)

## Installation
Install the single binary and run `bs --help`.
```

### Interruptores de `config.toml`

```toml
[features.fetch]
enabled = true            # Enable bs fetch
extract = true            # Enable bs extract
map = true                # Enable bs map
crawl = true              # Enable bs crawl
offline_challenges = true # Enable offline QuickJS challenge solving
```

### Caché, límites de tasa y errores autorreparables

- `fetch` en MCP guarda las páginas extraídas en una caché LRU en memoria limitada por bytes (`KEPT_PAGES = 16`, `MAX_CACHE_BYTES = 4 MiB`, `PAGE_TTL = 5 minutes`).
- Las claves de caché incluyen `url`, `format`, `outline`, `prune`, `no_links` y `max_chars`. Las solicitudes con `css_selector` omiten la caché.
- Las respuestas se devuelven en bloques de hasta `40,000` caracteres (`PAGE_CHARACTERS = 40_000`) con un puntero `offset` para continuar.
- La ejecución concurrente de herramientas MCP está limitada a 4 invocaciones simultáneas (`WORK_CONCURRENCY = 4`).

Ejemplo de envoltorio de error autorreparable (`--json`):

```json
{
  "error": "unsupported --impersonate 'opera'",
  "why": "The requested TLS impersonation profile is not recognized.",
  "suggestion": "Choose one of: safari, chrome, firefox, edge, random, none.",
  "example": "bs fetch https://example.com --impersonate chrome"
}
```

### Hooks sidecar opcionales de IA local (`Vision, OCR & Embeddings`)

`bs-core` incluye hooks sidecar en Rust puro y sin C FFI (`local_ai`) para flujos opcionales de **Vision, OCR & Embeddings**:

- **`compact_extract`** — corte escalonado de capas (`low`: 2–4 capas, `medium`: 10–16 capas, `high`: 20 capas) para extracción, embeddings densos y enrutamiento.
- **`ocr_mobile`** — paquete OCR ONNX móvil (u OCR rápido/ligero en `low`).
- **`vision_model`** — OCR visual y descripción de escenas (habilitado en `high`).

La IA local viene por defecto en `tier = "off"`, con **cero pesos de modelo empaquetados**, **cero descargas automáticas** y **cero C FFI**. Si está desactivada o falta un binario sidecar configurado, Beast Search devuelve `LocalAiOutcome::Fallback` y continúa sin problemas por la canalización pura de Rust `bs-extract` / `BM25F`. Consulta [Configuración](../../../docs/config.md) para las claves de ajuste.

### Límites honestos sin claves

`bs fetch` no ejecuta aplicaciones web SPA completas en un motor de navegador real, ni elude CAPTCHAs interactivos o inicios de sesión tras muros de pago. Cuando un sitio requiere un entorno DOM completo o una sesión autenticada, pasa un endpoint CDP externo opcional en MCP (`bs mcp --cdp-url ws://...`) o exporta cookies explícitamente donde esté soportado.

### Preguntas frecuentes

**¿`bs fetch` instala Chromium o Playwright?**
No. Utiliza suplantación TLS nativa en Rust y un solucionador QuickJS de desafíos integrado sin conexión.

**¿Cómo leo una página web muy larga en MCP sin saturar el contexto?**
Llama a `fetch` con `offset: 0`. Cada respuesta se limita a 40,000 caracteres y te entrega el siguiente `offset` para leer desde la caché LRU de 5 minutos.

**¿Qué cambia `--raw`?**
Omite la negociación de contenido Markdown y la poda heurística de contenido, devolviendo la salida de extracción sin podar.

Volver al [Índice de Documentación](README.md).

# Servidor MCP de Beast Search (`bs mcp`)

`bs mcp` expone Beast Search como servidor Model Context Protocol (MCP) sobre `stdio` (predeterminado) o Streamable HTTP (`/mcp`). Admite cuatro modos de exposición (`lean`, `discover`, `full` y `custom`) sobre **41 herramientas** para que los asistentes de código se mantengan dentro de presupuestos de contexto ajustados sin perder acceso a ninguna capacidad web, de desarrollo, de investigación o local.

## Parte 1 — Resumen de producto

El exceso de esquemas de herramientas MCP es una de las formas más rápidas de agotar la ventana de contexto de un asistente de IA: volcar decenas de esquemas JSON extensos en cada turno cuesta miles de tokens antes de que el usuario haga una sola pregunta. Los equipos terminan desactivando herramientas útiles solo para dejar espacio al código.

`bs mcp` resuelve la saturación de contexto con cuatro niveles limpios de exposición dentro de un único binario Rust de `26.647 MiB` (`54.16 ms` de inicio en caliente, `0` bloques `unsafe`, `0` CVEs):

- **`discover` (2 herramientas enrutadoras — `search_tools` + `call_tool`):** `1,022` chars RPC (`941` JSON de herramientas, `~235` tokens) — **`-96.3%`** frente a `full`. Meta-enrutador de descubrimiento dinámico sobre las 41 herramientas.
- **`lean` (2 herramientas principales — `search` + `fetch`):** `1,033` chars RPC (`989` JSON de herramientas, `~247` tokens).
- **`full --compact-schemas` (41 herramientas):** `12,952` chars RPC (`12,871` JSON de herramientas, `~3,218` tokens) — **`-49.7%`** frente a `full`.
- **`full` (41 herramientas):** `25,680` chars RPC (`25,599` JSON de herramientas, `~6,400` tokens base).

Para desarrolladores, equipos y ejecutores de agentes autoalojados, reemplaza puentes de API en la nube de múltiples contenedores por un único servidor MCP local con respuestas `ErrorEnvelope` autorreparables y truncamiento automático con archivo de volcado para salidas de gran tamaño.

## Parte 2 — Referencia técnica

### Diagrama de arquitectura

```mermaid
flowchart LR
    A["Host MCP (IDE / Agente)"] --> B{"Transporte"}
    B -- "stdio (defecto)" --> C["serve_stdio"]
    B -- "--http (/mcp)" --> D["serve_http (axum)"]
    D --> E["Auth / Host / Origin + Límite de tasa (120/60s)"]
    C --> F["McpServer (4 modos de exposición)"]
    E --> F
    F -- "lean (1,033 chars)" --> G["search + fetch"]
    F -- "discover (1,022 chars, -96.3%)" --> H["search_tools + call_tool"]
    F -- "full (41 herramientas, 25,680 / 12,952 compacto)" --> I["Todas las herramientas"]
    F -- "custom" --> J["--tools / config.toml"]
    G --> K["Semáforo (4) + PageCache (16 / 4 MiB / TTL 5m)"]
    H --> K
    I --> K
    J --> K
    K --> L["Crates de herramientas + guardia spill-file (<=8 MiB/archivo)"]
    L --> M["ErrorEnvelope autorreparable en error"]
```

### Sintaxis exacta de CLI y flags

```text
bs mcp [OPTIONS]
```

| Flag | Predeterminado | Descripción |
| --- | --- | --- |
| `--http` | `false` | Sirve por Streamable HTTP (`POST /mcp`) en lugar de `stdio`. |
| `--host <HOST>` | `127.0.0.1` | Host de enlace para `--http`. |
| `--port <PORT>` | `8080` | Puerto de enlace para `--http`. |
| `--auth-token <TOKEN>` | env `BEAST_MCP_AUTH_TOKEN` | Token Bearer compartido para `--http`. |
| `--allowed-host <HOST>` | ninguno | Valores permitidos de cabecera `Host` para protección contra DNS rebinding (repetible). |
| `--no-auth` | `false` | Permite `--http` sin autenticación en interfaces no loopback. |
| `--mode <MODE>` | `lean` | Perfil de herramientas: `lean`, `discover`, `full` o `custom`. |
| `--compact-schemas` | `false` | Elimina descripciones extensas y anotaciones de `tools/list` y esquemas de descubrimiento diferido. |
| `--tools <LIST>` | ninguno | Lista separada por comas de herramientas MCP habilitadas (usada con `--mode custom`). |
| `--extended-params` | `false` | Expone `format` y `css_selector` en `fetch` en modo `lean`. |
| `--wrap-untrusted` | `false` | Envuelve respuestas externas no confiables en etiquetas explícitas de frontera contra inyección de prompts. |
| `--no-fallbacks` | `false` | Desactiva user-agents alternativos de vista previa cuando hay bloqueos. |
| `--cdp-url <WS_URL>` | ninguno | Endpoint externo opcional WebSocket CDP de Chromium (`ws://...`). |

Los flags globales de compactación también aplican a `bs mcp`: `--text-only`, `--max-chars <N>` y `--budget-tokens <N>`.

Ejemplos comunes:

```bash
# Default stdio server in lean mode (search + fetch)
bs mcp

# 2-tool progressive-discovery router with compact schemas
bs mcp --mode discover --compact-schemas

# Custom subset over stdio
bs mcp --mode custom --tools search,fetch,docs,pkg,research

# Streamable HTTP with Bearer auth and Host allowlist
BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080
```

### Modos MCP y JSON para copiar y pegar

En modo `discover`, `tools/list` expone únicamente `call_tool` y `search_tools`.

Ejemplo de solicitud `search_tools`:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "search_tools",
    "arguments": {
      "query": "docs",
      "category": "dev",
      "include_schema": true,
      "limit": 5
    }
  }
}
```

Ejemplo de solicitud `call_tool`:

```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "method": "tools/call",
  "params": {
    "name": "call_tool",
    "arguments": {
      "name": "fetch",
      "arguments": {
        "url": "https://example.com"
      }
    }
  }
}
```

Fragmento manual estándar de configuración `mcpServers`:

```json
{
  "mcpServers": {
    "beast-search": {
      "command": "/usr/local/bin/bs",
      "args": ["mcp", "--mode", "discover"]
    }
  }
}
```

### Interruptores de `config.toml`

Cuando se ejecuta `--mode custom` sin `--tools`, `bs mcp` carga `enabled_tools` desde `config.toml`. También lee `allow_local_roots` para la herramienta `local`.

```toml
mcp_mode = "lean"
enabled_tools = ["search", "fetch"]
allow_local_roots = []
```

### Caché, límites de tasa y reglas de seguridad

- **PageCache (`bs-mcp`):** Caché LRU en memoria indexada por `(url, format, outline, prune, no_links, max_chars)`. Conserva hasta `16` páginas (`KEPT_PAGES`), máximo `4 MiB` en total (`MAX_CACHE_BYTES`), con TTL de `5 minutos` (`PAGE_TTL = 300s`).
- **Paginación de `fetch`:** Devuelve hasta `40,000` caracteres por bloque de `fetch` (`PAGE_CHARACTERS`). Pasa `offset` para paginar.
- **Concurrencia:** Limitada a `4` invocaciones simultáneas de herramientas (`WORK_CONCURRENCY`).
- **Límites del transporte HTTP (`--http`):** `POST /mcp` limita los cuerpos de solicitud a `1 MiB` (`MAX_BODY`), aplica un limitador de ventana deslizante de `120` solicitudes por `60` segundos por IP cliente, valida las cabeceras `Origin` y `Host` contra DNS rebinding y exige autenticación Bearer en interfaces no loopback salvo que se pase explícitamente `--no-auth`.
- **Frontera contra inyección de prompts:** Pasa `--wrap-untrusted` para delimitar contenido externo devuelto al modelo.
- **Ejemplo de error autorreparable:** Pasar una URL CDP inválida falla antes de iniciar el servidor con un error explícito de validación, y llamar a una herramienta desconocida en modo `discover` sugiere consultar `search_tools`.

### Límites honestos sin claves

- No se requieren claves API ni navegadores headless externos para las herramientas principales `search`, `fetch`, `docs`, `research`, `pkg`, `dataset`, `jobs`, `books`, `ui`, `fonts`, `colors`, `apis` y `free`.
- Las fuentes sociales restringidas (como X, LinkedIn, Instagram, TikTok o endpoints limitados de Reddit) devuelven advertencias explícitas en lugar de fallar en silencio con salida vacía.
- `--cdp-url` es opcional y solo se conecta a un navegador ya en ejecución si decides proporcionarlo.

### Preguntas frecuentes

**¿Con qué modo MCP debería empezar?**
Usa `lean` si solo necesitas búsqueda web y descarga con mínimo costo de contexto, o `discover` si quieres alcanzar todos los dominios mediante solo dos herramientas enrutadoras (`search_tools` y `call_tool`).

**¿`--http` requiere autenticación?**
Los enlaces loopback (`127.0.0.1`) funcionan para clientes locales. Para enlaces no loopback, configura `--auth-token` (o `BEAST_MCP_AUTH_TOKEN`); el enlace remoto sin autenticación se rechaza salvo que pases `--no-auth`.

**¿Cómo reduzco el uso de tokens de las definiciones de herramientas?**
Combina `--mode discover` con `--compact-schemas`, que conserva `name`, `inputSchema.type`, `required`, `enum` y tipos de propiedades anidadas mientras elimina prosa extensa y anotaciones.

## Niveles de esquema verificados en `v0.2.0` y autorreparación

| Modo MCP | Herramientas | Chars RPC | JSON de herramientas | Tokens est. | Ahorro frente a `full` |
| --- | --- | --- | --- | --- | --- |
| **`discover`** | `2` (`search_tools`, `call_tool`) | **`1,022`** | `941` | `~235` | **`-96.3%`** |
| **`lean`** | `2` (`search`, `fetch`) | **`1,033`** | `989` | `~247` | — (bajo el límite de `1,100` chars) |
| **`full --compact-schemas`** | **`41`** | **`12,952`** | `12,871` | `~3,218` | **`-49.7%`** |
| **`full`** | **`41`** | **`25,680`** | `25,599` | `~6,400` | base |

- **Guardia de truncamiento con archivo de volcado:** Las salidas demasiado grandes se compactan en el lugar y se guardan en un archivo de volcado local (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`) con la pista `[Truncated — Full output saved: <path>]`.
- **`ErrorEnvelope` autorreparable:** Los errores de herramientas emiten diagnósticos estructurados (`blocked_captcha`, `rate_limited`, `upstream_timeout`, `not_found`, `network_error`, `invalid_query`) con campos `did_you_mean`, `retry_example` y `hint` para que los agentes se corrijan solos en un turno.
- **Aviso de incorporación no bloqueante:** Cuando `first_run_seen == false` y `remind_after_sessions` no está configurado, `mcp` expone un aviso compacto de 4 opciones (Lean predeterminado sin claves, personalizar modo/funciones, nota opcional BYOK solo para redes sociales, recordar más tarde) sin bloquear `stdio` ni pedir claves/OTPs en el chat.

[Índice de Documentación](README.md)

# Ofertas y Cupones (`bs deals`)

**Ofertas y Cupones** (`bs deals`) encuentra ofertas de fuentes verificadas y páginas oficiales de promociones en CheapShark, RSS de OzBargain, RSS de DealNews, URLs directas `/deals`/`/offers`/`/student-discount`/`/sales` y comunidades curadas de ofertas en Reddit — con una **lista negra estricta de granjas SEO de cupones** y procedencia explícita **`VerifiedStatus`** en cada resultado.

Volver al [Índice de Documentación](README.md) · [Compras y Búsqueda de Productos](shop.md) · [Niveles gratuitos y créditos](../../../docs/free.md) · [Comunidades](../../../docs/communities.md) · [Reddit](../../../docs/reddit.md)

## Parte 1 — Resumen de producto

Buscar un código de cupón en línea suele llevarte a una granja de spam SEO que promociona códigos muertos o inventados de "70% de descuento". Hace perder tiempo y erosiona la confianza, sobre todo cuando un agente de IA alucina descuentos en el pago a partir de fragmentos antiguos.

`bs deals` resuelve ese problema con **procedencia estricta y una lista negra explícita de granjas de cupones**. Consulta feeds públicos transparentes (CheapShark para juegos de PC preservando el enlace de atribución obligatorio `cheapshark.com/redirect?dealID=...`, y los feeds RSS de OzBargain y DealNews para descuentos reportados por la comunidad), construye URLs directas oficiales de tiendas (`/deals`, `/offers`, `/student-discount`, `/sales`) y sugiere subreddits relevantes de ofertas. Las granjas SEO de cupones se filtran antes de que los resultados lleguen a tu terminal o al contexto del LLM.

Cada oferta incluye un `VerifiedStatus` explícito (`MerchantOfficial`, `CommunityReported`, `ExpiredReported` o `Unverified`) además de un `DEAL_DISCLAIMER` claro que recuerda a usuarios y agentes que `bs deals` **nunca garantiza la validez al pagar** — verifica siempre el precio final y la aceptación del código en el checkout del comercio.

**Quién usa `bs deals`:**
- **Jugadores de PC y compradores de tecnología** que siguen descuentos activos de CheapShark, OzBargain y DealNews con enlaces de atribución correctos.
- **Estudiantes y compradores ahorradores** que descubren páginas oficiales `/student-discount`, `/deals`, `/offers` y `/sales` sin atravesar granjas de cupones.
- **Agentes de IA** que obtienen feeds estructurados de ofertas con banderas de procedencia explícitas para no prometer descuentos no verificados.

## Parte 2 — Referencia técnica

### Arquitectura (`v0.2.0`)

```mermaid
flowchart LR
    In["Consulta, categoría, región"] --> R["Enrutador Deals<br/>(bs deals / MCP: deals)"]
    R --> CS["API CheapShark<br/>(preserva redirect?dealID=...)"]
    R --> RSS["RSS OzBargain y DealNews<br/>(ofertas comunitarias)"]
    R --> OFF["URLs oficiales de tiendas<br/>(/deals /offers /student-discount /sales)"]
    R --> SUB["Subreddits de ofertas<br/>(deals_subreddits)"]
    CS --> BL["Lista negra de granjas de cupones<br/>(is_blocked_coupon_farm)"]
    RSS --> BL
    OFF --> BL
    BL --> PROV["Procedencia VerifiedStatus +<br/>DEAL_DISCLAIMER"]
    SUB --> PROV
    PROV --> Out["Texto plano o --json"]
```

### Sintaxis de CLI y flags

```text
bs deals [query] [OPTIONS]
```

| Flag | Predeterminado | Propósito |
| :--- | :--- | :--- |
| `[query]` | opcional | Palabra clave, título de juego, tienda o filtro de marca. |
| `--category <cat>` | `general` | Categoría: `general`, `tech`, `games`, `groceries`, `travel`, `student` o `tickets`. |
| `--region <code>` | ninguno | Pista regional opcional (p. ej., `us`, `au`, `uk`, `eu`, `in`). |
| `--limit <n>` | `15` | Número máximo de ofertas a devolver. |
| `--json` | `false` | Emite salida JSON estructurada (`DealsReport`). |

### Garantías de procedencia, atribución y lista negra

- **Enum `VerifiedStatus`:**
  - `MerchantOfficial` — URLs oficiales de ofertas/rebajas/descuento estudiantil del propio comercio.
  - `CommunityReported` — feeds comunitarios como OzBargain RSS, DealNews RSS y CheapShark.
  - `ExpiredReported` — ofertas marcadas como vencidas en los metadatos de origen.
  - `Unverified` — cualquier otra fuente cuyo estado en caja no pueda confirmarse.
- **Lista negra de granjas de cupones (`BLOCKED_COUPON_FARM_DOMAINS` / `is_blocked_coupon_farm`):** elimina granjas SEO de cupones poco confiables y permite explícitamente agregadores comunitarios transparentes (`ozbargain.com.au`, `dealnews.com`).
- **Atribución de CheapShark:** siempre preserva la URL de redirección obligatoria `https://www.cheapshark.com/redirect?dealID=...` (`CHEAPSHARK_REDIRECT_BASE`).
- **Descargo obligatorio (`DEAL_DISCLAIMER`):** cada `DealsReport` incluye un aviso explícito que indica que `bs deals` **nunca garantiza la validez en el checkout**.

### Ejemplos

```bash
# Search PC game deals via CheapShark
bs deals "elden ring" --category games --limit 10 --json

# Browse tech deals with region context
bs deals "nvme ssd" --category tech --region au --limit 10

# Find official student discount and offer pages for a brand
bs deals "github" --category student --json
```

### Herramienta MCP

Nombre de la herramienta: `deals`, disponible en los modos `full` (41 herramientas), `custom` y `discover` (2 herramientas).

**Solicitud:**

```json
{
  "name": "deals",
  "arguments": {
    "query": "nvme ssd",
    "category": "tech",
    "region": "us",
    "limit": 5
  }
}
```

**Respuesta de ejemplo (abreviada):**

```json
{
  "category": "tech",
  "disclaimer": "Deals and promo links are informational only; checkout validity is never guaranteed.",
  "items": [
    {
      "title": "Example NVMe SSD Deal",
      "source": "dealnews",
      "verified_status": "CommunityReported"
    }
  ],
  "subreddits": ["r/buildapcsales", "r/deals"]
}
```

### Interruptores de `config.toml` (personalización)

```toml
[features.deals]
enabled = true
```

```bash
bs config set features.deals.enabled false
```

### Límites de tasa, seguridad y `ErrorEnvelope` autorreparable

- **Feeds públicos respetuosos:** usa endpoints públicos estándar de RSS y JSON de CheapShark sin claves API obligatorias.
- **Protección SSRF:** todas las solicitudes salientes aplican validación SSRF y revalidación de redirecciones.
- **`ErrorEnvelope` autorreparable:** las categorías no soportadas emiten un envoltorio accionable con `hint` y `retry_example`:

```json
{
  "error": "config",
  "message": "Unsupported deals category 'cars'",
  "hint": "Use one of: general, tech, games, groceries, travel, student, tickets.",
  "retry_example": "bs deals \"laptop\" --category tech --limit 10 --json"
}
```

- **Notas BYOK y autenticación:** cero claves API, cuentas o cookies requeridas.

### Límites honestos sin claves

- **Nunca garantiza validez en el checkout:** cada reporte incluye `DEAL_DISCLAIMER` y procedencia `VerifiedStatus` explícita.
- **Sin relleno de granjas SEO de cupones:** los dominios en `BLOCKED_COUPON_FARM_DOMAINS` quedan excluidos.
- **Preserva redirecciones de CheapShark:** los enlaces obligatorios `cheapshark.com/redirect?dealID=...` nunca se recortan ni reescriben.

### Preguntas frecuentes

**¿`bs deals` garantiza que un código de cupón funcione al pagar?**
No. Las ofertas expiran rápido y dependen de la región, la elegibilidad del carrito y el estado de la cuenta. `bs deals` informa la procedencia (`VerifiedStatus`) y nunca garantiza validez en el checkout.

**¿Por qué se permiten OzBargain y DealNews mientras se bloquean las granjas de cupones?**
`ozbargain.com.au` y `dealnews.com` son feeds comunitarios transparentes con señales de caducidad, mientras que las granjas SEO de cupones suelen publicar códigos inventados o expirados.

**¿Cómo maneja `bs deals` los enlaces de CheapShark?**
Preserva literalmente la URL de redirección obligatoria de CheapShark `https://www.cheapshark.com/redirect?dealID=...`.

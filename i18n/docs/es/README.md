# Índice de Documentación de Beast Search (`bs`)

Beast Search (`bs`) es una CLI de Rust y servidor Model Context Protocol (MCP) de un solo binario y sin claves API (`26.647 MiB` de binario de lanzamiento reducido, `54.16 ms` de inicio en caliente mediano, `AGPL-3.0-only`) para búsqueda web, obtención sigilosa de páginas, extracción estructurada, rastreo, investigación, consultas para desarrolladores, OSINT, herramientas de diseño e inteligencia de archivos locales de solo lectura. Cada comando se ejecuta localmente sin claves API obligatorias, sin descargas de navegadores headless y con salida predecible en JSON o Markdown.

## Inicio rápido

Instala o compila `bs`, luego ejecuta una búsqueda o una descarga directamente desde tu terminal:

```bash
# Run a meta-search across concurrent engines
bs search "rust async select" --limit 5

# Fetch a web page as clean Markdown
bs fetch https://example.com --format md

# Register Beast Search with your IDE or AI client (preview first)
bs install-mcp --dry-run
```

Los flags globales de compactación funcionan en cualquier comando para proteger el presupuesto de contexto de los LLM:

| Flag | Propósito |
| --- | --- |
| `--text-only` | Elimina el formato Markdown y los campos redundantes para obtener texto compacto. |
| `--max-chars <N>` | Trunca la salida de texto limpiamente a `N` caracteres (seguro para UTF-8 y bloques de código). |
| `--budget-tokens <N>` | Compacta la salida de texto a aproximadamente `N` tokens (`~4 chars/token`). |

## Cómo encajan las piezas de Beast Search

```mermaid
flowchart LR
    U["CLI de usuario / Cliente IA"] --> CLI["bs CLI (clap)"]
    U --> MCP["bs mcp (stdio / HTTP)"]
    CLI --> CORE["bs-core (fetch TLS + guardia SSRF)"]
    MCP --> CORE
    CORE --> CHAL["bs-challenge (QuickJS-NG sin conexión)"]
    CORE --> EXT["bs-extract (HTML a Markdown)"]
    CORE --> CACHE["PageCache (16 páginas, 4 MiB, TTL 5m)"]
    CLI --> CFG["config.toml (interruptores de funciones)"]
    MCP --> CFG
```

## Las 56 guías de funcionalidades

### Web principal, investigación y configuración (11)

| Comando / Tema | Guía | Resumen |
| --- | --- | --- |
| `bs search` / `bs search-batch` | [search.md](search.md) | Metabúsqueda concurrente sin claves con resultados deduplicados. |
| `bs fetch` | [fetch.md](fetch.md) | Descarga sigilosa TLS (`--preset`) a Markdown, texto o HTML limpio. |
| `bs extract` | [extract.md](../../../docs/extract.md) | Solicitudes HTTP con selector CSS, contenido principal y exportación a archivo. |
| `bs crawl` | [crawl.md](../../../docs/crawl.md) | Rastreo acotado de sitios con reanudación por punto de control `redb`. |
| `bs map` | [map.md](../../../docs/map.md) | Descubrimiento de URL mediante `/llms.txt`, `/robots.txt` y sitemaps. |
| `bs batch` | [batch.md](../../../docs/batch.md) | Flujos DAG concurrentes con encadenamiento de salida `$prev.<id>`. |
| `bs research` | [research.md](research.md) | Enrutador de investigación sin LLM en 4 etapas con citas `[1]..[N]`. |
| `bs docs` | [docs.md](../../../docs/docs.md) | Documentación de librerías en vivo, `--llms`, `--diff` y `--stackoverflow`. |
| `bs config` | [config.md](../../../docs/config.md) | Interruptores persistentes en `config.toml`, Centro de Control y claves con punto. |
| `sources/` y OPML 2.0 | [sources.md](../../../docs/sources.md) | 14 dominios de superposición seguros ante fallos e importaciones OPML 2.0. |
| `bs-sdk` | [sdk.md](../../../docs/sdk.md) | SDK seguro en Rust con constructores tipados, hooks y webhooks seguros frente a SSRF. |

### Desarrollo, auditoría, seguridad y diseño (11)

| Comando | Guía | Resumen |
| --- | --- | --- |
| `bs skill-search` (`skill`) | [skill-search.md](../../../docs/skill-search.md) | Descubrimiento estático de skills de agentes, controles de seguridad y fijación SHA-256. |
| `bs git` | [git.md](../../../docs/git.md) | Inteligencia Git: ingesta multiforja, mapa PageRank `--arch` y ADR `--advise`. |
| `bs pkg` | [pkg.md](../../../docs/pkg.md) | 12 registros, avisos OSV, `--latest`, `--check-manifest`, `--upgrade-plan`. |
| `bs audit` (`seo`) | [audit.md](../../../docs/audit.md) | 125+ reglas SEO/GEO/AEO, `--keywords` de 4 señales sin claves, `--a11y`, `--cro`, PageRank en `redb`. |
| `bs hunter` (`osint`) | [hunter.md](hunter.md) | Búsqueda de identidad: verificación de usuarios, RDAP, subdominios CT, pila tecnológica y feeds IOC. |
| `bs design` | [design.md](../../../docs/design.md) | Extracción de `DESIGN.md`, `--lint`, `--export dtcg\|css\|tailwind`, `--patterns`, `--breakpoints`. |
| `bs ui` | [ui.md](../../../docs/ui.md) | Busca en 150+ librerías UI, 50 temas predefinidos y 23 marcos CRO. |
| `bs fonts` | [fonts.md](../../../docs/fonts.md) | Fuentes y colores: 113 curadas + 1,700+ de Fontsource, `--scale` y `--hygiene`. |
| `bs colors` | [colors.md](../../../docs/colors.md) | Fuentes y colores: WCAG/APCA, extracción PNG `--from-image` (límite `32 MiB`), `--combos`, `--shadcn`. |
| `bs apis` | [apis.md](../../../docs/apis.md) | Busca APIs públicas curadas con sondas HTTP/TLS en vivo mediante `--check`. |
| `bs free` | [free.md](../../../docs/free.md) | Créditos para devs/estudiantes/startups (`CC BY 4.0`), `--stack` y `--compare`. |

### Datos, empleos, redes sociales y descubrimiento (26)

| Comando | Guía | Resumen |
| --- | --- | --- |
| `bs jobs` | [jobs.md](../../../docs/jobs.md) | Búsqueda de empleo en APIs ATS, feeds remotos gratuitos y portales regionales. |
| `bs papers` | [papers.md](../../../docs/papers.md) | Búsqueda académica (arXiv, OpenAlex, Semantic Scholar, Europe PMC) + `--extract`/`--download` legal en acceso abierto. |
| `bs patents` | [patents.md](../../../docs/patents.md) | Búsqueda pública sin claves en Google Patents por palabra clave, cesionario o inventor. |
| `bs academia` | [academia.md](../../../docs/academia.md) | Universidades y becas (`.ics`, `--compare` Wikidata, `--live-dates`, 10 portales de visas estudiantiles). |
| `bs books` | [books.md](../../../docs/books.md) | Libros legales de acceso abierto y bibliotecas de dominio público + `--extract`/`--download`. |
| `bs dataset` | [dataset.md](../../../docs/dataset.md) | Búsqueda de datasets sin claves en Hugging Face, Zenodo, OpenML, World Bank, OWID y Data.gov. |
| `bs news` | [news.md](../../../docs/news.md) | 258 feeds RSS/Atom verificados, OPML 2.0, Forex Factory y feeds de desarrollo. |
| `bs reddit` | [reddit.md](../../../docs/reddit.md) | Búsqueda en Reddit, hilos, árboles de comentarios e historial de usuario. |
| `bs youtube` | [youtube.md](../../../docs/youtube.md) | Búsqueda en YouTube, subtítulos `--list-tracks`, transcripciones, hook opcional `compact_stt`. |
| `bs x` | [x.md](../../../docs/x.md) | Descubrimiento público de publicaciones y perfiles de X / Twitter. |
| `bs linkedin` | [linkedin.md](../../../docs/linkedin.md) | Descubrimiento público de perfiles y publicaciones de LinkedIn. |
| `bs insta` | [insta.md](../../../docs/insta.md) | Descubrimiento público de perfiles y publicaciones de Instagram. |
| `bs facebook` | [facebook.md](../../../docs/facebook.md) | Descubrimiento público de páginas y publicaciones de Facebook. |
| `bs tiktok` | [tiktok.md](../../../docs/tiktok.md) | Descubrimiento público de videos y creadores de TikTok. |
| `bs doomscroll` | [doomscroll.md](../../../docs/doomscroll.md) | Radar de tendencias multiplataforma en Reddit, Noticias, YouTube, GitHub y X. |
| `bs intent` | [intent.md](../../../docs/intent.md) | Descubre puntos de dolor, alternativas e intención de tipo "cómo hacer". |
| `bs communities` | [communities.md](../../../docs/communities.md) | Comunidades sin claves en Discord, Threads, WhatsApp, Reddit, Facebook y X. |
| `bs music` | [music.md](../../../docs/music.md) | MusicBrainz CC0/abierto, Cover Art, ListenBrainz, LRCLIB, Radio Browser y `--kind sfx`. |
| `bs sponsors` | [sponsors.md](../../../docs/sponsors.md) | Eventos, proveedores y patrocinadores — OpenCollective GraphQL v2, GH Sponsors HTML, JSON-LD, ProPublica 990. |
| `bs shop` | [shop.md](shop.md) | Compras y cupones — Open Facts, Open Prices, Wikidata GTIN, FX, enlaces de viaje, diagnósticos WAF. |
| `bs deals` | [deals.md](deals.md) | Compras y cupones — CheapShark, RSS OzBargain/DealNews, ofertas oficiales, lista negra de granjas de cupones. |
| `bs investors` | [investors.md](../../../docs/investors.md) | Startups, inversores y subvenciones — SEC EDGAR `Form D`/`Form C`, enlaces `Form ADV`, directorios abiertos. |
| `bs visas` | [visas.md](../../../docs/visas.md) | Viajes, visas y mapas — 15 portales gubernamentales oficiales, 8 tipos, protección anti-suplantación. |
| `bs startups` | [startups.md](../../../docs/startups.md) | Startups, inversores y subvenciones — `--mode launches\|funding\|funded\|launch\|sponsors\|investors`. |
| `bs media` | [media.md](../../../docs/media.md) | Wikimedia, Openverse, NASA, Archive, Met, Art Institute, Iconify, Poly Haven (`gif`/`3d`) sin claves. |
| `bs maps` | [maps.md](../../../docs/maps.md) | Viajes, visas y mapas — OpenStreetMap Nominatim/Overpass (`--preset`) o Google Maps. |

### Archivos locales, MCP y operaciones (8)

| Comando / Tema | Guía | Resumen |
| --- | --- | --- |
| `bs local` / `bs find` | [local.md](local.md) | Búsqueda local de solo lectura, propiedades/MIME falso, archivos comprimidos, duplicados, escaneo de amenazas y sesiones IA. |
| `bs mcp` | [mcp.md](mcp.md) | Ejecuta el servidor MCP sobre `stdio` o Streamable HTTP (`/mcp`). |
| Skills y Plugins | [skills.md](../../../docs/skills.md) | Definiciones de skills incluidas y guía de integración de plugins. |
| `bs install` (`install-mcp`) | [install-mcp.md](install-mcp.md) | Registra Beast Search en IDEs y clientes IA compatibles. |
| `bs uninstall` (`uninstall-mcp`) | [uninstall.md](../../../docs/uninstall.md) | Elimina quirúrgicamente las entradas de Beast Search en IDEs y clientes locales. |
| `bs bench` | [bench.md](../../../docs/bench.md) | Ejecuta pruebas de detección de bots, calidad de búsqueda y smoke benchmarks de la CLI. |
| `bs update` (`upgrade`) | [update.md](../../../docs/update.md) | Verifica o instala actualizaciones verificadas de GitHub Releases para `bs`. |
| `bs shell` | [shell.md](../../../docs/shell.md) | Sesión REPL interactiva `bs>` en la terminal. |

## IA local opcional (`Vision, OCR & Embeddings`)

Beast Search **no requiere modelos de IA locales ni en la nube** para funcionar. Los hooks opcionales de integración sidecar, **desactivados por defecto**, para extracción visual, OCR y embeddings viven en `bs-core/src/local_ai.rs` para que los equipos que deseen enriquecimiento multimodal local puedan activarlos explícitamente sin inflar el binario predeterminado ni añadir dependencias obligatorias.

## Licencia y diseño honesto sin claves

Beast Search se distribuye bajo licencia **`AGPL-3.0-only`** (consulta [`LICENSE`](../../../LICENSE) y [`NOTICE`](../../../NOTICE) para las atribuciones de datasets `CC BY 4.0`).

La búsqueda principal, la descarga, la extracción, el rastreo, el mapeo, la consulta de documentación, la investigación, los metadatos de paquetes y los datasets abiertos requieren cero claves API. Las plataformas sociales con muros de inicio de sesión estrictos pueden devolver resultados públicos parciales salvo que pases archivos de cookies opcionales o un endpoint CDP externo. Cada llamada de red aplica comprobaciones SSRF para bloquear de forma predeterminada direcciones privadas, loopback y de metadatos en la nube.

<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs) — Búsqueda web en Rust sin claves API, stealth fetch, investigación profunda, compras y cupones, búsqueda de identidad y servidor MCP" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.3.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/binary-26.92%20MiB-1D1B1A.svg" alt="Binary 26.92 MiB" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 unsafe blocks" />
  <img src="https://img.shields.io/badge/MCP-43%20tools-c7964d.svg" alt="MCP 43 tools" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-62%20guides-839794.svg" alt="62 guías" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="License: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Deja de pagar por crédito en APIs o de levantar gigabytes de Chrome sin cabeza solo para buscar en la web.**
**Un único binario Rust de 26.92 MiB te ofrece más de 32 flujos de búsqueda, investigación, compras e inteligencia sin claves API — listo como plugin de agente IA, CLI independiente y SDK multilenguaje.**

Sin Python, Node.js, Deno, Docker ni Chromium.

```bash
npx @priaansh-gupta/beast-search   # Ejecutar al instante e iniciar `bs install` interactivo
```

**[Instalación rápida](#instalación-rápida-y-conexión-con-tu-agente-ia)** · **[Características](../../FEATURES.md)** · **[Documentación (62 guías)](../../docs/README.md)** · **[Benchmarks](../../BENCHMARKS.md)** · **[FAQ](../faq/es.md)** · **[SDKs](#sdks-y-paquetes)** · **[Seguridad y licencia](#seguridad-privacidad-y-licencia)**

---

## Matriz de funcionalidades

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Matriz de 32 funcionalidades de Beast Search (16 izquierda, 16 derecha)" width="100%" />
</p>

| Web principal, IA, Dev y Diseño | Ecosistemas, descubrimiento y día a día |
| :--- | :--- |
| **Búsqueda web** — Resultados limpios y ordenados en múltiples motores sin claves API | **Startups, inversores y subvenciones** — Sigue lanzamientos, rondas activas, registros de inversores y subvenciones no dilutivas |
| **Stealth Fetch** — Lee páginas modernas protegidas sin consumir memoria de navegador | **Eventos, proveedores y patrocinadores** — Encuentra sedes, proveedores locales, comunidades públicas y patrocinadores previos |
| **Extracción inteligente** — Convierte páginas saturadas, PDFs, docs y hojas de cálculo en Markdown legible | **Compras y cupones** — Compara productos globalmente, revisa precios con divisa ajustada y halla ofertas reales |
| **Rastreo y mapeo de sitios** — Descubre la estructura, sitemaps y páginas clave de cualquier sitio en segundos | **APIs y planes gratuitos** — Explora APIs públicas seleccionadas y arma un stack inicial gratuito para tu proyecto |
| **Investigación profunda** — Genera informes estructurados con citas basados en fuentes corroboradas | **Personalización** — Añade tus propios feeds, directorios y preferencias sin afectar los valores predeterminados |
| **Flujos por lotes** — Encadena decenas de pasos para ejecutar investigaciones complejas de una sola vez | **Empleo** — Busca empleadores verificados, feeds en vivo y portales regionales con afinidad de perfil |
| **Visión, OCR y Embeddings**\* — Complementos locales opcionales que leen imágenes y ahorran tokens de IA | **Búsqueda de identidad** — Verifica nombres de usuario públicos, dominios, stacks tecnológicos y huella digital |
| **Búsqueda de skills** — Descubre skills de agentes y analízalas en busca de riesgos antes de instalarlas | **Universidades y becas** — Compara universidades globales, becas, exámenes de admisión e intercambios |
| **Documentación en vivo** — Obtén docs actualizados de frameworks, librerías y lenguajes sin datos obsoletos | **Artículos, libros y patentes** — Busca papers legales de acceso abierto, libros de dominio público y patentes |
| **Datasets abiertos** — Encuentra conjuntos de datos públicos limpios para investigación, análisis y ML | **Noticias y tendencias** — Sigue noticias globales y locales, calendarios económicos y temas emergentes |
| **Paquetes y seguridad** — Audita dependencias, detecta vulnerabilidades conocidas y planifica actualizaciones seguras | **Medios, música y sonido** — Encuentra imágenes, videos, íconos, pistas, letras, radio y efectos gratuitos |
| **Inteligencia Git** — Entiende repositorios desconocidos rápido con mapas de arquitectura y cambios | **Reddit y Discord** — Descubre debates reales, puntos de dolor y servidores públicos activos |
| **SEO, GEO y AEO** — Detecta brechas de posicionamiento, preparación para IA, keywords y accesibilidad | **X y Threads** — Sigue conversaciones públicas, novedades y debates en microblogs |
| **Sistemas de diseño** — Captura colores, espaciado y tokens de sitios reales en especificaciones listas | **YouTube, IG y Facebook** — Busca videos, subtítulos, transcripciones y perfiles públicos de creadores |
| **UI y temas** — Elige entre librerías de componentes, temas y patrones de conversión curados | **Viajes, visas y mapas** — Consulta guías oficiales de visas gubernamentales y lugares locales |
| **Fuentes y colores** — Explora fuentes abiertas, escalas tipográficas fluidas y paletas accesibles | **Búsqueda de archivos** — Inspecciona archivos locales de forma segura para duplicados, metadatos, amenazas y chats de IA |

*\*Los ganchos opcionales de **Visión, OCR y Embeddings** están desactivados por defecto, no incluyen pesos de modelos y degradan con elegancia si no se configuran.*

---

## Benchmarks

Todas las cifras provienen de la compilación verificada **`v0.3.0`**. Desglose completo de 61 sitios y comandos reproducibles en [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Métrica | Resultado verificado `v0.3.0` | Detalle |
| :--- | :--- | :--- |
| **Tamaño del binario** | **`26.916 MiB`** (`28,223,488` B) | Ejecutable único optimizado (`bs 0.2.0`) |
| **Arranque en caliente** | **`61.28 ms`** mediana | 3 ejecuciones en caliente (`59.64`–`90.36 ms`) |
| **Búsqueda en vivo (30 consultas)** | **`29 / 30` (`96.67%`)** | `0.7565 s` med, `1.3159 s` p95, `20.57 MiB` RSS |
| **Fetch con protección bot (61 sitios)** | **`44 / 61` (`72.13%`)** | `1.4579 s` med, `5.1848 s` p95, `41.42 MiB` RSS |
| **Parseo HTML (`bs_5000`)** | **`1.0099 ms`** prom. | **`37.3×`** más rápido que la base Python (`37.70 ms`) |
| **MCP `discover` (2 herramientas)** | **`1,022` chars RPC** | `~235` tokens (**`-96.5%`** frente al catálogo completo) |
| **MCP `lean` (2 herramientas)** | **`1,033` chars RPC** | `~247` tokens (modo ligero por defecto) |
| **MCP `full --compact-schemas` (43)** | **`13,598` chars JSON** | `~3,400` tokens (`-49.6%` frente al catálogo completo) |
| **MCP `full` (43 herramientas)** | **`26,993` chars JSON** | `~6,748` tokens (referencia base) |
| **Pruebas y seguridad** | **`710` aprobadas / `0` fallidas / `0` ignoradas** | `0` bloques `unsafe`, `0` CVEs conocidos |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Comparativa de benchmarks de Beast Search v0.3.0" width="100%" />
  </picture>
</p>

### Comparativa

Posicionamiento factual frente a flujos abiertos y hospedados habituales:

| Enfoque | Beast Search (`bs`) | Flujo alternativo |
| :--- | :--- | :--- |
| **URL a Markdown y rastreo** | Binario Rust local único, sin costos por crédito ni Docker | APIs hospedadas (p. ej., Firecrawl) cambian ejecución local por colas en la nube |
| **Búsqueda para agentes e investigación** | Metabúsqueda sin claves e informes citados en 4 etapas | Herramientas API-first (p. ej., Tavily, Exa, Perplexity) ofrecen índices gestionados y síntesis LLM |
| **Fetch de páginas protegidas** | Suplantación TLS ligera y JS en sandbox (`41.42 MiB` Peak RSS) | Navegadores sin cabeza (p. ej., Crawl4AI, Playwright) ejecutan Chromium completo |
| **Metabúsqueda autohospedada** | Motores integrados en un binario y soporte opcional SearXNG | SearXNG ofrece UI web multiusuario y servidor Python vía Docker |
| **Búsqueda de identidad** | Usuarios, dominios, tech stacks, RDAP, CT e IOC en un comando | Herramientas dedicadas (p. ej., Sherlock, Maigret, Findomain) se enfocan en una sola tarea |
| **Auditorías SEO, GEO y AEO** | Keywords por señales públicas, auditorías de página y accesibilidad | Suites comerciales (p. ej., DataForSEO, Ahrefs) añaden grafos de backlinks propietarios |
| **Seguridad de skills** | Escaneo estático y fijado anti-manipulación antes de instalar | Escáneres empresariales (p. ej., Snyk Agent Scan, SkillSpector) integran paneles de políticas |

---

## Instalación rápida y conexión con tu agente IA

### 1. Instala la CLI

```bash
# Ejecutar al instante con npx (Node.js >= 18) o instalar globalmente
npm install -g @priaansh-gupta/beast-search
bs install

# O instalar desde crates.io (Rust 1.98+)
cargo install bs-cli
bs install

# O ejecutar el contenedor mínimo de solo lectura
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Conecta tu IDE de programación IA

Ejecuta `bs install` (o `bs install --dry-run`) para configurar los clientes instalados sin tocar otros servidores MCP. Desinstala cuando quieras con `bs uninstall`.

| IDE / Agente | Configuración |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` y luego `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (TUI interactiva multiselección) |

### 3. Elige tu modo MCP

```bash
bs mcp --mode lean                         # Predeterminado: search + fetch (2 herramientas)
bs mcp --mode discover                     # Meta-enrutador sobre las 43 herramientas (2 herramientas, -96.5% chars)
bs mcp --mode full --compact-schemas       # Las 43 herramientas comprimidas (-49.6% chars)
bs mcp --mode full                         # Catálogo completo de 43 herramientas
bs mcp --mode custom --tools search,fetch,research,git
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

Cada error devuelve un sobre estructurado de autorrecuperación (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) para que tanto humanos como agentes se recuperen limpiamente en el siguiente intento.

---

## Arquitectura

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Arquitectura del workspace Rust de 14 crates de Beast Search" width="100%" />
</p>

---

## Catálogo de funciones y documentación

Cada capacidad incluye su propia **visión general**, **referencia técnica**, **diagrama Mermaid** y ejemplos CLI/MCP listos para copiar dentro de **[`docs/README.md`](../../docs/README.md)** (`62` guías):

| Categoría | Guías | Flujos clave |
| :--- | :---: | :--- |
| **Web principal, investigación y config** | `12` | Búsqueda web, stealth fetch, extracción Markdown, rastreo y mapeo, DAGs por lotes, recetas de flujo (`recipes/*.json`), investigación profunda, overlays y SDKs |
| **Desarrollo, seguridad y diseño** | `11` | Docs en vivo, arquitectura git, auditorías de paquetes, seguridad de skills, búsqueda de identidad, SEO/GEO/AEO, sistemas de diseño, UI, fuentes, colores, APIs y planes gratuitos |
| **Datos, comercio y descubrimiento** | `30` | Compras y cupones, prospectos públicos (`prospects`), búsqueda legal (`legal`), retiradas y seguridad alimentaria (`safety`), calculadoras de eventos (`events-calc`), empleo, startups, inversores, subvenciones, patrocinadores, universidades y becas, viajes y visas, papers, libros, patentes, datasets, noticias, comunidades, música y SFX, medios, mapas y redes sociales |
| **Archivos locales, MCP y operaciones** | `9` | Inteligencia de archivos en solo lectura, vigilancia de precios y cambios (`watch`), historial de sesiones IA, modos MCP, skills de agentes, instalador, benchmarks, autoactualización y shell interactivo |

---

## SDKs y paquetes

Integra Beast Search directamente en tus aplicaciones, agentes o pipelines de CI — el mismo binario, clientes tipados y sin bloqueo de proveedor:

| Ecosistema | Paquete | Ideal para |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.3.0"` ([guía](../../docs/sdk.md)) | Builders tipados nativos, hooks, webhooks seguros frente a SSRF o incrustación directa |
| **Python** | [`sdk/python/`](../../sdk/python/) (`beast-search`) | Pipelines de IA, flujos de datos y configuración opcional de sidecar local |
| **TypeScript** | [`sdk/ts/`](../../sdk/ts/) (`@priaansh-gupta/beast-search-sdk`) | Servicios Node.js, apps web y cadenas de herramientas IA (ESM y CJS) |
| **Go** | [`sdk/go/`](../../sdk/go/) | Servicios backend ligeros que envuelven la CLI local `bs` |
| **npm CLI** | `@priaansh-gupta/beast-search` | Instalación instantánea con verificación automática SHA-256 (sin Rust) |

---

## Seguridad, privacidad y licencia

- **Seguridad de memoria y dependencias:** `#![forbid(unsafe_code)]` en los 14 crates del workspace y `bs-cli/src/main.rs` (`0` bloques `unsafe {`); `cargo-audit` reporta **`0` CVEs** (consulta [`SECURITY.md`](../../SECURITY.md) para la nota sobre avisos transitivos).
- **SSRF y fijado DNS:** Rechaza esquemas no HTTP(S), credenciales, `localhost`, rangos IPv4/IPv6 privados/loopback/link-local/CGNAT/ULA, NAT64 y 6to4; fija la IP validada y revalida cada redirección (`MAX_REDIRECTS = 5`).
- **Sandbox QuickJS-NG sin conexión:** Heap de `16 MiB`, stack de `256 KiB`, interrupción en `5s`; cero acceso a archivos, red, procesos o variables de entorno.
- **Guardia anti-suplantación para visas oficiales:** `bs visas` restringe los portales a dominios gubernamentales oficiales verificados y evita tarifas obsoletas fijas.
- **`bs local` de solo lectura:** Fallo cerrado (fail-closed) en MCP salvo que `allow_local_roots` esté configurado explícitamente; bloquea `.git`, `.ssh`, `.env*` y archivos de credenciales.
- **BYOK opcional solo para redes sociales:** Los secretos se ocultan en logs `Debug`, las plantillas `${...}` no definidas pasan a modo anónimo y nunca se leen perfiles personales del navegador.
- **Licencia:** Publicado bajo **[`AGPL-3.0-only`](../../LICENSE)**. Existe una **licencia dual comercial** para organizaciones que no puedan adoptar `AGPL-3.0-only` (ver [`CLA.md`](../../CLA.md)). Las atribuciones de terceros `CC BY 4.0` están en [`NOTICE`](../../NOTICE).

---

[Contribuir](../../CONTRIBUTING.md) · [Código de conducta](../../CODE_OF_CONDUCT.md) · [Política de seguridad](../../SECURITY.md) · [Accesibilidad](../../ACCESSIBILITY.md) · [FAQ](../faq/es.md) · [Registro de cambios](../../CHANGELOG.md) · [CLA](../../CLA.md) · [Índice LLM](../../llms.txt) · [Referencia LLM completa](../../llms-full.txt)

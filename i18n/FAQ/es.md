# Preguntas frecuentes de Beast Search (`bs`)

Referencia directa para desarrolladores, equipos y agentes de IA que usan Beast Search (`bs`) `v0.4.0`.

Volver a [README.md](../README/es.md) · [Índice de docs](../../docs/README.md) · [Características](../../FEATURES.md) · [Benchmarks](../../BENCHMARKS.md) · [Instalación](../../INSTALLATION.md)

---

## 1. Instalación y entorno de ejecución

### ¿Cómo instalo Beast Search (`bs`) con `npx`, `npm`, `cargo` o Docker?

Ejecuta `npx @priaansh-gupta/beast-search` (Node.js 18+) para iniciar al instante y abrir el asistente interactivo `bs install`. También puedes instalarlo globalmente con `npm install -g @priaansh-gupta/beast-search`, compilarlo con `cargo install bs-cli` (Rust 1.98+), descargar un archivo estático desde GitHub Releases o ejecutar `ghcr.io/priaansh-gupta/beast-search:latest`. Ver [INSTALLATION.md](../../INSTALLATION.md).

### ¿Requiere `bs` Python, Node.js, Deno, Docker o Chromium en tiempo de ejecución?

No. El binario compilado `bs` es autónomo y se ejecuta sin Python, Node.js, Deno, Docker ni Chromium sin cabeza. Utiliza suplantación TLS de BoringSSL y un sandbox QuickJS-NG aislado sin conexión en lugar de lanzar navegadores pesados.

### ¿Cuánto pesa el binario de publicación y qué tan rápido es el arranque en caliente?

El binario `bs.exe` (`v0.4.0`) compilado con Fat-LTO y stripped pesa `27.774 MiB` (`29,123,072` bytes) con un arranque en caliente mediano de `93.57 ms` (`bs --version`, 5 ejecuciones entre `86.45` y `130.43 ms`).

### ¿Qué IDEs de IA y clientes MCP configura automáticamente `bs install`?

Detecta y configura Google Antigravity, Claude Code, Claude Desktop, OpenAI Codex CLI, Cursor, OpenCode, VS Code Copilot, Gemini CLI, Windsurf, Cline y Zed. Solo muestra los clientes detectados en tu equipo.

### ¿Cómo previsualizo los cambios con `bs install --dry-run`?

Ejecuta `bs install --dry-run` (o `bs install-mcp --dry-run`) para imprimir las entradas exactas de configuración MCP que se añadirían o actualizarían sin modificar ningún archivo.

### ¿Cómo desinstalo `bs` sin tocar otros servidores MCP?

Ejecuta `bs uninstall` (alias `bs uninstall-mcp`). Elimina únicamente la entrada `beast-search` de cada cliente dejando intactos los demás servidores MCP y comentarios.

### ¿Cómo ejecuto el contenedor GHCR mínimo de solo lectura para `bs mcp`?

Ejecuta `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp`. Añade `--mode discover` para descubrimiento progresivo sobre las 45 herramientas.

### ¿Cómo verifico e instalo actualizaciones con `bs update --check`?

Ejecuta `bs update --check` para consultar la última etiqueta y sumas de verificación en GitHub Releases sin tocar tu binario. Ejecuta `bs update` para descargar y reemplazar el binario por una versión verificada.

---

## 2. Promesa sin claves y BYOK opcional

### ¿Qué comandos funcionan totalmente gratis y sin claves API?

Metabúsqueda web principal, stealth fetch, extracción, rastreo, mapeo, investigación profunda en 4 etapas, `Shopping & Coupons` (`bs shop`, `bs deals`), escaneo de seguridad de skills, `jobs`, `Identity Lookup` (`bs hunter`/`bs osint`), docs para desarrolladores, avisos de seguridad de paquetes, `Papers, Books & Patents` (OA legal), datasets, `Universities & Scholarships`, `Travel, Visas & Maps`, `Startups, Investors & Grants`, `Events, Vendors & Sponsors`, 258 feeds de noticias, `Media, Music & Sound` sin claves, `Fonts & Colors`, specs de diseño, auditorías `SEO`/`GEO`/`AEO`/`a11y` e inteligencia local de archivos en solo lectura.

### ¿Cuándo se necesitan tokens BYOK opcionales?

Nunca son obligatorios para la búsqueda o descarga principal. Solo se usan si deseas mayor cobertura autenticada en redes sociales estrictas (X, LinkedIn, Instagram, TikTok, Reddit OAuth) o proveedores comerciales de medios opcionales (Unsplash, Pexels, Pixabay, Freesound, Tenor, Giphy, Sketchfab).

### ¿Cómo paso claves opcionales de forma segura sin pegarlas en el chat?

Configúralas (`required: false`) mediante campos enmascarados nativos del host —`mcpb/manifest.json` `user_config`, `.claude-plugin/plugin.json` `userConfig`, `.cursor-plugin/plugin.json` `variables`— o variables de entorno locales. Nunca pegues claves API, cookies ni OTP en un chat con LLM.

### ¿Qué ocurre cuando un token opcional `${VAR}` no está definido en la configuración MCP?

Las cadenas `${...}` sin definir se tratan como ausentes y se ignoran limpiamente. Beast Search vuelve automáticamente al modo anónimo/sin claves.

### ¿Oculta `bs` secretos y cookies en los logs de depuración?

Sí. Todos los tokens, claves API y cookies se reemplazan por `[REDACTED]` en implementaciones `Debug` y logs estructurados.

### ¿Lee, modifica o automatiza `bs` mi perfil personal del navegador?

No. Nunca lee almacenes de cookies del navegador, no altera perfiles de usuario ni controla navegadores personales. Las cookies de sesión solo se activan mediante `--cookie-file` o variables de entorno explícitas.

### ¿Cómo amplían los overlays `sources/` y la importación OPML 2.0 los feeds sin claves?

Beast Search admite **14 overlays `sources/` a prueba de fallos** para añadir registros, RSS, bolsas de empleo y directorios personalizados sin recompilar, además de importación **OPML 2.0** en `bs news`. Ver [docs/sources.md](../../docs/sources.md).

---

## 3. Modos MCP, presupuestos de contexto y `ErrorEnvelope`

### ¿Qué diferencia hay entre los modos `lean`, `discover`, `full` y `custom`?

- `--mode lean` *(por defecto)*: expone `search` y `fetch` con mínimo uso de contexto.
- `--mode discover`: expone `search_tools` y `call_tool` como meta-enrutador dinámico sobre las **45** herramientas.
- `--mode full`: expone directamente las **45** herramientas (añade `--compact-schemas` para acortar descripciones).
- `--mode custom --tools <list>`: expone solo la lista permitida separada por comas (o `enabled_tools` en `config.toml`).

### ¿Cuántas herramientas y caracteres usa `discover` frente a `full`?

`discover` expone `2` herramientas con `1,022` chars RPC (`941` tools JSON, `~235` tokens): una reducción del **`-96.3%`** frente a `full` (`43` herramientas, `25,680` chars RPC, `25,599` tools JSON, `~6,400` tokens). `lean` usa `2` herramientas y `1,033` chars RPC (`~247` tokens).

### ¿Cómo evita `discover` la sobrecarga de herramientas en el turno 0?

En lugar de inyectar 43 esquemas JSON extensos en cada prompt, solo anuncia `search_tools` y `call_tool`. El agente busca lo que necesita bajo demanda y lo ejecuta al instante.

### ¿Cuándo conviene usar `bs mcp --mode full --compact-schemas`?

Cuando tu cliente necesita ver las 45 herramientas directamente a la mitad del costo en tokens: `12,952` chars RPC (`12,871` tools JSON, `~3,218` tokens), **`-49.7%`** frente a los esquemas completos.

### ¿Cómo habilito solo herramientas MCP específicas con `--mode custom`?

Pasa `--mode custom --tools search,fetch,docs,pkg,research` o define `mcp_mode = "custom"` y `enabled_tools = [...]` en `config.toml`.

### ¿Cómo ejecuto `bs mcp` sobre Streamable HTTP con autenticación Bearer y guardias `Host`/`Origin`?

Ejecuta `BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080`. `/mcp` aplica límite de cuerpo de `1 MiB`, límite de tasa (`120` peticiones por `60` segundos por IP), verificación `Host`/`Origin` contra DNS rebinding y autenticación Bearer en interfaces no loopback.

### ¿Qué pasa si una respuesta MCP excede el límite de contexto?

Las salidas demasiado grandes se compactan y se guardan en un archivo local de desbordamiento (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`), devolviendo la ruta en el aviso de truncamiento.

### ¿Qué es `ErrorEnvelope` y cómo se autorrecuperan los agentes ante `isError: true`?

Cada fallo devuelve `isError: true` junto a `structuredContent` formateado como `ErrorEnvelope` con códigos legibles por máquina (`blocked_captcha`, `rate_limited`, `upstream_timeout`, `not_found`, `network_error`, `invalid_query`).

### ¿Qué campos de `ErrorEnvelope` guían los reintentos automáticos?

Incluye `code`, `message`, `retryable`, `did_you_mean`, `retry_example` y `hint`.

### ¿Cómo ahorran tokens `--text-only`, `--max-chars`, `--budget-tokens` y `--wrap-untrusted`?

`--text-only` elimina formato innecesario, `--max-chars <N>` y `--budget-tokens <N>` truncan respetando UTF-8 y bloques de código, y `--wrap-untrusted` envuelve texto externo en etiquetas límite contra inyección de prompts.

---

## 4. Búsqueda web y Fetch con protección anti-bot

### ¿Qué motores combina `bs search` y cómo clasifica con RRF (`k=60`)?

Consulta en paralelo DuckDuckGo (con respaldo Lite), Bing, Yahoo, Startpage, Mojeek y Wikipedia, además de `BS_SEARXNG_URL` opcional. Deduplica, limpia rastreadores, filtra `site:` y fusiona con Reciprocal Rank Fusion (`k=60`).

### ¿Qué precisión logra la búsqueda en vivo en `bs bench --search`?

En la ejecución verificada `v0.4.0` aprobó **`29 / 30` (`96.67%`)** consultas (`0.7565 s` med, `1.3159 s` p95, `20.57 MiB` RSS). El único fallo fue `arch linux wiki`.

### ¿Puedo conectar mi instancia SearXNG con `BS_SEARXNG_URL`?

Sí. Define `BS_SEARXNG_URL=http://127.0.0.1:8888` para sumarla a la fusión de metabúsqueda.

### ¿Cómo gestiona `bs fetch` las huellas TLS/HTTP2 sin Chromium?

Mediante perfiles BoringSSL TLS/HTTP2 (`--preset`) directamente desde Rust, evitando cientos de MiB por pestaña.

### ¿Qué proveedores anti-bot superan `bs bench --bots`?

La corrida verificada `v0.4.0` aprobó **`44 / 61` (`72.13%`)** sitios (`1.4579 s` med, `5.1848 s` p95, `41.42 MiB` RSS): Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, In-house `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`.

### ¿Cómo resuelve `bs fetch` desafíos Anubis PoW o JS ligeros sin conexión?

`bs-challenge` incluye un solucionador SHA-256 PoW puro en Rust (`pow_challenge.rs`) y un entorno QuickJS-NG aislado sin conexión.

### ¿Cuáles son los límites de seguridad del sandbox QuickJS-NG?

Heap de `16 MiB`, stack de `256 KiB` y tiempo límite de `5 s`. Sin acceso a archivos, red ni procesos del host.

### ¿Cómo extrae `bs fetch --preset` Markdown limpio, texto o referencias `@eN`?

Negocia respuestas Markdown, ejecuta un parser HTML rápido en Rust (`bs_5000`: `1.1084 ms` prom., `34.0×` más rápido que Python `37.70 ms`), permite podar por selector CSS y emite referencias `@eN`.

### ¿Cómo evitan rastreos descontrolados `bs crawl` y `bs map`?

`bs crawl` limita su frontera con disco `redb`, `AutoThrottle` y cumplimiento RFC 9309 `robots.txt`. `bs map` descubre URLs mediante `/llms.txt`, `/robots.txt` y sitemaps XML.

### ¿Cómo se aplica la protección SSRF, el fijado DNS y la validación de redirecciones?

Bloquea esquemas no HTTP(S), credenciales, `localhost`, rangos privados/loopback/link-local/CGNAT/ULA IPv4 e IPv6, NAT64 y 6to4; fija la IP validada y revalida cada redirección (`MAX_REDIRECTS = 5`).

---

## 5. Investigación profunda y enrutador de 4 etapas

### ¿Cómo ejecuta `bs research` investigación profunda en 4 etapas sin llamar a un LLM?

Enrutador determinista en Rust: (1) clasificación de intención y plan de consultas, (2) búsqueda y descarga concurrente, (3) deduplicación, ranking y expansión de 2 saltos, y (4) síntesis con citas `[1]..[N]`.

### ¿Qué son `ResearchIntent` y `FreshnessWindow` (`24h..5y`)?

`ResearchIntent` adapta el ranking al tipo de consulta; `FreshnessWindow` aplica decaimiento temporal entre `24h` y `5y`.

### ¿Cómo combina `score_with_confidence` RRF, corroboración y autoridad?

Mezcla RRF (`k=60`), bonificación por corroboración entre dominios independientes, relevancia léxica BM25F + `q-log` y autoridad de dominio.

### ¿Qué reporta `FallbackMeta` cuando la evidencia es escasa o conflictiva?

Registra explícitamente qué respaldos se ejecutaron y dónde cayó la confianza.

### ¿Cómo genera la expansión de 2 saltos las citas `[1]..[N]`?

Sigue enlaces salientes de alta señal desde los resultados semilla, verifica pasajes y emite citas numeradas enlazadas directamente a cada URL.

### ¿Cómo maneja fuentes conflictivas y URLs duplicadas?

Usa MinHash para deduplicación, MMR para diversidad y muestra afirmaciones contradictorias lado a lado.

### ¿Cómo limito el tamaño de salida con `--depth` y `--budget-tokens`?

`--depth <N>` acota los saltos de expansión y `--budget-tokens <N>` compacta el informe al presupuesto de contexto.

### ¿Cuándo usar `bs search-batch` o `bs batch` en lugar de `bs research`?

Usa `bs search-batch` para búsquedas paralelas sin procesar y `bs batch` para orquestar hasta `32` pasos dependientes (DAG) con encadenamiento `$prev.<id>`.

---

## 6. Sidecars locales opcionales de IA (`Vision, OCR & Embeddings`)

### ¿Se incluyen modelos de Vision, OCR, Embeddings o STT dentro del binario?

No. El binario `bs` no incluye pesos de modelos ni sidecars obligatorios (`27.774 MiB`).

### ¿Cómo permanecen desactivados por defecto los ganchos `local_ai`?

En `config.toml` y `schema/beast-v1.json`, `local_ai.tier` está en `off` por defecto.

### ¿Cómo configuro `extract_model_path` o `vision_model_path`?

Define las rutas locales en `local_ai` dentro de tu configuración o builder del SDK; nunca se transmiten fuera.

### ¿Qué es `ocr_mobile` y cuándo se activa?

Es un respaldo opcional de OCR para PDFs escaneados o páginas de solo imagen cuando la extracción de texto en Rust devuelve vacío.

### ¿Qué 7 idiomas admite el gancho opcional `compact_stt` en CPU?

`en`, `es`, `fr`, `de`, `it`, `pt` y `nl`. Desactivado por defecto y sin pesos incluidos.

### ¿Requieren los sidecars opcionales enlaces C FFI en el núcleo Rust?

No. Los 15 crates mantienen `#![forbid(unsafe_code)]` con cero bloques `unsafe {` y cero C FFI.

### ¿Sigue siendo `bs` 100% funcional sin sidecars instalados?

Sí. Todos los flujos principales y las 45 herramientas MCP funcionan completamente en Rust puro.

---

## 7. Seguridad de skills y fijado de cadena de suministro

### ¿Qué amenazas detecta `bs skill-search` de forma estática?

Inyección de prompts (`PI-001..003`), contrabando Unicode (`UNI-001..004`), exfiltración de secretos (`EXFIL-001..003`), ejecución peligrosa (`EXEC-001..005`), envenenamiento de herramientas MCP (`MCP-001..004`), typosquatting y problemas SPDX (`SUP-001..003`).

### ¿Cómo detecta envenenamiento MCP e inyección oculta?

Inspecciona `SKILL.md`, scripts, comentarios HTML ocultos y descripciones en `mcp.json`, aportando evidencia exacta `file:line`.

### ¿Detecta contrabando Unicode?

Sí. Las reglas `UNI-001..004` marcan caracteres de ancho cero, controles bidi y homógrafos de alfabeto mixto.

### ¿Cómo funcionan el puntaje `0..=100` y los veredictos?

Asigna un puntaje determinista `0..=100` y un veredicto `Safe`, `Caution` o `DoNotInstall`.

### ¿Cómo prevengo modificaciones maliciosas con `--pin` y `--verify-pin`?

Ejecuta `bs skill-search <target> --pin skill.pin.json` para guardar hashes SHA-256 de archivos y esquema MCP `tools/list`, y `--verify-pin skill.pin.json` para detectar cambios antes de actualizar.

### ¿Qué límites protegen contra zip bombs y path traversal?

Límite de lectura de `16 MiB` y rechazo de rutas `../`, absolutas, unidades Windows y bytes nulos.

### ¿Puede escanear directorios locales, `.zip`, `mcp.json` y repositorios GitHub?

Sí, pásalos directamente a `bs skill-search <target>`.

### ¿Verifica typosquatting y licencias SPDX?

Sí (`SUP-001..003`). Ver [docs/skill-search.md](../../docs/skill-search.md).

---

## 8. Empleo e inteligencia laboral

### ¿Cómo consulta `bs jobs` 533 empleadores en 10 APIs ATS sin claves?

Consulta en paralelo endpoints JSON públicos sin autenticación en Greenhouse, Lever, Ashby y feeds similares.

### ¿Qué feeds remotos y portales regionales incluye?

8 feeds remotos en vivo y 109 portales regionales/globales sin muros de inicio de sesión.

### ¿Cómo funciona LinkedIn Guest Jobs sin cookies?

Consulta anónimamente el endpoint público Guest Jobs devolviendo título, empresa, ubicación y enlace directo.

### ¿Puede comparar ofertas con un CV o detectar cambios entre ejecuciones?

Sí, puntúa relevancia respecto a tu CV local y detecta vacantes nuevas o cerradas entre instantáneas.

### ¿Cómo calcula la autenticidad de una oferta?

Pondera origen ATS, coincidencia de dominio oficial, señales de republicación y frescura.

### ¿Puedo filtrar por remoto, rol o país?

Sí, con filtros de palabras clave, remoto y ubicación/país.

### ¿Cómo añado portales personalizados mediante `sources/`?

Agrega una entrada JSON/TOML en `sources/`. Ver [docs/jobs.md](../../docs/jobs.md) y [docs/sources.md](../../docs/sources.md).

---

## 9. `Identity Lookup` (`bs hunter` / `bs osint`) y reconocimiento de dominios

### ¿Cómo se compara con Sherlock, Maigret y Findomain?

Reúne enumeración de usuarios, subdominios pasivos, huellas tecnológicas, RDAP e IOC en un único binario Rust sin claves ni entornos virtuales Python.

### ¿Cuántas firmas de usuarios y huellas Wappalyzer incluye?

**480 firmas de usuarios** y **60 huellas tecnológicas compatibles con Wappalyzer**.

### ¿Qué fuentes pasivas de Certificate Transparency utiliza?

Consulta registros CT públicos sin tráfico activo intrusivo.

### ¿Cómo reduce falsos positivos con soft-404 y hash de favicon?

Valida firmas de cuerpo frente a patrones soft-404 y calcula hashes de favicon para confirmar identidad.

### ¿Soporta IANA RDAP y puntuación de pivote de dominio?

Sí, consulta endpoints oficiales IANA RDAP y evalúa relaciones entre infraestructuras.

### ¿Qué es el modo IOC TweetFeed v1?

Obtiene indicadores públicos de amenazas (IP, dominios, URL, hashes) sin claves API.

### ¿Es pasivo/solo lectura y protegido contra SSRF?

Sí, todas las consultas son pasivas y pasan por la guardia SSRF compartida.

### ¿Cómo lo ejecuto en modo JSON para CI o SOC?

Añade `--json` a `bs hunter <target>`. Ver [docs/hunter.md](../../docs/hunter.md).

---

## 10. `Universities & Scholarships`, `Travel, Visas & Maps` y `Papers, Books & Patents`

### ¿Qué subcomandos ofrece `bs academia`?

`uni`, `scholarships`, `tests`, `exchanges` y `visa` (10 portales oficiales de visas de estudiante). Ver [docs/academia.md](../../docs/academia.md).

### ¿Cómo comparo universidades con `bs academia uni`?

Ejecuta `bs academia uni --compare` con clasificación pública/privada de Wikidata.

### ¿Exporta `bs academia scholarships` fechas límite a `.ics`?

Sí, compatible con Google Calendar, Apple Calendar y Outlook.

### ¿Cuántos portales oficiales incluye `bs academia visa`?

**10 portales oficiales**, incluida la API JSON de GOV.UK.

### ¿Cómo cubre `bs visas --country <ISO2>` 15 portales y 8 tipos de visa?

Enruta directamente a **15 portales gubernamentales oficiales** en **8 tipos de visa**. Ver [docs/visas.md](../../docs/visas.md).

### ¿Cómo protege la guardia anti-suplantación en `bs visas`?

Valida cada URL frente a una lista permitida de dominios gubernamentales oficiales.

### ¿Soporta `bs papers` `--extract` y `--download` en acceso abierto legal?

Sí, en arXiv, OpenAlex, Semantic Scholar y Europe PMC sin eludir muros de pago.

### ¿Qué bibliotecas alimentan `bs books`?

Open Library, Internet Archive, DOAB, OpenStax/LibreTexts, Gutendex y Google Books (`free-ebooks`). Ver [docs/books.md](../../docs/books.md) y [docs/patents.md](../../docs/patents.md).

### ¿Qué proveedores alimentan `bs maps --preset`?

OpenStreetMap Nominatim y Overpass (sin claves), más soporte opcional de URLs de Google Maps. Ver [docs/maps.md](../../docs/maps.md).

---

## 11. `Startups, Investors & Grants` y patrocinadores

### ¿Qué modos admite `bs startups --mode`?

`launches`, `funding`, `funded`, `launch`, `sponsors` e `investors`. Ver [docs/startups.md](../../docs/startups.md).

### ¿Cómo consulta `bs investors` SEC EDGAR Form D/C y Form ADV sin claves?

Consulta directamente los registros públicos oficiales de SEC EDGAR y los enlaces IARD/SEC AdviserInfo. Ver [docs/investors.md](../../docs/investors.md).

### ¿Qué límite de tasa y User-Agent aplica a SEC EDGAR?

Intervalo mínimo de `110 ms` entre peticiones y un `User-Agent` identificativo conforme a Fair Access.

### ¿Qué directorios abiertos de inversores indexa?

OpenVC, Colaeb, FindFunding.vc, FishTank, NFX Signal y entradas del overlay `investors`.

### ¿Cómo descubre patrocinadores `bs sponsors`?

Combina OpenCollective GraphQL v2, GitHub Sponsors HTML público, bloques JSON-LD, ProPublica Nonprofit Explorer v2 (Form 990) y consultas de prensa/CFP. Ver [docs/sponsors.md](../../docs/sponsors.md).

### ¿Dónde están los catálogos de créditos y subvenciones (`bs free`)?

En `bs free`, con `--stack` para stacks gratuitos y `--compare` para matrices Markdown. Ver [docs/free.md](../../docs/free.md).

### ¿Cómo funcionan `bs shop` y `bs deals`?

`bs shop` consulta Open Food/Products/Beauty/Pet Food Facts, Open Prices, Wikidata y Frankfurter FX (`24h` TTL) con enlaces de comparación de vuelos/trenes y diagnósticos honestos `blocked_waf`/`captcha_required`. `bs deals` consulta CheapShark, OzBargain, DealNews RSS, páginas oficiales `/deals` y Reddit, bloqueando granjas SEO de cupones. Ver [docs/shop.md](../../docs/shop.md) y [docs/deals.md](../../docs/deals.md).

### ¿Qué conjuntos de datos `CC BY 4.0` se utilizan?

`curated startup credits catalog` (`bs free`) y `curated launch directory catalog` (`bs startups --mode launch`). Atribuciones en [NOTICE](../../NOTICE).

---

## 12. Noticias, `Media, Music & Sound` y `Events & Communities`

### ¿Cuántos feeds RSS/Atom verificados y países incluye `bs news`?

**258** feeds verificados en **32 países**, temas globales, Hacker News, Lobsters, Product Hunt y Dev.to.

### ¿Incluye importación OPML 2.0 y calendario económico Forex Factory?

Sí. Ver [docs/news.md](../../docs/news.md).

### ¿Qué fuentes sin claves usa `bs media`?

Wikimedia Commons (`gif`/`3d`), Openverse, NASA Library, Internet Archive (`gif`), Met Museum CC0, Art Institute of Chicago IIIF, Iconify (200k+ SVGs) y Poly Haven CC0.

### ¿Qué soporta `bs music`?

MusicBrainz, Cover Art Archive, ListenBrainz, LRCLIB (letras), Radio Browser, Wikidata y Openverse Audio (`--source itunes` opcional). Ver [docs/music.md](../../docs/music.md).

### ¿Cómo advierte `bs music --kind sfx` sobre licencias como BBC RemArc?

Marca explícitamente los audios no comerciales/restringidos para evitar usos indebidos.

### ¿Qué plataformas descubre `bs communities`?

`Reddit & Discord`, Threads, WhatsApp Channels, Facebook Groups, `X & Threads`, Lemmy, Matrix, Slack y foros web sin eludir Turnstile/CAPTCHA. Ver [docs/communities.md](../../docs/communities.md).

### ¿Qué hacen `bs doomscroll`, `bs intent`, `bs youtube --list-tracks` y `bs reddit`?

`bs doomscroll` agrega tendencias; `bs intent` extrae puntos de dolor y `DemandSummary`; `bs youtube --list-tracks` lista subtítulos sin descargar video; `bs reddit` usa respaldos públicos como PullPush y Arctic Shift.

---

## 13. Plataformas sociales y privacidad BYOK

### ¿Qué comandos sociales funcionan públicamente sin iniciar sesión?

`bs x`, `bs linkedin`, `bs insta`, `bs facebook` y `bs tiktok`.

### ¿Por qué las redes sociales estrictas devuelven resultados parciales?

Por muros de inicio de sesión y bloqueos anti-bot; Beast Search reporta datos parciales con advertencias explícitas en lugar de eludir la autenticación.

### ¿Cómo funcionan `--cookie-file` y `--cdp-url`?

Solo usan el archivo exportado por ti o tu propia instancia de navegador en ejecución; nunca acceden al perfil predeterminado.

### ¿Por qué TikTok aparece bloqueado por ISP en India y cómo responde `bs x`?

`bs tiktok` detecta el bloqueo regional y recurre a fragmentos de búsqueda validados por dominio. `bs x` usa FxTwitter y embeds de sindicación públicos. Ver [docs/x.md](../../docs/x.md).

---

## 14. `Git Intelligence`, docs, paquetes, diseño, `Fonts & Colors` y auditoría

### ¿Qué generan `bs git --arch` y `bs git --advise`?

`--arch` calcula un mapa Personalized PageRank de 4 capas (`alpha=0.85`, `25` iteraciones); `--advise` genera un ADR con capacidad QPS/almacenamiento y diagrama Mermaid. Ver [docs/git.md](../../docs/git.md).

### ¿Qué ofrecen `bs docs`, `bs pkg`, `bs design`, `bs ui`, `bs fonts`, `bs colors` y `bs audit`?

- `bs docs`: `--llms`, `--diff`, `--stackoverflow` y docs oficiales ([docs/docs.md](../../docs/docs.md)).
- `bs pkg`: **12 registros**, **9 familias de manifiestos**, avisos OSV y SBOM ([docs/pkg.md](../../docs/pkg.md)).
- `bs design`: extracción `DESIGN.md`, `--lint`, exportación DTCG/CSS/Tailwind v4 ([docs/design.md](../../docs/design.md)).
- `bs ui`: **156 librerías**, **50 temas** y **23 frameworks CRO** ([docs/ui.md](../../docs/ui.md)).
- `bs fonts`: **113 curadas** + **`1,700+`** de Fontsource, `--scale` y `--hygiene` ([docs/fonts.md](../../docs/fonts.md)).
- `bs colors`: `--from-image` (guardia de inflación `32 MiB`), WCAG/APCA y `--shadcn` ([docs/colors.md](../../docs/colors.md)).
- `bs audit`: 125+ reglas SEO/GEO/AEO, `--keywords` de 4 señales y `--a11y` ([docs/audit.md](../../docs/audit.md)).

---

## 15. Inteligencia de archivos locales y sesiones de IA

### ¿Es `bs local` (`bs find`) solo lectura y cerrado por defecto en MCP?

Sí. `features.local.enabled` es `false` y `allow_local_roots` está vacío hasta que apruebes carpetas explícitas. Bloquea incondicionalmente `.git`, `.ssh`, `.env*`, claves privadas y archivos de credenciales.

### ¿Qué inspeccionan `--props`, `--list-archive`, `--duplicates`, `--scan` y `--sessions`?

Metadatos + SHA-256 (`64 MiB`) + detección de spoofing MIME (`--props`), inspección de archivos sin extracción (`--list-archive`), duplicados por SHA-256 (`--duplicates`), escaneo heurístico offline (`--scan`) y búsqueda en **9 herramientas de IA** (`--sessions`: Claude Code, Claude Desktop, Codex, Cursor, Antigravity, Pi, Prime Agent, Google AI Studio y Gemini CLI). Ver [docs/local.md](../../docs/local.md).

---

## 16. Licencia, SDKs y solución de problemas

### ¿Qué licencia usa Beast Search y cómo solicitar una licencia comercial dual?

**`AGPL-3.0-only`** ([LICENSE](../../LICENSE)). Las organizaciones que no puedan adoptarla pueden solicitar una **licencia comercial dual** (ver [CLA.md](../../CLA.md)). Atribuciones `CC BY 4.0` en [NOTICE](../../NOTICE).

### ¿Qué SDKs se incluyen?

- **Rust:** `crates/bs-sdk` (más los 13 crates individuales)
- **Python:** `sdk/python/` (`beast-search`)
- **TypeScript:** `sdk/ts/` (`@priaansh-gupta/beast-search-sdk`)
- **Go:** `sdk/go/`

### ¿Todos los 15 crates Rust tienen `#![forbid(unsafe_code)]`?

Sí: `0` bloques `unsafe {`, `918` pruebas pasadas / `0` fallidas / `0` ignoradas en 46 suites y `0` CVEs (`cargo-audit`).

### ¿Cómo diagnostico enfriamientos (`HTTP 429`), `auth_required` o fallos en sitios protegidos?

Los enfriamientos por motor se manejan automáticamente. Para `auth_required`, usa fuentes sin claves o tokens BYOK opcionales. Para diagnósticos locales ejecuta `bs config show` y `bs bench --smoke`. En CI offline usa `--json` con comandos locales (`bs local`, `bs audit`, `bs skill-search`, `bs pkg --check-manifest`, `bs git --arch`).

---

## 17. Comparativa objetiva de código abierto

- **Firecrawl:** API en la nube / Docker por créditos. Beast Search: binario Rust único (`27.774 MiB`, `AGPL-3.0-only`), sin claves ni Docker.
- **Tavily / Exa / Perplexity Deep Research:** APIs hospedadas con claves y síntesis LLM. Beast Search: metabúsqueda local sin claves (RRF `k=60`) y enrutador de 4 etapas sin LLM.
- **Crawl4AI / Playwright:** Python/Node + Chromium (cientos de MiB por pestaña). Beast Search: BoringSSL TLS + QuickJS-NG (`41.42 MiB` RSS en 61 sitios).
- **SearXNG:** Docker + Python multiusuario. Beast Search: binario único con integración opcional `BS_SEARXNG_URL`.
- **Sherlock / Maigret / Findomain:** herramientas OSINT separadas. `bs hunter`: 480 firmas, 60 huellas Wappalyzer, CT pasivo, RDAP e IOC en un solo binario.
- **DataForSEO / Ahrefs:** bases comerciales de backlinks. `bs audit --keywords`: descubrimiento gratuito de 4 señales.
- **Snyk Agent Scan / SkillSpector / mcp-scanner:** escáneres comerciales/específicos. `bs skill-search`: análisis estático integrado con `--pin` / `--verify-pin` SHA-256.

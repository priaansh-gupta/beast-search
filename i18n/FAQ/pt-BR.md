# Perguntas Frequentes do Beast Search (`bs`)

Referência direta e objetiva para desenvolvedores, equipes e agentes de IA que usam o Beast Search (`bs`) `v0.4.0`.

Voltar para [README.md](../README/pt-BR.md) · [Índice de Documentação](../../docs/README.md) · [Recursos](../../FEATURES.md) · [Benchmarks](../../BENCHMARKS.md) · [Instalação](../../INSTALLATION.md)

---

## 1. Instalação e Execução

### Como instalo o Beast Search (`bs`) com `npx`, `npm`, `cargo` ou Docker?

Execute `npx @priaansh-gupta/beast-search` (Node.js 18+) para iniciar imediatamente e abrir o assistente interativo `bs install`. Você também pode instalar globalmente via `npm install -g @priaansh-gupta/beast-search`, compilar com `cargo install bs-cli` (Rust 1.98+), baixar um binário estático nas GitHub Releases ou rodar `ghcr.io/priaansh-gupta/beast-search:latest`. Veja [INSTALLATION.md](../../INSTALLATION.md).

### O `bs` precisa de Python, Node.js, Deno, Docker ou Chromium em tempo de execução?

Não. O binário compilado `bs` é autônomo e roda sem Python, Node.js, Deno, Docker ou Chromium headless. Ele usa impersonação TLS via BoringSSL e uma sandbox offline QuickJS-NG em vez de abrir vários navegadores.

### Qual é o tamanho do binário de release do `bs` e a velocidade da inicialização quente?

O binário de release Fat-LTO `bs.exe` (`v0.4.0`) tem `27.774 MiB` (`29,123,072` bytes) com mediana de `93.57 ms` na inicialização quente (`bs --version`, 5 execuções entre `86.45` e `130.43 ms`).

### Quais IDEs de IA e clientes MCP o `bs install` configura automaticamente?

O `bs install` detecta e configura clientes instalados, incluindo Google Antigravity, Claude Code, Claude Desktop, OpenAI Codex CLI, Cursor, OpenCode, VS Code Copilot, Gemini CLI, Windsurf, Cline e Zed. Ele lista apenas os clientes detectados na sua máquina.

### Como visualizo as alterações de configuração antes de aplicar com `bs install --dry-run`?

Execute `bs install --dry-run` (ou `bs install-mcp --dry-run`) para exibir exatamente quais entradas MCP serão adicionadas ou atualizadas sem modificar arquivos. Depois de revisar, execute `bs install` para aplicar.

### Como desinstalo o `bs` sem alterar outros servidores MCP?

Execute `bs uninstall` (alias `bs uninstall-mcp`). Ele remove apenas a entrada `beast-search` da configuração de cada cliente, preservando todos os outros servidores MCP e comentários intactos.

### Como executo o container mínimo somente leitura do GHCR para `bs mcp`?

Execute `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp`. Para descoberta progressiva das 45 ferramentas, adicione `--mode discover`.

### Como verifico e instalo atualizações com `bs update --check`?

Execute `bs update --check` para conferir a tag e os checksums da última GitHub Release sem alterar seu binário. Execute `bs update` para baixar e substituir o binário por uma build verificada.

---

## 2. Zero Chaves de API e BYOK Opcional

### Quais comandos do Beast Search funcionam gratuitamente sem chaves de API?

Meta-busca web, stealth fetch, extração, crawling, mapeamento, pesquisa profunda em 4 estágios, `Shopping & Coupons` (`bs shop`, `bs deals`), análise de segurança de skills, `jobs`, `Identity Lookup` (`bs hunter`/`bs osint`), docs de desenvolvedor, auditoria de pacotes, `Papers, Books & Patents` (acesso aberto legal), datasets, `Universities & Scholarships`, `Travel, Visas & Maps`, `Startups, Investors & Grants`, `Events, Vendors & Sponsors`, 258 feeds de notícias, `Media, Music & Sound` sem chaves, `Fonts & Colors`, design specs, auditorias `SEO`/`GEO`/`AEO`/`a11y` e inteligência local somente leitura funcionam todos sem chaves de API.

### Quando tokens BYOK opcionais são necessários?

Tokens BYOK (Bring-Your-Own-Key) opcionais nunca são exigidos para busca ou fetch essenciais. Eles só são necessários para cobertura autenticada mais profunda em redes sociais rígidas (X, LinkedIn, Instagram, TikTok, Reddit OAuth) ou provedores comerciais opcionais de mídia (Unsplash, Pexels, Pixabay, Freesound, Tenor, Giphy, Sketchfab).

### Como passo chaves opcionais com segurança sem colá-las no chat?

Configure chaves opcionais (`required: false`) pelos campos mascarados nativos do host — `user_config` em `mcpb/manifest.json`, `userConfig` em `.claude-plugin/plugin.json`, `variables` em `.cursor-plugin/plugin.json` — ou variáveis de ambiente locais. Nunca cole chaves de API, cookies ou OTPs no chat.

### O que acontece quando um token `${VAR}` opcional não está definido na config MCP?

Strings `${...}` não definidas ou não expandidas são tratadas como ausentes e ignoradas com segurança. O Beast Search volta automaticamente para o modo anônimo/sem chaves em vez de enviar cabeçalhos inválidos ou travar.

### O `bs` oculta segredos e cookies nos logs de depuração?

Sim. Todos os tokens, chaves de API e valores de cookie são mascarados como `[REDACTED]` nas implementações `Debug` e nos logs estruturados de diagnóstico.

### O `bs` lê, modifica ou automatiza meu perfil pessoal de navegador?

Não. O Beast Search nunca lê armazenamentos de cookies do navegador, não modifica perfis de usuário e não controla navegadores pessoais. Cookies de sessão são estritamente opt-in via `--cookie-file` ou variáveis de ambiente explícitas.

### Como os overlays `sources/` e importações OPML 2.0 estendem os feeds sem chaves?

O Beast Search suporta **14 overlays `sources/` seguros** para adicionar registros, feeds RSS, murais de vagas e diretórios de investidores/comunidades sem recompilar, além de importação **OPML 2.0** em `bs news`. Veja [docs/sources.md](../../docs/sources.md).

---

## 3. Modos MCP, Orçamento de Contexto e `ErrorEnvelope`

### Qual é a diferença entre os modos MCP `lean`, `discover`, `full` e `custom`?

- `--mode lean` *(padrão)* expõe `search` e `fetch` com baixíssimo custo de contexto.
- `--mode discover` expõe `search_tools` e `call_tool` como meta-roteador dinâmico para todas as **45** ferramentas.
- `--mode full` expõe todas as **45** ferramentas diretamente (adicione `--compact-schemas` para reduzir o texto).
- `--mode custom --tools <lista>` expõe apenas a lista exata separada por vírgulas que você precisa (ou `enabled_tools` em `config.toml`).

### Quantas ferramentas e caracteres o modo `discover` usa em comparação ao `full`?

`discover` expõe `2` ferramentas usando `1,022` caracteres RPC (`941` JSON de ferramentas, `~235` tokens) — redução de **`-96.3%`** em relação ao `full` (`43` ferramentas, `25,680` caracteres RPC, `~6,400` tokens). `lean` usa `2` ferramentas e `1,033` caracteres RPC (`~247` tokens).

### Como o modo `discover` evita sobrecarga de ferramentas no Turno 0?

Em vez de injetar 43 schemas JSON longos em todo prompt, `discover` anuncia apenas `search_tools` e `call_tool`. O agente busca ferramentas relevantes sob demanda, lê somente o schema necessário e invoca imediatamente.

### Quando devo usar `bs mcp --mode full --compact-schemas`?

Use quando seu cliente não lidar bem com meta-roteador e precisar ver todas as 45 ferramentas de imediato pela metade do custo de tokens (`12,952` caracteres RPC, `~3,218` tokens, **`-49.7%`**).

### Como habilito apenas ferramentas específicas com `--mode custom`?

Passe `--mode custom --tools search,fetch,docs,pkg,research` na CLI, ou defina `mcp_mode = "custom"` e `enabled_tools = [...]` no `config.toml`.

### Como executo `bs mcp` sobre Streamable HTTP com autenticação Bearer?

Execute `BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080`. O endpoint `/mcp` impõe limite de corpo de `1 MiB`, rate limit (`120` req/`60s` por IP), checagens de `Host`/`Origin` contra DNS rebinding e Bearer auth em binds não-loopback.

### O que acontece quando uma resposta MCP excede o limite de contexto?

Saídas grandes são compactadas e gravadas em arquivo de spill local (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`), retornando a indicação `[Truncated — Full output saved: <path>]`.

### O que é `ErrorEnvelope` e quais campos guiam novas tentativas automáticas?

Quando uma ferramenta falha, `bs mcp` retorna `isError: true` com `structuredContent` contendo `code`, `message`, `retryable`, `did_you_mean`, `retry_example` e `hint` (ex.: `blocked_captcha`, `rate_limited`, `upstream_timeout`, `not_found`, `network_error`, `invalid_query`), permitindo recuperação em uma única nova tentativa.

### Como `--text-only`, `--max-chars`, `--budget-tokens` e `--wrap-untrusted` economizam tokens?

Essas flags globais funcionam em todos os comandos CLI e chamadas MCP: `--text-only` remove formatação extra, `--max-chars <N>` e `--budget-tokens <N>` truncam com segurança para UTF-8 e blocos de código, e `--wrap-untrusted` envolve texto externo para neutralizar prompt injection.

---

## 4. Busca Web e Fetch Protegido por Bot

### Quais motores o `bs search` combina e como o RRF (`k=60`) ranqueia resultados?

`bs search` consulta simultaneamente DuckDuckGo (com fallback Lite), Bing, Yahoo, Startpage, Mojeek e Wikipedia, além de `BS_SEARXNG_URL` opcional. Os resultados são deduplicados, limpos de rastreadores e fundidos via Reciprocal Rank Fusion (`k=60`).

### Qual é a precisão da busca ao vivo em `bs bench --search`?

Na execução verificada `v0.4.0`, o Beast Search passou **`29 / 30` (`96.67%`)** consultas com mediana de `0.7565 s`, p95 `1.3159 s` e `20.57 MiB` RSS.

### Posso conectar minha instância própria de SearXNG via `BS_SEARXNG_URL`?

Sim. Defina `BS_SEARXNG_URL=http://127.0.0.1:8888` para incluir seu SearXNG na fusão de meta-busca.

### Quais provedores anti-bot passam em `bs bench --bots` e como o QuickJS-NG funciona?

A execução `v0.4.0` passou **`44 / 61` (`72.13%`)** sites (`1.4579 s` med, `5.1848 s` p95, `41.42 MiB` RSS): Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, In-house `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`. O `bs-challenge` inclui solucionador SHA-256 PoW nativo em Rust e sandbox offline QuickJS-NG (`16 MiB` heap, `256 KiB` stack, `5 s` timeout, zero acesso a disco/rede/processos).

### Como o `bs` protege contra SSRF, DNS rebinding e redirecionamentos maliciosos?

Toda requisição valida URLs contra esquemas não-HTTP(S), credenciais embutidas, `localhost`, faixas privadas/loopback/link-local/CGNAT/ULA IPv4 & IPv6, NAT64 e 6to4. Os sockets fixam o IP validado e revalidam cada redirecionamento (`MAX_REDIRECTS = 5`).

---

## 5. Pesquisa Profunda (4 Estágios)

O `bs research` executa um roteador determinístico puro em Rust sem chamar APIs de LLM: (1) classificação de intenção (`ResearchIntent`) e planejamento, (2) busca e fetch concorrentes com janela de atualidade (`FreshnessWindow`, `24h..5y`), (3) deduplicação MinHash, reranqueamento MMR e expansão de links 2-hop, e (4) síntese com citações inline `[1]..[N]`. Use `score_with_confidence` (RRF + corroboração + BM25F + autoridade de domínio), inspecione `FallbackMeta` quando houver poucas evidências e limite o tamanho com `--depth` e `--budget-tokens`. Para múltiplos comandos independentes use `bs search-batch`; para DAGs dependentes de até 32 etapas use `bs batch`.

---

## 6. Sidecars Locais Opcionais de IA (`Vision, OCR & Embeddings`)

Nenhum peso de modelo é incluído no binário `bs` (`27.774 MiB`). Em `config.toml`, `local_ai.tier` vem como `off` por padrão. O hook opcional `compact_stt` suporta `en`, `es`, `fr`, `de`, `it`, `pt` e `nl` quando habilitado externamente. Todos os 15 crates mantêm `#![forbid(unsafe_code)]` com zero FFI em C. Sem sidecars, 100% dos fluxos principais e das 45 ferramentas MCP continuam funcionando.

---

## 7. Segurança de Skills e Pinning de Supply Chain

`bs skill-search` (alias `bs skill`) faz análise estática sem execução de prompt injection (`PI-001..003`), smuggling Unicode (`UNI-001..004`), exfiltração (`EXFIL-001..003`), execução perigosa (`EXEC-001..005`), envenenamento MCP (`MCP-001..004`), typosquatting e SPDX (`SUP-001..003`). Gera nota `0..=100` e veredito `Safe`, `Caution` ou `DoNotInstall` com evidência `file:line`. Use `--pin skill.pin.json` e `--verify-pin skill.pin.json` para detectar rug pulls. Arquivos `.zip` são limitados a `16 MiB` com proteção contra path traversal. Veja [docs/skill-search.md](../../docs/skill-search.md).

---

## 8. Vagas (`bs jobs`)

`bs jobs` consulta endpoints públicos de **533 empregadores em 10 APIs ATS**, 8 feeds remotos ao vivo, 109 murais regionais e busca pública LinkedIn Guest Jobs sem cookies. Suporta compatibilidade com currículo local, comparação entre execuções e pontuação de autenticidade. Veja [docs/jobs.md](../../docs/jobs.md).

---

## 9. `Identity Lookup` (`bs hunter` / `bs osint`)

Consolida **480 assinaturas de handle**, **60 fingerprints compatíveis com Wappalyzer**, Certificate Transparency passivo, detecção de soft-404, hash de favicon, RDAP oficial da IANA e IOCs TweetFeed v1 em um único binário Rust passivo, somente leitura e protegido contra SSRF. Use `--json` para pipelines CI/SOC. Veja [docs/hunter.md](../../docs/hunter.md).

---

## 10. Universidades, Vistos, Artigos, Livros e Mapas

- `bs academia`: `uni --compare`, `scholarships` (exporta `.ics`), `tests`, `exchanges` e `visa` (10 portais estudantis oficiais). Veja [docs/academia.md](../../docs/academia.md).
- `bs visas --country <ISO2>`: 15 portais governamentais oficiais e 8 tipos de visto com validação anti-spoofing de domínio oficial. Veja [docs/visas.md](../../docs/visas.md).
- `bs papers` e `bs books`: arXiv, OpenAlex, Semantic Scholar, Europe PMC, Open Library, Internet Archive, DOAB, OpenStax/LibreTexts, Gutendex e Google Books (`free-ebooks`), sempre apenas acesso aberto legal.
- `bs maps`: OpenStreetMap Nominatim e Overpass sem chaves. Veja [docs/maps.md](../../docs/maps.md).

---

## 11. Startups, Investidores, Compras e Ofertas

- `bs startups --mode`: `launches`, `funding`, `funded`, `launch`, `sponsors` e `investors`.
- `bs investors`: SEC EDGAR `Form D`/`Form C` e links `Form ADV` com governador de `110 ms`, além de OpenVC, Colaeb, FindFunding.vc, FishTank e NFX Signal.
- `bs sponsors`: OpenCollective GraphQL v2, GitHub Sponsors, JSON-LD e ProPublica 990.
- `bs free`: planos gratuitos e créditos (`--stack`, `--compare`). Atribuições `CC BY 4.0` em [NOTICE](../../NOTICE).
- `bs shop`: busca de produtos, códigos de barras, câmbio Frankfurter (`24h` TTL) e links de voos/trens com matemática decimal exata (`Money`).
- `bs deals`: CheapShark, OzBargain, DealNews e Reddit bloqueando fazendas de cupons SEO via `BLOCKED_COUPON_FARM_DOMAINS`.

---

## 12. Notícias, Mídia, Música e Comunidades

- `bs news`: **258** feeds RSS/Atom em **32 países**, OPML 2.0 e calendário econômico Forex Factory.
- `bs media`: Wikimedia Commons, Openverse, NASA, Internet Archive, Met CC0, Art Institute of Chicago IIIF, Iconify (200k+ SVGs) e Poly Haven CC0.
- `bs music`: MusicBrainz, Cover Art Archive, ListenBrainz, LRCLIB, Radio Browser, Wikidata e Openverse Audio, com avisos de licença em `--kind sfx` (ex.: BBC RemArc não comercial).
- `bs communities`, `bs doomscroll`, `bs intent`, `bs youtube --list-tracks` e `bs reddit` (com fallback PullPush/Arctic Shift sem chaves).

---

## 13. Redes Sociais e Privacidade BYOK

`bs x`, `bs linkedin`, `bs insta`, `bs facebook` e `bs tiktok` usam endpoints públicos e dorks `site:` validados por domínio sem login. Quando há bloqueios rígidos ou ISP block (como TikTok na Índia), avisos explícitos são exibidos. Use `--cookie-file` ou `--cdp-url` apenas de forma explícita; perfis pessoais nunca são acessados.

---

## 14. Git Intelligence, Docs, Pacotes, Design, Fontes, Cores e Auditoria

- `bs git --arch` (Personalized PageRank `alpha=0.85`, 25 iterações) e `bs git --advise` (ADR, dimensionamento e Mermaid).
- `bs docs --llms`, `--diff <pkg>@<v1>..<v2>` e `--stackoverflow`.
- `bs pkg`: **12 registries**, **9 famílias de manifesto**, avisos OSV, `--upgrade-plan`, SPDX e SBOM.
- `bs design --lint`, `--export dtcg|css|tailwind` e `--breakpoints`.
- `bs ui`: **156 bibliotecas UI**, **50 temas** e **23 frameworks CRO**.
- `bs fonts`: **113 fontes curadas** + **`1,700+`** via `--fontsource`, `--scale` e `--hygiene`.
- `bs colors`: `--from-image` (guarda inflate `32 MiB`), `--combos` (WCAG/APCA) e `--shadcn`.
- `bs audit`: 125+ regras SEO/GEO/AEO, PageRank `redb`, `--a11y` e `--keywords` (4 sinais sem API paga).

---

## 15. Arquivos Locais e Histórico de Sessões de IA

`bs local` (`bs find` / `bs files`) é **100% somente leitura** e fail-closed no MCP até você configurar `allow_local_roots` e `features.local.enabled`. Bloqueia incondicionalmente `.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure`, `.env*`, chaves SSH e credenciais. Oferece `--props` (SHA-256 até `64 MiB` + detecção MIME), `--list-archive` (sem extrair), `--duplicates`, `--all-drives`, `--scan` e `--sessions` (busca logs de 9 ferramentas de IA). Veja [docs/local.md](../../docs/local.md).

---

## 16. Licença, SDKs e Solução de Problemas

O Beast Search `v0.4.0` é licenciado sob **`AGPL-3.0-only`** ([LICENSE](../../LICENSE)) com opção de **Licença Dual Comercial** ([CLA.md](../../CLA.md)). Possui SDKs em **Rust** (`bs-sdk`), **Python** (`sdk/python/`), **TypeScript** (`sdk/ts/`) e **Go** (`sdk/go/`). Todos os 15 crates usam `#![forbid(unsafe_code)]` (`0` blocos `unsafe {`, `0` CVEs). Em caso de `cooldown (CAPTCHA)` ou `HTTP 429`, o roteamento contorna automaticamente o motor limitado. Use `bs config show` e `bs bench --smoke` para diagnóstico rápido.

---

## 17. Comparação Factual Open-Source

- **Firecrawl:** API em nuvem/Docker com cobrança por crédito vs binário Rust local único (`27.774 MiB`, `AGPL-3.0-only`) sem chaves.
- **Tavily / Exa / Perplexity Deep Research:** APIs hospedadas vs meta-busca concorrente RRF (`k=60`) e pesquisa 4 estágios determinística local.
- **Crawl4AI / Playwright:** Python/Node + Chromium pesado vs BoringSSL TLS + sandbox QuickJS-NG (`41.42 MiB` RSS).
- **SearXNG:** meta-busca Docker/Python vs binário único com integração opcional via `BS_SEARXNG_URL`.
- **Sherlock / Maigret / Findomain:** ferramentas OSINT separadas vs `bs hunter` integrado (`480` handles, `60` fingerprints).
- **DataForSEO / Ahrefs:** bases pagas de backlinks vs `bs audit --keywords` gratuito em 4 sinais.
- **Snyk Agent Scan / SkillSpector:** scanners comerciais/ecossistema vs `bs skill-search` embutido com `--pin` / `--verify-pin`.

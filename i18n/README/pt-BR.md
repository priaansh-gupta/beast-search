<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs): Busca web em Rust sem chaves de API, stealth fetch, pesquisa profunda, compras e cupons, Identity Lookup e servidor MCP de 1 ferramenta" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Lançamento v0.5.1" /></a>
  <img src="https://img.shields.io/badge/rust-1.101%2B-c74d33.svg" alt="Rust 1.101+" />
  <img src="https://img.shields.io/badge/crates-14%20pure%20safe%20Rust-1D1B1A.svg" alt="14 crates pure safe-Rust" />
  <img src="https://img.shields.io/badge/memory-~12%20MiB%20RSS-c7964d.svg" alt="~12 MiB RSS" />
  <img src="https://img.shields.io/badge/MCP-1%20tool%20%2F%2053%20actions-c7964d.svg" alt="MCP 1 ferramenta bs_run (53 ações)" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-68%20guides-839794.svg" alt="68 guias" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="Licença: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Pare de pagar tarifas de API por crédito ou subir gigabytes de Chrome headless apenas para pesquisar na web.**
**Um único binário pure safe-Rust (`v0.5.1`, MSRV `1.101`) entrega 40 fluxos de busca, pesquisa, mercados e inteligência sem chaves de API como CLI, servidor MCP de 1 ferramenta (`bs_run`, `readOnlyHint: true`, `53` ações canônicas) e SDK em 4 linguagens.**

Sem Python, Node.js, Deno, Docker ou Chromium. Zero chaves de API obrigatórias. Na instalação, o `bs` prepara seu **runtime local compactado** (`static-embed` para indexação semântica no dispositivo, `~29 MiB` em cache / `~3.7 MiB` empacotado, verificado por SHA-256), rodando **100% localmente na sua CPU** sem chamadas à nuvem e com fallback offline elegante. A extração estruturada (`compact-extract`) usa parsers determinísticos rápidos em Rust puro (`JSON-LD`, blobs de hidratação, tabelas HTML, densidade DOM, extratores PDF/markup) sem download de modelo neural de extração.

```bash
npx @priaansh-gupta/beast-search
```

*Executa imediatamente e inicia a configuração interativa `bs install`. Veja [todas as opções de instalação](#instalação-rápida-e-conexão-com-seu-agente-de-ia) para Homebrew, Scoop, Cargo, Python (`uvx`) e Docker.*

**[Instalação rápida](#instalação-rápida-e-conexão-com-seu-agente-de-ia)** · **[Recursos](../../FEATURES.md)** · **[Documentação (68 guias)](../../docs/README.md)** · **[Benchmarks](../../BENCHMARKS.md)** · **[FAQ](../FAQ/pt-BR.md)** · **[SDKs](#sdks-e-pacotes)** · **[Segurança e licença](#segurança-privacidade-e-licenciamento)**

---

## Matriz de recursos

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Matriz de recursos Beast Search com 40 cartões (20 à esquerda, 20 à direita)" width="100%" />
</p>

| Core Web, IA, Dev e Design | Ecossistemas, Descoberta e Dia a Dia |
| :--- | :--- |
| **Web Search**: Resultados limpos e ranqueados de vários motores sem chaves de API | **Startups, Investors & Grants**: Acompanhe lançamentos, rodadas, registros de investidores e editais não dilutivos |
| **Stealth Fetch**: Leia páginas modernas protegidas sem desperdiçar memória de navegador | **Lead Finder**: Identifique sinais públicos éticos de compra B2B/B2C em empresas e comunidades |
| **Smart Extract**: Transforme páginas complexas, PDFs, documentos e planilhas em Markdown | **Events, Vendors & Sponsors**: Encontre locais, fornecedores, comunidades públicas e patrocinadores |
| **Document Index**: Árvores de seções sem embeddings, pontuação de boilerplate e tabelas limpas | **Shopping & Coupons**: Compare produtos no mundo todo, ajuste moedas e ache descontos reais |
| **Site Crawl & Map**: Descubra a estrutura inteira de um site, sitemaps e páginas-chave em segundos | **Legal & Finance**: Pesquise legislação oficial, regulações, jurisprudência e arquivos públicos em 7 jurisdições |
| **Deep Research**: Gere resumos estruturados e citados com fontes corroboradas e recentes | **Consumer Safety**: Verifique recalls globais, bulas, preços e notas alimentares em 26 fontes |
| **Multi-Step Workflows**: Encadeie DAGs de 32 etapas com 10 presets `recipes/*.json` prontos | **APIs, Free Tiers & Alternatives**: Explore APIs públicas curadas e monte uma stack inicial gratuita |
| **Price & Page Watch**: Monitore menores preços, reposição de estoque e diffs JSONPath/CSS localmente | **Global Markets, Trade & Crypto**: Indicadores macro, comércio e mercados read-only (`markets` #53) com aviso obrigatório |
| **On-Device Intelligence**: Indexação semântica CPU `static-embed` (`~29 MiB` em cache) + extração determinística | **Jobs & Hiring**: Parsers ATS em Rust puro, specs multi-board, JSON-LD, facetas sem LLM e `bs jobs --analyze` |
| **Skill Search**: Descubra skills de agentes e verifique riscos antes de instalar | **Web & Identity Check**: `bs hunter --site` passivo (headers, TLS, DoH DNS, blocklists) + footprints |
| **Live Docs**: Obtenha documentação atualizada de frameworks, bibliotecas e linguagens | **Universities & Scholarships**: Compare universidades, bolsas, vestibulares e intercâmbios |
| **Open Datasets**: Reranker multi-fonte, licenças e prévia HF mais checagens heurísticas de qualidade | **Papers, Books & Patents**: arXiv, bioRxiv, medRxiv, Crossref, BibTeX/RIS e livros de proveniência |
| **Package Safety & Bugs**: `bs vuln`/`cve`/`sec` (NVD 2.0, KEV, EPSS, OSV, GHSA, MITRE) + export SARIF | **News & Trends**: Feeds RSS/Atom em streaming via `quick-xml`/`feed-rs` (`bs-social::news`), calendários e tendências |
| **Security Scanner**: Regras estáticas passivas de segredos, links OWASP, PR diff-gating e triagem | **Media, Music & Sound**: Encontre imagens, vídeos, ícones, faixas, letras, rádio e efeitos sonoros gratuitos |
| **Git Intelligence**: `bs git --anatomy`, mapas PageRank, sugestões ADR e `estimated_tokens_saved` | **Reddit & Discord**: Descubra discussões reais, dores de usuários e servidores públicos ativos |
| **SEO, GEO & AEO**: Identifique lacunas de ranking, prontidão para IA, keywords e acessibilidade | **X & Threads**: Acompanhe conversas públicas, atualizações e debates em microblogs |
| **Design Systems**: Capture cores, espaçamentos e tokens de sites ativos em specs prontas | **YouTube, TikTok & IG**: IDs de Shorts/embed/live, `oEmbed`, legendas e `--media-sidecar` opcional |
| **UI & Themes**: Escolha bibliotecas de componentes curadas, temas e padrões de conversão | **Travel, Visas & Maps**: Consulte guias oficiais de visto governamental e locais próximos |
| **Fonts & Colors**: Explore fontes abertas, escalas tipográficas fluidas e paletas acessíveis | **File Search**: Inspecione arquivos locais com `grep-searcher`, duplicatas, metadados, ameaças e chats de IA |
| **Intent & Pain Points**: Encontre intenções de compra, reclamações e comparações com análise de sentimento | **Analytics & Monitoring**: `bs status --json`, `bs analytics` (`redb`), `bs hook` e canários semanais |

---

## Benchmarks e fatos verificados `v0.5.0`

Os números finais LLVM PGO do `bs 0.5.0` estão em [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json) e [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Métrica | Resultado verificado `v0.5.0` | Detalhe |
| :--- | :--- | :--- |
| **Workspace e toolchain** | **`14` crates pure safe-Rust** | MSRV **`1.101`** (Rust `1.101.0`, Edition `2024`, `trim-paths = "object"`) |
| **Testes automatizados** | **`6,414` Rust (+ `53` doc) + `75` Go/Py/TS = `6,489`** | `0` falhas, `0` ignorados |
| **Segurança e licenças** | **`0` CVEs · `cargo deny` exit `0`** | `#![forbid(unsafe_code)]`, `96` entradas verificadas no clone-ledger |
| **Pacotes de dados (`ruzstd`)** | **`10` pacotes Tier-A (`636,640 B`)** | Comprimidos frente ao limite de `15 MiB` (`4.05%`) |
| **MCP `bs_run` (200 chamadas)** | **`0.18 ms` `p50` / `0.31 ms` `p95`** | `1` ferramenta (`53` ações), `11.71 MiB` RSS, `0` erros |
| **Cold start e binário (PGO `v0.5.0`)** | **`53.74 ms` mediana (`--version`)** | `55.86 ms` `status --json`, `44.74 MiB` (`46,909,440` B), `0.10%` deriva em 1k req |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Comparação de Benchmarks Beast Search v0.5.0" width="100%" />
  </picture>
</p>

<!-- sanitize:comparison-start -->
### Quando combinar / Como se compara

Posicionamento factual diante de fluxos open-source e hospedados populares:

| Abordagem | Beast Search (`bs`) | Fluxo alternativo |
| :--- | :--- | :--- |
| **URL-to-Markdown e Crawling** | Um único binário Rust local, zero custo por crédito, sem Docker | APIs hospedadas (ex.: Firecrawl) trocam execução local por filas gerenciadas na nuvem |
| **Busca para agentes e citações** | Busca multi-motor sem chave e resumos de 4 estágios com citações | Ferramentas API-first (ex.: Tavily, Exa, Perplexity) oferecem índices gerenciados e síntese LLM |
| **Fetch de páginas protegidas** | Impersonação TLS leve e JS em sandbox | Navegadores headless (ex.: Crawl4AI, Playwright) rodam Chromium completo para apps pesados |
| **Meta-Search self-hosted** | Motores embutidos em um binário + suporte opcional ao SearXNG | SearXNG self-hosted fornece UI web multiusuário e servidor Python via Docker |
| **Identity Lookup** | Handles, domínios, tech stack, RDAP, CT e checagens IOC em um comando | Ferramentas dedicadas (ex.: Sherlock, Maigret, Findomain) focam em uma tarefa de recon |
| **Auditorias SEO, GEO e AEO** | Descoberta de keywords por sinais públicos, auditorias e acessibilidade | Suítes comerciais (ex.: DataForSEO, Ahrefs) adicionam clickstream e backlinks proprietários |
| **Segurança de skills** | Varredura estática e fixação contra adulteração antes da instalação | Scanners enterprise (ex.: Snyk Agent Scan, SkillSpector) integram com painéis de políticas |
<!-- sanitize:comparison-end -->

---

## Instalação rápida e conexão com seu agente de IA

### 1. Instale a CLI

**npm (Node.js ≥ 18):**

```bash
npm install -g @priaansh-gupta/beast-search && bs install
```

**macOS / Linux (Homebrew):**

```bash
brew install priaansh-gupta/search/beast-search
```

**Windows (Scoop):**

```bash
scoop bucket add search https://github.com/priaansh-gupta/search-scoop && scoop install beast-search
```

**Binário Rust pré-compilado (Cargo Binstall):**

```bash
cargo binstall bs-cli
```

**Launcher Python (sem Rust/Node):**

```bash
uvx --from beast-search-cli bs --version
```

**Docker (contêiner somente leitura):**

```bash
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Conecte seu IDE de código com IA

Execute `bs install` (ou `bs install --dry-run`) para configurar os clientes instalados sem afetar outros servidores MCP. Remova quando quiser com `bs uninstall`.

<!-- sanitize:comparison-start -->
| IDE / Agente | Configuração |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` e depois `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (TUI interativa de seleção múltipla) |
<!-- sanitize:comparison-end -->

### 3. Execute o servidor MCP de 1 ferramenta (`bs_run`)

```bash
bs mcp                                                                            # stdio: 1 ferramenta (bs_run, 53 ações)
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"  # Streamable HTTP /mcp
```

Cada erro retorna um envelope estruturado de autorrecuperação (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) para que humanos e agentes de IA se recuperem na próxima tentativa.

---

## Arquitetura

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Arquitetura do workspace pure safe-Rust com 14 crates do Beast Search" width="100%" />
</p>

---

## Catálogo de recursos e documentação

Cada capacidade conta com um guia em **[`docs/README.md`](../../docs/README.md)** (`68` guias Markdown):

| Categoria | Guias | Principais fluxos |
| :--- | :---: | :--- |
| **Core Web, Pesquisa e Config** | `12` | Busca web, stealth fetch, extração Markdown, crawl e mapa de site, batch DAG, receitas (`recipes/*.json`), deep research, overlays personalizados, SDKs |
| **Desenvolvedor, Segurança e Design** | `11` | Documentação ao vivo, arquitetura git, auditoria de pacotes, segurança de skills, Identity Lookup, auditorias SEO/GEO/AEO, design systems, UI, fontes, cores, APIs e tiers gratuitos |
| **Dados, Mercados, Comércio e Descoberta** | `31` | Compras e cupons, Lead Finder (`prospects`), busca jurídica (`legal`), segurança do consumidor (`safety`), mercados globais (`markets` #53), vagas, startups, investidores, editais, patrocinadores, universidades e bolsas, viagens e vistos, artigos, livros, patentes, datasets, notícias, comunidades, música e SFX, mídia, mapas e plataformas sociais |
| **Arquivos locais, MCP, Operações e Plataforma** | `14` | Inteligência de arquivos somente leitura, watch, sessões de IA, MCP `bs_run` de 1 ferramenta, skill unificada (`1` + `7` refs), instalador, benchmarks, autoatualização, shell, [`auth`](../../docs/auth.md), [`analytics`](../../docs/analytics.md), [`hooks`](../../docs/hooks.md), [`runtime`](../../docs/runtime.md), [`monitoring`](../../docs/monitoring.md) |

---

## SDKs e pacotes

| Ecossistema | Pacote | Ideal para |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.5.1"` ([guia](../../docs/sdk.md)) | Builders tipados nativos, hooks, webhooks seguros SSRF ou incorporação direta de crates |
| **Python** | [`beast-search`](../../sdk/python/) (`pip install beast-search`) | Pipelines de IA tipados e fluxos de dados |
| **Python CLI** | [`beast-search-cli`](../../packaging/pypi-cli/) (`uvx --from beast-search-cli bs`) | Launcher binário verificado por SHA-256 (sem Rust/Node) |
| **TypeScript** | [`@priaansh-gupta/beast-search-sdk`](../../sdk/ts/) (`npm install @priaansh-gupta/beast-search-sdk`) | SDK ESM sem dependências para Node.js, web apps e toolchains de agentes |
| **Go** | [`github.com/priaansh-gupta/beast-search/sdk/go`](https://pkg.go.dev/github.com/priaansh-gupta/beast-search/sdk/go@v0.5.1) | Serviços backend leves que encapsulam a CLI local `bs` |
| **npm CLI** | `@priaansh-gupta/beast-search` | Instalação instantânea com verificação automática SHA-256 (sem toolchain Rust) |

---

## Segurança, privacidade e licenciamento

- **Segurança de memória e dependências:** `#![forbid(unsafe_code)]` em todos os `14` crates do workspace e em `bs-cli/src/main.rs` (`0` blocos `unsafe {`); `cargo audit` **`0` vulnerabilidades**, `cargo deny` exit `0` (veja [`SECURITY.md`](../../SECURITY.md)).
- **Padrões fail-closed:** `allow_local_roots = []` em toda ação MCP de caminho local com bloqueio taint de `batch` por ferramenta; chaveiro do SO em `bs auth` fail-closed (`KEYRING_UNAVAILABLE`, exceto com `--accept-tos --allow-plaintext-auth-file` explícito).
- **SSRF e DNS Pinning:** Rejeita esquemas não HTTP(S), credenciais, `localhost`, IPv4/IPv6 privados/loopback/link-local/CGNAT/ULA, NAT64 e 6to4; fixa IPs validados e revalida cada redirecionamento (`MAX_REDIRECTS = 5`).
- **Sandbox QuickJS-NG offline:** Heap `16 MiB`, stack `256 KiB`, interrupção `5s`; sem acesso a sistema de arquivos, rede, processos ou env.
- **Proteção anti-spoofing de vistos oficiais:** `bs visas` restringe portais a domínios governamentais oficiais verificados e evita taxas obsoletas hardcoded.
- **Licença:** Publicado sob **[`AGPL-3.0-only`](../../LICENSE)**. Uma **Licença Dual Comercial** está disponível para organizações que não podem adotar `AGPL-3.0-only` (veja [`CLA.md`](../../CLA.md)).

---

[Contribuindo](../../CONTRIBUTING.md) · [Código de conduta](../../CODE_OF_CONDUCT.md) · [Governança](../../GOVERNANCE.md) · [Mantenedores](../../MAINTAINERS.md) · [Política de segurança](../../SECURITY.md) · [Acessibilidade](../../ACCESSIBILITY.md) · [Atualização](../../UPGRADING.md) · [FAQ](../FAQ/pt-BR.md) · [Changelog](../../CHANGELOG.md) · [CLA](../../CLA.md) · [Índice LLM](../../llms.txt) · [Referência LLM completa](../../llms-full.txt)

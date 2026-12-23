<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs) — Pesquisa web em Rust sem chaves de API, stealth fetch, pesquisa profunda, compras e cupons, Identity Lookup e servidor MCP" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.3.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/binary-26.92%20MiB-1D1B1A.svg" alt="Binário 26.92 MiB" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 blocos unsafe" />
  <img src="https://img.shields.io/badge/MCP-43%20tools-c7964d.svg" alt="MCP 43 ferramentas" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-62%20guides-839794.svg" alt="62 guias" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="Licença: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Pare de pagar por crédito em APIs ou subir gigabytes de Chrome headless só para pesquisar na web.**
**Um único binário Rust de 26.92 MiB entrega mais de 32 fluxos de trabalho sem chaves de API para pesquisa, investigação profunda, compras e inteligência — pronto como Plugin de Agente de IA, CLI standalone e SDK multilíngue.**

Sem necessidade de Python, Node.js, Deno, Docker ou Chromium.

```bash
npx @priaansh-gupta/beast-search   # Execute imediatamente e abra o `bs install` interativo
```

**[Instalação Rápida](#instalação-rápida-e-conexão-com-seu-agente-de-ia)** · **[Recursos](../../FEATURES.md)** · **[Documentação (62 Guias)](../../docs/README.md)** · **[Benchmarks](../../BENCHMARKS.md)** · **[FAQ](../faq/pt-BR.md)** · **[SDKs](#sdks-e-pacotes)** · **[Segurança e Licença](#segurança-privacidade-e-licenciamento)**

---

## Matriz de Recursos

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Matriz de recursos de 32 cartões do Beast Search (16 à esquerda, 16 à direita)" width="100%" />
</p>

| Web Essencial, IA, Dev e Design | Ecossistemas, Descoberta e Dia a Dia |
| :--- | :--- |
| **Pesquisa Web** — Resultados limpos e ranqueados de múltiplos motores sem chaves de API | **Startups, Investidores e Subsídios** — Acompanhe lançamentos, rodadas ativas, registros de investidores e editais não dilutivos |
| **Stealth Fetch** — Leia páginas modernas e protegidas sem o consumo excessivo de memória de um navegador | **Eventos, Fornecedores e Patrocinadores** — Encontre locais, fornecedores locais, comunidades públicas e patrocinadores de edições anteriores |
| **Extração Inteligente** — Transforme páginas poluídas, PDFs, documentos e planilhas em Markdown legível | **Compras e Cupons** — Compare produtos globalmente, veja preços ajustados por moeda e encontre ofertas confiáveis |
| **Rastreamento e Mapa de Site** — Descubra a estrutura inteira de um site, sitemaps e páginas-chave em segundos | **APIs e Planos Gratuitos** — Navegue por APIs públicas curadas e monte uma stack inicial gratuita para qualquer projeto |
| **Pesquisa Profunda** — Receba resumos estruturados e citados com fontes corroboradas e resultados recentes | **Personalização** — Adicione seus próprios feeds, diretórios e preferências sem arriscar os padrões integrados |
| **Fluxos em Lote** — Encadeie dezenas de etapas para executar pesquisas em várias partes de uma só vez | **Vagas** — Pesquise empregadores verificados, feeds ao vivo e murais regionais com compatibilidade inteligente de perfil |
| **Visão, OCR e Embeddings**\* — Complementos locais opcionais que leem imagens e economizam tokens de IA | **Identity Lookup** — Verifique nomes de usuário públicos, domínios, stacks tecnológicas e pegadas online em uma única passada |
| **Busca de Skills** — Descubra skills de agentes e analise riscos antes que toquem no seu ambiente | **Universidades e Bolsas** — Compare instituições globais, bolsas, exames de admissão e programas de intercâmbio |
| **Documentação ao Vivo** — Obtenha docs atualizadas de frameworks, bibliotecas e linguagens sem chutes obsoletos | **Artigos, Livros e Patentes** — Pesquise artigos open-access legais, livros em domínio público e patentes globais |
| **Datasets Abertos** — Encontre conjuntos de dados públicos limpos para pesquisa, analytics e machine learning | **Notícias e Tendências** — Acompanhe notícias globais e locais, calendários econômicos e tópicos em alta na comunidade |
| **Pacotes e Segurança** — Audite dependências, identifique vulnerabilidades conhecidas e planeje atualizações seguras | **Mídia, Música e Som** — Encontre imagens, vídeos, ícones, faixas, letras, rádios e efeitos sonoros gratuitos |
| **Inteligência Git** — Entenda repositórios desconhecidos rapidamente com mapas de arquitetura e análise de mudanças | **Reddit e Discord** — Descubra discussões reais, dores de usuários e servidores públicos ativos |
| **SEO, GEO e AEO** — Identifique lacunas de ranqueamento, problemas de prontidão para IA, palavras-chave e correções de acessibilidade | **X e Threads** — Acompanhe conversas públicas, atualizações e debates em microblogs |
| **Design Systems** — Capture cores, espaçamentos e tokens de sites ao vivo em especificações prontas para uso | **YouTube, IG e Facebook** — Pesquise vídeos, legendas, transcrições e perfis públicos de criadores |
| **UI e Temas** — Escolha entre bibliotecas de componentes curadas, presets de tema e padrões de conversão | **Viagens, Vistos e Mapas** — Explore guias oficiais de visto governamentais e descoberta rica de lugares locais |
| **Fontes e Cores** — Explore fontes abertas, gere escalas tipográficas fluidas e valide paletas acessíveis | **Busca de Arquivos** — Inspecione arquivos locais com segurança para duplicatas, metadados, ameaças e chats antigos de IA |

*\*Os ganchos opcionais de **Visão, OCR e Embeddings** vêm desativados por padrão, não incluem pesos de modelo embutidos e fazem fallback limpo quando não configurados.*

---

## Benchmarks

Todos os números abaixo são da build verificada da release **`v0.3.0`**. Detalhamento completo dos 61 sites e comandos reproduzíveis: [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Métrica | Resultado Verificado `v0.3.0` | Detalhe |
| :--- | :--- | :--- |
| **Tamanho do binário** | **`26.916 MiB`** (`28,223,488` B) | Executável único stripped (`bs 0.2.0`) |
| **Inicialização quente** | **`61.28 ms`** mediana | 3 execuções quentes (`59.64`–`90.36 ms`) |
| **Busca ao vivo (30 consultas)** | **`29 / 30` (`96.67%`)** | `0.7565 s` med, `1.3159 s` p95, `20.57 MiB` RSS |
| **Fetch protegido por bot (61 sites)** | **`44 / 61` (`72.13%`)** | `1.4579 s` med, `5.1848 s` p95, `41.42 MiB` RSS |
| **Parse HTML (`bs_5000`)** | **`1.0099 ms`** média | **`37.3×`** mais rápido que a baseline em Python (`37.70 ms`) |
| **MCP `discover` (2 ferramentas)** | **`1,022` caracteres RPC** | `~235` tokens (**`-96.5%`** vs catálogo completo) |
| **MCP `lean` (2 ferramentas)** | **`1,033` caracteres RPC** | `~247` tokens (modo leve padrão) |
| **MCP `full --compact-schemas` (43)** | **`13,598` caracteres JSON** | `~3,400` tokens (`-49.6%` vs catálogo completo) |
| **MCP `full` (43 ferramentas)** | **`26,993` caracteres JSON** | `~6,748` tokens (baseline) |
| **Testes e segurança** | **`710` passaram / `0` falharam / `0` ignorados** | `0` blocos `unsafe`, `0` CVEs conhecidas |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Comparação de Benchmarks do Beast Search v0.3.0" width="100%" />
  </picture>
</p>

### Como Se Compara

Posicionamento factual entre fluxos de trabalho open-source e hospedados comuns:

| Abordagem | Beast Search (`bs`) | Fluxo Alternativo |
| :--- | :--- | :--- |
| **URL para Markdown e Crawling** | Binário Rust local único, zero custo por crédito, sem Docker | APIs hospedadas (ex.: Firecrawl) trocam execução local por filas gerenciadas na nuvem |
| **Busca para Agentes e Pesquisa Citada** | Busca multimotor sem chaves e resumos citados em 4 estágios | Ferramentas de busca via API (ex.: Tavily, Exa, Perplexity) oferecem índices gerenciados e síntese por LLM |
| **Fetch de Páginas Protegidas** | Impersonação TLS leve e JS em sandbox (`41.42 MiB` Peak RSS) | Navegadores headless (ex.: Crawl4AI, Playwright) rodam Chromium completo para apps pesados no cliente |
| **Meta-busca Auto-hospedada** | Motores integrados em um binário, mais suporte opcional a SearXNG | SearXNG hospedado oferece UI web multiusuário e servidor Python plugável via Docker |
| **Identity Lookup** | Handles, domínios, tech stacks, RDAP, CT e IOC em um comando | Ferramentas dedicadas (ex.: Sherlock, Maigret, Findomain) focam profundamente em tarefas únicas de recon |
| **Auditorias SEO, GEO e AEO** | Descoberta de palavras-chave por sinais públicos, auditoria de página e acessibilidade | Suítes comerciais (ex.: DataForSEO, Ahrefs) adicionam grafos proprietários de clickstream e backlinks |
| **Segurança de Skills de Agentes** | Análise estática e fixação contra adulteração antes da instalação | Scanners corporativos (ex.: Snyk Agent Scan, SkillSpector) integram com dashboards de política |

---

## Instalação Rápida e Conexão com seu Agente de IA

### 1. Instale a CLI

```bash
# Execute imediatamente via npx (Node.js >= 18) ou instale globalmente
npm install -g @priaansh-gupta/beast-search
bs install

# Ou instale pelo crates.io (Rust 1.98+)
cargo install bs-cli
bs install

# Ou execute o container mínimo somente leitura
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Conecte seu IDE de IA

Execute `bs install` (ou `bs install --dry-run`) para configurar os clientes instalados sem alterar outros servidores MCP. Remova quando quiser com `bs uninstall`.

| IDE / Agente | Configuração |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` depois `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (TUI interativa de múltipla seleção) |

### 3. Escolha seu Modo MCP

```bash
bs mcp --mode lean                         # Padrão: search + fetch (2 ferramentas)
bs mcp --mode discover                     # Meta-roteador sobre todas as 43 ferramentas (2 ferramentas, -96.5% caracteres)
bs mcp --mode full --compact-schemas       # Todas as 43 ferramentas comprimidas (-49.6% caracteres)
bs mcp --mode full                         # Catálogo completo de 43 ferramentas
bs mcp --mode custom --tools search,fetch,research,git
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

Todo erro retorna um envelope estruturado de autocorreção (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) para que humanos e agentes de IA se recuperem facilmente na próxima tentativa.

---

## Arquitetura

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Arquitetura de workspace Rust de 14 crates do Beast Search" width="100%" />
</p>

---

## Catálogo de Recursos e Documentação

Cada capacidade vem com sua própria **Visão Geral**, **Referência Técnica**, **diagrama Mermaid de arquitetura** e exemplos prontos para copiar de CLI/MCP em **[`docs/README.md`](../../docs/README.md)** (`62` guias):

| Categoria | Guias | Principais Fluxos |
| :--- | :---: | :--- |
| **Web Essencial, Pesquisa e Config** | `12` | Busca web, stealth fetch, extração Markdown, crawl e mapa de site, DAGs em lote, receitas de fluxo (`recipes/*.json`), pesquisa profunda, overlays customizados, SDKs |
| **Desenvolvedor, Segurança e Design** | `11` | Docs ao vivo, arquitetura git, auditoria de pacotes, segurança de skills, Identity Lookup, auditorias SEO/GEO/AEO, design systems, UI, fontes, cores, APIs e planos gratuitos |
| **Dados, Comércio e Descoberta** | `30` | Compras e cupons, prospects públicos (`prospects`), busca jurídica (`legal`), recalls e segurança alimentar (`safety`), calculadoras de eventos (`events-calc`), vagas, startups, investidores, subsídios, patrocinadores, universidades e bolsas, viagens e vistos, artigos, livros, patentes, datasets, notícias, comunidades, música e SFX, mídia, mapas e plataformas sociais |
| **Arquivos Locais, MCP e Ops** | `9` | Inteligência de arquivos somente leitura, monitoramento de preços e páginas (`watch`), histórico de sessões de IA, modos de servidor MCP, skills de agente, instalador, benchmarks, autoatualização, shell interativo |

---

## SDKs e Pacotes

Incorpore o Beast Search diretamente nos seus apps, agentes ou pipelines de CI — mesmo binário, clientes tipados, zero aprisionamento de fornecedor:

| Ecossistema | Pacote | Melhor Para |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.3.0"` ([guia](../../docs/sdk.md)) | Builders tipados nativos, hooks, webhooks seguros contra SSRF ou incorporação direta de crate |
| **Python** | [`sdk/python/`](../../sdk/python/) (`beast-search`) | Pipelines de IA, fluxos de dados e configuração opcional de sidecar local |
| **TypeScript** | [`sdk/ts/`](../../sdk/ts/) (`@priaansh-gupta/beast-search-sdk`) | Serviços Node.js, web apps e toolchains de agentes (ESM e CJS) |
| **Go** | [`sdk/go/`](../../sdk/go/) | Serviços de backend leves envolvendo a CLI `bs` local |
| **npm CLI** | `@priaansh-gupta/beast-search` | Instalação instantânea com verificação automática SHA-256 do binário (sem precisar da toolchain Rust) |

---

## Segurança, Privacidade e Licenciamento

- **Segurança de Memória e Dependências:** `#![forbid(unsafe_code)]` em todos os 14 crates do workspace e em `bs-cli/src/main.rs` (`0` blocos `unsafe {`); `cargo-audit` reporta **`0` CVEs** (veja [`SECURITY.md`](../../SECURITY.md) para a nota sobre aviso transitivo sem manutenção).
- **SSRF e DNS Pinning:** Rejeita esquemas não HTTP(S), credenciais embutidas, `localhost`, IPv4 e IPv6 privados/loopback/link-local/CGNAT/ULA, NAT64 e 6to4; fixa IPs validados e revalida cada redirecionamento (`MAX_REDIRECTS = 5`).
- **Sandbox QuickJS-NG Offline:** Heap de `16 MiB`, stack de `256 KiB`, interrupção em `5s`; zero acesso a sistema de arquivos, rede, processos ou variáveis de ambiente.
- **Proteção Oficial de Vistos Anti-Spoofing:** `bs visas` restringe portais a domínios governamentais oficiais verificados e evita taxas fixas desatualizadas.
- **`bs local` Somente Leitura:** Fail-closed no MCP a menos que `allow_local_roots` seja explicitamente configurado; bloqueia `.git`, `.ssh`, `.env*` e arquivos de credenciais.
- **BYOK Opcional Apenas para Redes Sociais:** Segredos são ocultados em logs `Debug`, templates `${...}` não definidos voltam ao modo anônimo e perfis pessoais de navegador nunca são lidos ou automatizados.
- **Licença:** Publicado sob **[`AGPL-3.0-only`](../../LICENSE)**. Uma **Licença Dual Comercial** está disponível para organizações que não podem adotar `AGPL-3.0-only` (veja [`CLA.md`](../../CLA.md)). Atribuições de dados de terceiros `CC BY 4.0` ficam em [`NOTICE`](../../NOTICE).

---

[Contribuindo](../../CONTRIBUTING.md) · [Código de Conduta](../../CODE_OF_CONDUCT.md) · [Política de Segurança](../../SECURITY.md) · [Acessibilidade](../../ACCESSIBILITY.md) · [FAQ](../faq/pt-BR.md) · [Changelog](../../CHANGELOG.md) · [CLA](../../CLA.md) · [Índice LLM](../../llms.txt) · [Referência LLM Completa](../../llms-full.txt)

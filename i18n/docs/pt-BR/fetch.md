# Beast Search `fetch`: Busca furtiva de páginas web para Markdown

> <!-- v0.5.0-sync -->**Nota de sincronização `v0.5.0`:** Atualizado para MSRV `1.101`, `14` crates em Rust seguro, MCP de ferramenta única `bs_run` (`53` ações canônicas, `markets` #53), `1` skill unificada + `7` referências e `5,099` testes Rust / `5,170` no total. Consulte a referência canônica em [docs/README.md](../../../docs/README.md).

`bs fetch` baixa uma página web com imitação TLS de navegador, executa resolução offline de desafios anti-bot via QuickJS quando necessário e converte HTML em Markdown limpo, texto simples ou HTML bruto. Roda localmente em um único binário, sem instalar Chromium headless.

## Parte 1 — Visão geral do produto

Ler uma página web moderna a partir de um script básico falha o tempo todo. Sites exibem telas de verificação anti-bot, escondem artigos em meio a menus de navegação ou forçam você a abrir um navegador pesado só para ler alguns parágrafos de documentação.

O Beast Search busca Markdown limpo e legível diretamente de documentações, blogs e fóruns públicos — negociando formatos enxutos automaticamente, removendo ruído de navegação e lidando rapidamente com verificações comuns sem abrir um navegador pesado nem cobrar taxas de nuvem por página.

Para quem é:

- **Redatores e pesquisadores** transformando artigos web poluídos em notas limpas e legíveis em segundos.
- **Engenheiros** obtendo documentação e referências atualizadas sem o peso de automação de navegador lenta.
- **Assistentes de IA** lendo páginas web de forma compacta enquanto economizam espaço na janela de contexto.

---

## Parte 2 — Referência técnica

### Diagrama de arquitetura

```mermaid
flowchart LR
    URL["URL alvo (http / https)"] --> SSRF["Guarda SSRF (bs-core)"]
    SSRF --> TLS["Fetch TLS furtivo (safari/chrome/firefox/edge)"]
    TLS --> CHK{"Desafio anti-bot?"}
    CHK -- "Sim" --> QJS["Solucionador QuickJS offline (bs-challenge)"]
    CHK -- "Não" --> EXT["bs-extract (HTML para md/text/html)"]
    QJS --> EXT
    EXT --> AI{"Sidecar local_ai opcional?"}
    AI -- "Desligado (padrão) / ausente" --> CACHE["PageCache (16 páginas, 4 MiB, TTL 5m)"]
    AI -- "Configurado" --> SC["compact_extract / ocr_mobile / vision_model"]
    SC --> CACHE
    CACHE --> OUT["Saída em blocos (40,000 chars/bloco)"]
```

### Sintaxe da CLI e flags

```bash
bs fetch <URL> [--format <md|text|html>] [-s|--css <SELECTOR>] \
  [--impersonate <safari|chrome|firefox|edge|random|none>] \
  [--no-fallbacks] [--no-challenges] [--timeout <MS>] \
  [--raw] [--outline] [--no-links] [--json]
```

| Flag | Padrão | Descrição |
| --- | --- | --- |
| `<URL>` | obrigatório | URL alvo `http://` ou `https://`. |
| `--format <FMT>` | `md` | Formato de saída (`md`, `markdown`, `text` ou `html`). |
| `-s`, `--css <SEL>` | nenhum | Seletor CSS opcional para extrair elementos correspondentes. |
| `--impersonate <PROF>` | `safari` | Perfil de imitação TLS de navegador (`safari`, `chrome`, `firefox`, `edge`, `random`, `none`). |
| `--no-fallbacks` | `false` | Desativa user-agents alternativos de prévia de link quando bloqueado. |
| `--no-challenges` | `false` | Desativa resolução offline de desafios anti-bot QuickJS. |
| `--timeout <MS>` | `30000` | Tempo limite total da busca em milissegundos. |
| `--raw` | `false` | Desativa negociação Markdown e poda de conteúdo. |
| `--outline` | `false` | Adiciona no topo um sumário de títulos H1-H3 com deslocamentos de caracteres. |
| `--no-links` | `false` | Remove os destinos de hiperlinks mantendo o texto âncora. |
| `--json` | `false` | Emite JSON estruturado em vez de texto formatado. |

### Formas de entrada

- URLs HTTP/HTTPS completas: `bs fetch https://example.com/docs`
- Extração direcionada com CSS: `bs fetch https://example.com -s "article main"`
- Navegação em páginas longas no MCP: passe o `offset` do final do bloco anterior para ler a próxima fatia de `40,000` caracteres do cache sem baixar novamente.

### Ferramenta MCP e exemplo JSON

`fetch` está disponível nos modos MCP `lean`, `discover`, `full` e `custom`. No modo `lean`, apenas `url` e `offset` são expostos, a menos que `--extended-params` esteja definido (o que adiciona `format` e `css_selector`). Nos modos `full` e `custom`, `raw`, `outline`, `no_links` e `max_chars` também ficam expostos.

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

Saída de exemplo:

```markdown
# Example Guide
Source: https://example.com/guide

## Outline
- H1 Example Guide (offset 0)
- H2 Installation (offset 142)

## Installation
Install the single binary and run `bs --help`.
```

### Controles no `config.toml`

```toml
[features.fetch]
enabled = true            # Enable bs fetch
extract = true            # Enable bs extract
map = true                # Enable bs map
crawl = true              # Enable bs crawl
offline_challenges = true # Enable offline QuickJS challenge solving
```

### Cache, limites de taxa e erros autorreparáveis

- A ferramenta MCP `fetch` armazena páginas extraídas em um cache LRU em memória limitado em bytes (`KEPT_PAGES = 16`, `MAX_CACHE_BYTES = 4 MiB`, `PAGE_TTL = 5 minutes`).
- As chaves de cache incluem `url`, `format`, `outline`, `prune`, `no_links` e `max_chars`. Requisições com `css_selector` ignoram o cache.
- As respostas retornam em blocos de até `40,000` caracteres (`PAGE_CHARACTERS = 40_000`) com um ponteiro `offset` para continuação.
- A execução concorrente de ferramentas MCP é limitada a 4 invocações simultâneas (`WORK_CONCURRENCY = 4`).

Exemplo de envelope de erro autorreparável (`--json`):

```json
{
  "error": "unsupported --impersonate 'opera'",
  "why": "The requested TLS impersonation profile is not recognized.",
  "suggestion": "Choose one of: safari, chrome, firefox, edge, random, none.",
  "example": "bs fetch https://example.com --impersonate chrome"
}
```

### Hooks opcionais de sidecar de IA local (`Vision, OCR & Embeddings`)

`bs-core` inclui hooks de sidecar em Rust puro sem C FFI (`local_ai`) para fluxos opcionais de **Vision, OCR e Embeddings**:

- **`compact_extract`** — fatiamento de camadas por nível (`low`: 2–4 camadas, `medium`: 10–16 camadas, `high`: 20 camadas) para extração, embeddings densos e roteamento.
- **`ocr_mobile`** — pacote OCR móvel ONNX (ou OCR rápido/enxuto em `low`).
- **`vision_model`** — OCR por visão e legendagem de cena (habilitado em `high`).

A IA local vem configurada por padrão como `tier = "off"` com **zero pesos de modelo incluídos**, **zero downloads automáticos** e **zero C FFI**. Se estiver desativada ou se um binário sidecar configurado não existir, o Beast Search retorna `LocalAiOutcome::Fallback` e segue normalmente no pipeline Rust puro `bs-extract` / `BM25F`. Consulte [Configuração](../../../docs/config.md) para ver as chaves.

### Limites honestos sem chaves

`bs fetch` não executa aplicações web de página única (SPA) completas em um motor de navegador real e não contorna CAPTCHAs interativos nem logins pagos. Quando um site exigir runtime DOM completo ou sessão autenticada, passe um endpoint CDP externo opcional no MCP (`bs mcp --cdp-url ws://...`) ou exporte cookies explicitamente quando suportado.

### Perguntas frequentes

**`bs fetch` instala Chromium ou Playwright?**
Não. Ele usa imitação TLS nativa em Rust e um solucionador offline de desafios anti-bot QuickJS embutido.

**Como leio uma página muito longa no MCP sem estourar o contexto?**
Chame `fetch` com `offset: 0`. Cada resposta limita-se a 40.000 caracteres e fornece o próximo `offset` para ler do cache LRU de 5 minutos.

**O que `--raw` altera?**
Ele pula a negociação de conteúdo Markdown e a poda heurística de conteúdo, retornando a saída de extração sem poda.

Voltar ao [Índice de Documentação](../../../docs/README.md).

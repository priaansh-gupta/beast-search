# Servidor MCP Beast Search (`bs mcp`)

> <!-- v0.5.0-sync -->**Nota de sincronização `v0.5.0`:** Atualizado para MSRV `1.101`, `14` crates em Rust seguro, MCP de ferramenta única `bs_run` (`53` ações canônicas, `markets` #53), `1` skill unificada + `7` referências e `5,099` testes Rust / `5,170` no total. Consulte a referência canônica em [docs/README.md](../../../docs/README.md).

`bs mcp` expõe o Beast Search como um servidor Model Context Protocol (MCP) via `stdio` (padrão) ou Streamable HTTP (`/mcp`). Ele suporta quatro modos de exposição (`lean`, `discover`, `full` e `custom`) em **39 ferramentas** para que assistentes de código fiquem dentro de orçamentos de contexto apertados mantendo todas as capacidades web, dev, pesquisa e locais acessíveis.

## Parte 1 — Visão geral do produto

Carregar dezenas de definições de ferramentas verbosas em cada conversa consome a janela de contexto do assistente de IA antes mesmo de você fazer uma pergunta. Equipes acabam desativando ferramentas úteis apenas para sobrar espaço para o trabalho real.

O Beast Search resolve o excesso de ferramentas com níveis flexíveis de exposição dentro de um único servidor local leve. Mantenha seu assistente ultraenxuto com apenas duas ferramentas dinâmicas de descoberta, foque estritamente em busca e leitura essenciais ou habilite acesso compacto ou completo sempre que o fluxo exigir — com orientação de erro autorreparável e truncamento automático de resultados grandes.

Para quem é:

- **Desenvolvedores** mantendo assistentes de código rápidos e focados sem desperdiçar prompt em schemas não utilizados.
- **Equipes e self-hosters** substituindo pontes de API de nuvem em múltiplos contêineres por um único servidor local de ferramentas.
- **Criadores de agentes** descobrindo e invocando ferramentas especializadas de pesquisa web sob demanda.

---

## Parte 2 — Referência técnica

### Diagrama de arquitetura

```mermaid
flowchart LR
    A["Host MCP (IDE / Agente)"] --> B{"Transporte"}
    B -- "stdio (padrão)" --> C["serve_stdio"]
    B -- "--http (/mcp)" --> D["serve_http (axum)"]
    D --> E["Auth / Host / Origin + Rate Limiter (120/60s)"]
    C --> F["McpServer (4 modos de exposição)"]
    E --> F
    F -- "lean (1,033 chars)" --> G["search + fetch"]
    F -- "discover (1,022 chars, -96.3%)" --> H["search_tools + call_tool"]
    F -- "full (39 ferramentas, 25,680 / 12,952 compacto)" --> I["Todas as 39 ferramentas"]
    F -- "custom" --> J["--tools / config.toml"]
    G --> K["Work Semaphore (4) + PageCache (16 / 4 MiB / TTL 5m)"]
    H --> K
    I --> K
    J --> K
    K --> L["Crates de ferramentas + guarda spill-file (<=8 MiB/arquivo)"]
    L --> M["ErrorEnvelope autorreparável em caso de erro"]
```

### Sintaxe exata da CLI e flags

```text
bs mcp [OPTIONS]
```

| Flag | Padrão | Descrição |
| --- | --- | --- |
| `--http` | `false` | Serve via Streamable HTTP (`POST /mcp`) em vez de `stdio`. |
| `--host <HOST>` | `127.0.0.1` | Host de bind para `--http`. |
| `--port <PORT>` | `8080` | Porta de bind para `--http`. |
| `--auth-token <TOKEN>` | env `BEAST_MCP_AUTH_TOKEN` | Token Bearer compartilhado para `--http`. |
| `--allowed-host <HOST>` | nenhum | Valores de cabeçalho `Host` permitidos para proteção contra DNS-rebinding (repetível). |
| `--no-auth` | `false` | Permite `--http` sem autenticação em interfaces não-loopback. |
| `--mode <MODE>` | `lean` | Perfil de ferramentas: `lean`, `discover`, `full` ou `custom`. |
| `--compact-schemas` | `false` | Remove prosa verbosa e anotações de `tools/list` e schemas de descoberta sob demanda. |
| `--tools <LIST>` | nenhum | Ferramentas MCP habilitadas separadas por vírgula (usado com `--mode custom`). |
| `--extended-params` | `false` | Expõe `format` e `css_selector` em `fetch` no modo `lean`. |
| `--wrap-untrusted` | `false` | Envolve respostas externas não confiáveis em tags explícitas contra injeção de prompt. |
| `--no-fallbacks` | `false` | Desativa user-agents alternativos de prévia de link quando bloqueado. |
| `--cdp-url <WS_URL>` | nenhum | Endpoint WebSocket CDP externo opcional do Chromium (`ws://...`). |

As flags globais de compactação também se aplicam a `bs mcp`: `--text-only`, `--max-chars <N>` e `--budget-tokens <N>`.

Exemplos comuns:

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

### Modos MCP e JSON pronto para copiar

No modo `discover`, `tools/list` expõe apenas `call_tool` e `search_tools`.

Exemplo de requisição `search_tools`:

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

Exemplo de requisição `call_tool`:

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

Trecho padrão de configuração manual `mcpServers`:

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

### Controles no `config.toml`

Quando `--mode custom` é executado sem `--tools`, `bs mcp` carrega `enabled_tools` do `config.toml`. Ele também lê `allow_local_roots` para a ferramenta `local`.

```toml
mcp_mode = "lean"
enabled_tools = ["search", "fetch"]
allow_local_roots = []
```

### Cache, limites de taxa e regras de segurança

- **PageCache (`bs-mcp`):** Cache LRU em memória indexado por `(url, format, outline, prune, no_links, max_chars)`. Mantém até `16` páginas (`KEPT_PAGES`), máximo de `4 MiB` no total (`MAX_CACHE_BYTES`), com TTL de `5 minutes` (`PAGE_TTL = 300s`).
- **Fatiamento do `fetch`:** Retorna até `40,000` caracteres por bloco de `fetch` (`PAGE_CHARACTERS`). Passe `offset` para paginar.
- **Concorrência de trabalho:** Limitada a `4` invocações simultâneas de ferramentas (`WORK_CONCURRENCY`).
- **Limites do transporte HTTP (`--http`):** `POST /mcp` limita corpos de requisição a `1 MiB` (`MAX_BODY`), aplica rate limiter de janela deslizante de `120` requisições por `60` segundos por IP cliente, valida cabeçalhos `Origin` e `Host` contra DNS rebinding e exige autenticação Bearer em interfaces não-loopback a menos que `--no-auth` seja passado explicitamente.
- **Fronteira contra injeção de prompt:** Passe `--wrap-untrusted` para delimitar conteúdo externo retornado ao modelo.
- **Exemplo de erro autorreparável:** Passar uma URL CDP inválida falha antes de iniciar o servidor com erro explícito de validação, e chamar uma ferramenta desconhecida no modo `discover` orienta a consultar `search_tools`.

### Limites honestos sem chaves

- Zero chaves de API ou navegadores headless externos são necessários para `search`, `fetch`, `docs`, `research`, `pkg`, `dataset`, `jobs`, `books`, `ui`, `fonts`, `colors`, `apis` e `free`.
- Fontes sociais restritas (como X, LinkedIn, Instagram, TikTok ou endpoints limitados do Reddit) retornam avisos explícitos em vez de ter sucesso silencioso com saída vazia.
- `--cdp-url` é opcional e só se conecta a um navegador já em execução se você optar por fornecê-lo.

### Perguntas frequentes

**Qual modo MCP devo começar usando?**
Use `lean` se precisar apenas de busca e leitura web com custo mínimo de contexto, ou `discover` se quiser todos os domínios acessíveis por apenas duas ferramentas roteadoras (`search_tools` e `call_tool`).

**`--http` exige autenticação?**
Binds loopback (`127.0.0.1`) funcionam para clientes locais. Para binds não-loopback, defina `--auth-token` (ou `BEAST_MCP_AUTH_TOKEN`); bind remoto sem autenticação é rejeitado salvo se você passar `--no-auth`.

**Como reduzo o uso de tokens das definições de ferramentas?**
Combine `--mode discover` com `--compact-schemas`, que mantém `name`, `inputSchema.type`, `required`, `enum` e tipos de propriedades aninhadas enquanto remove prosa verbosa e anotações.

## Níveis de schema verificados `v0.2.0` e autorreparação

| Modo MCP | Ferramentas | Chars RPC | JSON das ferramentas | Tokens est. | Economia vs `full` |
| --- | --- | --- | --- | --- | --- |
| **`discover`** | `2` (`search_tools`, `call_tool`) | **`1,022`** | `941` | `~235` | **`-96.3%`** |
| **`lean`** | `2` (`search`, `fetch`) | **`1,033`** | `989` | `~247` | — (abaixo do limite de `1,100` chars) |
| **`full --compact-schemas`** | **`39`** | **`12,952`** | `12,871` | `~3,218` | **`-49.7%`** |
| **`full`** | **`39`** | **`25,680`** | `25,599` | `~6,400` | referência |

- **Guarda de truncamento spill-file:** Saídas de ferramentas muito grandes são compactadas no local e salvas em um arquivo spill local (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`) com a dica `[Truncated — Full output saved: <path>]`.
- **`ErrorEnvelope` autorreparável:** Erros de ferramentas emitem diagnósticos estruturados (`blocked_captcha`, `rate_limited`, `upstream_timeout`, `not_found`, `network_error`, `invalid_query`) com campos `did_you_mean`, `retry_example` e `hint` para que agentes se corrijam em um único turno.
- **Dica de onboarding não bloqueante:** Quando `first_run_seen == false` e `remind_after_sessions` não está definido, `mcp` exibe uma dica compacta de 4 opções (Lean padrão sem chaves, personalizar modo/recursos, nota BYOK opcional apenas para redes sociais, lembrar depois) sem bloquear `stdio` nem pedir chaves/OTPs no chat.

[Índice de Documentação](../../../docs/README.md)

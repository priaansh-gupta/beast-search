# Beast Search `search` e `search-batch`: Metabusca Web sem Chaves

> <!-- v0.5.0-sync -->**Nota de sincronização `v0.5.0`:** Atualizado para MSRV `1.101`, `14` crates em Rust seguro, MCP de ferramenta única `bs_run` (`53` ações canônicas, `markets` #53), `1` skill unificada + `7` referências e `5,099` testes Rust / `5,170` no total. Consulte a referência canônica em [docs/README.md](../../../docs/README.md).

`bs search` executa uma consulta de metabusca concorrente em mecanismos de busca públicos e retorna títulos, URLs e trechos deduplicados sem exigir chaves de API. `bs search-batch` executa até cinco consultas em sequência e retorna resultados deduplicados por consulta em uma única chamada.

## Parte 1 — Visão geral do produto

Encontrar links confiáveis na web a partir de um terminal ou dentro de um assistente de IA geralmente significa assinar uma API de busca paga, controlar cotas mensais e rotacionar credenciais. Quando um único mecanismo limita requisições ou traz poucos resultados, scripts falham e fluxos de agentes param.

`bs search` é uma ferramenta de busca web de código aberto criada para acesso sem chaves de API em um único binário rápido. Você faz uma pergunta uma vez e o Beast Search consulta vários mecanismos públicos em paralelo, mescla links repetidos e retorna texto limpo ou saída estruturada com alta precisão e baixa latência.

**Quem usa `bs search`:**
- **Desenvolvedores** consultando documentação atual, notas de lançamento e referências de bibliotecas direto do terminal.
- **Pesquisadores e analistas** explorando múltiplos ângulos rapidamente com busca em lote sem acumular abas no navegador.
- **Agentes de IA e automações** fundamentando respostas em links web atualizados e deduplicados, sem cotas de APIs pagas.

---

## Parte 2 — Referência técnica

### Diagrama de arquitetura

```mermaid
flowchart LR
    Q["Consulta / Consultas (1..=5)"] --> CLI["bs search / search-batch"]
    Q --> MCP["Ferramenta MCP: search / search_batch"]
    CLI --> ENG["MetaSearchEngine (motores concorrentes)"]
    MCP --> ENG
    ENG --> COOLDOWN["Cooldown e proteção de retentativa por motor"]
    COOLDOWN --> DEDUP["Deduplicação e ranking RRF"]
    DEDUP --> FMT["Texto (trechos de 500 chars) ou JSON"]
```

### Sintaxe da CLI e flags

`bs search`:

```bash
bs search <QUERY> [--limit <1..=20>] [--json]
```

| Flag | Padrão | Descrição |
| --- | --- | --- |
| `<QUERY>` | obrigatório | String da consulta de busca. |
| `--limit <N>` | `8` | Número máximo de resultados (`1..=20`). |
| `--json` | `false` | Emite JSON estruturado em vez de saída em texto simples. |

`bs search-batch`:

```bash
bs search-batch <QUERY_1> [QUERY_2 ... QUERY_5] [--limit <1..=20>] [--json]
```

| Flag | Padrão | Descrição |
| --- | --- | --- |
| `<QUERIES>` | obrigatório | De uma a cinco consultas de busca (`1..=5`). |
| `--limit <N>` | `8` | Número máximo de resultados por consulta (`1..=20`). |
| `--json` | `false` | Emite JSON estruturado em vez de saída em texto simples. |

As flags globais de compactação (`--text-only`, `--max-chars`, `--budget-tokens`) também se aplicam à saída em texto simples.

### Formas de entrada

- Palavras-chave padrão: `bs search "tokio select cancel safety"`
- Escopo por domínio com sintaxe padrão: `bs search "async trait site:docs.rs"`
- Parâmetro MCP `scope`: quando `scope` parece um nome de host (por exemplo `docs.rs`), o Beast Search adiciona automaticamente `site:docs.rs` à consulta.
- Sintaxe de bang não suportada (`!!`) é rejeitada logo no início com um erro claro em vez de enviar consultas quebradas.

### Ferramentas MCP e exemplos JSON

`search` está habilitada em todos os modos MCP (`lean`, `discover`, `full`, `custom`). `search_batch` está disponível nos modos `full`, `discover`, ou quando listada no modo `custom`.

Chamada a `search`:

```json
{
  "name": "search",
  "arguments": {
    "query": "rust clap derive subcommand",
    "limit": 5,
    "scope": "docs.rs"
  }
}
```

Saída de exemplo (texto simples retornado pela ferramenta MCP):

```text
1. clap - Rust
   https://docs.rs/clap/latest/clap/
   A simple to use, efficient, and full-featured Command Line Argument Parser.

2. Subcommand in clap - Rust
   https://docs.rs/clap/latest/clap/trait.Subcommand.html
   Parse a sub-command into a user-defined enum.
```

Chamada a `search_batch`:

```json
{
  "name": "search_batch",
  "arguments": {
    "queries": ["rust serde_json value", "rust toml crate docs"],
    "limit": 5
  }
}
```

### Controles no `config.toml`

```toml
[features.search]
enabled = true      # Enable bs search
batch = true        # Enable bs search-batch
safe_search = false # Prefer safe-search filtering when supported by engines
```

Atualize via CLI:

```bash
bs config set features.search.safe_search true
```

### Cache, limites de taxa e erros autorreparáveis

- As consultas são limitadas a `1..=20` resultados (`DEFAULT_LIMIT = 8`, `MAX_LIMIT = 20`), e `search_batch` aceita no máximo `5` consultas por chamada (`MAX_BATCH_QUERIES = 5`).
- Os trechos são condensados e truncados em `500` caracteres (`MAX_SNIPPET = 500`) para manter saídas previsíveis em janelas de contexto de IA.
- Se um motor falhar, os demais continuam; se todos retornarem vazio, o Beast Search informa quais motores falharam e por quê.

Exemplo de envelope de erro autorreparável (`--json`):

```json
{
  "error": "empty search query",
  "why": "search requires a non-empty query string.",
  "suggestion": "Pass a keyword or phrase after `bs search`.",
  "example": "bs search \"rust async runtime\" --limit 5"
}
```

### Limites honestos sem chaves

Como `bs search` consulta endpoints públicos sem chaves de API, mecanismos individuais podem ocasionalmente limitar IPs compartilhados ou retornar zero resultados para consultas muito restritivas. Use `bs search-batch` com moderação (até 5 consultas) e combine com `bs fetch` para ler páginas confiáveis diretamente.

### Perguntas frequentes

**`bs search` precisa de chave de API do Google, Bing ou Brave?**
Não. Ele consulta mecanismos públicos em paralelo com zero chaves de API ou etapas de cadastro.

**Quantas consultas posso executar em `bs search-batch`?**
Até 5 consultas por comando, retornando de 1 a 20 resultados por consulta.

**Como restrinjo os resultados a um único site?**
Use `site:example.com` na sua consulta pela CLI, ou passe `"scope": "example.com"` na ferramenta MCP `search`.

Voltar ao [Índice de Documentação](../../../docs/README.md).

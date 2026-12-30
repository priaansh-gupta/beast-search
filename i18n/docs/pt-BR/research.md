# Beast Search `research`: Pesquisa profunda multiângulo sem LLM

> <!-- v0.5.0-sync -->**Nota de sincronização `v0.5.0`:** Atualizado para MSRV `1.101`, `14` crates em Rust seguro, MCP de ferramenta única `bs_run` (`53` ações canônicas, `markets` #53), `1` skill unificada + `7` referências e `5,099` testes Rust / `5,170` no total. Consulte a referência canônica em [docs/README.md](../../../docs/README.md).

`bs research` executa pesquisa recursiva multiângulo na web e em APIs de artigos acadêmicos, classifica fontes com Reciprocal Rank Fusion (RRF) orientada à diversidade de domínios, comprime contexto com BM25 e gera citações em linha `[1]..[N]` sem chamar nenhuma API de LLM.

## Parte 1 — Visão geral do produto

Produtos de pesquisa profunda geralmente prendem você a assinaturas mensais ou consomem grandes orçamentos de tokens de LLM apenas para coletar e deduplicar fontes. Na maioria das vezes, você já tem um bom assistente ou seu próprio critério; o que realmente precisa é de um pacote de evidências classificado, pronto para citação e vindo de domínios variados.

`bs research` é uma ferramenta de pesquisa profunda de código aberto com citações e sem chaves de API. Ela expande sua pergunta por múltiplos ângulos, consulta opcionalmente índices acadêmicos gratuitos, equilibra resultados entre domínios diferentes e ajusta trechos ao seu orçamento de leitura ou assistente. Cada excerto traz uma citação em linha limpa.

**Quem usa `bs research`:**
- **Engenheiros e líderes técnicos** reunindo resumos verificáveis com múltiplas fontes antes de decisões de arquitetura.
- **Analistas e estudantes** coletando fontes web e acadêmicas equilibradas com citações prontas para colar.
- **Agentes de IA e fluxos de trabalho** separando coleta local rápida de fontes da síntese final sem lock-in de assinatura.

---

## Parte 2 — Referência técnica

### Diagrama de arquitetura

```mermaid
flowchart LR
    Q["Consulta de pesquisa (profundidade 1..=3)"] --> ROUTER["Expansão sem LLM e filtro de intenção/janela"]
    ROUTER --> WEB["Metabusca (bs-search)"]
    ROUTER --> ACAD["Fan-out acadêmico (arXiv, Europe PMC, OpenAlex)"]
    WEB --> RRF["RRF com diversidade de domínios (--per-domain)"]
    ACAD --> RRF
    RRF --> BM25["Compressão de trechos BM25 (--budget-tokens)"]
    BM25 --> OUT["Pacote de evidências com citações [1]..[N]"]
```

### Sintaxe da CLI e flags

```bash
bs research <QUERY> [--depth <1..=3>] [--per-domain <N>] \
  [--no-academic] [--json] [--budget-tokens <N>]
```

| Flag | Padrão | Descrição |
| --- | --- | --- |
| `<QUERY>` | obrigatório | Pergunta ou tópico de pesquisa. |
| `--depth <N>` | `1` | Profundidade de expansão recursiva (`1..=3`). |
| `--per-domain <N>` | `2` | Máximo de fontes citadas mantidas por domínio. |
| `--no-academic` | `false` | Desativa a consulta a artigos acadêmicos (arXiv, Europe PMC, OpenAlex). |
| `--budget-tokens <N>` | `8000` | Flag global de compactação que controla o orçamento de tokens da compressão. |
| `--json` | `false` | Emite JSON estruturado em vez de Markdown formatado. |

### Ferramenta MCP e exemplo JSON

`research` está disponível nos modos MCP `full`, `discover` e `custom`.

```json
{
  "name": "research",
  "arguments": {
    "query": "WebAssembly component model WASI 0.2 adoption",
    "depth": 2,
    "budget_tokens": 6000,
    "per_domain": 2,
    "academic": true,
    "window": "1y"
  }
}
```

Filtros MCP adicionais de data e fonte: `window` (`24h`, `7d`, `30d`, `1y`), `from` (`YYYY-MM-DD`), `to` (`YYYY-MM-DD`), `ago` (`7d`, `2w`, `3m`), `span` (`2024..2025`) e `sources`.

Saída de exemplo (abreviada):

```markdown
## Evidence Pack: WebAssembly component model WASI 0.2 adoption

WASI 0.2 stabilized the component model interfaces for CLI and HTTP workloads [1].
Tooling across Rust and Go now targets preview2 components directly [2].

### Sources
[1] WASI 0.2 Release Notes — https://wasi.dev/
[2] Component Model Book — https://component-model.bytecodealliance.org/
```

### Controles no `config.toml`

```toml
[features.research]
enabled = true  # Enable bs research
papers = true   # Enable bs papers
dataset = true  # Enable bs dataset
books = true    # Enable bs books
```

### Cache, limites de taxa e erros autorreparáveis

- A profundidade de recursão é estritamente limitada a `1..=3` para evitar fan-out descontrolado.
- `--per-domain` (padrão `2`) impede que um único site SEO ou wiki monopolize a bibliografia.
- `--budget-tokens` (padrão `8000`) limita o tamanho da saída comprimida antes de entrar na janela de contexto do LLM.

Exemplo de envelope de erro autorreparável (`--json`):

```json
{
  "error": "empty query",
  "why": "research requires a non-empty question or topic.",
  "suggestion": "Provide a research topic after `bs research`.",
  "example": "bs research \"QUIC congestion control\" --depth 2 --per-domain 2"
}
```

### Limites honestos sem chaves

`bs research` usa zero LLMs e zero APIs de busca pagas. Ele produz excertos classificados e citados em vez de um texto dissertativo gerado por modelo. Combine sua saída com seu assistente local ou modelo de IA para sintetizar conclusões finais e verifique fatos críticos diretamente nas URLs primárias `[1]..[N]`.

### Perguntas frequentes

<!-- sanitize:comparison-start -->
**`bs research` precisa de chave da OpenAI ou Anthropic?**
<!-- sanitize:comparison-end -->
Não. Ele faz expansão de consulta sem LLM, ranking RRF e compressão BM25 localmente.

**Quais fontes acadêmicas são consultadas por padrão?**
arXiv, Europe PMC e OpenAlex. Passe `--no-academic` (ou `"academic": false` no MCP) para desativar o fan-out acadêmico.

**Como limito quantos resultados vêm do mesmo site?**
Use `--per-domain 2` (ou `1` para máxima diversidade de domínios).

Voltar ao [Índice de Documentação](../../../docs/README.md).

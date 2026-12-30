# Inteligência Git (`bs git`)

> <!-- v0.5.0-sync -->**Nota de sincronização `v0.5.0`:** Atualizado para MSRV `1.101`, `14` crates em Rust seguro, MCP de ferramenta única `bs_run` (`53` ações canônicas, `markets` #53), `1` skill unificada + `7` referências e `5,099` testes Rust / `5,170` no total. Consulte a referência canônica em [docs/README.md](../../../docs/README.md).

`bs git` é uma CLI de **Inteligência Git** multi-forge sem chaves e **`codebase pagerank architecture map rust cli`**. Ela transforma repositórios públicos ou diretórios locais em resumos prontos para LLM (`--ingest`, `--compress`), diagramas de módulos Mermaid (`--diagram`), wikis de módulos (`--wiki`), mapas de arquitetura Personalized PageRank de 4 camadas (`--arch`) e ADRs de design de sistema em Rust puro com dimensionamento de capacidade (`--advise`).

Voltar ao [Índice de Documentação](../../../docs/README.md) · [Consulta de Docs](../../../docs/docs.md) · [Pacotes](../../../docs/pkg.md)

## Parte 1 — Visão geral do produto

Entender uma base de código desconhecida geralmente leva uma hora clicando em pastas, abrindo arquivos aninhados e tentando adivinhar qual módulo importa qual. Quando você quer que um assistente de IA explique uma biblioteca, mapeie sua arquitetura ou redija um registro de decisão de arquitetura, colar arquivos manualmente desperdiça contexto e perde a visão geral.

O Beast Search transforma qualquer repositório local ou público em um resumo nítido em segundos. Gere um mapa classificado de símbolos e camadas principais ou elabore um ADR prático completo com trade-offs de armazenamento, cache, escala e um diagrama visual.

Para quem é:

- **Engenheiros** entrando rapidamente em bibliotecas e projetos open source desconhecidos sem exploração manual lenta.
- **Arquitetos e líderes técnicos** redigindo registros de arquitetura claros e trade-offs de sistema com agilidade.
- **Agentes de código de IA** navegando grandes repositórios de forma compacta em vez de entupir o contexto com arquivos inteiros.

---

## Parte 2 — Referência técnica

### Arquitetura

```mermaid
flowchart LR
    Input["Alvo (owner/repo, URL multi-forge, caminho local ou consulta)"] --> Dispatch["CLI: bs git / MCP: git"]
    Dispatch -->|"ingest / diagram / wiki"| Loader["Carregador de fonte (arquivo ou FS local)"]
    Dispatch -->|"--arch"| PPR["Personalized PageRank 4 camadas (alpha=0.85, 25 iterações)"]
    Dispatch -->|"--advise"| Adv["Consultor de arquitetura Rust puro (ADR + sizing + Mermaid)"]
    Dispatch -->|"--search / --awesome"| Reg["Busca em registros (GitHub, crates.io, npm, PyPI)"]
    Loader --> Parse["Scanner AST / imports e filtro"]
    Parse --> OutDigest["Resumo LLM (--compress)"]
    Parse --> OutDiag["Diagrama de módulos Mermaid"]
    Parse --> OutWiki["Wiki de módulos e llms.txt"]
    PPR --> OutArch["Mapa de símbolos esqueletizado (--budget-tokens)"]
    Adv --> OutAdv["ADR 1 página + CAP/PACELC + flowchart LR"]
    Reg --> OutList["Resultados classificados (texto ou --json)"]
```

### Sintaxe da CLI e flags

```text
bs git <target> [target_arg] [OPTIONS]
```

| Flag | Padrão | Finalidade |
| :--- | :--- | :--- |
| `<target>` | obrigatório | Slug do repositório (`owner/repo`), URL (multi-forge), caminho local ou alias de ação (`search`, `ingest`, `diagram`, `wiki`). |
| `[target_arg]` | nenhum | Argumento alvo ao usar um alias de ação (ex.: `bs git search tokio`). |
| `--ingest` | modo padrão | Ingere o repositório em um resumo pronto para LLM. |
| `--compress` | `false` | Remove comentários e linhas em branco para reduzir o tamanho do resumo. |
| `--diagram` | `false` | Gera um diagrama Mermaid de arquitetura de módulos/imports. |
| `--wiki` | `false` | Gera uma wiki de módulos e índice `llms.txt`. |
| `--arch` | `false` | Constrói um mapa de símbolos Personalized PageRank de 4 camadas (`alpha=0.85`, 25 iterações sobre arestas import/def/ref) com ajuste esqueletizado e corte de cauda por orçamento de tokens. |
| `--budget-tokens <N>` | nenhum | Limita o orçamento de tokens (especialmente útil com `--arch` e `--ingest`). |
| `--advise` | `false` | Emite um ADR de 1 página com trade-offs de armazenamento/API/cache/fila, postura CAP/PACELC, modos de falha, dimensionamento QPS/armazenamento/egress e diagrama Mermaid `flowchart LR`. |
| `--search <ecosystem>` | nenhum | Busca em registro de pacotes (`github`, `crates`, `npm` ou `pypi`). |
| `--awesome` | `false` | Busca repositórios selecionados `awesome-*`. |
| `--branch <ref>` | branch padrão | Branch ou referência git opcional. |
| `--subpath <dir>` | raiz do repo | Filtro opcional de subcaminho dentro do repositório. |
| `--limit <n>` | `10` | Máximo de resultados de busca. |
| `--json` | `false` | Emite saída JSON estruturada. |

### Exemplos

```bash
bs git BurntSushi/ripgrep
bs git ingest BurntSushi/ripgrep --compress --subpath crates/regex
bs git diagram https://github.com/tokio-rs/tokio --branch tokio-1.x
bs git wiki ./my-local-repo
bs git ./my-local-repo --arch --budget-tokens 4000
bs git "multi-tenant webhook queue 10k qps" --advise
bs git search "async runtime" --search crates --limit 5
bs git --awesome rust
```

### Ferramenta MCP

Nome da ferramenta: `git` (disponível nos modos `full`, `custom` e `discover`; faz parte do catálogo `full` de **39 ferramentas**).

**Requisição:**

```json
{
  "name": "git",
  "arguments": {
    "action": "diagram",
    "target": "BurntSushi/ripgrep",
    "compress": true,
    "limit": 10
  }
}
```

**Resposta de exemplo (abreviada):**

```json
{
  "target": "BurntSushi/ripgrep",
  "action": "diagram",
  "format": "mermaid",
  "content": "flowchart TD\n  rg[\"crates/core\"] --> grep[\"crates/grep\"]"
}
```

### Controles no `config.toml`

```toml
mcp_mode = "custom"
enabled_tools = ["search", "fetch", "git"]

[output]
json = false
lean = true
ansi = true
```

### Cache, limites de taxa e erros autorreparáveis

- Endpoints públicos de forges aplicam limites anônimos de taxa por IP. Use `--subpath` e `--compress` para manter leituras remotas pequenas e passe um caminho local sempre que já tiver um clone no disco.
- Ações desconhecidas ou alvos malformados emitem um `ErrorEnvelope`:

```json
{
  "error": "config",
  "message": "Invalid target or unsupported ecosystem",
  "retry_example": "bs git search tokio --search crates --limit 5",
  "hint": "Pass owner/repo, a valid http(s) URL, a local path, or use --search github|crates|npm|pypi."
}
```

### Limites sem chaves

- Funciona sem chaves de API para repositórios públicos e buscas em registros públicos (`github`, `crates`, `npm`, `pypi`).
- Repositórios privados nunca são acessados remotamente; inspecione-os localmente passando um caminho do sistema de arquivos.
- Tráfego anônimo pesado de API pode acionar limites temporários HTTP 403/429 até a janela de reset do servidor remoto.

### Perguntas frequentes

**Posso rodar `bs git` em um repositório local privado?**
Sim. Passe o caminho do diretório local, como `bs git ./private-service --arch --budget-tokens 4000`. Tudo permanece local.

**`--compress` altera o comportamento do código ou identificadores?**
Não. Ele remove comentários e linhas em branco redundantes para reduzir o uso de tokens mantendo a sintaxe estrutural intacta.

[Índice de Documentação](../../../docs/README.md)

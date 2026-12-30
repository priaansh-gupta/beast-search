# Beast Search `crawl`: Rastreador de sites limitado com retomada por checkpoint

> <!-- v0.5.0-sync -->**Nota de sincronização `v0.5.0`:** Atualizado para MSRV `1.101`, `14` crates em Rust seguro, MCP de ferramenta única `bs_run` (`53` ações canônicas, `markets` #53), `1` skill unificada + `7` referências e `5,099` testes Rust / `5,170` no total. Consulte a referência canônica em [docs/README.md](../../../docs/README.md).

`bs crawl` percorre um site a partir de uma URL inicial com memória limitada, workers concorrentes, controle automático de ritmo e checkpoint opcional em `redb` para pausa e retomada. Ele exporta as páginas descobertas em JSONL, CSV ou Markdown.

## Parte 1 — Visão geral do produto

Arquivar um site de documentação ou base de conhecimento uma página por vez é lento, e scripts recursivos ingênuos rapidamente esgotam a memória ou sobrecarregam os servidores alvo. Quando um rastreamento para na metade de centenas de páginas, recomeçar do zero desperdiça tempo e banda.

O Beast Search oferece rastreamento de sites controlado e limitado diretamente na sua máquina. Defina um limite de profundidade, um teto de páginas e o número de workers; as requisições seguem em ritmo educado dentro dos domínios permitidos e são exportadas de forma limpa para leitura ou indexação — com checkpoint integrado para pausar e retomar sem baixar novamente páginas concluídas.

Para quem é:

- **Equipes de documentação** espelhando bases de conhecimento estruturadas e verificando a cobertura de páginas.
- **Engenheiros de busca e IA** criando corpora locais de recuperação sem subir um cluster de contêineres.
- **Pesquisadores e analistas** arquivando seções específicas de sites de forma limpa sem cobrança de nuvem por página.

---

## Parte 2 — Referência técnica

### Diagrama de arquitetura

```mermaid
flowchart LR
    SEED["URL inicial"] --> Q["Fila de fronteira limitada"]
    Q --> ROB["Filtro robots.txt e domínios permitidos"]
    ROB --> W["Workers concorrentes (padrão 4)"]
    W --> FETCH["bs-core fetch furtivo + AutoThrottle"]
    FETCH --> EXT["bs-extract (seletor CSS opcional)"]
    FETCH --> DB["Checkpoint redb opcional (--crawldir)"]
    DB -. "retomada" .-> Q
    EXT --> OUT["Exportação (.jsonl / .csv / .md)"]
```

### Sintaxe da CLI e flags

```bash
bs crawl <URL> [--depth <N>] [--max-pages <N>] [--concurrency <N>] \
  [--out <PATH>] [--format <jsonl|csv|md>] [--crawldir <DIR>] \
  [--robots] [--allowed-domain <DOMAIN>] [-s|--css-selector <SELECTOR>] [--json]
```

| Flag | Padrão | Descrição |
| --- | --- | --- |
| `<URL>` | obrigatório | URL inicial para começar o rastreamento. |
| `--depth <N>` | `2` | Profundidade máxima de links a partir da URL inicial. |
| `--max-pages <N>` | `500` | Número máximo total de páginas a buscar. |
| `--concurrency <N>` | `4` | Número de workers concorrentes de rastreamento. |
| `--out <PATH>` | nenhum | Caminho do arquivo de saída (`.jsonl`, `.csv` ou `.md`). |
| `--format <FMT>` | inferido | Formato de saída explícito (`jsonl`, `csv` ou `md`). |
| `--crawldir <DIR>` | nenhum | Diretório de checkpoint para estado de pausa/retomada em `redb`. |
| `--robots` | `false` | Respeita diretivas de `robots.txt`. |
| `--allowed-domain <DOM>` | host inicial | Restringe o rastreamento a domínios permitidos (repetível). |
| `-s`, `--css-selector <SEL>` | nenhum | Seletor CSS opcional para limitar a extração de cada página. |
| `--json` | `false` | Emite estatísticas resumidas do rastreamento em JSON. |

### Status da ferramenta MCP

O rastreamento de sites é intencionalmente um comando de CLI (`bs crawl`) e não uma ferramenta MCP para que rastreamentos longos não bloqueiem sessões interativas de IA. Para fluxos multipágina rápidos e limitados no MCP, combine `map` com `fetch_batch` (até 8 URLs) ou `batch` (até 32 etapas DAG).

### Controles no `config.toml`

```toml
[features.fetch]
enabled = true
crawl = true
```

### Cache, limites de taxa e erros autorreparáveis

- O estado do rastreamento é persistido somente quando `--crawldir` é informado, usando um banco `redb` embutido nesse diretório.
- O AutoThrottle adapta o intervalo entre requisições para evitar sobrecarregar o host alvo.
- `--allowed-domain` impede que o rastreamento saia para sites externos, e `--robots` aplica as regras de `robots.txt`.

Exemplo de envelope de erro autorreparável (`--json`):

```json
{
  "error": "invalid URL",
  "why": "crawl requires a valid http:// or https:// seed URL.",
  "suggestion": "Provide a full seed URL starting with https:// or http://.",
  "example": "bs crawl https://example.com --depth 2 --max-pages 50 --out site.jsonl"
}
```

### Limites honestos sem chaves

`bs crawl` não exige chaves de API nem servidor de banco de dados externo. Ele analisa links HTML em vez de executar roteadores JavaScript no cliente, portanto aplicações de página única baseadas apenas em JavaScript podem revelar menos rotas a menos que estejam listadas em um sitemap.

### Perguntas frequentes

**Como retomo um rastreamento interrompido?**
Passe o mesmo diretório `--crawldir <DIR>` na próxima execução. O Beast Search lê as URLs já concluídas do checkpoint `redb` e continua a partir da fila restante.

**Quais formatos de exportação são suportados?**
`jsonl`, `csv` e `md`, inferidos pela extensão de `--out` ou definidos explicitamente via `--format`.

**Por que `crawl` não é exposto como ferramenta MCP?**
Rastrear centenas de páginas pode levar minutos. Em sessões MCP, use `map` para descobrir URLs e `fetch_batch` para ler as páginas específicas que você precisa.

Voltar ao [Índice de Documentação](../../../docs/README.md).

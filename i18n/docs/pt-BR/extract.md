# Beast Search `extract`: Requisições HTTP e extração direcionada para arquivo

> <!-- v0.5.0-sync -->**Nota de sincronização `v0.5.0`:** Atualizado para MSRV `1.101`, `14` crates em Rust seguro, MCP de ferramenta única `bs_run` (`53` ações canônicas, `markets` #53), `1` skill unificada + `7` referências e `5,099` testes Rust / `5,170` no total. Consulte a referência canônica em [docs/README.md](../../../docs/README.md).

`bs extract` envia uma requisição HTTP `get`, `post`, `put` ou `delete` com cabeçalhos, corpo ou cookies personalizados e salva o conteúdo extraído em um arquivo. A extensão do arquivo de saída (`.md`, `.txt`, `.html` ou `.json`) escolhe automaticamente o formato.

## Parte 1 — Visão geral do produto

Fluxos de automação geralmente precisam de mais do que uma leitura simples de página web. Talvez você precise enviar uma requisição personalizada com payload, anexar cabeçalhos ou um cookie de sessão, isolar uma seção específica de uma página e salvar o resultado limpo diretamente no disco.

O Beast Search combina tratamento flexível de requisições com extração estruturada ultrarrápida em uma só ferramenta. Em vez de encadear scripts shell frágeis em parsers improvisados, você faz a requisição, isola exatamente o conteúdo desejado e grava a saída formatada direto em um arquivo.

Para quem é:

- **Engenheiros de automação** capturando snapshots limpos e testando endpoints autorizados com confiabilidade.
- **Analistas de dados** extraindo conteúdo estruturado de páginas web para arquivos limpos sem regexes frágeis.
- **Pipelines de CI** arquivando fixtures web reproduzíveis rapidamente com zero dependências extras de runtime.

---

## Parte 2 — Referência técnica

### Diagrama de arquitetura

```mermaid
flowchart LR
    REQ["Método + URL + Cabeçalhos/Corpo/Cookies"] --> SSRF["Guarda SSRF (bs-core)"]
    SSRF --> HTTP["Cliente HTTP furtivo (--impersonate)"]
    HTTP --> SEL["bs-extract (main_only / CSS / regex)"]
    SEL --> AI{"Sidecar local_ai opcional?"}
    AI -- "Desligado (padrão) / ausente" --> FMT["Formato por extensão (.md/.txt/.html/.json)"]
    AI -- "Configurado" --> SC["compact_extract / ocr_mobile / vision_model"]
    SC --> FMT
    FMT --> FILE["Arquivo de saída em disco"]
```

### Sintaxe da CLI e flags

```bash
bs extract <get|post|put|delete> <URL> <OUT_FILE> \
  [-s|--css-selector <SELECTOR>] [--main-only <true|false>] \
  [-H|--header "Key: Value"] [-d|--data <BODY>] [-j|--json <JSON_BODY>] \
  [--cookies "k=v; ..."] [--impersonate <PROFILE>] [--timeout <SECS>]
```

| Flag | Padrão | Descrição |
| --- | --- | --- |
| `<METHOD>` | obrigatório | Método HTTP: `get`, `post`, `put` ou `delete`. |
| `<URL>` | obrigatório | URL alvo `http://` ou `https://`. |
| `<OUT_FILE>` | obrigatório | Caminho do arquivo de saída. A extensão (`.md`, `.txt`, `.html`, `.json`) define o formato. |
| `-s`, `--css-selector <SEL>` | nenhum | Filtro opcional de seletor CSS. |
| `--main-only <BOOL>` | `true` | Mantém apenas o conteúdo principal/artigo dominante. |
| `-H`, `--header <HDR>` | nenhum | Cabeçalho de requisição `"Key: Value"` adicional (repetível). |
| `-d`, `--data <STR>` | nenhum | Corpo da requisição em texto para `post` ou `put`. |
| `-j`, `--json <JSON>` | nenhum | Corpo da requisição em JSON para `post` ou `put`. |
| `--cookies <STR>` | nenhum | String de cabeçalho de cookies (`"name1=val1; name2=val2"`). |
| `--impersonate <PROF>` | `safari` | Perfil de imitação TLS de navegador. |
| `--timeout <SECS>` | `30` | Tempo limite da requisição em segundos. |

Observação: `bs extract` usa segundos em `--timeout`, enquanto `bs fetch` usa milissegundos.

### Ferramenta MCP e exemplo JSON

No MCP (modos `full`, `discover` ou `custom`), a ferramenta `extract` executa uma requisição GET e suporta seletor CSS e correspondência por regex diretamente em memória (retornando texto em vez de gravar em arquivo).

```json
{
  "name": "extract",
  "arguments": {
    "url": "https://example.com/pricing",
    "format": "markdown",
    "css_selector": "main table",
    "main_content_only": true
  }
}
```

Saída de exemplo (ao usar `regex`):

```text
Starter: $0/month
Pro: $19/month
```

Parâmetros adicionais do `extract` no MCP: `regex`, `raw`, `outline`, `no_links` e `max_chars`.

### Controles no `config.toml`

```toml
[features.fetch]
enabled = true
extract = true
```

### Cache, limites de taxa e erros autorreparáveis

- `bs extract` e a ferramenta MCP `extract` sempre executam requisições ao vivo sem ler do `PageCache`, pois cabeçalhos, métodos, seletores ou padrões regex podem variar a cada chamada.
- A proteção SSRF bloqueia requisições para endereços de loopback, privados, link-local ou de metadados de nuvem.

Exemplo de envelope de erro autorreparável:

```json
{
  "error": "invalid URL",
  "why": "extract requires a valid http:// or https:// URL.",
  "suggestion": "Include the scheme and hostname before the output file path.",
  "example": "bs extract get https://example.com page.md"
}
```

### Hooks opcionais de sidecar de IA local (`Vision, OCR & Embeddings`)

Para equipes que optam por sidecars locais de extração web com modelos de visão, `bs-core` expõe hooks JSON-over-stdio em Rust puro para:

- **`compact_extract`** (extração / embedding / roteamento)
- **`ocr_mobile`** (OCR dedicado)
- **`vision_model`** (OCR por visão e legendagem de cena em `tier = "high"`)

Todos os hooks vêm como **`off`** por padrão, com zero pesos de modelo incluídos, zero C FFI e zero downloads automáticos. Sidecars ausentes ou desativados emitem `LocalAiOutcome::Fallback` e recorrem ao `bs-extract` / `BM25F` em Rust puro. Consulte [Configuração](../../../docs/config.md).

### Limites honestos sem chaves

`bs extract` não exige chaves de API para endpoints públicos. Ele não executa frameworks JavaScript no cliente para hidratar páginas HTML vazias e não contorna telas de login a menos que você forneça seus próprios cabeçalhos ou cookies autorizados.

### Perguntas frequentes

**Como `bs extract` decide qual formato salvar?**
Pela extensão de `<OUT_FILE>`: `.md`, `.txt`, `.html` ou `.json`.

**Posso enviar uma requisição POST com JSON pela CLI?**
Sim: `bs extract post https://httpbin.org/post out.json -j '{"hello":"world"}'`.

**A ferramenta MCP `extract` grava arquivos no disco?**
Não. A ferramenta MCP retorna o texto extraído diretamente ao chamador e suporta `regex` além de `css_selector`.

Voltar ao [Índice de Documentação](../../../docs/README.md).

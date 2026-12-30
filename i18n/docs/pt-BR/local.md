# Busca de arquivos locais, inteligência somente leitura e sessões de IA (`bs local`)

> <!-- v0.5.0-sync -->**Nota de sincronização `v0.5.0`:** Atualizado para MSRV `1.101`, `14` crates em Rust seguro, MCP de ferramenta única `bs_run` (`53` ações canônicas, `markets` #53), `1` skill unificada + `7` referências e `5,099` testes Rust / `5,170` no total. Consulte a referência canônica em [docs/README.md](../../../docs/README.md).

`bs local` (aliases `bs find` / `bs files`) busca arquivos locais do projeto por caminho fuzzy, conteúdo BM25 Tantivy ou ranking híbrido, monitora diretórios aprovados em tempo real, consulta logs de sessões locais de código de IA em nove provedores e oferece **inteligência de arquivos 100% somente leitura** (`--props`, `--all-drives`, `--list-archive`, `--duplicates`, `--scan`, `--check-scanners`). Ele impõe uma lista de permissão `allow_local_roots` fail-closed e bloqueia caminhos sensíveis como `.git`, `.ssh`, `.env*` e arquivos de credenciais.

## Parte 1 — Visão geral do produto

Encontrar uma anotação específica, configuração, arquivo disfarçado ou sessão antiga de depuração em um computador cheio não deveria exigir enviar sua pasta pessoal para a nuvem nem rodar um indexador pesado em segundo plano.

O Beast Search oferece inteligência rápida e somente leitura de arquivos locais que fica totalmente bloqueada até você aprovar explicitamente quais pastas podem ser lidas. Depois de ativada, você pode buscar nomes e conteúdos, espiar arquivos compactados sem extraí-los, achar duplicados, rodar checagens de segurança e relembrar sessões antigas de assistentes de IA — tudo com zero ações destrutivas.

Para quem é:

- **Desenvolvedores** buscando código, notas e sessões antigas de código de IA sem indexação na nuvem.
- **Usuários preocupados com segurança** detectando localmente duplicados, tipos de arquivo disfarçados e conteúdo suspeito.
- **Pesquisadores e usuários avançados** mantendo arquivos locais pesquisáveis em modo estritamente somente leitura.

---

## Parte 2 — Referência técnica

### Diagrama de arquitetura

```mermaid
flowchart LR
    A["bs local / find / files (CLI / MCP)"] --> B{"Submodo"}
    B -- "--sessions" --> C["Descoberta de sessões (9 provedores)"]
    C --> D["Filtro de caminhos sensíveis"]
    D --> E["Ranker Fuzzy / Trecho (<=8 MiB/arquivo)"]
    B -- "intel flags" --> INTEL["Intel somente leitura (bs-local::intel)"]
    INTEL --> IP["--props (SHA-256 + detecção spoof MIME)"]
    INTEL --> IA["--all-drives / --list-archive / --duplicates"]
    INTEL --> IS["--scan (regras YARA + badge git) / --check-scanners"]
    B -- "search / --watch" --> F["SecurityPolicy (allow_local_roots fail-closed)"]
    F --> G{"Negado (.git/.ssh/keys)?"}
    G -- Sim --> H["LocalError::SensitivePathDenied"]
    G -- Não --> I{"--watch?"}
    I -- Sim --> J["LocalWatcher (eventos ao vivo)"]
    I -- Não --> K["Fuzzy / Tantivy BM25 / Híbrido"]
    E --> O["Saída texto ou JSON"]
    IP --> O
    IA --> O
    IS --> O
    J --> O
    K --> O
```

### Sintaxe exata da CLI e flags

```text
bs local [OPTIONS] [QUERY]
```

| Flag / Arg | Padrão | Descrição |
| --- | --- | --- |
| `[QUERY]` | obrigatório exceto `--watch` ou `--sessions` | String da consulta de busca. |
| `--sessions` | `false` | Busca logs locais de sessões de código de IA (`claude`, `claude-desktop`, `codex`, `cursor`, `antigravity`, `pi`, `prime-agent`, `aistudio`, `gemini-cli`). |
| `--allow-local-root <PATH>` | `config.toml` | Diretório raiz permitido repetível (aliases: `--root`, `--path`). |
| `--watch` | `false` | Transmite eventos ao vivo do sistema de arquivos nas raízes permitidas até `Ctrl+C`. |
| `--mode <MODE>` | `hybrid` | Modo de busca: `fuzzy` (`path`), `bm25` (`content`) ou `hybrid`. |
| `--limit <N>` | `25` | Número máximo de resultados retornados. |
| `--props <PATH>` | nenhum | Propriedades ricas somente leitura: timestamps ISO-8601 UTC, flags, SHA-256 (`<=64 MiB`), prévia UTF-8 (`2 KiB`) e detecção de spoof MIME por magic bytes. |
| `--all-drives` | `false` | Enumera unidades montadas no host. |
| `--list-archive <PATH>` | nenhum | Listagem somente leitura para `.zip`, `.tar` e `.tar.gz` (zero extração; sinaliza `zip-slip`, caminhos absolutos, prefixos de unidade e bytes nulos). |
| `--duplicates` | `false` | Localizador de duplicados agrupado por tamanho; calcula SHA-256 em streaming apenas em colisões de tamanho. |
| `--scan <PATH>` | nenhum | Varredura heurística/assinatura em Rust puro com regras tipo YARA e badge de status git (**nunca envia nem executa arquivos**). |
| `--check-scanners` | `false` | Verificação somente leitura da existência de scanners antivírus locais instalados (nunca executados). |
| `--json` | `false` | Emite JSON estruturado em vez de linhas de texto formatadas. |

Exemplos comuns:

```bash
# Hybrid path + BM25 content search inside the current repo
bs local "Cargo.toml" --root . --json

# BM25 content-only search across two approved roots
bs local "SlidingWindowCounter" --allow-local-root ./crates --allow-local-root ./docs --mode bm25

# Fuzzy path lookup
bs local "install_mcp" --root ./crates --mode fuzzy --limit 10

# Search local AI coding session logs across supported providers
bs local "mcp_mode" --sessions --json

# Watch approved roots for live file changes (JSONL events)
bs local --watch --root ./crates --json
```

### Chamada de ferramenta MCP e saída

Nome da ferramenta: `local` (disponível em `--mode full`, `--mode discover` ou `--mode custom --tools local`). Usa a lista `allow_local_roots` de `config.toml`.

Exemplo de requisição `tools/call`:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "local",
    "arguments": {
      "query": "SlidingWindowCounter",
      "mode": "hybrid",
      "limit": 5
    }
  }
}
```

Exemplo de estrutura JSON (de `bs local --json`):

```json
{
  "path_hits": [
    {
      "path": "./crates/bs-mcp/src/http.rs",
      "score": 82
    }
  ],
  "content_hits": [
    {
      "path": "./crates/bs-mcp/src/http.rs",
      "score": 6.42,
      "snippet": "pub struct SlidingWindowCounter",
      "modified_unix": 1734758400
    }
  ],
  "warnings": []
}
```

### Controles no `config.toml`

Por padrão, os valores `features.local.*` são `false` por privilégio mínimo e privacidade:

```toml
allow_local_roots = []

[features.local]
enabled = false
watch = false
ai_sessions = false
```

Atualize com `bs config set`:

```bash
bs config set allow_local_roots "/path/to/repo"
bs config set features.local.enabled true
bs config set features.local.watch true
bs config set features.local.ai_sessions true
```

### Cache, limites e regras de segurança

- **Raízes fail-closed:** Se `allow_local_roots` estiver vazio e nenhum `--allow-local-root` / `--root` / `--path` for passado, `SecurityPolicy` rejeita a busca geral com `RootNotAllowed`.
- **Lista de bloqueio de caminhos sensíveis:** Bloqueia incondicionalmente componentes `.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure`; nomes exatos `.netrc`, `.npmrc`, `.pypirc`, `.htpasswd`, `credentials`, `credentials.json`, `secrets.json`, `secrets.yaml`, `secrets.yml`, `id_rsa`, `id_ed25519`, `id_ecdsa`, `id_dsa`, `authorized_keys`, `known_hosts`; e extensões `.pem`, `.key`, `.p12`, `.pfx`, `.kdbx`.
- **Proteção contra escape por symlink:** Canonicaliza caminhos antes das verificações de contenção e normaliza letras de unidade no Windows, prefixos verbatim (`\\?\`) e UNC.
- **Limites de indexação:** Tantivy BM25 ignora arquivos binários e limita arquivos indexados a `2 MiB` (`DEFAULT_MAX_INDEX_FILE_BYTES`). O tamanho da consulta é limitado a `2,048` caracteres.
- **Limites de logs de sessão:** `--sessions` analisa até `20,000` arquivos, profundidade máxima `12` e `8 MiB` por arquivo, mantendo até `500` avisos não fatais.
- **Exemplo de erro autorreparável:** Executar `bs local` sem consulta, `--sessions` ou `--watch` retorna um erro corretivo claro:

```text
Error: bs local requires <query> or --sessions / --watch
```

### Limites honestos sem chaves

- `bs local` roda 100% localmente com zero chaves de API e zero chamadas de rede.
- Não faz OCR em PDFs escaneados ou imagens a menos que um backend externo opcional `local_ai` seja configurado explicitamente (`local_ai.tier` vem como `off` por padrão).
- Arquivos binários, arquivos acima de `2 MiB` e dotfiles sensíveis são ignorados em vez de indexados.

### Perguntas frequentes

**`bs local` varre toda a minha pasta pessoal por padrão?**
Não. `features.local.enabled` começa como `false` e `allow_local_roots` começa vazio, então você precisa passar `--root` / `--allow-local-root` explicitamente ou salvar raízes em `config.toml`.

**Quais assistentes de código de IA `--sessions` pesquisa?**
Ele descobre logs locais do <!-- sanitize:comparison-start -->
Claude Code (`~/.claude/projects`), Claude Desktop, OpenAI Codex (`~/.codex/sessions`), Cursor, Antigravity (`~/.gemini/antigravity/brain`), Pi, Prime Agent, Google AI Studio e Gemini CLI.
<!-- sanitize:comparison-end -->

**Posso rodar `bs local` dentro do MCP?**
Sim, mas apenas depois de adicionar diretórios permitidos em `allow_local_roots` no `config.toml` e habilitar a ferramenta `local` no modo `full`, `discover` ou `custom`.

## Inteligência de arquivos somente leitura (`bs find` / `bs files`)

Além da busca fuzzy/BM25, `--watch` e `--sessions`, `bs-local::intel` oferece inteligência de arquivos **100% somente leitura** sem nenhuma ação destrutiva silenciosa:

- **Propriedades ricas (`--props`):** Timestamps (ISO-8601 UTC), flags de arquivo, SHA-256 em streaming (limitado a `64 MiB`), prévia UTF-8 (`2 KiB`) e **detecção de spoof MIME por magic bytes** (`check_extension_spoof` sinaliza executáveis PE/ELF/scripts disfarçados).
- **Enumeração multiunidades (`--all-drives`):** Lista unidades montadas no host.
- **Listagem de arquivo compactado como pasta (`--list-archive`):** Listagem somente leitura para `.zip`, `.tar` e `.tar.gz` (zero extração em disco; sinaliza `zip-slip`, caminhos absolutos, prefixos de unidade do Windows e bytes nulos).
- **Localizador de duplicados (`--duplicates`):** Agrupa por tamanho primeiro e calcula SHA-256 em streaming apenas quando há colisão de tamanho.
- **Varredura local de ameaças e assinaturas (`--scan` e `--check-scanners`):** Scanner Rust puro com regras personalizadas tipo YARA, badges de status git e checagem somente leitura de scanners AV locais instalados (**nunca envia nem executa arquivos automaticamente**).
- **Trava de segurança:** Qualquer ação mutável futura exige um `FileActionPlan` explícito + dupla confirmação `ActionConfirmToken`.

```bash
# Inspect file metadata, SHA-256, and magic-byte MIME spoof check
bs local --props ./suspicious.pdf --json

# List mounted drives (read-only)
bs local --all-drives --json

# Inspect an archive without extracting to disk
bs local --list-archive ./bundle.tar.gz

# Find duplicate files under an approved root
bs local --duplicates --root ./docs --json

# Pure-Rust heuristic / YARA-like scan + check installed local AV binaries
bs local --scan ./download.bin --json
bs local --check-scanners
```

Voltar ao [Índice de Documentação](../../../docs/README.md).

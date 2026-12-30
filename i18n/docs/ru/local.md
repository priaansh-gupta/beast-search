# Поиск локальных файлов, анализ файлов только для чтения и поиск по сессиям ИИ (`bs local`)

`bs local` (алиасы `bs find` / `bs files`) ищет локальные файлы проекта по нечёткому пути, содержимому Tantivy BM25 или гибридному ранжированию, отслеживает изменения в одобренных каталогах в реальном времени, опрашивает логи локальных сессий ИИ-кодинга у девяти провайдеров и предоставляет **100% анализ файлов в режиме только для чтения** (`--props`, `--all-drives`, `--list-archive`, `--duplicates`, `--scan`, `--check-scanners`). Он применяет закрытый по умолчанию список `allow_local_roots` и блокирует чувствительные пути вроде `.git`, `.ssh`, `.env*` и файлов учётных данных.

## Часть 1 — Обзор возможностей

Чтобы найти нужную заметку, настройку, замаскированный файл или забытую сессию отладки на компьютере, не нужно загружать домашнюю папку в облако или держать тяжёлый фоновый индексатор.

Beast Search даёт быстрый локальный анализ файлов в режиме только для чтения, который полностью закрыт, пока вы явно не разрешите нужные папки. После включения вы можете искать по именам и содержимому, заглядывать внутрь архивов без распаковки, находить дубликаты, запускать проверки безопасности и вспоминать прошлые сессии ИИ-ассистентов — без каких-либо разрушающих действий.

Кому это нужно:

- **Разработчикам**, ищущим код, заметки и прошлые сессии ИИ-кодинга без облачной индексации.
- **Пользователям, заботящимся о безопасности**, выявляющим дубликаты, замаскированные типы файлов и подозрительное содержимое локально.
- **Исследователям и продвинутым пользователям**, поддерживающим поиск по локальным архивам строго в режиме только для чтения.

---

## Часть 2 — Техническая документация

### Архитектурная диаграмма

```mermaid
flowchart LR
    A["bs local / find / files (CLI / MCP)"] --> B{"Подрежим"}
    B -- "--sessions" --> C["Поиск сессий (9 провайдеров)"]
    C --> D["Фильтр чувствительных путей"]
    D --> E["Нечёткий / сниппет-ранкер (<=8 MiB/file)"]
    B -- "intel flags" --> INTEL["Read-Only Intel (bs-local::intel)"]
    INTEL --> IP["--props (SHA-256 + MIME spoof)"]
    INTEL --> IA["--all-drives / --list-archive / --duplicates"]
    INTEL --> IS["--scan (YARA-like + git badge) / --check-scanners"]
    B -- "search / --watch" --> F["SecurityPolicy (fail-closed allow_local_roots)"]
    F --> G{"Запрещено (.git/.ssh/keys)?"}
    G -- Да --> H["LocalError::SensitivePathDenied"]
    G -- Нет --> I{"--watch?"}
    I -- Да --> J["LocalWatcher (живые события)"]
    I -- Нет --> K["Fuzzy / Tantivy BM25 / Hybrid"]
    E --> O["Текстовый или JSON вывод"]
    IP --> O
    IA --> O
    IS --> O
    J --> O
    K --> O
```

### Точный синтаксис CLI и флаги

```text
bs local [OPTIONS] [QUERY]
```

| Флаг / аргумент | По умолчанию | Описание |
| --- | --- | --- |
| `[QUERY]` | обязательно, кроме `--watch` и `--sessions` | Строка поискового запроса. |
| `--sessions` | `false` | Поиск по локальным логам сессий ИИ-кодинга (`claude`, `claude-desktop`, `codex`, `cursor`, `antigravity`, `pi`, `prime-agent`, `aistudio`, `gemini-cli`). |
| `--allow-local-root <PATH>` | `config.toml` | Повторяемый разрешённый корневой каталог (алиасы: `--root`, `--path`). |
| `--watch` | `false` | Потоковый вывод событий файловой системы из разрешённых корней до `Ctrl+C`. |
| `--mode <MODE>` | `hybrid` | Режим поиска: `fuzzy` (`path`), `bm25` (`content`) или `hybrid`. |
| `--limit <N>` | `25` | Максимальное число результатов. |
| `--props <PATH>` | нет | Расширенные свойства только для чтения: метки ISO-8601 UTC, флаги, SHA-256 (`<=64 MiB`), превью UTF-8 (`2 KiB`) и проверка подмены MIME по сигнатуре байтов. |
| `--all-drives` | `false` | Перечисление смонтированных дисков. |
| `--list-archive <PATH>` | нет | Просмотр содержимого `.zip`, `.tar` и `.tar.gz` без распаковки (выявляет `zip-slip`, абсолютные пути, буквы дисков и нулевые байты). |
| `--duplicates` | `false` | Поиск дубликатов с группировкой по размеру; потоковый SHA-256 считается только при совпадении размеров. |
| `--scan <PATH>` | нет | Эвристическое/сигнатурное сканирование на чистом Rust с YARA-подобными правилами и бейджем статуса git (**никогда не загружает и не запускает файлы**). |
| `--check-scanners` | `false` | Проверка наличия установленных локальных антивирусов без их запуска. |
| `--json` | `false` | Вывод структурированного JSON вместо обычного текста. |

Примеры использования:

```bash
# Гибридный поиск по пути и содержимому BM25 в текущем репозитории
bs local "Cargo.toml" --root . --json

# Поиск только по содержимому BM25 в двух одобренных каталогах
bs local "SlidingWindowCounter" --allow-local-root ./crates --allow-local-root ./docs --mode bm25

# Нечёткий поиск по пути
bs local "install_mcp" --root ./crates --mode fuzzy --limit 10

# Поиск по логам локальных сессий ИИ-кодинга
bs local "mcp_mode" --sessions --json

# Отслеживание изменений в разрешённых корнях (события JSONL)
bs local --watch --root ./crates --json
```

### Вызов инструмента MCP и вывод

Имя инструмента: `local` (доступен в `--mode full`, `--mode discover` или `--mode custom --tools local`). Использует список `allow_local_roots` из `config.toml`.

Пример запроса `tools/call`:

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

Пример структуры JSON-вывода (`bs local --json`):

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

### Настройки `config.toml`

По умолчанию параметры `features.local.*` выключены (`false`) ради принципа наименьших привилегий и приватности:

```toml
allow_local_roots = []

[features.local]
enabled = false
watch = false
ai_sessions = false
```

Обновите их командой `bs config set`:

```bash
bs config set allow_local_roots "/path/to/repo"
bs config set features.local.enabled true
bs config set features.local.watch true
bs config set features.local.ai_sessions true
```

### Кэширование, лимиты и правила безопасности

- **Закрытые по умолчанию корни:** если `allow_local_roots` пуст и не передан `--allow-local-root` / `--root` / `--path`, `SecurityPolicy` отклоняет общий поиск с ошибкой `RootNotAllowed`.
- **Чёрный список чувствительных путей:** безусловно блокируются каталоги `.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure`; точные имена `.netrc`, `.npmrc`, `.pypirc`, `.htpasswd`, `credentials`, `credentials.json`, `secrets.json`, `secrets.yaml`, `secrets.yml`, `id_rsa`, `id_ed25519`, `id_ecdsa`, `id_dsa`, `authorized_keys`, `known_hosts`; и расширения `.pem`, `.key`, `.p12`, `.pfx`, `.kdbx`.
- **Защита от выхода через симлинки:** канонизирует пути перед проверкой вложенности и нормализует регистр букв дисков Windows, префиксы verbatim (`\\?\`) и UNC.
- **Ограничения индексации:** Tantivy BM25 пропускает бинарные файлы и ограничивает размер индексируемого файла `2 MiB` (`DEFAULT_MAX_INDEX_FILE_BYTES`). Длина запроса ограничена `2 048` символами.
- **Ограничения поиска сессий:** `--sessions` сканирует до `20 000` файлов, глубиной до `12` и размером до `8 MiB` на файл, сохраняя до `500` некритичных предупреждений.
- **Пример ошибки:** запуск `bs local` без запроса, `--sessions` или `--watch` возвращает понятную подсказку:

```text
Error: bs local requires <query> or --sessions / --watch
```

### Честные границы работы без ключей

- `bs local` работает на 100% локально без API-ключей и сетевых вызовов.
- Он не выполняет OCR для сканированных PDF или изображений, если явно не настроен внешний бэкенд `local_ai` (`local_ai.tier` по умолчанию `off`).
- Бинарные файлы, файлы больше `2 MiB` и чувствительные dotfiles пропускаются.

### Частые вопросы

**Сканирует ли `bs local` всю мою домашнюю папку по умолчанию?**
Нет. `features.local.enabled` выключен (`false`), а `allow_local_roots` пуст, поэтому нужно явно указать `--root` / `--allow-local-root` или сохранить корни в `config.toml`.

**Какие ИИ-ассистенты для кода поддерживает `--sessions`?**
<!-- sanitize:comparison-start -->
Логи Claude Code (`~/.claude/projects`), Claude Desktop, OpenAI Codex (`~/.codex/sessions`), Cursor, Antigravity (`~/.gemini/antigravity/brain`), Pi, Prime Agent, Google AI Studio и Gemini CLI.
<!-- sanitize:comparison-end -->

**Можно ли запускать `bs local` внутри MCP?**
Да, но только после добавления разрешённых каталогов в `allow_local_roots` в `config.toml` и вызова `bs_run` с `action: "local"`.

## Анализ файлов только для чтения (`bs find` / `bs files`)

Помимо нечёткого/BM25-поиска, `--watch` и `--sessions`, модуль `bs-local::intel` обеспечивает **100% read-only** анализ файлов без скрытых разрушающих операций:

- **Расширенные свойства (`--props`):** метки времени (ISO-8601 UTC), флаги, потоковый SHA-256 (до `64 MiB`), предпросмотр UTF-8 (`2 KiB`) и **обнаружение подмены MIME по магическим байтам** (`check_extension_spoof` выявляет замаскированные исполняемые файлы PE/ELF/скрипты).
- **Список дисков (`--all-drives`):** показывает смонтированные диски в системе.
- **Просмотр архива как папки (`--list-archive`):** чтение оглавления `.zip`, `.tar` и `.tar.gz` без извлечения на диск (помечает `zip-slip`, абсолютные пути, префиксы дисков Windows и нулевые байты).
- **Поиск дубликатов (`--duplicates`):** сначала группирует по размеру, затем считает потоковый SHA-256 только при совпадении размеров.
- **Локальное сканирование угроз и сигнатур (`--scan` и `--check-scanners`):** чистый Rust-сканер с YARA-подобными правилами, статусом git и проверкой наличия локальных антивирусов (**никогда не загружает и не запускает файлы**).
- **Предохранитель:** любые будущие изменяющие действия требуют явного `FileActionPlan` и двойного подтверждения `ActionConfirmToken`.

```bash
# Проверка метаданных, SHA-256 и подмены MIME
bs local --props ./suspicious.pdf --json

# Список смонтированных дисков (только чтение)
bs local --all-drives --json

# Просмотр архива без распаковки на диск
bs local --list-archive ./bundle.tar.gz

# Поиск дубликатов внутри разрешённого каталога
bs local --duplicates --root ./docs --json

# Эвристическое / YARA-подобное сканирование + проверка локальных AV
bs local --scan ./download.bin --json
bs local --check-scanners
```

Назад к [индексу документации](../../../docs/README.md).

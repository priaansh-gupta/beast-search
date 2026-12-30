# Анализ Git-репозиториев (`bs git`)

`bs git` — это CLI-инструмент **Git Intelligence** для нескольких хостингов без API-ключей и **`codebase pagerank architecture map rust cli`**. Он превращает публичные репозитории или локальные каталоги в готовые для LLM дайджесты (`--ingest`, `--compress`), диаграммы модулей Mermaid (`--diagram`), вики модулей (`--wiki`), 4-уровневые архитектурные карты Personalized PageRank (`--arch`) и ADR системного дизайна с расчётом мощности (`--advise`).

Назад к [индексу документации](../../../docs/README.md) · [Поиск по документации](../../../docs/docs.md) · [Пакеты](../../../docs/pkg.md)

## Часть 1 — Обзор возможностей

Разбор незнакомой кодовой базы обычно занимает целый час: клики по папкам, открытие вложенных файлов и догадки о том, какой модуль что импортирует. А когда нужно объяснить библиотеку ИИ-ассистенту, построить карту архитектуры или составить ADR, ручное копирование файлов съедает контекст и упускает общую картину.

Beast Search превращает любой локальный или публичный репозиторий в чёткий дайджест за считанные секунды. Стройте ранжированную карту ключевых символов и слоёв или готовьте практичный ADR с компромиссами хранения, кэширования, масштабирования и визуальной диаграммой.

Кому это нужно:

- **Инженерам**, быстро осваивающим незнакомые библиотеки и open-source проекты.
- **Архитекторам и тимлидам**, оформляющим ясные архитектурные решения и расчёты компромиссов.
- **ИИ-агентам для кода**, ориентирующимся в крупных репозиториях компактно, без загрузки целых файлов в контекст.

---

## Часть 2 — Техническая документация

### Архитектура

```mermaid
flowchart LR
    Input["Цель (owner/repo, Multi-Forge URL, локальный путь или запрос)"] --> Dispatch["CLI: bs git / MCP: git"]
    Dispatch -->|"ingest / diagram / wiki"| Loader["Загрузчик репозитория (архив или локальная ФС)"]
    Dispatch -->|"--arch"| PPR["4-уровневый Personalized PageRank (alpha=0.85, 25 iters)"]
    Dispatch -->|"--advise"| Adv["Советник по системному дизайну на чистом Rust (ADR + Sizing + Mermaid)"]
    Dispatch -->|"--search / --awesome"| Reg["Поиск в реестрах (GitHub, crates.io, npm, PyPI)"]
    Loader --> Parse["Сканер AST / импортов и фильтр"]
    Parse --> OutDigest["LLM-дайджест (--compress)"]
    Parse --> OutDiag["Диаграмма модулей Mermaid"]
    Parse --> OutWiki["Вики модулей и llms.txt"]
    PPR --> OutArch["Скелетированная карта символов (--budget-tokens)"]
    Adv --> OutAdv["1-страничный ADR + CAP/PACELC + flowchart LR"]
    Reg --> OutList["Ранжированные результаты (текст или --json)"]
```

### Синтаксис CLI и флаги

```text
bs git <target> [target_arg] [OPTIONS]
```

| Флаг | По умолчанию | Назначение |
| :--- | :--- | :--- |
| `<target>` | обязательно | Имя репозитория (`owner/repo`), URL (multi-forge), локальный путь или алиас действия (`search`, `ingest`, `diagram`, `wiki`). |
| `[target_arg]` | нет | Аргумент цели при использовании алиаса действия (например, `bs git search tokio`). |
| `--ingest` | режим по умолчанию | Сборка репозитория в готовый для LLM дайджест. |
| `--compress` | `false` | Удаление комментариев и пустых строк для уменьшения объёма. |
| `--diagram` | `false` | Генерация Mermaid-диаграммы модулей/импортов. |
| `--wiki` | `false` | Генерация вики модулей и индекса `llms.txt`. |
| `--arch` | `false` | Построение 4-уровневой карты символов Personalized PageRank (`alpha=0.85`, 25 итераций по рёбрам import/def/ref) со скелетизацией и обрезкой хвоста по лимиту токенов. |
| `--budget-tokens <N>` | нет | Ограничение бюджета токенов (особенно полезно с `--arch` и `--ingest`). |
| `--advise` | `false` | Генерация 1-страничного ADR с компромиссами хранилища/API/кэша/очереди, CAP/PACELC, режимами отказов, оценкой QPS/хранилища/egress и диаграммой Mermaid `flowchart LR`. |
| `--search <ecosystem>` | нет | Поиск в реестре пакетов (`github`, `crates`, `npm` или `pypi`). |
| `--awesome` | `false` | Поиск по подборкам репозиториев `awesome-*`. |
| `--branch <ref>` | ветка по умолчанию | Необязательная ветка или git ref. |
| `--subpath <dir>` | корень репозитория | Необязательный фильтр подкаталога. |
| `--limit <n>` | `10` | Максимум результатов поиска. |
| `--json` | `false` | Вывод структурированного JSON. |

### Примеры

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

### Инструмент MCP

Имя инструмента: `git` (доступен в режимах `full`, `custom` и `discover`; входит в каталог `full` из **39 инструментов**).

**Запрос:**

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

**Пример ответа (сокращённо):**

```json
{
  "target": "BurntSushi/ripgrep",
  "action": "diagram",
  "format": "mermaid",
  "content": "flowchart TD\n  rg[\"crates/core\"] --> grep[\"crates/grep\"]"
}
```

### Настройки `config.toml`

```toml
mcp_mode = "custom"
enabled_tools = ["search", "fetch", "git"]

[output]
json = false
lean = true
ansi = true
```

### Кэширование, лимиты запросов и самовосстанавливающиеся ошибки

- Публичные Git-хостинги вводят анонимные лимиты запросов на IP. Используйте `--subpath` и `--compress`, чтобы сократить объём удалённого чтения, а если репозиторий уже есть на диске, передавайте локальный путь.
- Неизвестные действия или некорректные цели возвращают `ErrorEnvelope`:

```json
{
  "error": "config",
  "message": "Invalid target or unsupported ecosystem",
  "retry_example": "bs git search tokio --search crates --limit 5",
  "hint": "Pass owner/repo, a valid http(s) URL, a local path, or use --search github|crates|npm|pypi."
}
```

### Границы работы без ключей

- Работает без API-ключей для публичных репозиториев и поиска по публичным реестрам (`github`, `crates`, `npm`, `pypi`).
- Приватные репозитории никогда не запрашиваются удалённо — анализируйте их локально по пути в файловой системе.
- Интенсивные анонимные запросы к API могут временно упереться в HTTP 403/429 до сброса окна лимитов.

### Частые вопросы

**Можно ли запустить `bs git` на приватном локальном репозитории?**
Да. Передайте локальный путь, например `bs git ./private-service --arch --budget-tokens 4000`. Всё остаётся локально.

**Меняет ли `--compress` поведение кода или идентификаторы?**
Нет. Он удаляет только комментарии и лишние пустые строки, снижая расход токенов при сохранении синтаксиса.

[Индекс документации](../../../docs/README.md)

# Beast Search `fetch`: скрытная загрузка веб-страниц в Markdown

`bs fetch` загружает веб-страницу с имитацией TLS как у браузера, при необходимости запускает офлайн-решение бот-проверок через QuickJS и преобразует HTML в чистый Markdown, обычный текст или сырой HTML. Всё работает локально в одном бинарном файле без установки headless Chromium.

## Часть 1 — Обзор возможностей

Чтение современной веб-страницы простым скриптом постоянно срывается: сайты показывают проверки на ботов, прячут статьи среди навигационного шума или заставляют поднимать тяжёлый браузер ради пары абзацев документации.

Beast Search получает чистый, удобный для чтения Markdown напрямую из документации, блогов и публичных форумов — автоматически согласовывает компактные форматы, удаляет лишнюю навигацию и быстро проходит типовые проверки без запуска тяжёлого браузера и без облачной оплаты за каждую страницу.

Кому это нужно:

- **Авторам и исследователям**, превращающим перегруженные веб-статьи в чистые заметки за секунды.
- **Инженерам**, загружающим свежую документацию и справочники без накладных расходов браузерной автоматизации.
- **ИИ-ассистентам**, компактно читающим веб-страницы и экономящим место в контекстном окне.

---

## Часть 2 — Техническая документация

### Архитектурная диаграмма

```mermaid
flowchart LR
    URL["Целевой URL (http / https)"] --> SSRF["Защита SSRF (bs-core)"]
    SSRF --> TLS["Скрытный TLS-запрос (safari/chrome/firefox/edge)"]
    TLS --> CHK{"Бот-проверка?"}
    CHK -- "Да" --> QJS["Офлайн-решатель QuickJS (bs-challenge)"]
    CHK -- "Нет" --> EXT["bs-extract (HTML в md/text/html)"]
    QJS --> EXT
    EXT --> AI{"Опциональный local_ai sidecar?"}
    AI -- "Выкл. (по умолчанию) / отсутствует" --> CACHE["PageCache (16 страниц, 4 MiB, 5 мин TTL)"]
    AI -- "Настроен" --> SC["compact_extract / ocr_mobile / vision_model"]
    SC --> CACHE
    CACHE --> OUT["Фрагментированный вывод (40 000 симв./часть)"]
```

### Синтаксис CLI и флаги

```bash
bs fetch <URL> [--format <md|text|html>] [-s|--css <SELECTOR>] \
  [--impersonate <safari|chrome|firefox|edge|random|none>] \
  [--no-fallbacks] [--no-challenges] [--timeout <MS>] \
  [--raw] [--outline] [--no-links] [--json]
```

| Флаг | По умолчанию | Описание |
| --- | --- | --- |
| `<URL>` | обязательно | Целевой URL `http://` или `https://`. |
| `--format <FMT>` | `md` | Формат вывода (`md`, `markdown`, `text` или `html`). |
| `-s`, `--css <SEL>` | нет | Необязательный CSS-селектор для извлечения подходящих элементов. |
| `--impersonate <PROF>` | `safari` | Профиль имитации TLS браузера (`safari`, `chrome`, `firefox`, `edge`, `random`, `none`). |
| `--no-fallbacks` | `false` | Отключить резервные User-Agent предпросмотра ссылок при блокировке. |
| `--no-challenges` | `false` | Отключить офлайн-решение бот-проверок через QuickJS. |
| `--timeout <MS>` | `30000` | Общий таймаут загрузки в миллисекундах. |
| `--raw` | `false` | Отключить согласование Markdown и очистку контента. |
| `--outline` | `false` | Добавить оглавление заголовков H1–H3 со смещениями в символах. |
| `--no-links` | `false` | Удалить адреса гиперссылок, оставив текст ссылок. |
| `--json` | `false` | Вывод структурированного JSON вместо форматированного текста. |

### Формы ввода

- Полные URL HTTP/HTTPS: `bs fetch https://example.com/docs`
- Точечное извлечение по CSS: `bs fetch https://example.com -s "article main"`
- Чтение длинных страниц в MCP: передавайте `offset` из конца предыдущего фрагмента, чтобы получить следующие `40 000` символов из кэша без повторного запроса.

### Инструмент MCP и пример JSON

Инструмент `fetch` доступен в режимах MCP `lean`, `discover`, `full` и `custom`. В режиме `lean` открыты только `url` и `offset`, если не задан флаг `--extended-params` (он добавляет `format` и `css_selector`). В режимах `full` и `custom` также доступны `raw`, `outline`, `no_links` и `max_chars`.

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

Пример вывода:

```markdown
# Example Guide
Source: https://example.com/guide

## Outline
- H1 Example Guide (offset 0)
- H2 Installation (offset 142)

## Installation
Install the single binary and run `bs --help`.
```

### Настройки `config.toml`

```toml
[features.fetch]
enabled = true            # Enable bs fetch
extract = true            # Enable bs extract
map = true                # Enable bs map
crawl = true              # Enable bs crawl
offline_challenges = true # Enable offline QuickJS challenge solving
```

### Кэширование, лимиты запросов и самовосстанавливающиеся ошибки

- MCP `fetch` хранит извлечённые страницы в ограниченном по объёму LRU-кэше в памяти (`KEPT_PAGES = 16`, `MAX_CACHE_BYTES = 4 MiB`, `PAGE_TTL = 5 minutes`).
- Ключ кэша включает `url`, `format`, `outline`, `prune`, `no_links` и `max_chars`. Запросы с `css_selector` обходят кэш.
- Ответы возвращаются фрагментами до `40 000` символов (`PAGE_CHARACTERS = 40_000`) с указателем `offset` для продолжения.
- Параллельное выполнение инструментов MCP ограничено 4 одновременными вызовами (`WORK_CONCURRENCY = 4`).

Пример самовосстанавливающейся ошибки (`--json`):

```json
{
  "error": "unsupported --impersonate 'opera'",
  "why": "The requested TLS impersonation profile is not recognized.",
  "suggestion": "Choose one of: safari, chrome, firefox, edge, random, none.",
  "example": "bs fetch https://example.com --impersonate chrome"
}
```

### Опциональные хуки локального ИИ (`Vision, OCR & Embeddings`)

`bs-core` включает хуки на чистом Rust без C FFI (`local_ai`) для опциональных сценариев **Vision, OCR & Embeddings**:

- **`compact_extract`** — послойная нарезка (`low`: 2–4 слоя, `medium`: 10–16 слоёв, `high`: 20 слоёв) для извлечения, плотных эмбеддингов и маршрутизации.
- **`ocr_mobile`** — мобильный ONNX OCR (или быстрый/компактный OCR на `low`).
- **`vision_model`** — визуальный OCR и описание сцен (доступно на `high`).

По умолчанию локальный ИИ имеет `tier = "off"` без **встроенных весов моделей**, **автоматических загрузок** и **C FFI**. Если он отключён или sidecar отсутствует, Beast Search возвращает `LocalAiOutcome::Fallback` и продолжает работу на чистом Rust-конвейере `bs-extract` / `BM25F`. Подробнее см. в [Конфигурации](../../../docs/config.md).

### Честные границы работы без ключей

`bs fetch` не выполняет полноценные одностраничные приложения в реальном браузерном движке и не обходит интерактивные CAPTCHA или платный вход. Если сайту требуется полноценный DOM-рантайм или сессия авторизации, передайте внешний CDP-эндпоинт в MCP (`bs mcp --cdp-url ws://...`) или явно экспортируйте cookies там, где это поддерживается.

### Частые вопросы

**Устанавливает ли `bs fetch` Chromium или Playwright?**
Нет. Он использует нативную имитацию TLS на Rust и встроенный офлайн-решатель проверок QuickJS.

**Как прочитать очень длинную страницу в MCP, не переполнив контекст?**
Вызовите `fetch` с `offset: 0`. Каждый ответ ограничен 40 000 символами и возвращает следующий `offset` для чтения из 5-минутного LRU-кэша.

**Что меняет флаг `--raw`?**
Он отключает согласование формата Markdown и эвристическую очистку контента, возвращая неочищенный результат извлечения.

Назад к [индексу документации](../../../docs/README.md).

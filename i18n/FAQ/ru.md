# Часто задаваемые вопросы о Beast Search (`bs`)

Прямой справочник с ответами для разработчиков, команд и ИИ-агентов, использующих Beast Search (`bs`) `v0.4.0`.

Назад к [README.md](../README/ru.md) · [Индекс документации](../../docs/README.md) · [Возможности](../../FEATURES.md) · [Бенчмарки](../../BENCHMARKS.md) · [Установка](../../INSTALLATION.md)

---

## 1. Установка и запуск

### Как установить Beast Search (`bs`) через `npx`, `npm`, `cargo` или Docker?

Выполните `npx @priaansh-gupta/beast-search` (Node.js 18+) для мгновенного запуска и открытия интерактивного мастера `bs install`. Также можно установить глобально через `npm install -g @priaansh-gupta/beast-search`, собрать из исходников через `cargo install bs-cli` (Rust 1.98+), скачать статический архив из GitHub Releases или запустить `ghcr.io/priaansh-gupta/beast-search:latest`. См. [INSTALLATION.md](../../INSTALLATION.md).

### Нужны ли Python, Node.js, Deno, Docker или Chromium во время работы?

Нет. Скомпилированный бинарник `bs` автономен и работает без Python, Node.js, Deno, Docker и headless Chromium. Он использует BoringSSL TLS-имперсонацию и изолированную офлайн-песочницу QuickJS-NG вместо парка браузеров.

### Какой размер релизного бинарника `bs` и скорость тёплого старта?

Stripped Fat-LTO релизный бинарник `bs.exe` (`v0.4.0`) весит `27.774 MiB` (`29,123,072` байт), медианный тёплый старт — `93.57 ms` (`bs --version`, 5 запусков от `86.45` до `130.43 ms`).

### Какие ИИ-IDE и MCP-клиенты `bs install` настраивает автоматически?

`bs install` автоматически определяет и настраивает установленные клиенты: Google Antigravity, Claude Code, Claude Desktop, OpenAI Codex CLI, Cursor, OpenCode, VS Code Copilot, Gemini CLI, Windsurf, Cline и Zed.

### Как предварительно просмотреть изменения или безопасно удалить `bs`?

Выполните `bs install --dry-run` для предпросмотра записей MCP без изменения файлов, затем `bs install` для применения. Команда `bs uninstall` аккуратно удаляет только запись `beast-search`, не затрагивая остальные MCP-серверы.

### Как запустить минимальный read-only контейнер GHCR или проверить обновления?

Выполните `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp` (добавьте `--mode discover` для прогрессивного поиска по 45 инструменту). Для проверки обновлений выполните `bs update --check`, затем `bs update`.

---

## 2. Работа без API-ключей и опциональный BYOK

### Какие команды работают полностью бесплатно без API-ключей?

Метапоиск, stealth fetch, извлечение, обход и карта сайта, 4-этапное глубокое исследование, `Shopping & Coupons` (`bs shop`, `bs deals`), сканирование безопасности навыков, `jobs`, `Identity Lookup` (`bs hunter`/`bs osint`), документация для разработчиков, аудит пакетов, `Papers, Books & Patents` (легальный OA), датасеты, `Universities & Scholarships`, `Travel, Visas & Maps`, `Startups, Investors & Grants`, `Events, Vendors & Sponsors`, 258 новостных лент, бесплатные `Media, Music & Sound`, `Fonts & Colors`, дизайн-спецификации, аудиты `SEO`/`GEO`/`AEO`/`a11y` и read-only анализ локальных файлов.

### Когда нужны опциональные BYOK-ключи и как передавать их безопасно?

Опциональные BYOK-ключи никогда не нужны для базового поиска или загрузки. Они требуются только для расширенного авторизованного доступа к строгим соцсетям (X, LinkedIn, Instagram, TikTok, Reddit OAuth) или коммерческим медиа-провайдерам. Задавайте их через нативные маскированные поля клиента (`user_config`, `userConfig`, `variables`) или локальные переменные окружения. Никогда не вставляйте ключи в чат. Незаданные шаблоны `${...}` игнорируются с откатом в анонимный режим, секреты в логах `Debug` скрываются как `[REDACTED]`, а личный профиль браузера никогда не читается.

### Как оверлеи `sources/` и импорт OPML 2.0 расширяют ленты?

Beast Search поддерживает **14 безопасных оверлеев `sources/`** для добавления своих реестров, RSS-лент, площадок вакансий и каталогов инвесторов/сообществ без перекомпиляции, а также импорт **OPML 2.0** в `bs news`. См. [docs/sources.md](../../docs/sources.md).

---

## 3. Режимы MCP, бюджет контекста и `ErrorEnvelope`

### В чём разница между режимами `lean`, `discover`, `full` и `custom`?

- `--mode lean` *(по умолчанию)* открывает `search` и `fetch` (`1,033` символов RPC).
- `--mode discover` открывает `search_tools` и `call_tool` как мета-маршрутизатор для всех **45** инструмента (`1,022` символов RPC, **`-96.3%`** к `full`).
- `--mode full` открывает все **45** инструмент напрямую (с `--compact-schemas` — `12,952` символов RPC, **`-49.7%`**).
- `--mode custom --tools <list>` открывает только указанный список инструментов.

### Как запустить `bs mcp` по Streamable HTTP с Bearer-авторизацией?

Выполните `BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080`. Эндпоинт `/mcp` ограничивает тело запроса (`1 MiB`), включает rate limiter (`120` запросов / `60 с` на IP), проверки `Host`/`Origin` и Bearer-авторизацию на не-loopback адресах.

### Как работают `ErrorEnvelope` и лимиты вывода?

При сбое `bs mcp` возвращает `isError: true` и `structuredContent` с полями `code`, `message`, `retryable`, `did_you_mean`, `retry_example` и `hint`. Слишком большие ответы сохраняются локально (`8 MiB` на файл, `32` файла, `32 MiB` всего). Флаги `--text-only`, `--max-chars`, `--budget-tokens` и `--wrap-untrusted` экономят токены и защищают от prompt injection.

---

## 4. Веб-поиск и загрузка защищённых сайтов

`bs search` объединяет DuckDuckGo (с откатом на Lite), Bing, Yahoo, Startpage, Mojeek и Wikipedia (плюс опциональный `BS_SEARXNG_URL`) через Reciprocal Rank Fusion (`k=60`). В проверенном запуске `v0.4.0` пройдено **`29 / 30` (`96.67%`)** запросов (`0.7565 s` мед, `20.57 MiB` RSS). В тесте защиты от ботов пройдено **`44 / 61` (`72.13%`)** сайтов (`1.4579 s` мед, `41.42 MiB` RSS): Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, In-house `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`. `bs-challenge` включает нативный SHA-256 PoW-решатель и офлайн-песочницу QuickJS-NG (`16 MiB` кучи, `256 KiB` стека, `5 s` таймаут). Все запросы защищены от SSRF и DNS rebinding (`MAX_REDIRECTS = 5`).

---

## 5. Глубокое исследование (4 этапа)

`bs research` работает полностью на Rust без вызовов LLM: (1) классификация намерения (`ResearchIntent`), (2) параллельный поиск и загрузка (`FreshnessWindow` `24h..5y`), (3) дедупликация MinHash, переранжирование MMR и расширение 2-hop, (4) синтез с цитатами `[1]..[N]` и отчётом `FallbackMeta`. Размер регулируется через `--depth` и `--budget-tokens`.

---

## 6. Опциональные локальные ИИ-сайдкары

В бинарнике `bs` нет встроенных весов моделей; `local_ai.tier` по умолчанию равен `off`. Опциональный `compact_stt` поддерживает 7 языков (`en`, `es`, `fr`, `de`, `it`, `pt`, `nl`). Все 14 крейтов используют `#![forbid(unsafe_code)]`, и все 45 MCP-инструмент полностью работают без сайдкаров.

---

## 7. Безопасность навыков и pinning цепочки поставок

`bs skill-search` (алиас `bs skill`) выполняет статическую проверку без запуска кода на prompt injection (`PI-001..003`), Unicode smuggling (`UNI-001..004`), утечку секретов (`EXFIL-001..003`), опасное выполнение (`EXEC-001..005`), отравление MCP (`MCP-001..004`), тайпсквоттинг и SPDX (`SUP-001..003`). Присваивает оценку `0..=100` и вердикт `Safe`/`Caution`/`DoNotInstall` с доказательствами `file:line`. Используйте `--pin` и `--verify-pin` против rug pull. См. [docs/skill-search.md](../../docs/skill-search.md).

---

## 8. Вакансии (`bs jobs`)

Опрашивает **533 работодателя через 10 API ATS**, 8 живых лент удалённой работы, 109 региональных площадок и публичный поиск LinkedIn Guest Jobs без cookie. Поддерживает сопоставление с резюме и оценку подлинности объявлений. См. [docs/jobs.md](../../docs/jobs.md).

---

## 9. `Identity Lookup` (`bs hunter` / `bs osint`)

Объединяет **480 сигнатур никнеймов**, **60 Wappalyzer-совместимых отпечатков технологий**, пассивные логи Certificate Transparency, фильтрацию soft-404, хеширование favicon, IANA RDAP и IOC из TweetFeed v1 в одном пассивном read-only Rust-бинарнике с защитой от SSRF. См. [docs/hunter.md](../../docs/hunter.md).

---

## 10. Университеты, визы, статьи, книги и карты

- `bs academia`: `uni --compare`, `scholarships` (экспорт `.ics`), `tests`, `exchanges` и `visa` (10 официальных студенческих порталов).
- `bs visas --country <ISO2>`: 15 официальных государственных порталов и 8 типов виз с защитой от подмены домена.
- `bs papers` и `bs books`: только легальный open-access без обхода пейволлов.
- `bs maps`: OpenStreetMap Nominatim и Overpass без ключей.

---

## 11. Стартапы, инвесторы, покупки и скидки

- `bs startups --mode`: `launches`, `funding`, `funded`, `launch`, `sponsors`, `investors`.
- `bs investors`: SEC EDGAR `Form D`/`Form C` и `Form ADV` с лимитом `110 ms`, а также OpenVC, Colaeb, FindFunding.vc, FishTank и NFX Signal.
- `bs sponsors`: OpenCollective GraphQL v2, GitHub Sponsors, JSON-LD и ProPublica 990.
- `bs free`: бесплатные тарифы и гранты (`--stack`, `--compare`). Атрибуции `CC BY 4.0` — в [NOTICE](../../NOTICE).
- `bs shop`: товары, штрихкоды, курсы Frankfurter (`24h` TTL) и ссылки на перелёты/поезда.
- `bs deals`: CheapShark, OzBargain, DealNews и Reddit с блокировкой SEO-ферм купонов через `BLOCKED_COUPON_FARM_DOMAINS`.

---

## 12. Новости, медиа, музыка и сообщества

- `bs news`: **258** RSS/Atom-лент в **32 странах**, OPML 2.0 и экономический календарь Forex Factory.
- `bs media`: Wikimedia, Openverse, NASA, Internet Archive, Met CC0, Art Institute of Chicago IIIF, Iconify и Poly Haven CC0.
- `bs music`: MusicBrainz, Cover Art Archive, ListenBrainz, LRCLIB, Radio Browser, Wikidata и Openverse Audio с предупреждениями о лицензиях в `--kind sfx`.
- `bs communities`, `bs doomscroll`, `bs intent`, `bs youtube --list-tracks` и `bs reddit`.

---

## 13. Соцсети и приватность BYOK

`bs x`, `bs linkedin`, `bs insta`, `bs facebook` и `bs tiktok` используют публичные эндпоинты и проверенные по домену запросы `site:` без входа. При строгих блокировках или ISP-блоке (например, TikTok в Индии) возвращаются явные предупреждения. `--cookie-file` и `--cdp-url` включаются только вручную.

---

## 14. Git-аналитика, доки, пакеты, дизайн и аудит

- `bs git --arch` (Personalized PageRank `alpha=0.85`, 25 итераций) и `bs git --advise` (ADR и Mermaid).
- `bs docs --llms`, `--diff` и `--stackoverflow`.
- `bs pkg`: **12 реестров**, **9 семейств манифестов**, проверки OSV, `--upgrade-plan`, SPDX и SBOM.
- `bs design --lint`, `--export dtcg|css|tailwind` и `--breakpoints`.
- `bs ui`: **156 UI-библиотек**, **50 тем** и **23 CRO-фреймворка**.
- `bs fonts`: **113 отобранных шрифтов** + **`1,700+`** через `--fontsource`, `--scale` и `--hygiene`.
- `bs colors`: `--from-image` (защита `32 MiB`), `--combos` (WCAG/APCA) и `--shadcn`.
- `bs audit`: 125+ правил SEO/GEO/AEO, `--a11y` и бесплатный `--keywords` по 4 сигналам.

---

## 15. Локальные файлы и история ИИ-сессий

`bs local` (`bs find`/`bs files`) работает **строго на чтение (read-only)** и закрыт по умолчанию в MCP, пока не заданы `allow_local_roots` и `features.local.enabled`. Безусловно блокирует `.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure`, `.env*`, SSH-ключи и файлы учётных данных. Поддерживает `--props`, `--list-archive`, `--duplicates`, `--all-drives`, `--scan` и `--sessions` (поиск по логам 9 ИИ-инструментов). См. [docs/local.md](../../docs/local.md).

---

## 16. Лицензия, SDK и диагностика

Beast Search `v0.4.0` распространяется под **`AGPL-3.0-only`** ([LICENSE](../../LICENSE)) с опцией **коммерческой двойной лицензии** ([CLA.md](../../CLA.md)). Доступны SDK для **Rust** (`bs-sdk`), **Python** (`sdk/python/`), **TypeScript** (`sdk/ts/`) и **Go** (`sdk/go/`). Все 14 крейтов содержат `#![forbid(unsafe_code)]` (`0` блоков `unsafe {`, `0` CVE). Для диагностики используйте `bs config show` и `bs bench --smoke`.

---

## 17. Фактическое сравнение с альтернативами

- **Firecrawl:** облачный API/Docker с кредитами против одного локального бинарника Rust (`27.774 MiB`, `AGPL-3.0-only`) без ключей.
- **Tavily / Exa / Perplexity Deep Research:** хостируемые API против параллельного метапоиска (`k=60`) и локального 4-этапного роутера.
- **Crawl4AI / Playwright:** Python/Node + тяжёлый Chromium против BoringSSL TLS и песочницы QuickJS-NG (`41.42 MiB` RSS).
- **SearXNG:** Docker/Python-метапоиск против одного бинарника с опциональной привязкой через `BS_SEARXNG_URL`.
- **Sherlock / Maigret / Findomain:** разрозненные OSINT-утилиты против встроенного `bs hunter` (`480` хендлов, `60` отпечатков).
- **DataForSEO / Ahrefs:** платные базы бэклинков против бесплатного `bs audit --keywords` по 4 сигналам.
- **Snyk Agent Scan / SkillSpector:** коммерческие сканеры против встроенного `bs skill-search` с `--pin` / `--verify-pin`.

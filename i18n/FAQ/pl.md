# Beast Search (`bs`) — Najczęściej zadawane pytania (FAQ)

Konkretna dokumentacja w formule „najpierw odpowiedź” dla programistów, zespołów i agentów AI korzystających z Beast Search (`bs`) `v0.4.0`.

Powrót do [README.md](../../README.md) · [Indeks dokumentacji](../../docs/README.md) · [Funkcje](../../FEATURES.md) · [Benchmarki](../../BENCHMARKS.md) · [Instalacja](../../INSTALLATION.md)

---

## 1. Instalacja i środowisko uruchomieniowe

### Jak zainstalować Beast Search (`bs`) za pomocą `npx`, `npm`, `cargo` lub Dockera?

Uruchom `npx @priaansh-gupta/beast-search` (Node.js 18+), aby wystartować natychmiast i otworzyć interaktywny kreator `bs install`. Możesz też zainstalować narzędzie globalnie przez `npm install -g @priaansh-gupta/beast-search`, zbudować ze źródeł przez `cargo install bs-cli` (Rust 1.98+), pobrać statyczne archiwum z GitHub Releases lub uruchomić `ghcr.io/priaansh-gupta/beast-search:latest`. Zobacz [INSTALLATION.md](../../INSTALLATION.md).

### Czy `bs` wymaga Pythona, Node.js, Deno, Dockera lub Chromium podczas działania?

Nie. Skompilowany plik binarny `bs` jest samodzielny i działa bez Pythona, Node.js, Deno, Dockera oraz bezgłowego Chromium. Zamiast uruchamiać farmę przeglądarek, wykorzystuje impersonację TLS BoringSSL oraz odizolowaną piaskownicę QuickJS-NG offline.

### Jaki jest rozmiar pliku binarnego `bs` i jak szybki jest ciepły start?

Oczyszczony (stripped) plik binarny `bs.exe` (`v0.4.0`) skompilowany z Fat-LTO zajmuje `27.774 MiB` (`29,123,072` bajtów), a mediana ciepłego startu wynosi `93.57 ms` (`bs --version`, 5 ciepłych uruchomień w zakresie `86.45`–`130.43 ms`).

### Które IDE do programowania z AI i klienty MCP konfiguruje `bs install` automatycznie?

`bs install` wykrywa i konfiguruje zainstalowanych klientów, w tym Google Antigravity, Claude Code, Claude Desktop, OpenAI Codex CLI, Cursor, OpenCode, VS Code Copilot, Gemini CLI, Windsurf, Cline oraz Zed. Wyświetla wyłącznie klientów wykrytych na Twoim komputerze.

### Jak podejrzeć zmiany w konfiguracji IDE przed zapisem za pomocą `bs install --dry-run`?

Uruchom `bs install --dry-run` (lub `bs install-mcp --dry-run`), aby wypisać dokładne wpisy konfiguracji MCP, które zostałyby dodane lub zaktualizowane, bez modyfikowania jakichkolwiek plików. Po sprawdzeniu różnic uruchom `bs install`, aby je zastosować.

### Jak odinstalować `bs` bez naruszania innych serwerów MCP?

Uruchom `bs uninstall` (alias `bs uninstall-mcp`). Narzędzie precyzyjnie usuwa wyłącznie wpis `beast-search` z pliku konfiguracyjnego każdego klienta, pozostawiając pozostałe serwery MCP i komentarze bez zmian.

### Jak uruchomić minimalny kontener GHCR tylko do odczytu dla `bs mcp`?

Uruchom `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp`. Aby włączyć progresywne odkrywanie wszystkich 45 narzędzi, dopisz `--mode discover`.

### Jak sprawdzić i zainstalować aktualizacje przez `bs update --check`?

Uruchom `bs update --check`, aby sprawdzić najnowszy tag w GitHub Releases oraz sumy kontrolne bez modyfikowania pliku binarnego. Uruchom `bs update`, aby pobrać i podmienić plik binarny na zweryfikowaną wersję wydania.

---

## 2. Brak obowiązkowych kluczy API i opcjonalne BYOK

### Które polecenia Beast Search działają całkowicie za darmo bez kluczy API?

Podstawowa metawyszukiwarka sieciowa, stealth fetch, ekstrakcja, indeksowanie, mapowanie, 4-etapowe głębokie badania, `Shopping & Coupons` (`bs shop`, `bs deals`), skanowanie bezpieczeństwa umiejętności, `jobs`, `Identity Lookup` (`bs hunter`/`bs osint`), dokumentacja dla programistów, audyty pakietów, `Papers, Books & Patents` (legalne OA), zbiory danych, `Universities & Scholarships`, `Travel, Visas & Maps`, `Startups, Investors & Grants`, `Events, Vendors & Sponsors`, 258 kanałów informacyjnych, `Media, Music & Sound`, `Fonts & Colors`, specyfikacje projektowe, audyty `SEO`/`GEO`/`AEO`/`a11y` oraz analiza plików lokalnych tylko do odczytu — wszystko to działa bez żadnych kluczy API.

### Kiedy potrzebne są opcjonalne tokeny BYOK i czy są wymagane do podstawowego wyszukiwania?

Opcjonalne tokeny Bring-Your-Own-Key (BYOK) nigdy nie są wymagane do podstawowego wyszukiwania ani pobierania stron. Przydają się wyłącznie wtedy, gdy chcesz uzyskać głębszy, uwierzytelniony dostęp na restrykcyjnych platformach społecznościowych (X, LinkedIn, Instagram, TikTok, Reddit OAuth) lub w opcjonalnych komercyjnych bankach mediów (Unsplash, Pexels, Pixabay, Freesound, Tenor, Giphy, Sketchfab).

### Jak bezpiecznie przekazywać opcjonalne klucze bez wklejania ich na czat?

Konfiguruj opcjonalne klucze (`required: false`) przez natywne maskowane pola klienta — `user_config` w `mcpb/manifest.json`, `userConfig` w `.claude-plugin/plugin.json`, `variables` w `.cursor-plugin/plugin.json` — lub przez lokalne zmienne środowiskowe. Nigdy nie wklejaj kluczy API, ciasteczek ani kodów OTP do rozmowy z LLM.

### Co się dzieje, gdy opcjonalny token szablonu `${VAR}` nie jest ustawiony w konfiguracji MCP?

Nieustawione lub nierozwinięte ciągi `${...}` są traktowane jako nieobecne i bezpiecznie ignorowane. Beast Search automatycznie przełącza się w tryb anonimowy bez kluczy zamiast wysyłać błędne nagłówki lub przerywać start.

### Czy `bs` ukrywa sekrety i ciasteczka w logach debugowania?

Tak. Wszystkie wartości tokenów, kluczy API i ciasteczek są zastępowane przez `[REDACTED]` w implementacjach `Debug` oraz w ustrukturyzowanych logach diagnostycznych.

### Czy `bs` kiedykolwiek odczytuje, modyfikuje lub automatyzuje mój osobisty profil przeglądarki?

Nie. Beast Search nigdy nie czyta magazynów ciasteczek przeglądarek, nie modyfikuje profili użytkowników ani nie steruje osobistą przeglądarką. Ciasteczka sesji są wyłącznie opcjonalne (opt-in) przez `--cookie-file` lub jawne zmienne środowiskowe.

### Jak własne nakładki `sources/` i import OPML 2.0 rozszerzają źródła bez kluczy?

Beast Search obsługuje **14 odpornych na błędy nakładek `sources/`**, które pozwalają dodawać własne rejestry, kanały RSS, tablice ogłoszeń o pracę i katalogi inwestorów/społeczności bez ponownej kompilacji, a także import **OPML 2.0** w `bs news`. Nieprawidłowe wpisy wyświetlają bezpieczne ostrzeżenie i nigdy nie psują wbudowanych źródeł. Zobacz [docs/sources.md](../../docs/sources.md).

---

## 3. Tryby MCP, budżety kontekstu i `ErrorEnvelope`

### Jaka jest różnica między trybami MCP `lean`, `discover`, `full` i `custom`?

- `--mode lean` *(domyślny)* udostępnia `search` i `fetch` dla minimalnego zużycia kontekstu.
- `--mode discover` udostępnia `search_tools` i `call_tool` jako dynamiczny meta-router nad wszystkimi **45** narzędziami.
- `--mode full` udostępnia bezpośrednio wszystkie **45** narzędzi (dodaj `--compact-schemas`, aby skrócić opisy).
- `--mode custom --tools <lista>` udostępnia dokładnie wybraną listę narzędzi oddzielonych przecinkami (lub `enabled_tools` z `config.toml`).

### Ile narzędzi i znaków zużywa tryb `discover` w porównaniu z `full`?

`discover` udostępnia `2` narzędzia, zajmując `1,022` znaków RPC (`941` znaków JSON narzędzi, `~235` tokenów) — to redukcja o **`-96.3%`** względem `full` (`43` narzędzi, `25,680` znaków RPC, `25,599` znaków JSON, `~6,400` tokenów). `lean` używa `2` narzędzi i `1,033` znaków RPC (`989` znaków JSON, `~247` tokenów), mieszcząc się poniżej limitu `1,100` znaków.

### Jak tryb `discover` zapobiega przepełnieniu listy narzędzi MCP w pierwszej turze?

Zamiast wstrzykiwać 43 rozbudowanych schematów JSON do każdego promptu, `discover` reklamuje wyłącznie `search_tools` i `call_tool`. Agent wyszukuje potrzebne narzędzia na żądanie, pobiera tylko wybrany schemat i od razu go wywołuje.

### Kiedy warto użyć `bs mcp --mode full --compact-schemas`?

Użyj `--mode full --compact-schemas`, gdy Twój klient nie obsługuje wygodnie meta-routera i musi widzieć od razu wszystkie 45 narzędzi przy połowie kosztu tokenów. Zużywa `12,952` znaków RPC (`12,871` znaków JSON, `~3,218` tokenów) — **`-49.7%`** względem pełnych schematów.

### Jak włączyć tylko wybrane narzędzia MCP przez `--mode custom`?

Przekaż `--mode custom --tools search,fetch,docs,pkg,research` w CLI albo ustaw `mcp_mode = "custom"` i `enabled_tools = [...]` w `config.toml`. Daje to zespołom ścisłą kontrolę zgodnie z zasadą najmniejszych uprawnień (`Customizability`).

### Jak uruchomić `bs mcp` przez Streamable HTTP z autoryzacją Bearer i ochroną `Host`/`Origin`?

Uruchom `BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080`. Punkt końcowy `/mcp` wymusza limit rozmiaru żądania `1 MiB`, limiter prędkości z oknem przesuwnym (`120` żądań na `60` sekund na IP), sprawdzanie `Host`/`Origin` przeciwko DNS rebinding oraz autoryzację Bearer na interfejsach innych niż loopback.

### Co się dzieje, gdy odpowiedź MCP przekroczy limit kontekstu?

Zbyt duże wyniki są kompaktowane w miejscu i zapisywane do lokalnego pliku przepełnienia (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`). Odpowiedź zawiera wskazówkę o skróceniu (`[Truncated — Full output saved: <path>]`), aby żadne dane nie przepadły po cichu.

### Czym jest `ErrorEnvelope` i jak agenci samonaprawiają się po `isError: true`?

Gdy narzędzie zakończy się błędem, `bs mcp` zwraca `isError: true` oraz `structuredContent` sformatowany jako samonaprawcza koperta `ErrorEnvelope`. Zamiast nieczytelnych zrzutów stosu agenci otrzymują diagnostykę maszynową (`blocked_captcha`, `rate_limited`, `upstream_timeout`, `not_found`, `network_error`, `invalid_query`), co pozwala odzyskać działanie w jednej kolejnej próbie.

### Które pola `ErrorEnvelope` pomagają w automatycznych ponowieniach?

Każdy `ErrorEnvelope` zawiera pola `code`, `message`, `retryable`, `did_you_mean`, `retry_example` oraz `hint`. Agent może sprawdzić `retryable`, podstawić `did_you_mean` lub uruchomić dokładne `retry_example` bez zgadywania składni.

### Jak `--text-only`, `--max-chars`, `--budget-tokens` i `--wrap-untrusted` oszczędzają tokeny?

Te globalne flagi działają w każdym poleceniu CLI i wywołaniu MCP. `--text-only` usuwa zbędne formatowanie, `--max-chars <N>` i `--budget-tokens <N>` przycinają tekst bezpiecznie dla UTF-8 i bloków kodu, a `--wrap-untrusted` otacza treść zewnętrzną znacznikami granicznymi, neutralizując wstrzykiwanie promptów (prompt injection).

---

## 4. Wyszukiwanie w sieci i pobieranie chronionych stron

### Które wyszukiwarki łączy `bs search` i jak działa ranking RRF (`k=60`)?

`bs search` odpytuje równolegle DuckDuckGo (z zapasowym Lite), Bing, Yahoo, Startpage, Mojeek i Wikipedię oraz opcjonalnie `BS_SEARXNG_URL`. Wyniki są deduplikowane, czyszczone z trackerów, ściśle filtrowane dla zapytań `site:` i łączone algorytmem Reciprocal Rank Fusion (`k=60`).

### Jaka jest skuteczność wyszukiwania na żywo w `bs bench --search`?

W zweryfikowanym uruchomieniu `v0.4.0` polecenia `bs bench --search` Beast Search zaliczył **`29 / 30` (`96.67%`)** zapytań przy medianie opóźnienia `0.7565 s`, p95 `1.3159 s` i `20.57 MiB` RSS. Jedyny brakujący wynik to `arch linux wiki` (oczekiwano `archlinux.org`; `ddg_instant` i `wiby` zwróciły `en.wikipedia.org/wiki/Arch_Linux`, gdy kilka silników było w okresie cooldownu, a `bing`/`wikipedia`/`yahoo` zwróciły przejściowe błędy).

### Czy mogę podpiąć własną instancję SearXNG przez `BS_SEARXNG_URL`?

Tak. Ustaw `BS_SEARXNG_URL=http://127.0.0.1:8888` (lub adres swojej instancji), aby dołączyć SearXNG do wbudowanych silników podczas fuzji wyników. Jeśli zmienna nie jest ustawiona, Docker nie jest potrzebny.

### Jak `bs fetch` radzi sobie z odciskiem palca TLS/HTTP2 bez bezgłowego Chromium?

`bs fetch` wykorzystuje profile klienta BoringSSL TLS/HTTP2 (`--preset`), dzięki czemu żądania prezentują spójne uzgadnianie TLS nowoczesnych przeglądarek, zestawy szyfrów i kolejność ALPN/nagłówków bezpośrednio z poziomu Rusta. Pozwala to uniknąć wielusetmegabajtowego narzutu pamięci na każdą kartę Chromium.

### Które zabezpieczenia przed botami przechodzą `bs bench --bots` i jakie są wyniki?

Zweryfikowane uruchomienie `v0.4.0` zaliczyło **`44 / 61` (`72.13%`)** witryn przy medianie `1.4579 s`, p95 `5.1848 s` i `41.42 MiB` RSS. Rozkład: Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, rozwiązania własne `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`.

### Jak `bs fetch` rozwiązuje wyzwania Anubis PoW i lekkie skrypty JS offline?

`bs-challenge` zawiera natywny, czysto rustowy solver Proof-of-Work SHA-256 (`pow_challenge.rs`) dla wyzwań typu Anubis oraz osadzone środowisko wykonawcze QuickJS-NG offline dla lekkich stron pośrednich JS. Nie wymaga zewnętrznej przeglądarki ani połączeń zwrotnych.

### Jakie są limity bezpieczeństwa piaskownicy QuickJS-NG offline?

Niezaufany kod JS wyzwań wykonuje się w odizolowanej piaskownicy QuickJS-NG ograniczonej do sterty `16 MiB`, stosu `256 KiB` i limitu czasu `5 s`. Ma zerowy dostęp do systemu plików, sieci oraz procesów hosta.

### Jak `bs fetch --preset` wydobywa czysty Markdown, tekst lub referencje `@eN`?

`bs fetch` negocjuje odpowiedzi Markdown, uruchamia szybki parser HTML w czystym Rust (benchmark `bs_5000`: średnio `1.1084 ms`, `34.0×` szybciej niż `37.70 ms` w Pythonie), wspiera przycinanie selektorami CSS i potrafi emitować referencje elementów `@eN` dla dalszych akcji agenta.

### Jak `bs crawl` (zrzut na dysk `redb`) i `bs map` (`/llms.txt`, mapy witryny) unikają niekontrolowanego indeksowania?

`bs crawl` ogranicza kolejkę przez zrzut na dysk w `redb`, `AutoThrottle` oraz zgodność z RFC 9309 `robots.txt`, dzięki czemu zużycie pamięci pozostaje stałe na dużych witrynach. `bs map` odkrywa adresy URL przez `/llms.txt`, `/robots.txt` i mapy XML bez ślepej rekurencji.

### Jak `bs` wymusza ochronę przed SSRF, przypinanie DNS i walidację przekierowań?

Każde żądanie wychodzące sprawdza adresy URL pod kątem schematów innych niż HTTP(S), osadzonych poświadczeń, `localhost`, prywatnych/loopback/link-local/CGNAT/ULA IPv4 i IPv6, NAT64 oraz 6to4. Gniazda przypinają zweryfikowany adres IP przeciwko atakom DNS rebinding, a każdy przeskok przekierowania jest ponownie sprawdzany (`MAX_REDIRECTS = 5`).

---

## 5. Głębokie badania i 4-etapowy router

### Jak `bs research` przeprowadza 4-etapowe badania bez wywoływania API LLM?

`bs research` uruchamia deterministyczny 4-etapowy router w czystym Rust: (1) klasyfikacja intencji i planowanie zapytań, (2) równoległe wyszukiwanie i pobieranie z wielu źródeł, (3) deduplikacja, ranking i rozszerzanie linków na 2 skoki (2-hop), (4) synteza dowodów z przypisami `[1]..[N]`. Nie wymaga płatnych kluczy LLM.

### Czym są `ResearchIntent` i `FreshnessWindow` (`24h..5y`)?

`ResearchIntent` klasyfikuje zapytania (np. wiadomości, techniczne, porównawcze, ponadczasowe), aby automatycznie dostosować ranking. `FreshnessWindow` stosuje krzywą zaniku czasowego od `24h` do `5y`, promując świeże źródła dla bieżących wydarzeń i sprawdzone referencje dla tematów podstawowych.

### Jak `score_with_confidence` łączy RRF, potwierdzanie i autorytet domeny?

Ocena łączy Reciprocal Rank Fusion (`k=60`), premie za potwierdzenie z niezależnych domen, trafność leksykalną BM25F + `q-log` oraz autorytet domeny w przejrzysty wynik pewności.

### Co raportuje `FallbackMeta`, gdy dowody są skąpe lub sprzeczne?

Gdy główne źródła zwracają mało wyników, limity zapytań lub sprzeczne twierdzenia, `FallbackMeta` jawnie zapisuje, które mechanizmy zapasowe zadziałały i gdzie spadła pewność.

### Jak rozszerzanie 2-hop generuje przypisy `[1]..[N]`?

Po pobraniu wyników bazowych z etapów 1–2 `bs research` podąża za najważniejszymi linkami wychodzącymi (2 skoki), weryfikuje fragmenty źródłowe i generuje numerowane przypisy (`[1]..[N]`) powiązane bezpośrednio z adresami URL.

### Jak `bs research` radzi sobie ze sprzecznymi źródłami i duplikatami?

Prawie identyczne strony są scalane za pomocą MinHash, różnorodność zachowuje reranking MMR (Maximal Marginal Relevance), a sprzeczne twierdzenia są prezentowane obok siebie do weryfikacji.

### Jak ograniczyć rozmiar wyniku badań za pomocą `--depth` i `--budget-tokens`?

Przekaż `--depth <N>`, aby ograniczyć głębokość eksploracji linków, oraz `--budget-tokens <N>`, aby dopasować raport do okna kontekstowego agenta.

### Kiedy użyć `bs search-batch` lub DAG-ów `bs batch` zamiast `bs research`?

Użyj `bs search-batch`, gdy chcesz surowych równoległych wyników wyszukiwania dla wielu niezależnych zapytań. Użyj `bs batch`, gdy orkiestrujesz do `32` zależnych kroków DAG z przekazywaniem wyników `$prev.<id>` i projekcją `select`.

---

## 6. Opcjonalne lokalne sidecary AI (`Vision, OCR & Embeddings`)

### Czy jakiekolwiek modele Vision, OCR, Embeddings lub STT są wbudowane w plik binarny `bs`?

Nie. Plik binarny `bs` jest dostarczany z **zerową liczbą wbudowanych wag modeli** i bez obowiązkowych sidecarów AI. Pozostaje kompaktowy (`27.774 MiB`) i działa w czystym Rust.

### Jak opcjonalne hooki `local_ai` pozostają domyślnie wyłączone?

W `config.toml` i `schema/beast-v1.json` wartość `local_ai.tier` jest domyślnie ustawiona na `off`. Żaden zewnętrzny proces ani model nie jest uruchamiany, dopóki użytkownik jawnie tego nie włączy.

### Jak skonfigurować `extract_model_path` lub `vision_model_path` w SDK lub konfiguracji?

Jeśli korzystasz z własnego zgodnego sidecara lokalnego, ustaw `extract_model_path` (dla `compact_extract`) lub `vision_model_path` (dla `vision_model`) w sekcji `local_ai` lub w builderze SDK. Ścieżki pozostają wyłącznie lokalne.

### Czym jest flaga zapasowa `ocr_mobile` i kiedy się aktywuje?

`ocr_mobile` to opcjonalna flaga zapasowa dla OCR na skanowanych plikach PDF lub stronach z dużą liczbą obrazów, gdy czysto rustowa ekstrakcja tekstu zwraca pusty wynik. Jest domyślnie wyłączona.

### Które 7 języków obsługuje opcjonalny hook `compact_stt` działający na CPU?

Gdy brakuje napisów timedtext, opcjonalny hook CPU `compact_stt` obsługuje 7 języków europejskich: `en`, `es`, `fr`, `de`, `it`, `pt` i `nl`. Jest domyślnie wyłączony i nie zawiera wag modeli.

### Czy opcjonalne sidecary AI wymagają powiązań C FFI w głównym pliku binarnym Rust?

Nie. Wszystkie 14 crate'ów workspace'u wymusza `#![forbid(unsafe_code)]` bez żadnych bloków `unsafe {` i bez powiązań C FFI.

### Czy `bs` jest w 100% funkcjonalny bez żadnych sidecarów AI?

Tak. Każdy główny przepływ pracy — wyszukiwanie, pobieranie, ekstrakcja Markdown, 4-etapowe badania, zakupy/okazje, napisy YouTube `--list-tracks`, analiza plików lokalnych, audyty i wszystkie 45 narzędzi MCP — działa w pełni w czystym Rust.

---

## 7. Bezpieczeństwo umiejętności i przypinanie łańcucha dostaw

### Jakie zagrożenia wykrywa `bs skill-search` statycznie bez uruchamiania kodu?

`bs skill-search` (alias `bs skill`) wykonuje w 100% statyczną inspekcję obejmującą prompt injection (`PI-001..003`), przemycanie znaków Unicode (`UNI-001..004`), wyciek sekretów (`EXFIL-001..003`), niebezpieczne wywołania powłoki/eval (`EXEC-001..005`), zatruwanie narzędzi MCP (`MCP-001..004`), typosquatting oraz problemy z licencjami SPDX (`SUP-001..003`).

### Jak `bs skill-search` wykrywa zatruwanie narzędzi MCP i ukryte wstrzykiwanie promptów?

Analizuje `SKILL.md`, skrypty, ukryte komentarze HTML oraz opisy narzędzi w `mcp.json` pod kątem fraz nadpisujących instrukcje, poleceń eksfiltracji danych i niezgodności schematów. Każde znalezisko podaje dokładną lokalizację `file:line`.

### Czy `bs skill-search` wykrywa przemycanie Unicode (znaki o zerowej szerokości, bidi, homoglyfy)?

Tak. Reguły `UNI-001..004` oznaczają niewidoczne znaki o zerowej szerokości, sterowanie dwukierunkowe (bidi) oraz homoglyfy z różnych alfabetów.

### Jak działa wynik ryzyka `0..=100` oraz werdykty `Safe`/`Caution`/`DoNotInstall`?

Skanowanie sumuje wagi reguł do deterministycznej oceny `0..=100` i przypisuje werdykt `Safe`, `Caution` lub `DoNotInstall` wraz z identyfikatorami reguł i lokalizacją `file:line`.

### Jak zapobiec podmianie umiejętności (rug pull) dzięki `--pin` i `--verify-pin`?

Uruchom `bs skill-search <cel> --pin skill.pin.json`, aby zapisać migawkę SHA-256 dla `SKILL.md`, skryptów i schematów JSON `tools/list` MCP. Przed aktualizacją uruchom `--verify-pin skill.pin.json`, aby wykryć dodane, usunięte lub zmienione pliki oraz dryf schematu.

### Jakie limity archiwów chronią `bs skill-search` przed bombami zip i path traversal?

Inspekcja archiwów zip ogranicza odczyt do `16 MiB` i odrzuca wpisy zawierające `../`, ścieżki bezwzględne, litery dysków Windows oraz bajty zerowe przed analizą w pamięci.

### Czy `bs skill-search` może skanować katalogi lokalne, pliki `.zip`, `mcp.json` i repozytoria GitHub?

Tak. Przekaż słowa kluczowe, `owner/repo`, adres URL, katalog lokalny, archiwum `.zip` lub plik `mcp.json` bezpośrednio do `bs skill-search <cel>`.

### Czy `bs skill-search` sprawdza typosquatting i licencje SPDX?

Tak. Reguły `SUP-001..003` sprawdzają nazwy pod kątem podszywania się (typosquatting) oraz weryfikują metadane licencji SPDX. Zobacz [docs/skill-search.md](../../docs/skill-search.md).

---

## 8. Oferty pracy i wywiad rekrutacyjny

### Jak `bs jobs` odpytuje 533 pracodawców w 10 API ATS bez kluczy?

`bs jobs` łączy się równolegle z publicznymi, nieuwierzytelnionymi punktami końcowymi JSON 533 pracodawców w ramach 10 platform ATS (m.in. Greenhouse, Lever, Ashby, Workable) bez żadnych kluczy API.

### Które kanały pracy zdalnej i tablice regionalne są zawarte w `bs jobs`?

Obok API ATS `bs jobs` agreguje 8 aktywnych kanałów pracy zdalnej oraz 109 regionalnych/globalnych tablic ogłoszeń.

### Jak działa wyszukiwanie LinkedIn Guest Jobs bez ciasteczek?

`bs jobs` odpytuje publiczny punkt końcowy Guest Jobs serwisu LinkedIn anonimowo, bez ciasteczek i bez danych logowania, zwracając tytuły stanowisk, firmy, lokalizacje i bezpośrednie linki.

### Czy `bs jobs` dopasowuje ogłoszenia do CV i śledzi różnice między uruchomieniami?

Tak. Przekaż lokalny plik CV, aby ocenić dopasowanie ofert, i porównuj zapisane migawki, aby wychwycić nowe lub usunięte ogłoszenia.

### Jak `bs jobs` oblicza wynik autentyczności ogłoszenia?

Każda oferta otrzymuje ocenę uwzględniającą pochodzenie ATS, zgodność domeny pracodawcy, sygnały duplikatów/repostów oraz świeżość ogłoszenia.

### Czy mogę filtrować `bs jobs` według pracy zdalnej, stanowiska lub kraju?

Tak. Użyj słów kluczowych stanowiska oraz filtrów pracy zdalnej i kraju/lokalizacji.

### Jak dodać własne tablice ogłoszeń przez nakładki `sources/`?

Umieść własny plik JSON/TOML w katalogu `sources/`, aby zarejestrować dodatkowe identyfikatory ATS lub regionalne tablice bez ponownej kompilacji. Zobacz [docs/jobs.md](../../docs/jobs.md) i [docs/sources.md](../../docs/sources.md).

---

## 9. `Identity Lookup` (`bs hunter` / `bs osint`) i rekonesans domen

### Jak `bs hunter` (`bs osint`) wypada na tle Sherlock, Maigret i Findomain?

`bs hunter` (alias `bs osint`) łączy enumerację nazw użytkowników, pasywne odkrywanie subdomen, wykrywanie technologii, zapytania RDAP i sprawdzanie IOC w jednym pliku binarnym Rust bez kluczy API.

### Ile sygnatur nazw użytkowników i odcisków technologii Wappalyzer jest wbudowanych?

`bs hunter` zawiera **480 sygnatur nazw użytkowników** oraz **60 odcisków technologii zgodnych z Wappalyzer**.

### Z jakich pasywnych źródeł Certificate Transparency korzysta `bs hunter`?

Odpytuje publiczne dzienniki Certificate Transparency (CT), aby wyliczyć subdomeny bez wysyłania aktywnego ruchu skanującego do celu.

### Jak `bs hunter` ogranicza fałszywe trafienia dzięki filtrowaniu soft-404 i haszom favicon?

Zamiast polegać wyłącznie na kodzie HTTP 200, sprawdza sygnatury treści przeciwko wzorcom soft-404 i wylicza hasze favicon.

### Czy `bs hunter` obsługuje zapytania IANA RDAP i ocenę powiązań domen?

Tak. Odpytuje oficjalne punkty końcowe IANA RDAP o dane rejestracyjne, serwery nazw i daty cyklu życia domeny.

### Czym jest tryb IOC TweetFeed v1 w `bs hunter`?

Pobiera publiczne wskaźniki zagrożeń (IP, domeny, adresy URL, hasze) z TweetFeed v1 do defensywnej analizy i wzbogacania danych bez kluczy API.

### Czy `bs hunter` jest pasywny/tylko do odczytu i chroniony przed SSRF?

Tak. Wszystkie zapytania są pasywne i przechodzą przez wspólną zaporę SSRF.

### Jak uruchomić `bs hunter` w trybie JSON dla potoków CI lub SOC?

Dodaj `--json` do dowolnego polecenia `bs hunter <cel>`, aby uzyskać ustrukturyzowany zapis gotowy dla `jq`, SIEM lub CI. Zobacz [docs/hunter.md](../../docs/hunter.md).

---

## 10. `Universities & Scholarships`, `Travel, Visas & Maps` oraz `Papers, Books & Patents`

### Jakie podpolecenia oferuje `bs academia`?

`bs academia` oferuje pięć podpoleceń: `uni` (porównywanie uczelni), `scholarships` (terminy i stypendia), `tests` (egzaminy wstępne), `exchanges` (programy wymiany) oraz `visa` (10 oficjalnych portali wiz studenckich). Zobacz [docs/academia.md](../../docs/academia.md).

### Jak porównać uczelnie lub sprawdzić status publiczna/prywatna za pomocą `bs academia uni`?

Uruchom `bs academia uni --compare` z wybranymi instytucjami, aby zobaczyć zestawienie wzbogacone danymi z Wikidata.

### Czy `bs academia scholarships` eksportuje terminy jako pliki kalendarza `.ics`?

Tak. Obsługuje eksport `.ics` do Google Calendar, Apple Calendar i Outlooka.

### Ile oficjalnych portali wiz studenckich zawiera `bs academia visa`?

Łączy bezpośrednio z **10 oficjalnymi rządowymi portalami wiz studenckich**, w tym przez API JSON GOV.UK Content.

### Jak `bs visas --country <ISO2>` obsługuje 15 oficjalnych portali rządowych i 8 typów wiz?

Kieruje zapytania bezpośrednio do **15 oficjalnych portali imigracyjnych** dla **8 typów wiz** (praca, studia, turystyka, cyfrowy nomada, tranzyt itd.) bez pośredników. Zobacz [docs/visas.md](../../docs/visas.md).

### Jak ochrona przed podszywaniem chroni `bs visas`?

Każdy zwracany adres URL jest weryfikowany względem listy dozwolonych oficjalnych domen rządowych.

### Czy `bs papers` obsługuje legalne `--extract` i `--download` dla Open Access?

Tak. Przeszukuje arXiv, OpenAlex, Semantic Scholar i Europe PMC, a `--extract`/`--download` działają wyłącznie dla legalnych publikacji Open Access. Nigdy nie omija paywalli.

### Jakie legalne biblioteki zasilają `bs books`?

`bs books` łączy Open Library, Internet Archive, DOAB, OpenStax/LibreTexts, Gutendex i Google Books (`free-ebooks`). Zobacz [docs/books.md](../../docs/books.md) oraz [docs/patents.md](../../docs/patents.md).

### Jakie źródła zasilają `bs maps --preset`?

OpenStreetMap Nominatim i Overpass (bez kluczy) oraz opcjonalne linki Google Maps. Zobacz [docs/maps.md](../../docs/maps.md).

---

## 11. `Startups, Investors & Grants` i sponsorzy

### Jakie tryby obsługuje `bs startups --mode`?

`launches`, `funding`, `funded`, `launch`, `sponsors` oraz `investors`. Zobacz [docs/startups.md](../../docs/startups.md).

### Jak `bs investors` odpytuje SEC EDGAR Form D/C i Form ADV bez kluczy?

Łączy się bezpośrednio z publicznymi zgłoszeniami SEC EDGAR `Form D`/`Form C` oraz linkami IARD/SEC AdviserInfo `Form ADV`. Zobacz [docs/investors.md](../../docs/investors.md).

### Jakie limity prędkości i zasady `User-Agent` obowiązują dla SEC EDGAR?

Wymusza odstęp `110 ms` między żądaniami i wysyła zgodny nagłówek identyfikacyjny `User-Agent`.

### Które otwarte katalogi inwestorów indeksuje `bs investors`?

Obok SEC EDGAR przeszukuje OpenVC, Colaeb, FindFunding.vc, FishTank, NFX Signal oraz własne wpisy z nakładki `investors` w `sources/`.

### Jak `bs sponsors` odkrywa sponsorów?

Łączy OpenCollective GraphQL v2, publiczny HTML GitHub Sponsors, bloki JSON-LD z wydarzeń, ProPublica Nonprofit Explorer v2 (Form 990) oraz zapytania prasowe/CFP. Zobacz [docs/sponsors.md](../../docs/sponsors.md).

### Gdzie znajdują się katalogi kredytów i grantów dla startupów (`bs free`)?

`bs free` przeszukuje darmowe pakiety dla programistów, kredyty chmurowe i granty — z flagami `--stack` i `--compare`. Zobacz [docs/free.md](../../docs/free.md).

### Jak `bs shop` obsługuje wyszukiwanie produktów, kody kreskowe, kursy walut i linki podróży?

`bs shop <zapytanie> --kind product|barcode|flights|trains` odpytuje Open Food/Products/Beauty/Pet Food Facts, Open Prices, Wikidata `wdt:P3962` oraz opcjonalny `UPCITEMDB_KEY`, przelicza waluty przez cache Frankfurter FX (`24h` TTL) i uczciwie zgłasza `blocked_waf`/`captcha_required` dla zablokowanych platform. Zobacz [docs/shop.md](../../docs/shop.md).

### Jak `bs deals` znajduje okazje, blokując farmy kuponów SEO?

Odpytuje CheapShark, kanały RSS OzBargain i DealNews, oficjalne strony `/deals`/`/offers`/`/student-discount`/`/sales` oraz subreddity z okazjami. Farmy SEO są usuwane przez `BLOCKED_COUPON_FARM_DOMAINS`, a każda pozycja zawiera status `VerifiedStatus`. Zobacz [docs/deals.md](../../docs/deals.md).

### Które zbiory danych `CC BY 4.0` zasilają `bs free` i `bs startups --mode launch`?

`curated startup credits catalog` (`CC BY 4.0`) oraz `curated launch directory catalog` (`CC BY 4.0`). Pełne atrybucje znajdują się w [NOTICE](../../NOTICE).

### Jak `bs free --stack` rekomenduje bezkosztowy stos startowy?

Dobiera uzupełniające się darmowe usługi z zakresu hostingu, bazy danych, uwierzytelniania, pamięci, poczty e-mail i monitoringu.

---

## 12. Wiadomości, `Media, Music & Sound` i `Events & Communities`

### Ile zweryfikowanych kanałów RSS/Atom i krajów zawiera `bs news`?

**258** zweryfikowanych kanałów RSS/Atom z **32 krajów**, tematy globalne oraz Hacker News, Lobsters, Product Hunt i Dev.to.

### Czy `bs news` obsługuje import OPML 2.0 i kalendarz ekonomiczny Forex Factory?

Tak. Zobacz [docs/news.md](../../docs/news.md).

### Jak `bs media` przeszukuje darmowe źródła obrazów, wideo, audio, GIF, 3D i ikon?

Łączy Wikimedia Commons, Openverse, NASA Image/Video/Audio Library, Internet Archive, Met Museum CC0, Art Institute of Chicago IIIF, Iconify (200k+ SVG) oraz Poly Haven CC0.

### Co obsługuje `bs music`?

MusicBrainz, Cover Art Archive, ListenBrainz, LRCLIB (teksty piosenek), Radio Browser, Wikidata i Openverse Audio. `--source itunes` jest opcjonalne. Zobacz [docs/music.md](../../docs/music.md).

### Jak `bs music --kind sfx` obsługuje ostrzeżenia licencyjne (np. BBC RemArc)?

Jawnie oznacza ograniczenia licencyjne, takie jak niekomercyjne audio BBC RemArc.

### Jakie publiczne platformy odkrywa `bs communities` bez omijania Turnstile?

Reddit, Discord, Threads, WhatsApp Channels, Facebook Groups, X Communities/Lists, Lemmy, Matrix, Slack i fora WWW. Nigdy nie omija ścian logowania ani CAPTCHA/Turnstile. Zobacz [docs/communities.md](../../docs/communities.md).

### Jak działają `bs doomscroll` i `bs intent`?

`bs doomscroll` agreguje trendy z Reddita, News, YouTube, GitHuba i X. `bs intent` wydobywa powtarzające się problemy użytkowników, zapytania o alternatywy i `DemandSummary`.

### Jak `bs youtube --list-tracks` pobiera napisy bez pobierania wideo?

Wyświetla wszystkie dostępne ścieżki napisów timedtext bez ściągania plików wideo.

### Jakie źródła bez kluczy zasilają `bs reddit` i kiedy potrzebne jest OAuth?

Publiczne archiwa PullPush i Arctic Shift. Przy ścisłych limitach Reddita może pojawić się ostrzeżenie `auth_required`, jeśli nie skonfigurowano opcjonalnego OAuth.

---

## 13. Platformy społecznościowe i prywatność BYOK

### Które polecenia społecznościowe działają publicznie bez logowania?

`bs x`, `bs linkedin`, `bs insta`, `bs facebook` oraz `bs tiktok`.

### Dlaczego ściany logowania zwracają częściowe wyniki w trybie anonimowym?

Duże platformy chronią profile i drzewa komentarzy przed botami; Beast Search uczciwie zwraca dostępne publiczne dane wraz z ostrzeżeniem.

### Jak działają opcjonalne `--cookie-file` i `--cdp-url` bez dotykania osobistych profili?

Przekaż własny wyeksportowany plik `--cookie-file <ścieżka>` lub adres `--cdp-url ws://...` do kontrolowanej przez Ciebie instancji przeglądarki.

### Dlaczego TikTok jest oznaczony jako zablokowany przez ISP w Indiach?

W Indiach TikTok jest zablokowany regulacyjnie; `bs tiktok` wykrywa blokadę sieciową i przechodzi na zweryfikowane fragmenty wyszukiwarek.

### Jak `bs x` korzysta z FxTwitter i osadzania syndykacji?

Gdy strony X wymagają logowania, pobiera treść postów przez publiczne punkty FxTwitter i embedy syndykacji. Zobacz [docs/x.md](../../docs/x.md).

### Jak zwalidowane zapytania `site:` chronią przed fałszywymi wynikami?

Wymuszają ścisłe dopasowanie kanonicznych domen (`x.com`, `linkedin.com`, `instagram.com`, `facebook.com`, `tiktok.com`).

### Jak natywne maskowane pola konfiguracji chronią tokeny?

Klienci IDE przechowują opcjonalne sekrety BYOK poza historią promptów i plikami repozytorium.

---

## 14. `Git Intelligence`, dokumentacja, pakiety, design, `Fonts & Colors` i audyt

### Co zwraca `bs git --arch` z 4-warstwową mapą Personalized PageRank?

Mapę symboli Personalized PageRank (`alpha=0.85`, `25` iteracji potęgowych) dopasowaną do `--budget-tokens`.

### Co zawiera raport `bs git --advise`?

Kompromisy architektury, ocenę CAP/PACELC, tryby awarii, szacowanie pojemności QPS/pamięci/ruchu oraz jednostronicowy ADR z diagramem Mermaid. Zobacz [docs/git.md](../../docs/git.md).

### Które platformy Git obsługuje `bs git` poza GitHubem?

GitHub, GitLab, Codeberg/Gitea oraz lokalne repozytoria.

### Jak działają `bs docs --llms`, `--diff` i `--stackoverflow`?

Pobiera `/llms-full.txt` (z zapasowym `/llms.txt`), porównuje dokumentację między wersjami (`--diff <pakiet>@<v1>..<v2>`) oraz przeszukuje Stack Exchange bez kluczy. Zobacz [docs/docs.md](../../docs/docs.md).

### Które ekosystemy sprawdza `bs pkg --upgrade-plan`?

**12 rejestrów** i **9 rodzin manifestów/lockfile'ów** z doradztwem OSV, klasyfikacją semver, licencjami SPDX, wykrywaniem typosquattingu, SBOM i lintingiem GitHub Actions. Zobacz [docs/pkg.md](../../docs/pkg.md).

### Co robią `bs design --lint`, `--export dtcg|css|tailwind` i `--breakpoints`?

Wydobywa i łączy specyfikacje `DESIGN.md`, waliduje je, eksportuje tokeny do W3C DTCG JSON, CSS lub Tailwind v4 oraz generuje breakpointy mobile-first. Zobacz [docs/design.md](../../docs/design.md).

### Ile bibliotek UI, motywów i frameworków CRO zawiera `bs ui`?

**156 bibliotek UI** (`782` wpisy), **50 motywów** i **23 frameworki CRO** — wyszukiwane lokalnie bez sieci. Zobacz [docs/ui.md](../../docs/ui.md).

### Ile czcionek zawiera `bs fonts --fontsource`?

Obok **113 wyselekcjonowanych** czcionek open-source odpytuje **`1,700+`** czcionek z Fontsource z 24-godzinnym cache lokalnym. Zobacz [docs/fonts.md](../../docs/fonts.md).

### Jak `bs colors --from-image` bezpiecznie wyodrębnia palety z PNG?

Używa dekodera PNG w czystym Rust z zabezpieczeniem **`32 MiB`** przed bombami dekompresyjnymi.

### Jak `bs colors --combos` (WCAG/APCA) i `--shadcn` generują dostępne motywy?

Oblicza kontrasty WCAG 2.1 i APCA oraz eksportuje gotowe zmienne CSS dla `shadcn/ui`. Zobacz [docs/colors.md](../../docs/colors.md).

### Jak `bs audit --keywords` odkrywa słowa kluczowe bez płatnych API?

Łączy autouzupełnianie (Google, Bing, DuckDuckGo, YouTube, Wikipedia), klasyfikację intencji pytań, klastrowanie SERP, statystyki odwiedzin Wikimedia REST i analizę nagłówków H1–H3.

### Jakie testy uruchamia `bs audit --a11y` oraz ponad 125 reguł SEO/GEO/AEO?

Ponad 125 reguł SEO, PageRank w `redb`, kontrole GEO `/llms.txt` i AEO JSON-LD oraz statyczne testy dostępności (`<img alt>`, hierarchia nagłówków, etykiety formularzy, `<html lang>`, duplikaty ID). Zobacz [docs/audit.md](../../docs/audit.md).

---

## 15. Analiza plików lokalnych i wyszukiwanie sesji AI

### Czy `bs local` (`bs find`) działa wyłącznie w trybie tylko do odczytu i jest zablokowany w MCP?

Tak. `features.local.enabled` jest domyślnie ustawione na `false`, a `allow_local_roots` jest puste — dopóki jawnie nie zatwierdzisz katalogów.

### Jak bezpiecznie włączyć `allow_local_roots` w `config.toml`?

Uruchom `bs config set allow_local_roots "/sciezka/do/repo"` i `bs config set features.local.enabled true`, albo przekaż `--allow-local-root <ŚCIEŻKA>` przy wywołaniu CLI.

### Które wrażliwe ścieżki (`.git`, `.ssh`, `.env*`, poświadczenia) są blokowane?

`SecurityPolicy` bezwarunkowo blokuje `.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure`, `.netrc`, `.npmrc`, `.pypirc`, `.htpasswd`, `.env*`, `credentials*`, `secrets.json`/`.yaml`/`.yml`, prywatne klucze SSH (`id_rsa`, `id_ed25519`, `id_ecdsa`, `id_dsa`), `authorized_keys`, `known_hosts` oraz pliki `.pem`/`.key`/`.p12`/`.pfx`/`.kdbx`.

### Co sprawdza `bs local --props`?

Znaczniki czasu ISO-8601 UTC, flagi plików, strumieniowy SHA-256 (do `64 MiB`), podgląd UTF-8 (`2 KiB`) oraz wykrywanie podszywania rozszerzeń (`check_extension_spoof`).

### Czy `bs local` przegląda archiwa, szuka duplikatów i skanuje dyski?

Tak, wyłącznie w trybie odczytu: `--list-archive`, `--duplicates` oraz `--all-drives`.

### Co wykonuje `bs local --scan`?

Heurystyczne/sygnaturowe skanowanie zagrożeń w czystym Rust z regułami podobnymi do YARA bez wysyłania lub uruchamiania plików.

### Które 9 narzędzi AI przeszukuje `bs local --sessions`?

Claude Code, Claude Desktop, OpenAI Codex, Cursor, Antigravity, Pi, Prime Agent, Google AI Studio oraz Gemini CLI. Zobacz [docs/local.md](../../docs/local.md).

---

## 16. Licencja, SDK i rozwiązywanie problemów

### Jakiej licencji używa Beast Search i jak uzyskać licencję komercyjną?

Beast Search `v0.4.0` jest udostępniany na licencji **GNU Affero General Public License v3.0 only (`AGPL-3.0-only`)** ([LICENSE](../../LICENSE)). Organizacje, które nie mogą przyjąć `AGPL-3.0-only`, mogą wystąpić o **komercyjną licencję podwójną** (zobacz [CLA.md](../../CLA.md)).

### Jakie atrybucje `CC BY 4.0` są opisane w `NOTICE` i `CLA.md`?

[NOTICE](../../NOTICE) zawiera atrybucje dla `curated startup credits catalog` (`bs free`) oraz `curated launch directory catalog` (`bs startups --mode launch`).

### Jakie SDK zawiera `bs`?

- **Rust:** `crates/bs-sdk`
- **Python:** `sdk/python/` (`beast-search`)
- **TypeScript:** `sdk/ts/` (`@priaansh-gupta/beast-search-sdk`)
- **Go:** `sdk/go/`

### Czy wszystkie 14 crate'ów Rust ma `#![forbid(unsafe_code)]` i zero bloków `unsafe`?

Tak. Wszystkie **14** crate'ów wymusza `#![forbid(unsafe_code)]`, z `0` bloków `unsafe {`, `918` zaliczonych / `0` błędów / `0` pominiętych testów w 46 zestawach i `0` CVE (`cargo-audit`).

### Dlaczego `bs search` może pokazać `cooldown (CAPTCHA)` lub `HTTP 429`?

Wyszukiwarki tymczasowo ograniczają powtarzające się zapytania z jednego IP. Beast Search automatycznie omija obciążone silniki i korzysta z pozostałych zdrowych źródeł.

### Jak rozwiązać ostrzeżenia `auth_required` dla Reddita lub opcjonalnych mediów?

Użyj domyślnych źródeł bez kluczy (`Openverse`, `Wikimedia`, `NASA`, `Met CC0`, `Iconify`, `Poly Haven`) lub podaj opcjonalny token BYOK.

### Dlaczego niektóre chronione strony (Imperva, Fastly, ścisły Cloudflare/DataDome) nie przechodzą w `bs fetch`?

Stosują agresywne wyzwania JS lub interaktywne CAPTCHA, których Beast Search celowo nie obchodzi. W `v0.4.0` `bs fetch` zalicza `44/61` (`72.13%`) witryn. Dla stron, do których masz uprawnienia, użyj `--cdp-url` ze swoją przeglądarką lub oficjalnego API.

### Jak uruchomić `bs bench --smoke` lub `bs config show`?

Uruchom `bs config show`, aby sprawdzić aktywne ustawienia, lub `bs bench --smoke`, aby szybko zweryfikować działanie bez obciążania zewnętrznych witryn.

### Jak utrzymać działanie CI/CD offline lub z proxy?

Używaj `--json` i lokalnych poleceń deterministycznych oraz zmiennych `HTTP_PROXY`/`HTTPS_PROXY`. W Windows upewnij się, że `%USERPROFILE%\.cargo\bin` lub globalny katalog npm jest w `PATH`.

---

## 17. Porównanie z innymi rozwiązaniami open-source

*Neutralne, rzeczowe zestawienie pod kątem środowiska uruchomieniowego, kluczy API, rozmiaru pliku binarnego i licencji.*

### Jak Beast Search wypada na tle Firecrawl?

Firecrawl to API chmurowe i stos Docker z rozliczeniem za kredyty. Beast Search oferuje lokalne URL-do-Markdown, ograniczone indeksowanie i mapowanie `/llms.txt` w jednym pliku binarnym `27.774 MiB` (`AGPL-3.0-only`) bez kluczy API i bez Dockera.

### Jak Beast Search wypada na tle Tavily?

Tavily to hostowane API wyszukiwania dla agentów z płatnymi kluczami. Beast Search wykonuje lokalną metawyszukiwarkę bez kluczy z fuzją RRF (`k=60`) i 4-etapowym routerem badawczym.

### Jak Beast Search wypada na tle Exa?

Exa oferuje semantyczne API wyszukiwania dla LLM. Beast Search skupia się na lokalnym wyszukiwaniu bez kluczy, dokumentacji, legalnych publikacjach OA i ultralekkim routingu MCP (`discover`: `2` narzędzia, `1,022` znaków RPC, `-96.3%` vs `full`).

### Jak Beast Search wypada na tle Perplexity Deep Research?

Perplexity wykorzystuje hostowane modele LLM w chmurze. Beast Search oferuje deterministyczny 4-etapowy router w czystym Rust bez kosztów API LLM.

### Jak Beast Search wypada na tle Crawl4AI i Playwright?

Crawl4AI i Playwright wymagają Pythona/Node oraz bezgłowego Chromium. Beast Search używa impersonacji TLS BoringSSL i piaskownicy QuickJS-NG offline (`16 MiB` sterty / `5 s`), zużywając `41.42 MiB` RSS w teście 61 witryn.

### Jak Beast Search wypada na tle samodzielnie hostowanego SearXNG?

SearXNG zwykle działa w Dockerze z Pythonem. Beast Search jest pojedynczym plikiem binarnym bez Dockera i pozwala podłączyć istniejący SearXNG przez `BS_SEARXNG_URL`.

### Jak Beast Search wypada na tle Sherlock, Maigret i Findomain?

Zamiast instalować osobne narzędzia, `bs hunter` łączy `480` sygnatur, `60` odcisków Wappalyzer, pasywne CT, IANA RDAP i TweetFeed IOC w jednym pliku binarnym `bs`.

### Jak Beast Search wypada na tle DataForSEO i Ahrefs?

Beast Search nie zastępuje płatnych baz backlinków; `bs audit --keywords` oferuje bezpłatne 4-sygnałowe odkrywanie słów kluczowych z publicznych autouzupełnień, klastrowania pytań, statystyk Wikimedia REST i analizy H1–H3.

### Jak Beast Search wypada na tle Snyk Agent Scan, SkillSpector i mcp-scanner?

`bs skill-search` jest wbudowany w CLI i oferuje statyczne kontrole bez wykonywania kodu, ocenę ryzyka `0..=100`, dowody `file:line` oraz przypinanie SHA-256 (`--pin` / `--verify-pin`).

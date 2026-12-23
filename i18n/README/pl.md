<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs) — Wyszukiwarka webowa w Rust bez kluczy API, stealth fetch, głębokie badania, zakupy i kupony, Identity Lookup oraz serwer MCP" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.3.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/binary-26.92%20MiB-1D1B1A.svg" alt="Binary 26.92 MiB" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 unsafe blocks" />
  <img src="https://img.shields.io/badge/MCP-43%20tools-c7964d.svg" alt="MCP 43 tools" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-62%20guides-839794.svg" alt="62 guides" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="License: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Przestań płacić za każde zapytanie do API i uruchamiać gigabajtowe instancje bezgłowego Chrome tylko po to, by przeszukać sieć.**
**Jeden plik binarny w Rust o rozmiarze 26.92 MiB zapewnia ponad 32 przepływy pracy do wyszukiwania, badań, zakupów i analizy danych bez kluczy API — gotowy jako wtyczka dla agentów AI, samodzielne CLI oraz wielojęzyczne SDK.**

Nie wymaga Pythona, Node.js, Deno, Dockera ani Chromium.

```bash
npx @priaansh-gupta/beast-search   # Uruchom natychmiast i otwórz interaktywny instalator `bs install`
```

**[Szybka instalacja](#szybka-instalacja-i-podłączenie-agenta-ai)** · **[Funkcje](../../FEATURES.md)** · **[Dokumentacja (62 poradników)](../../docs/README.md)** · **[Benchmarki](../../BENCHMARKS.md)** · **[FAQ](../../FAQ.md)** · **[SDK](#sdk-i-pakiety)** · **[Bezpieczeństwo i licencja](#bezpieczeństwo-prywatność-i-licencjonowanie)**

---

## Macierz funkcji

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Macierz 32 funkcji Beast Search (16 po lewej, 16 po prawej)" width="100%" />
</p>

| Sieć, AI, Programowanie i Design | Ekosystemy, Odkrywanie i Życie codzienne |
| :--- | :--- |
| **Wyszukiwanie w sieci** — Przejrzyste, uszeregowane wyniki z wielu wyszukiwarek bez żadnych kluczy API | **Startupy, inwestorzy i granty** — Śledź nowe premiery, aktywne rundy finansowania, zgłoszenia inwestorów i granty bezzwrotne |
| **Stealth Fetch** — Pobieraj nowoczesne, chronione strony bez nadmiernego zużycia pamięci przez przeglądarkę | **Wydarzenia, dostawcy i sponsorzy** — Znajduj miejsca, lokalnych dostawców, publiczne społeczności i byłych sponsorów wydarzeń |
| **Inteligentna ekstrakcja** — Przekształcaj przeładowane strony, pliki PDF, dokumenty i arkusze w czytelny Markdown | **Zakupy i kupony** — Porównuj produkty na świecie, sprawdzaj ceny po przeliczeniu walut i znajduj uczciwe okazje |
| **Indeksowanie i mapowanie witryn** — Odkrywaj strukturę całej strony, mapy witryny i kluczowe podstrony w sekundy | **API i darmowe pakiety** — Przeglądaj sprawdzone publiczne API i buduj bezkosztowy stos startowy dla dowolnego projektu |
| **Głębokie badania** — Otrzymuj ustrukturyzowane raporty z cytatami oparte na zweryfikowanych i świeżych źródłach | **Możliwość dostosowania** — Dodawaj własne kanały, katalogi i preferencje bez naruszania wbudowanych ustawień |
| **Przepływy wsadowe** — Łącz dziesiątki kroków, aby wieloetapowe badania wykonywały się za jednym razem | **Oferty pracy** — Przeszukuj zweryfikowanych pracodawców, aktualne kanały i regionalne tablice z dopasowaniem ról |
| **Wizja, OCR i embeddingi**\* — Opcjonalne lokalne dodatki do odczytu obrazów i oszczędzania tokenów AI | **Wyszukiwanie tożsamości** — Sprawdzaj publiczne nazwy użytkowników, domeny, stosy technologiczne i ślad w sieci jednym poleceniem |
| **Wyszukiwanie umiejętności** — Odkrywaj umiejętności agentów i skanuj je pod kątem zagrożeń przed instalacją | **Uczelnie i stypendia** — Porównuj światowe uczelnie, stypendia, egzaminy wstępne i programy wymiany |
| **Aktualna dokumentacja** — Pobieraj bieżącą dokumentację frameworków, bibliotek i języków bez zgadywania | **Artykuły, książki i patenty** — Szukaj legalnych publikacji Open Access, książek z domeny publicznej i światowych patentów |
| **Otwarte zbiory danych** — Znajduj czyste publiczne zbiory danych do badań, analityki i uczenia maszynowego | **Wiadomości i trendy** — Śledź wiadomości lokalne i światowe, kalendarze ekonomiczne oraz zyskujące popularność tematy |
| **Pakiety i bezpieczeństwo** — Audytuj zależności, wykrywaj znane podatności i planuj bezpieczne aktualizacje | **Media, muzyka i dźwięk** — Znajduj darmowe obrazy, wideo, ikony, utwory, teksty piosenek, radio i efekty dźwiękowe |
| **Analiza repozytoriów Git** — Szybko poznawaj nieznane repozytoria dzięki mapom architektury i analizie zmian | **Reddit i Discord** — Wyłapuj prawdziwe dyskusje, problemy użytkowników i aktywne publiczne serwery |
| **SEO, GEO i AEO** — Wychwytuj luki w pozycjonowaniu, gotowość pod AI, słowa kluczowe i poprawki dostępności | **X i Threads** — Śledź publiczne rozmowy, aktualizacje i dyskusje w serwisach mikroblogowych |
| **Systemy projektowe** — Pobieraj kolory, odstępy i tokeny z działających stron do gotowych specyfikacji | **YouTube, IG i Facebook** — Szukaj filmów, napisów, transkrypcji oraz publicznych profili twórców |
| **UI i motywy** — Wybieraj spośród sprawdzonych bibliotek komponentów, motywów i wzorców konwersji | **Podróże, wizy i mapy** — Korzystaj z oficjalnych rządowych poradników wizowych i bogatego wyszukiwania miejsc |
| **Czcionki i kolory** — Przeglądaj otwarte czcionki, buduj płynne skale typograficzne i sprawdzaj dostępność palet | **Wyszukiwanie plików** — Bezpiecznie sprawdzaj lokalne pliki pod kątem duplikatów, metadanych, zagrożeń i historii czatów AI |

*\*Opcjonalne rozszerzenia **Wizja, OCR i embeddingi** są domyślnie wyłączone, nie zawierają wbudowanych wag modeli i bezpiecznie się wycofują, gdy nie są skonfigurowane.*

---

## Benchmarki

Wszystkie poniższe liczby pochodzą ze zweryfikowanej kompilacji **`v0.3.0`**. Pełne zestawienie 61 witryn i powtarzalne polecenia znajdziesz w: [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Metryka | Zweryfikowany wynik `v0.3.0` | Szczegóły |
| :--- | :--- | :--- |
| **Rozmiar pliku binarnego** | **`26.916 MiB`** (`28,223,488` B) | Pojedynczy plik wykonywalny po strip (`bs 0.2.0`) |
| **Ciepły start** | **`61.28 ms`** mediana | 3 ciepłe uruchomienia (`59.64`–`90.36 ms`) |
| **Wyszukiwanie na żywo (30 zapytań)** | **`29 / 30` (`96.67%`)** | `0.7565 s` med, `1.3159 s` p95, `20.57 MiB` RSS |
| **Pobieranie stron chronionych przed botami (61 witryn)** | **`44 / 61` (`72.13%`)** | `1.4579 s` med, `5.1848 s` p95, `41.42 MiB` RSS |
| **Parsowanie HTML (`bs_5000`)** | **`1.0099 ms`** średnio | **`37.3×`** szybciej niż `37.70 ms` w bazowym Pythonie |
| **MCP `discover` (2 narzędzia)** | **`1,022` znaków RPC** | `~235` tokenów (**`-96.5%`** względem pełnego katalogu) |
| **MCP `lean` (2 narzędzia)** | **`1,033` znaków RPC** | `~247` tokenów (domyślny lekki tryb) |
| **MCP `full --compact-schemas` (43)** | **`13,598` znaków JSON narzędzi** | `~3,400` tokenów (`-49.6%` względem pełnego katalogu) |
| **MCP `full` (43 narzędzi)** | **`26,993` znaków JSON narzędzi** | `~6,748` tokenów (poziom bazowy) |
| **Testy i bezpieczeństwo** | **`710` zaliczonych / `0` błędów / `0` pominiętych** | `0` bloków `unsafe`, `0` znanych CVE |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Porównanie benchmarków Beast Search v0.3.0" width="100%" />
  </picture>
</p>

### Jak wypada na tle innych rozwiązań

Rzeczowe porównanie popularnych przepływów open-source oraz usług hostowanych:

| Podejście | Beast Search (`bs`) | Alternatywne rozwiązanie |
| :--- | :--- | :--- |
| **URL do Markdown i indeksowanie** | Pojedynczy lokalny plik binarny w Rust, bez opłat za kredyty i bez Dockera | Hostowane API (np. Firecrawl) wymieniają lokalne wykonanie na zarządzane kolejki w chmurze |
| **Wyszukiwanie dla agentów i badania z cytatami** | Wyszukiwanie w wielu silnikach bez kluczy i 4-etapowe raporty z cytatami | Narzędzia API-first (np. Tavily, Exa, Perplexity) oferują zarządzane indeksy i syntezę LLM |
| **Pobieranie chronionych stron** | Lekka impersonacja TLS i piaskownica JS (`41.42 MiB` szczytowego RSS) | Bezgłowe przeglądarki (np. Crawl4AI, Playwright) uruchamiają pełne Chromium dla ciężkich aplikacji klienckich |
| **Samodzielnie hostowana metawyszukiwarka** | Wbudowane silniki w jednym pliku binarnym plus opcjonalna obsługa własnego SearXNG | Hostowane SearXNG zapewnia wieloużytkownikowy interfejs WWW i serwer Python w Dockerze |
| **Wyszukiwanie tożsamości** | Nazwy użytkowników, domeny, stosy technologiczne, RDAP, CT i IOC w jednym poleceniu | Dedykowane narzędzia (np. Sherlock, Maigret, Findomain) skupiają się na pojedynczych zadaniach rekonesansu |
| **Audyty SEO, GEO i AEO** | Odkrywanie słów kluczowych na bazie sygnałów publicznych, audyty stron i testy dostępności | Pakiety komercyjne (np. DataForSEO, Ahrefs) dodają własne dane clickstream i grafy linków zwrotnych |
| **Bezpieczeństwo umiejętności agentów** | Statyczne skanowanie i przypinanie sum kontrolnych przed instalacją | Skanery korporacyjne (np. Snyk Agent Scan, SkillSpector) integrują się z panelami polityk |

---

## Szybka instalacja i podłączenie agenta AI

### 1. Zainstaluj CLI

```bash
# Uruchom natychmiast przez npx (Node.js >= 18) lub zainstaluj globalnie
npm install -g @priaansh-gupta/beast-search
bs install

# Lub zainstaluj z crates.io (Rust 1.98+)
cargo install bs-cli
bs install

# Lub uruchom minimalny kontener tylko do odczytu
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Podłącz swoje IDE do programowania z AI

Uruchom `bs install` (lub `bs install --dry-run`), aby skonfigurować zainstalowanych klientów bez modyfikowania innych serwerów MCP. Możesz usunąć konfigurację w dowolnym momencie poleceniem `bs uninstall`.

| IDE / Agent | Konfiguracja |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` następnie `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (interaktywne TUI z wielokrotnym wyborem) |

### 3. Wybierz tryb MCP

```bash
bs mcp --mode lean                         # Domyślny: search + fetch (2 narzędzia)
bs mcp --mode discover                     # Meta-router nad wszystkimi 43 narzędziami (2 narzędzia, -96.5% znaków)
bs mcp --mode full --compact-schemas       # Wszystkie 43 narzędzi w wersji skompresowanej (-49.6% znaków)
bs mcp --mode full                         # Pełny katalog 43 narzędzi
bs mcp --mode custom --tools search,fetch,research,git
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

Każdy błąd zwraca ustrukturyzowaną kopertę samonaprawczą (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`), dzięki czemu zarówno ludzie, jak i agenci AI mogą poprawnie ponowić próbę.

---

## Architektura

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Architektura 14-skrzynkowego workspace'u Rust projektu Beast Search" width="100%" />
</p>

---

## Katalog funkcji i dokumentacja

Każda funkcja posiada własny **przegląd marketingowy**, **dokumentację techniczną**, **diagram architektury Mermaid** oraz gotowe przykłady CLI/MCP do skopiowania w **[`docs/README.md`](../../docs/README.md)** (`62` poradników):

| Kategoria | Poradniki | Kluczowe przepływy pracy |
| :--- | :---: | :--- |
| **Rdzeń WWW, badania i konfiguracja** | `12` | Wyszukiwanie w sieci, stealth fetch, ekstrakcja Markdown, indeksowanie i mapowanie stron, wsadowe grafy DAG, przepisy przepływu pracy (`recipes/*.json`), głębokie badania, własne nakładki, SDK |
| **Programowanie, bezpieczeństwo i design** | `11` | Aktualna dokumentacja, architektura Git, audyty pakietów, bezpieczeństwo umiejętności, Identity Lookup, audyty SEO/GEO/AEO, systemy projektowe, UI, czcionki, kolory, API i darmowe pakiety |
| **Dane, handel i odkrywanie** | `30` | Zakupy i kupony, publiczne prospekty (`prospects`), wyszukiwarka prawna (`legal`), wycofania i bezpieczeństwo żywności (`safety`), kalkulatory wydarzeń (`events-calc`), oferty pracy, startupy, inwestorzy, granty, sponsorzy, uczelnie i stypendia, podróże i wizy, artykuły, książki, patenty, zbiory danych, wiadomości, społeczności, muzyka i SFX, media, mapy oraz platformy społecznościowe |
| **Pliki lokalne, MCP i operacje** | `9` | Analiza plików lokalnych tylko do odczytu, obserwowanie cen i zmian stron (`watch`), historia sesji AI, tryby serwera MCP, umiejętności agentów, instalator, benchmarki, autoaktualizacja, interaktywna powłoka |

---

## SDK i pakiety

Osadzaj Beast Search bezpośrednio we własnych aplikacjach, agentach lub potokach CI — ten sam plik binarny, typowani klienci, brak uzależnienia od dostawcy:

| Ekosystem | Pakiet | Najlepsze zastosowanie |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.3.0"` ([poradnik](../../docs/sdk.md)) | Natywne typowane buildery, hooki, bezpieczne webhooki SSRF lub bezpośrednie osadzenie crate'a |
| **Python** | [`sdk/python/`](../../sdk/python/) (`beast-search`) | Potoki AI, przepływy danych oraz opcjonalna lokalna konfiguracja sidecara |
| **TypeScript** | [`sdk/ts/`](../../sdk/ts/) (`@priaansh-gupta/beast-search-sdk`) | Usługi Node.js, aplikacje webowe i narzędzia agentów (ESM i CJS) |
| **Go** | [`sdk/go/`](../../sdk/go/) | Lekkie usługi backendowe opakowujące lokalne CLI `bs` |
| **npm CLI** | `@priaansh-gupta/beast-search` | Natychmiastowa instalacja z automatyczną weryfikacją SHA-256 (nie wymaga kompilatora Rust) |

---

## Bezpieczeństwo, prywatność i licencjonowanie

- **Bezpieczeństwo pamięci i zależności:** `#![forbid(unsafe_code)]` we wszystkich 14 crate'ach workspace'u oraz w `bs-cli/src/main.rs` (`0` bloków `unsafe {`); `cargo-audit` zgłasza **`0` CVE** (zobacz [`SECURITY.md`](../../SECURITY.md) po informację o przejściowym ostrzeżeniu dotyczącym nieutrzymywanej zależności).
- **Ochrona przed SSRF i przypinanie DNS:** Odrzuca schematy inne niż HTTP(S), poświadczenia w URL, `localhost`, prywatne/loopback/link-local/CGNAT/ULA IPv4 i IPv6, NAT64 oraz 6to4; przypina zweryfikowane adresy IP i ponownie sprawdza każde przekierowanie (`MAX_REDIRECTS = 5`).
- **Piaskownica QuickJS-NG offline:** Sterta `16 MiB`, stos `256 KiB`, limit czasu `5s`; zerowy dostęp do systemu plików, sieci, procesów i zmiennych środowiskowych.
- **Ochrona przed podszywaniem pod oficjalne portale wizowe:** `bs visas` ogranicza portale do zweryfikowanych oficjalnych domen rządowych i unika na stałe wpisanych, nieaktualnych opłat.
- **`bs local` tylko do odczytu:** W trybie MCP domyślnie zablokowany (fail-closed), dopóki `allow_local_roots` nie zostanie jawnie skonfigurowany; blokuje `.git`, `.ssh`, `.env*` oraz pliki z poświadczeniami.
- **Opcjonalne BYOK wyłącznie dla serwisów społecznościowych:** Sekrety są ukrywane w logach `Debug`, nieustawione szablony `${...}` przechodzą w tryb anonimowy, a osobiste profile przeglądarek nigdy nie są odczytywane ani automatyzowane.
- **Licencja:** Opublikowano na licencji **[`AGPL-3.0-only`](../../LICENSE)**. Dla organizacji, które nie mogą przyjąć `AGPL-3.0-only`, dostępna jest **komercyjna licencja podwójna** (zobacz [`CLA.md`](../../CLA.md)). Atrybucje danych stron trzecich na licencji `CC BY 4.0` znajdują się w [`NOTICE`](../../NOTICE).

---

[Współtworzenie](../../CONTRIBUTING.md) · [Kodeks postępowania](../../CODE_OF_CONDUCT.md) · [Polityka bezpieczeństwa](../../SECURITY.md) · [Dostępność](../../ACCESSIBILITY.md) · [FAQ](../../FAQ.md) · [Lista zmian](../../CHANGELOG.md) · [CLA](../../CLA.md) · [Indeks LLM](../../llms.txt) · [Pełna dokumentacja LLM](../../llms-full.txt)

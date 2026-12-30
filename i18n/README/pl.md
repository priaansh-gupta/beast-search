<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs): Wyszukiwarka webowa w Rust bez kluczy API, stealth fetch, głęboki research, zakupy i kupony, Identity Lookup oraz serwer MCP 1-narzędziowy" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Wydanie v0.5.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.101%2B-c74d33.svg" alt="Rust 1.101+" />
  <img src="https://img.shields.io/badge/crates-14%20pure%20safe%20Rust-1D1B1A.svg" alt="14 czystych crate'ów safe-Rust" />
  <img src="https://img.shields.io/badge/memory-~12%20MiB%20RSS-c7964d.svg" alt="~12 MiB RSS" />
  <img src="https://img.shields.io/badge/MCP-1%20tool%20%2F%2053%20actions-c7964d.svg" alt="MCP 1 narzędzie bs_run (53 akcje)" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-68%20guides-839794.svg" alt="68 przewodników" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="Licencja: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Przestań płacić za kredyty API lub uruchamiać gigabajty headless Chrome tylko po to, aby przeszukiwać sieć.**
**Jeden plik binarny pure safe-Rust (`v0.5.0`, MSRV `1.101`) dostarcza 40 przepływów wyszukiwania, badań, rynków i wywiadu bez kluczy API jako CLI, 1-narzędziowy serwer MCP (`bs_run`, `readOnlyHint: true`, `53` kanoniczne akcje) oraz SDK dla 4 języków.**

Bez Pythona, Node.js, Deno, Dockera i Chromium. Zero obowiązkowych kluczy API. Podczas instalacji `bs` konfiguruje **kompaktowe środowisko lokalne** (`static-embed` do indeksowania semantycznego na urządzeniu, `~29 MiB` w pamięci podręcznej / `~3.7 MiB` spakowane, weryfikacja SHA-256), dzięki czemu indeksowanie działa **w 100% lokalnie na CPU** bez wywołań chmury i z płynnym trybem offline. Ekstrakcja strukturalna (`compact-extract`) używa szybkich deterministycznych parserów pure-Rust (`JSON-LD`, bloki hydracji, tabele HTML, gęstość DOM, ekstraktory PDF/markup) bez pobierania modeli neuronowych.

```bash
npx @priaansh-gupta/beast-search
```

*Uruchamia się natychmiast i startuje interaktywny kreator `bs install`. Zobacz [wszystkie opcje instalacji](#szybka-instalacja-i-podłączenie-agenta-ai) dla Homebrew, Scoop, Cargo, Python (`uvx`) i Docker.*

**[Szybka instalacja](#szybka-instalacja-i-podłączenie-agenta-ai)** · **[Funkcje](../../FEATURES.md)** · **[Dokumentacja (68 przewodników)](../../docs/README.md)** · **[Benchmarki](../../BENCHMARKS.md)** · **[FAQ](../FAQ/pl.md)** · **[SDK](#sdk-i-pakiety)** · **[Bezpieczeństwo i licencja](#bezpieczeństwo-prywatność-i-licencja)**

---

## Matryca funkcji

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Matryca 40 funkcji Beast Search (20 po lewej, 20 po prawej)" width="100%" />
</p>

| Core Web, AI, Dev i Design | Ekosystemy, Odkrywanie i Codzienność |
| :--- | :--- |
| **Web Search**: Czyste, uszeregowane wyniki z wielu wyszukiwarek bez kluczy API | **Startups, Investors & Grants**: Śledzenie premier, rund finansowania, dokumentów inwestorskich i grantów |
| **Stealth Fetch**: Odczyt nowoczesnych chronionych stron bez nadmiernego zużycia RAM | **Lead Finder**: Etyczne wyszukiwanie publicznych sygnałów zakupowych B2B/B2C |
| **Smart Extract**: Konwersja złożonych stron, PDF-ów, dokumentów i arkuszy do Markdown | **Events, Vendors & Sponsors**: Lokalizacje wydarzeń, dostawcy, społeczności i dawni sponsorzy |
| **Document Index**: Drzewa sekcji bez embeddingów, ocena boilerplate i czyste tabele | **Shopping & Coupons**: Porównywanie produktów globalnie, przeliczanie walut i uczciwe okazje |
| **Site Crawl & Map**: Odkrywanie struktury witryny, map witryn i kluczowych podstron w sekundy | **Legal & Finance**: Oficjalne ustawy, regulacje, orzecznictwo i raporty w 7 jurysdykcjach |
| **Deep Research**: Strukturalne raporty z cytatami oparte na aktualnych, potwierdzonych źródłach | **Consumer Safety**: Wycofania produktów, etykiety leków, ceny i oceny żywności z 26 źródeł |
| **Multi-Step Workflows**: 32-krokowe przepływy DAG z 10 gotowymi presetami `recipes/*.json` | **APIs, Free Tiers & Alternatives**: Katalog publicznych API i bezpłatny stos startowy |
| **Price & Page Watch**: Lokalne śledzenie najniższych cen, powrotu towaru i diffów JSONPath/CSS | **Global Markets, Trade & Crypto**: Wskaźniki makro, handlu i rynków read-only (`markets` #53) z wymaganym zastrzeżeniem |
| **On-Device Intelligence**: Indeksowanie CPU `static-embed` (`~29 MiB` cache) + deterministyczna ekstrakcja | **Jobs & Hiring**: Parser ATS pure-Rust, specyfikacje multi-board, JSON-LD, fasety zero-LLM i `bs jobs --analyze` |
| **Skill Search**: Odkrywanie skilli agentów AI i skanowanie ryzyk przed instalacją | **Web & Identity Check**: Pasywny `bs hunter --site` (nagłówki, TLS, DoH DNS, listy blokad) + ślady |
| **Live Docs**: Aktualna dokumentacja frameworków, bibliotek i języków bez zgadywania | **Universities & Scholarships**: Porównanie uczelni, stypendiów, egzaminów i wymian |
| **Open Datasets**: Cross-source reranker, licencje i podgląd HF oraz heurystyczna kontrola jakości | **Papers, Books & Patents**: arXiv, bioRxiv, medRxiv, Crossref, BibTeX/RIS i rejestry pochodzenia |
| **Package Safety & Bugs**: `bs vuln`/`cve`/`sec` (NVD 2.0, KEV, EPSS, OSV, GHSA, MITRE) + eksport SARIF | **News & Trends**: Strumieniowe RSS/Atom przez `quick-xml`/`feed-rs` (`bs-social::news`), kalendarze i trendy |
| **Security Scanner**: Pasywne reguły sekretów, linki OWASP, PR diff-gating i schematy triażu | **Media, Music & Sound**: Darmowe obrazy, wideo, ikony, utwory, teksty, radio i efekty SFX |
| **Git Intelligence**: `bs git --anatomy`, mapy PageRank, wskazówki ADR i `estimated_tokens_saved` | **Reddit & Discord**: Realne dyskusje, problemy użytkowników i aktywne publiczne serwery |
| **SEO, GEO & AEO**: Luki w rankingu, gotowość na AI, słowa kluczowe i poprawki dostępności | **X & Threads**: Publiczne rozmowy, aktualizacje i dyskusje na mikroblogach |
| **Design Systems**: Pobieranie kolorów, odstępów i tokenów z działających witryn | **YouTube, TikTok & IG**: ID Shorts/embed/live, `oEmbed`, napisy i opcjonalny `--media-sidecar` |
| **UI & Themes**: Wyselekcjonowane biblioteki komponentów, presety motywów i wzorce konwersji | **Travel, Visas & Maps**: Oficjalne rządowe przewodniki wizowe i wyszukiwanie miejsc |
| **Fonts & Colors**: Otwarte fonty, płynne skale typograficzne i dostępne palety barw | **File Search**: Bezpieczne skanowanie plików z `grep-searcher`, duplikaty, metadane, zagrożenia i czaty AI |
| **Intent & Pain Points**: Wykrywanie intencji zakupowych, skarg i porównań z analizą sentymentu | **Analytics & Monitoring**: `bs status --json`, `bs analytics` (`redb`), `bs hook` i cotygodniowe kanarki |

---

## Benchmarki i zweryfikowane fakty `v0.5.0`

Końcowe wyniki LLVM PGO `bs 0.5.0` znajdują się w [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json) oraz [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Metryka | Zweryfikowany wynik `v0.5.0` | Szczegóły |
| :--- | :--- | :--- |
| **Workspace i toolchain** | **`14` crate'ów pure safe-Rust** | MSRV **`1.101`** (Rust `1.101.0`, Edition `2024`, `trim-paths = "object"`) |
| **Testy automatyczne** | **`5,099` Rust (+ `53` doc) + `71` Go/Py/TS = `5,170`** | `0` niepowodzeń, `0` pominiętych |
| **Bezpieczeństwo i licencje** | **`0` CVE · `cargo deny` exit `0`** | `#![forbid(unsafe_code)]`, `96` zweryfikowanych wpisów clone-ledger |
| **Pakiety danych (`ruzstd`)** | **`10` pakietów Tier-A (`636,640 B`)** | Rozmiar skompresowany vs limit `15 MiB` (`4.05%`) |
| **MCP `bs_run` (200 wywołań)** | **`0.18 ms` `p50` / `0.31 ms` `p95`** | `1` narzędzie (`53` akcje), `11.71 MiB` RSS, `0` błędów |
| **Zimny start i plik binarny (PGO `v0.5.0`)** | **`53.74 ms` mediana (`--version`)** | `55.86 ms` `status --json`, `44.74 MiB` (`46,909,440` B), `0.10%` dryf 1k req |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Porównanie benchmarków Beast Search v0.5.0" width="100%" />
  </picture>
</p>

<!-- sanitize:comparison-start -->
### Kiedy łączyć / Porównanie

Rzeczowe zestawienie względem popularnych narzędzi open-source i usług chmurowych:

| Podejście | Beast Search (`bs`) | Alternatywny przepływ |
| :--- | :--- | :--- |
| **URL-to-Markdown i Crawling** | Jeden lokalny plik binarny Rust, zero opłat za kredyt, bez Dockera | API hostowane (np. Firecrawl) wymieniają lokalne wykonanie na zarządzane kolejki w chmurze |
| **Wyszukiwanie dla agentów i cytaty** | Wyszukiwanie wielosilnikowe bez klucza i 4-etapowe raporty z cytatami | Narzędzia API-first (np. Tavily, Exa, Perplexity) oferują zarządzane indeksy i syntezę LLM |
| **Pobieranie chronionych stron** | Lekka imitacja TLS i JS w piaskownicy | Przeglądarki headless (np. Crawl4AI, Playwright) uruchamiają pełne Chromium |
| **Self-Hosted Meta-Search** | Wbudowane silniki w jednym pliku + opcjonalny własny SearXNG | Self-hosted SearXNG zapewnia wieloużytkownikowy interfejs WWW i serwer Python w Dockerze |
| **Identity Lookup** | Nicki, domeny, stosy technologiczne, RDAP, CT i IOC jednym poleceniem | Dedykowane narzędzia (np. Sherlock, Maigret, Findomain) skupiają się na pojedynczym zadaniu |
| **Audyty SEO, GEO i AEO** | Słowa kluczowe z sygnałów publicznych, audyty stron i dostępność | Pakiety komercyjne (np. DataForSEO, Ahrefs) dodają własne dane clickstream i linków |
| **Bezpieczeństwo skilli agentów** | Skanowanie statyczne i przypinanie wykrywające manipulacje przed instalacją | Skanery enterprise (np. Snyk Agent Scan, SkillSpector) integrują się z panelami polityk |
<!-- sanitize:comparison-end -->

---

## Szybka instalacja i podłączenie agenta AI

### 1. Zainstaluj CLI

**npm (Node.js ≥ 18):**

```bash
npm install -g @priaansh-gupta/beast-search && bs install
```

**macOS / Linux (Homebrew):**

```bash
brew install priaansh-gupta/search/beast-search
```

**Windows (Scoop):**

```bash
scoop bucket add search https://github.com/priaansh-gupta/search-scoop && scoop install beast-search
```

**Gotowy plik binarny Rust (Cargo Binstall):**

```bash
cargo binstall bs-cli
```

**Launcher Python (bez Rust/Node):**

```bash
uvx --from beast-search-cli bs --version
```

**Docker (kontener read-only):**

```bash
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Podłącz swoje IDE do kodowania AI

Uruchom `bs install` (lub `bs install --dry-run`), aby skonfigurować zainstalowanych klientów bez modyfikowania innych serwerów MCP. Usuń w dowolnym momencie przez `bs uninstall`.

<!-- sanitize:comparison-start -->
| IDE / Agent | Konfiguracja |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search`, potem `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (interaktywne TUI wielokrotnego wyboru) |
<!-- sanitize:comparison-end -->

### 3. Uruchom 1-narzędziowy serwer MCP (`bs_run`)

```bash
bs mcp                                                                            # stdio: 1 narzędzie (bs_run, 53 akcje)
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"  # Streamable HTTP /mcp
```

Każdy błąd zwraca ustrukturyzowaną kopertę samonaprawczą (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`), dzięki czemu użytkownicy i agenci AI sprawnie ponawiają wywołanie.

---

## Architektura

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Architektura workspace pure safe-Rust z 14 crate'ami Beast Search" width="100%" />
</p>

---

## Katalog funkcji i dokumentacja

Każda funkcja ma przewodnik w **[`docs/README.md`](../../docs/README.md)** (`68` dokumentów Markdown):

| Kategoria | Przewodniki | Główne przepływy |
| :--- | :---: | :--- |
| **Core Web, Research i Konfiguracja** | `12` | Wyszukiwanie, stealth fetch, ekstrakcja Markdown, crawl i mapa witryny, batch DAG, przepisy (`recipes/*.json`), deep research, nakładki, SDK |
| **Programiści, Bezpieczeństwo i Design** | `11` | Dokumentacja live, architektura git, audyty pakietów, bezpieczeństwo skilli, Identity Lookup, audyty SEO/GEO/AEO, systemy projektowe, UI, fonty, kolory, API i darmowe tiery |
| **Dane, Rynki, Handel i Odkrywanie** | `31` | Zakupy i kupony, Lead Finder (`prospects`), prawo (`legal`), bezpieczeństwo konsumenckie (`safety`), rynki globalne (`markets` #53), praca, startupy, inwestorzy, granty, sponsorzy, uczelnie i stypendia, podróże i wizy, artykuły, książki, patenty, zbiory danych, newsy, społeczności, muzyka i SFX, media, mapy oraz platformy społecznościowe |
| **Pliki lokalne, MCP, Operacje i Platforma** | `14` | Analiza plików read-only, watch, sesje AI, 1-narzędziowy MCP `bs_run`, zunifikowany skill (`1` + `7` ref), instalator, benchmarki, auto-aktualizacja, shell, [`auth`](../../docs/auth.md), [`analytics`](../../docs/analytics.md), [`hooks`](../../docs/hooks.md), [`runtime`](../../docs/runtime.md), [`monitoring`](../../docs/monitoring.md) |

---

## SDK i pakiety

| Ekosystem | Pakiet | Najlepsze do |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.5.0"` ([przewodnik](../../docs/sdk.md)) | Natywne typowane buildery, hooki, bezpieczne webhooki SSRF lub bezpośrednie osadzanie crate'ów |
| **Python** | [`beast-search`](../../sdk/python/) (`pip install beast-search`) | Typowane potoki AI i przepływy danych |
| **Python CLI** | [`beast-search-cli`](../../packaging/pypi-cli/) (`uvx --from beast-search-cli bs`) | Launcher binarny z weryfikacją SHA-256 (bez Rust/Node) |
| **TypeScript** | [`@priaansh-gupta/beast-search-sdk`](../../sdk/ts/) (`npm install @priaansh-gupta/beast-search-sdk`) | Bez-zależnościowe SDK ESM dla Node.js, aplikacji webowych i agentów |
| **Go** | [`github.com/priaansh-gupta/beast-search/sdk/go`](https://pkg.go.dev/github.com/priaansh-gupta/beast-search/sdk/go@v0.5.0) | Lekkie usługi backendowe opakowujące lokalne CLI `bs` |
| **npm CLI** | `@priaansh-gupta/beast-search` | Natychmiastowa instalacja z automatyczną weryfikacją SHA-256 (bez kompilatora Rust) |

---

## Bezpieczeństwo, prywatność i licencja

- **Bezpieczeństwo pamięci i zależności:** `#![forbid(unsafe_code)]` we wszystkich `14` crate'ach workspace i `bs-cli/src/main.rs` (`0` bloków `unsafe {`); `cargo audit` **`0` podatności**, `cargo deny` exit `0` (zobacz [`SECURITY.md`](../../SECURITY.md)).
- **Domyślne fail-closed:** `allow_local_roots = []` dla każdej lokalnej akcji MCP z blokadą taint `batch` na poziomie narzędzia; pęk kluczy OS w `bs auth` w trybie fail-closed (`KEYRING_UNAVAILABLE`, chyba że podano `--accept-tos --allow-plaintext-auth-file`).
- **SSRF i przypinanie DNS:** Odrzuca schematy inne niż HTTP(S), poświadczenia, `localhost`, prywatne/loopback/link-local/CGNAT/ULA IPv4 i IPv6, NAT64 oraz 6to4; przypina zweryfikowane adresy IP i sprawdza każde przekierowanie (`MAX_REDIRECTS = 5`).
- **Piaskownica QuickJS-NG offline:** Sterta `16 MiB`, stos `256 KiB`, przerwanie `5s`; brak dostępu do systemu plików, sieci, procesów i zmiennych środowiskowych.
- **Ochrona przed spoofingiem wiz:** `bs visas` ogranicza portale do zweryfikowanych domen rządowych i unika nieaktualnych zahardkodowanych opłat.
- **Licencja:** Opublikowano na licencji **[`AGPL-3.0-only`](../../LICENSE)**. Dostępna jest **komercyjna licencja dualna** dla organizacji, które nie mogą przyjąć `AGPL-3.0-only` (zobacz [`CLA.md`](../../CLA.md)).

---

[Współtworzenie](../../CONTRIBUTING.md) · [Kodeks postępowania](../../CODE_OF_CONDUCT.md) · [Zarządzanie](../../GOVERNANCE.md) · [Opiekunowie](../../MAINTAINERS.md) · [Polityka bezpieczeństwa](../../SECURITY.md) · [Dostępność](../../ACCESSIBILITY.md) · [Aktualizacja](../../UPGRADING.md) · [FAQ](../FAQ/pl.md) · [Lista zmian](../../CHANGELOG.md) · [CLA](../../CLA.md) · [Indeks LLM](../../llms.txt) · [Pełna dokumentacja LLM](../../llms-full.txt)

<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs): API anahtarı gerektirmeyen Rust web arama, gizli sayfa getirme, derin araştırma, alışveriş ve kuponlar, Kimlik Sorgulama ve 1 araçlı MCP sunucusu" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.5.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.101%2B-c74d33.svg" alt="Rust 1.101+" />
  <img src="https://img.shields.io/badge/crates-14%20pure%20safe%20Rust-1D1B1A.svg" alt="14 saf güvenli Rust crate" />
  <img src="https://img.shields.io/badge/memory-~12%20MiB%20RSS-c7964d.svg" alt="~12 MiB RSS" />
  <img src="https://img.shields.io/badge/MCP-1%20tool%20%2F%2053%20actions-c7964d.svg" alt="1 araçlı MCP bs_run (53 eylem)" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-68%20guides-839794.svg" alt="68 rehber" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="Lisans: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Sadece web'de arama yapmak için kredi başına API ücreti ödemeyi veya gigabaytlarca headless Chrome çalıştırmayı bırakın.**
**Tek bir saf güvenli Rust ikili dosyası (`v0.5.0`, MSRV `1.101`), 40 adet API anahtarsız arama, araştırma, piyasa ve istihbarat iş akışını CLI, 1 araçlı MCP sunucusu (`bs_run`, `readOnlyHint: true`, `53` kanonik eylem) ve 4 dilli SDK olarak sunar.**

Python, Node.js, Deno, Docker veya Chromium gerekmez. Zorunlu API anahtarı yoktur. Kurulum sırasında `bs`, **özel paketlenmiş yerel çalışma zamanını** (`static-embed` cihaz içi anlamsal indeksleme, diskte önbelleğe alınmış `~29 MiB` / paketlenmiş `~3.7 MiB`, SHA-256 bütünlük doğrulamalı) ayarlar; böylece anlamsal indeksleme sıfır bulut çağrısı ve sorunsuz çevrimdışı geri dönüşle **CPU'nuzda %100 yerel olarak** çalışır. Yapılandırılmış çıkarım (`compact-extract`), sıfır sinirsel çıkarım indirmesiyle hızlı saf Rust deterministik ayrıştırıcılarını (`JSON-LD`, hidrasyon blokları, HTML tabloları, DOM yoğunluğu, PDF/biçimlendirme çıkarıcıları) çalıştırır.

```bash
npx @priaansh-gupta/beast-search
```

*Hemen çalışır ve etkileşimli `bs install` kurulumunu başlatır. Homebrew, Scoop, Cargo, Python (`uvx`) ve Docker için [tüm kurulum seçeneklerine](#hızlı-kurulum-ve-ai-ajanınızı-bağlama) bakın.*

**[Hızlı Kurulum](#hızlı-kurulum-ve-ai-ajanınızı-bağlama)** · **[Özellikler](../../FEATURES.md)** · **[Dokümantasyon (68 Rehber)](../../docs/README.md)** · **[Kıyaslamalar](../../BENCHMARKS.md)** · **[SSS](../FAQ/tr.md)** · **[SDK'lar](#sdklar-ve-paketler)** · **[Güvenlik ve Lisans](#güvenlik-gizlilik-ve-lisanslama)**

---

## Özellik Matrisi

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Beast Search 40 kartlık özellik matrisi (solda 20, sağda 20)" width="100%" />
</p>

| Temel Web, Yapay Zekâ, Geliştirme ve Tasarım | Ekosistemler, Keşif ve Günlük Yaşam |
| :--- | :--- |
| **Web Arama**: Sıfır API anahtarıyla birden fazla arama motorunda temiz, sıralı sonuçlar | **Girişimler, Yatırımcılar ve Hibeler**: Yeni lansmanları, aktif fonlamaları, yatırımcı kayıtlarını ve geri ödemesiz hibeleri izleyin |
| **Gizli Sayfa Getirme (Stealth Fetch)**: Şişkin tarayıcı belleği olmadan modern, korumalı web sayfalarını temiz biçimde okuyun | **Potansiyel Müşteri Bulucu (Lead Finder)**: Etik B2B/B2C herkese açık şirket ve topluluk satın alma sinyallerini ortaya çıkarın |
| **Akıllı Çıkarım**: Karmaşık sayfaları, PDF'leri, belgeleri ve tabloları Markdown'a dönüştürün | **Etkinlikler, Tedarikçiler ve Sponsorlar**: Mekânları, yerel tedarikçileri, açık toplulukları ve geçmiş etkinlik sponsorlarını bulun |
| **Belge İndeksi**: Gömme gerektirmeyen bölüm ağaçları, gereksiz içerik (boilerplate) puanlaması ve temiz tablo çıkarımı | **Alışveriş ve Kuponlar**: Ürünleri dünya çapında karşılaştırın, döviz uyarlamalı fiyatları kontrol edin ve güvenilir fırsatları bulun |
| **Site Tarama ve Haritalama**: Bir sitenin tüm yapısını, site haritalarını ve önemli sayfalarını saniyeler içinde keşfedin | **Hukuk ve Finans**: 7 yargı bölgesinde resmî mevzuat, yönetmelik, içtihat ve halka açık kayıtları arayın |
| **Derin Araştırma**: Doğrulanmış kaynaklardan ve güncel sonuçlardan oluşturulan yapılandırılmış, atıflı özetler alın | **Tüketici Güvenliği**: 26 kaynakta küresel geri çağırmaları, ilaç etiketlerini, fiyatlandırmaları ve gıda puanlarını kontrol edin |
| **Çok Adımlı İş Akışları**: 10 hazır `recipes/*.json` ön ayarıyla 32 adımlı DAG iş akışlarını zincirleyin | **API'ler, Ücretsiz Katmanlar ve Alternatifler**: Derlenmiş açık API'lere göz atın ve her proje için sıfır maliyetli bir başlangıç yığını oluşturun |
| **Fiyat ve Sayfa İzleme**: Tüm zamanların en düşük fiyatlarını, stok dönüşlerini ve JSONPath/CSS sayfa farklarını yerel olarak izleyin | **Küresel Piyasalar, Ticaret ve Kripto**: Zorunlu feragatnameyle salt okunur makro, ticaret ve piyasa göstergeleri (`markets` #53) |
| **Cihaz İçi Zekâ**: `static-embed` CPU anlamsal indeksleme (`~29 MiB` önbellekli) + deterministik yapılandırılmış çıkarım | **İş İlanları ve İşe Alım**: Saf Rust ATS ayrıştırıcıları, çoklu pano tanımları, JSON-LD, LLM'siz fasetler ve `bs jobs --analyze` |
| **Yetenek (Skill) Arama**: Ajan yeteneklerini keşfedin ve kurulumunuza dokunmadan önce risklere karşı tarayın | **Web ve Kimlik Kontrolü**: Pasif `bs hunter --site` (başlıklar, TLS, DoH DNS, engelleme listeleri) + ayak izleri |
| **Canlı Dokümantasyon**: Eski tahminler yerine güncel çatı (framework), kütüphane ve dil belgelerini çekin | **Üniversiteler ve Burslar**: Dünya genelindeki okulları, bursları, giriş sınavlarını ve değişim programlarını karşılaştırın |
| **Açık Veri Setleri**: Kaynaklar arası yeniden sıralayıcı, HF lisansları ve önizleme ile sezgisel kalite kontrolleri | **Makaleler, Kitaplar ve Patentler**: arXiv, bioRxiv, medRxiv, Crossref, BibTeX/RIS ve köken kayıtları |
| **Paket Güvenliği ve Hatalar**: `bs vuln`/`cve`/`sec` (NVD 2.0, KEV, EPSS, OSV, GHSA, MITRE) + SARIF dışa aktarımı | **Haberler ve Trendler**: `quick-xml`/`feed-rs` (`bs-social::news`) ile akışlı RSS/Atom beslemeleri, takvimler ve trendler |
| **Güvenlik Tarayıcısı**: Pasif statik gizli anahtar kuralları, OWASP bağlantıları, PR fark kapısı ve önceliklendirme şemaları | **Medya, Müzik ve Ses**: Ücretsiz görseller, videolar, simgeler, parçalar, şarkı sözleri, radyo ve ses efektleri bulun |
| **Git İstihbaratı**: `bs git --anatomy`, PageRank haritaları, ADR önerileri ve `estimated_tokens_saved` makbuzları | **Reddit ve Discord**: Gerçek tartışmaları, sorun noktalarını ve aktif herkese açık sunucuları ortaya çıkarın |
| **SEO, GEO ve AEO**: Sıralama boşluklarını, yapay zekâ uyumluluk sorunlarını, anahtar kelimeleri ve erişilebilirlik düzeltmelerini tespit edin | **X ve Threads**: Mikrobloglardaki herkese açık sohbetleri, güncellemeleri ve tartışmaları takip edin |
| **Tasarım Sistemleri**: Canlı sitelerdeki renkleri, boşlukları ve token'ları kullanıma hazır spesifikasyonlara aktarın | **YouTube, TikTok ve IG**: Shorts/embed/canlı kimlikleri, `oEmbed`, altyazılar ve isteğe bağlı `--media-sidecar` |
| **Arayüz (UI) ve Temalar**: Seçkin bileşen kütüphaneleri, tema ön ayarları ve dönüşüm kalıpları arasından seçim yapın | **Seyahat, Vizeler ve Haritalar**: Resmî hükümet vize rehberlerini ve zengin yerel mekân keşfini inceleyin |
| **Yazı Tipleri ve Renkler**: Açık kaynak yazı tiplerini keşfedin, akışkan tip ölçekleri oluşturun ve erişilebilir paletleri kontrol edin | **Dosya Arama**: Yerel dosyaları `grep-searcher`, yinelenenler, meta veriler, tehditler ve AI sohbetleri için güvenle inceleyin |
| **Niyet ve Sorun Noktaları**: Duygu puanlamasıyla alıcı niyeti taşıyan tartışmaları, şikâyetleri ve karşılaştırmaları ortaya çıkarın | **Analitik ve İzleme**: `bs status --json`, `bs analytics` (`redb`), `bs hook` ve haftalık kaynak kanaryaları |

---

## Kıyaslamalar ve Doğrulanmış `v0.5.0` Verileri

Nihai LLVM PGO `bs 0.5.0` kıyaslama sayıları [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json) ve [`BENCHMARKS.md`](../../BENCHMARKS.md) dosyalarında izlenmektedir.

| Metrik | Doğrulanmış `v0.5.0` Sonucu | Ayrıntı |
| :--- | :--- | :--- |
| **Çalışma alanı ve araç zinciri** | **`14` saf güvenli Rust crate** | MSRV **`1.101`** (Rust `1.101.0`, Edition `2024`, `trim-paths = "object"`) |
| **Otomatik testler** | **`6,414` Rust (+ `53` doc) + `75` Go/Py/TS = `6,489`** | `0` başarısız, `0` yoksayıldı |
| **Güvenlik ve lisanslar** | **`0` CVE · `cargo deny` çıkış `0`** | `#![forbid(unsafe_code)]`, `96` doğrulanmış clone-ledger girdisi |
| **Veri paketleri (`ruzstd`)** | **`10` Tier-A paketi (`636,640 B`)** | `15 MiB` sınırına göre sıkıştırılmış (`%4.05`) |
| **MCP `bs_run` (200 çağrı)** | **`0.18 ms` `p50` / `0.31 ms` `p95`** | `1` araç (`53` eylem), `11.71 MiB` RSS, `0` hata |
| **Soğuk başlangıç ve ikili dosya (PGO `v0.5.0`)** | **`53.74 ms` medyan (`--version`)** | `55.86 ms` `status --json`, `44.74 MiB` (`46,909,440` B), `0.10%` 1k-req sapma |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Beast Search v0.5.0 Kıyaslama Karşılaştırması" width="100%" />
  </picture>
</p>

<!-- sanitize:comparison-start -->
### Ne Zaman Eşleştirilmeli / Nasıl Karşılaştırılır?

Yaygın açık kaynaklı ve barındırılan iş akışlarıyla tarafsız konumlandırma:

| Yaklaşım | Beast Search (`bs`) | Alternatif İş Akışı |
| :--- | :--- | :--- |
| **URL'den Markdown'a ve Tarama** | Tek yerel Rust ikili dosyası, kredi başına sıfır ücret, Docker gerekmez | Barındırılan API'ler (ör. Firecrawl) yerel çalıştırmayı yönetilen bulut kuyruklarıyla değiştirir |
| **Ajan Araması ve Atıflı Araştırma** | Sıfır anahtarlı çoklu motor araması ve 4 aşamalı atıflı araştırma özetleri | API öncelikli arama araçları (ör. Tavily, Exa, Perplexity) yönetilen dizinler ve LLM sentezi sunar |
| **Korumalı Sayfa Getirme** | Hafif TLS taklidi ve sanal alanlı (sandboxed) JS | Headless tarayıcılar (ör. Crawl4AI, Playwright) ağır istemci taraflı uygulamalar için tam Chromium çalıştırır |
| **Kendi Kendine Barındırılan Meta-Arama** | Tek ikili dosyada yerleşik motorlar ve isteğe bağlı özel SearXNG desteği | Barındırılan SearXNG, Docker üzerinden çok kullanıcılı bir web arayüzü ve eklentili Python sunucusu sağlar |
| **Kimlik Sorgulama** | Tek komutta kullanıcı adları, alan adları, teknoloji yığınları, RDAP, CT ve IOC kontrolleri | Özel araçlar (ör. Sherlock, Maigret, Findomain) tekil keşif görevlerine derinlemesine odaklanır |
| **SEO, GEO ve AEO Denetimleri** | Açık sinyalli anahtar kelime keşfi, sayfa denetimleri ve erişilebilirlik kontrolleri | Ticari paketler (ör. DataForSEO, Ahrefs) özel tıklama akışı ve geri bağlantı grafikleri ekler |
| **Ajan Yetenek Güvenliği** | Kurulum öncesi statik tarama ve kurcalama algılama sabitlemesi | Kurumsal tarayıcılar (ör. Snyk Agent Scan, SkillSpector) politika panolarıyla entegre olur |
<!-- sanitize:comparison-end -->

---

## Hızlı Kurulum ve AI Ajanınızı Bağlama

### 1. CLI Kurulumu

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

**Rust önceden derlenmiş ikili dosya (Cargo Binstall):**

```bash
cargo binstall bs-cli
```

**Python başlatıcı (sıfır Rust/Node):**

```bash
uvx --from beast-search-cli bs --version
```

**Docker (salt okunur konteyner):**

```bash
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. AI Kodlama IDE'nizi Bağlayın

Diğer MCP sunucularına dokunmadan kurulu istemcileri yapılandırmak için `bs install` (veya `bs install --dry-run`) çalıştırın. İstediğiniz zaman `bs uninstall` ile kaldırın.

<!-- sanitize:comparison-start -->
| IDE / Ajan | Kurulum |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` ardından `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (etkileşimli çoklu seçim TUI) |
<!-- sanitize:comparison-end -->

### 3. 1 Araçlı MCP Sunucusunu Çalıştırın (`bs_run`)

```bash
bs mcp                                                                            # stdio: 1 tool (bs_run, 53 actions)
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"  # Streamable HTTP /mcp
```

Her hata, hem insanların hem de AI ajanlarının bir sonraki denemede temiz biçimde toparlanması için yapılandırılmış kendi kendini onaran bir zarf (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) döndürür.

---

## Mimari

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Beast Search 14-crate saf güvenli Rust çalışma alanı mimarisi" width="100%" />
</p>

---

## Özellik Kataloğu ve Dokümantasyon

Her yetenek, **[`docs/README.md`](../../docs/README.md)** (`68` Markdown dokümanı) içinde bir rehberle birlikte gelir:

| Kategori | Rehberler | Ana İş Akışları |
| :--- | :---: | :--- |
| **Temel Web, Araştırma ve Yapılandırma** | `12` | Web arama, gizli sayfa getirme, Markdown çıkarımı, site tarama ve haritalama, toplu DAG'ler, iş akışı reçeteleri (`recipes/*.json`), derin araştırma, özel katmanlar, SDK'lar |
| **Geliştirici, Güvenlik ve Tasarım** | `11` | Canlı dokümantasyon, git mimarisi, paket denetimleri, yetenek güvenliği, Kimlik Sorgulama, SEO/GEO/AEO denetimleri, tasarım sistemleri, UI, yazı tipleri, renkler, API'ler ve ücretsiz katmanlar |
| **Veri, Piyasalar, Ticaret ve Keşif** | `31` | Alışveriş ve kuponlar, Potansiyel Müşteri Bulucu (`prospects`), hukuk araması (`legal`), Tüketici Güvenliği (`safety`), küresel piyasalar (`markets` #53), iş ilanları, girişimler, yatırımcılar, hibeler, sponsorlar, üniversiteler ve burslar, seyahat ve vizeler, makaleler, kitaplar, patentler, veri setleri, haberler, topluluklar, müzik ve SFX, medya, haritalar ve sosyal platformlar |
| **Yerel Dosyalar, MCP, Operasyonlar ve Platform** | `14` | Salt okunur dosya istihbaratı, izleme (`watch`), AI oturumları, 1 araçlı `bs_run` MCP, birleşik yetenek (`1` + `7` ref), yükleyici, kıyaslamalar, otomatik güncelleme, kabuk, [`auth`](../../docs/auth.md), [`analytics`](../../docs/analytics.md), [`hooks`](../../docs/hooks.md), [`runtime`](../../docs/runtime.md), [`monitoring`](../../docs/monitoring.md) |

---

## SDK'lar ve Paketler

| Ekosistem | Paket | En Uygun Olduğu Alan |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.5.0"` ([rehber](../../docs/sdk.md)) | Yerel tipli oluşturucular, kancalar, SSRF korumalı webhook'lar veya doğrudan crate gömme |
| **Python** | [`beast-search`](../../sdk/python/) (`pip install beast-search`) | Tipli yapay zekâ hatları ve veri iş akışları |
| **Python CLI** | [`beast-search-cli`](../../packaging/pypi-cli/) (`uvx --from beast-search-cli bs`) | SHA-256 doğrulamalı ikili dosya başlatıcı (sıfır Rust/Node gerekir) |
| **TypeScript** | [`@priaansh-gupta/beast-search-sdk`](../../sdk/ts/) (`npm install @priaansh-gupta/beast-search-sdk`) | Node.js servisleri, web uygulamaları ve ajan araç zincirleri için bağımlılıksız ESM SDK |
| **Go** | [`github.com/priaansh-gupta/beast-search/sdk/go`](https://pkg.go.dev/github.com/priaansh-gupta/beast-search/sdk/go@v0.5.0) | Yerel `bs` CLI'ını saran hafif arka uç servisleri |
| **npm CLI** | `@priaansh-gupta/beast-search` | Otomatik SHA-256 ikili dosya doğrulamasıyla anında kurulum (Rust araç zinciri gerekmez) |

---

## Güvenlik, Gizlilik ve Lisanslama

- **Bellek ve Bağımlılık Güvenliği:** Tüm `14` çalışma alanı crate'inde ve `bs-cli/src/main.rs` dosyasında `#![forbid(unsafe_code)]` (`0` `unsafe {` blok); `cargo audit` **`0` güvenlik açığı**, `cargo deny` çıkış `0` ([`SECURITY.md`](../../SECURITY.md) dosyasına bakın).
- **Hata Halinde Kapalı (Fail-Closed) Varsayılanlar:** Tüm yerel yollu MCP eylemlerinde `allow_local_roots = []` ve araç bazlı `batch` kirlenme (taint) engellemesi; `bs auth` OS anahtarlığında fail-closed davranış (açıkça `--accept-tos --allow-plaintext-auth-file` verilmedikçe `KEYRING_UNAVAILABLE`).
- **SSRF ve DNS Sabitleme:** HTTP(S) dışı şemaları, kimlik bilgilerini, `localhost`u, özel/loopback/link-local/CGNAT/ULA IPv4 ve IPv6, NAT64 ve 6to4 adreslerini reddeder; doğrulanan IP'leri sabitler ve her yönlendirmeyi yeniden kontrol eder (`MAX_REDIRECTS = 5`).
- **Çevrimdışı QuickJS-NG Sanal Alanı:** `16 MiB` yığın (heap), `256 KiB` stack, `5s` kesme; sıfır dosya sistemi, ağ, süreç veya ortam erişimi.
- **Sahtecilik Karşıtı Resmî Vize Koruması:** `bs visas`, portalları doğrulanmış resmî hükümet alan adlarıyla sınırlar ve eski sabit kodlanmış ücretlerden kaçınır.
- **Lisans:** **[`AGPL-3.0-only`](../../LICENSE)** altında yayınlanmıştır. `AGPL-3.0-only` lisansını benimseyemeyen kuruluşlar için **Ticari Çift Lisans** mevcuttur ([`CLA.md`](../../CLA.md) dosyasına bakın).

---

[Katkıda Bulunma](../../CONTRIBUTING.md) · [Davranış Kuralları](../../CODE_OF_CONDUCT.md) · [Yönetişim](../../GOVERNANCE.md) · [Bakımcılar](../../MAINTAINERS.md) · [Güvenlik Politikası](../../SECURITY.md) · [Erişilebilirlik](../../ACCESSIBILITY.md) · [Yükseltme](../../UPGRADING.md) · [SSS](../FAQ/tr.md) · [Değişiklik Günlüğü](../../CHANGELOG.md) · [CLA](../../CLA.md) · [LLM Dizini](../../llms.txt) · [Tam LLM Referansı](../../llms-full.txt)

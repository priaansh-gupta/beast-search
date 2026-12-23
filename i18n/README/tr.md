<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs) — API anahtarı gerektirmeyen Rust web arama, gizli sayfa getirme, derin araştırma, alışveriş ve kuponlar, Kimlik Sorgulama ve MCP sunucusu" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.3.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/binary-26.92%20MiB-1D1B1A.svg" alt="Binary 26.92 MiB" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 unsafe blocks" />
  <img src="https://img.shields.io/badge/MCP-43%20tools-c7964d.svg" alt="MCP 43 tools" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-62%20guides-839794.svg" alt="62 rehber" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="Lisans: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Sadece web'de arama yapmak için kredi başına API ücreti ödemeyi veya gigabaytlarca headless Chrome çalıştırmayı bırakın.**
**Tek bir 26.92 MiB Rust ikili dosyası size 32'den fazla API anahtarsız arama, araştırma, alışveriş ve istihbarat iş akışı sunar — AI Agent eklentisi, bağımsız CLI ve çok dilli SDK olarak kullanıma hazır.**

Python, Node.js, Deno, Docker veya Chromium gerekmez.

```bash
npx @priaansh-gupta/beast-search   # Hemen çalıştırın ve etkileşimli `bs install` sihirbazını başlatın
```

**[Hızlı Kurulum](#hızlı-kurulum-ve-ai-ajanınızı-bağlama)** · **[Özellikler](../../FEATURES.md)** · **[Dokümantasyon (62 Rehber)](../../docs/README.md)** · **[Kıyaslamalar](../../BENCHMARKS.md)** · **[SSS](../../FAQ.md)** · **[SDK'lar](#sdkler-ve-paketler)** · **[Güvenlik ve Lisans](#güvenlik-gizlilik-ve-lisanslama)**

---

## Özellik Matrisi

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Beast Search 32 kartlık özellik matrisi (solda 16, sağda 16)" width="100%" />
</p>

| Temel Web, Yapay Zekâ, Geliştirme ve Tasarım | Ekosistemler, Keşif ve Günlük Yaşam |
| :--- | :--- |
| **Web Arama** — Sıfır API anahtarıyla birden fazla arama motorunda temiz, sıralı sonuçlar | **Girişimler, Yatırımcılar ve Hibeler** — Yeni lansmanları, aktif fonlamaları, yatırımcı kayıtlarını ve geri ödemesiz hibeleri izleyin |
| **Gizli Sayfa Getirme (Stealth Fetch)** — Şişkin tarayıcı belleği olmadan modern, korumalı web sayfalarını temiz biçimde okuyun | **Etkinlikler, Tedarikçiler ve Sponsorlar** — Mekânları, yerel tedarikçileri, açık toplulukları ve geçmiş etkinlik sponsorlarını bulun |
| **Akıllı Çıkarım** — Karmaşık sayfaları, PDF'leri, belgeleri ve tabloları net, okunabilir Markdown'a dönüştürün | **Alışveriş ve Kuponlar** — Ürünleri dünya çapında karşılaştırın, döviz uyarlamalı fiyatları kontrol edin ve güvenilir fırsatları bulun |
| **Site Tarama ve Haritalama** — Bir sitenin tüm yapısını, site haritalarını ve önemli sayfalarını saniyeler içinde keşfedin | **API'ler ve Ücretsiz Katmanlar** — Derlenmiş açık API'lere göz atın ve her proje için sıfır maliyetli bir başlangıç yığını oluşturun |
| **Derin Araştırma** — Doğrulanmış kaynaklardan ve güncel sonuçlardan oluşturulan yapılandırılmış, atıflı özetler alın | **Özelleştirilebilirlik** — Yerleşik varsayılanları riske atmadan kendi akışlarınızı, dizinlerinizi ve tercihlerinizi ekleyin |
| **Toplu İş Akışları** — Çok aşamalı araştırmaların tek seferde çalışması için onlarca adımı birbirine zincirleyin | **İş İlanları** — Akıllı rol eşleştirmesiyle doğrulanmış işverenleri, canlı akışları ve bölgesel panoları arayın |
| **Görü, OCR ve Gömme (Embeddings)**\* — Görüntüleri okuyan ve AI token tasarrufu sağlayan isteğe bağlı yerel eklentiler | **Kimlik Sorgulama** — Herkese açık kullanıcı adlarını, alan adlarını, teknoloji yığınlarını ve çevrimiçi ayak izlerini tek seferde kontrol edin |
| **Yetenek (Skill) Arama** — Ajan yeteneklerini keşfedin ve kurulumunuza dokunmadan önce risklere karşı tarayın | **Üniversiteler ve Burslar** — Dünya genelindeki okulları, bursları, giriş sınavlarını ve değişim programlarını karşılaştırın |
| **Canlı Dokümantasyon** — Eski tahminler yerine güncel çatı (framework), kütüphane ve dil belgelerini çekin | **Makaleler, Kitaplar ve Patentler** — Yasal açık erişimli makaleleri, kamu malı kitapları ve küresel patentleri arayın |
| **Açık Veri Setleri** — Araştırma, analitik ve makine öğrenimi için temiz açık veri setlerini bulun | **Haberler ve Trendler** — Küresel ve yerel haberleri, ekonomik takvimleri ve yükselen topluluk konularını takip edin |
| **Paketler ve Güvenlik** — Bağımlılıkları denetleyin, bilinen güvenlik açıklarını yakalayın ve güvenli yükseltmeler planlayın | **Medya, Müzik ve Ses** — Ücretsiz görseller, videolar, simgeler, parçalar, şarkı sözleri, radyo ve ses efektleri bulun |
| **Git İstihbaratı** — Mimari haritalar ve değişiklik analizleriyle yabancı depoları hızla anlayın | **Reddit ve Discord** — Gerçek tartışmaları, sorun noktalarını ve aktif herkese açık sunucuları ortaya çıkarın |
| **SEO, GEO ve AEO** — Sıralama boşluklarını, yapay zekâ uyumluluk sorunlarını, anahtar kelimeleri ve erişilebilirlik düzeltmelerini tespit edin | **X ve Threads** — Mikrobloglardaki herkese açık sohbetleri, güncellemeleri ve tartışmaları takip edin |
| **Tasarım Sistemleri** — Canlı sitelerdeki renkleri, boşlukları ve token'ları kullanıma hazır spesifikasyonlara aktarın | **YouTube, IG ve Facebook** — Videoları, altyazıları, transkriptleri ve herkese açık içerik üretici profillerini arayın |
| **Arayüz (UI) ve Temalar** — Seçkin bileşen kütüphaneleri, tema ön ayarları ve dönüşüm kalıpları arasından seçim yapın | **Seyahat, Vizeler ve Haritalar** — Resmî hükümet vize rehberlerini ve zengin yerel mekân keşfini inceleyin |
| **Yazı Tipleri ve Renkler** — Açık kaynak yazı tiplerini keşfedin, akışkan tip ölçekleri oluşturun ve erişilebilir paletleri kontrol edin | **Dosya Arama** — Yerel dosyaları yinelenenler, meta veriler, tehditler ve geçmiş AI sohbetleri için güvenle inceleyin |

*\*İsteğe bağlı **Görü, OCR ve Gömme** kancaları varsayılan olarak kapalıdır, paketlenmiş model ağırlığı içermez ve yapılandırılmadığında sorunsuz biçimde geri çekilir.*

---

## Kıyaslamalar

Aşağıdaki tüm sayılar doğrulanmış **`v0.3.0`** sürüm derlemesine aittir. 61 sitelik tam döküm ve yeniden üretilebilir komutlar: [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Metrik | Doğrulanmış `v0.3.0` Sonucu | Ayrıntı |
| :--- | :--- | :--- |
| **İkili dosya boyutu** | **`26.916 MiB`** (`28,223,488` B) | Sadeleştirilmiş tek çalıştırılabilir dosya (`bs 0.2.0`) |
| **Sıcak başlangıç** | **`61.28 ms`** medyan | 3 sıcak çalıştırma (`59.64`–`90.36 ms`) |
| **Canlı arama (30 sorgu)** | **`29 / 30` (`%96.67`)** | `0.7565 s` med, `1.3159 s` p95, `20.57 MiB` RSS |
| **Bot korumalı getirme (61 site)** | **`44 / 61` (`%72.13`)** | `1.4579 s` med, `5.1848 s` p95, `41.42 MiB` RSS |
| **HTML ayrıştırma (`bs_5000`)** | **`1.0099 ms`** ort. | `37.70 ms` Python temel çizgisinden **`37.3×`** daha hızlı |
| **MCP `discover` (2 araç)** | **`1,022` RPC karakter** | `~235` token (tam kataloğa göre **`-%96.5`**) |
| **MCP `lean` (2 araç)** | **`1,033` RPC karakter** | `~247` token (varsayılan hafif mod) |
| **MCP `full --compact-schemas` (43)** | **`13,598` araç JSON karakter** | `~3,400` token (tam kataloğa göre `-%49.6`) |
| **MCP `full` (43 araç)** | **`26,993` araç JSON karakter** | `~6,748` token (temel çizgi) |
| **Testler ve güvenlik** | **`710` geçti / `0` başarısız / `0` yoksayıldı** | `0` `unsafe` blok, `0` bilinen CVE |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Beast Search v0.3.0 Kıyaslama Karşılaştırması" width="100%" />
  </picture>
</p>

### Nasıl Karşılaştırılır?

Yaygın açık kaynaklı ve barındırılan iş akışlarıyla tarafsız konumlandırma:

| Yaklaşım | Beast Search (`bs`) | Alternatif İş Akışı |
| :--- | :--- | :--- |
| **URL'den Markdown'a ve Tarama** | Tek yerel Rust ikili dosyası, kredi başına sıfır ücret, Docker gerekmez | Barındırılan API'ler (ör. Firecrawl) yerel çalıştırmayı yönetilen bulut kuyruklarıyla değiştirir |
| **Ajan Araması ve Atıflı Araştırma** | Sıfır anahtarlı çoklu motor araması ve 4 aşamalı atıflı araştırma özetleri | API öncelikli arama araçları (ör. Tavily, Exa, Perplexity) yönetilen dizinler ve LLM sentezi sunar |
| **Korumalı Sayfa Getirme** | Hafif TLS taklidi ve sanal alanlı (sandboxed) JS (`41.42 MiB` Tepe RSS) | Headless tarayıcılar (ör. Crawl4AI, Playwright) ağır istemci taraflı uygulamalar için tam Chromium çalıştırır |
| **Kendi Kendine Barındırılan Meta-Arama** | Tek ikili dosyada yerleşik motorlar ve isteğe bağlı özel SearXNG desteği | Barındırılan SearXNG, Docker üzerinden çok kullanıcılı bir web arayüzü ve eklentili Python sunucusu sağlar |
| **Kimlik Sorgulama** | Tek komutta kullanıcı adları, alan adları, teknoloji yığınları, RDAP, CT ve IOC kontrolleri | Özel araçlar (ör. Sherlock, Maigret, Findomain) tekil keşif görevlerine derinlemesine odaklanır |
| **SEO, GEO ve AEO Denetimleri** | Açık sinyalli anahtar kelime keşfi, sayfa denetimleri ve erişilebilirlik kontrolleri | Ticari paketler (ör. DataForSEO, Ahrefs) özel tıklama akışı ve geri bağlantı grafikleri ekler |
| **Ajan Yetenek Güvenliği** | Kurulum öncesi statik tarama ve kurcalama algılama sabitlemesi | Kurumsal tarayıcılar (ör. Snyk Agent Scan, SkillSpector) politika panolarıyla entegre olur |

---

## Hızlı Kurulum ve AI Ajanınızı Bağlama

### 1. CLI Kurulumu

```bash
# npx ile hemen çalıştırın (Node.js >= 18) veya genel olarak kurun
npm install -g @priaansh-gupta/beast-search
bs install

# Veya crates.io'dan kurun (Rust 1.98+)
cargo install bs-cli
bs install

# Veya minimal salt okunur konteyneri çalıştırın
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. AI Kodlama IDE'nizi Bağlayın

Diğer MCP sunucularına dokunmadan kurulu istemcileri yapılandırmak için `bs install` (veya `bs install --dry-run`) çalıştırın. İstediğiniz zaman `bs uninstall` ile kaldırın.

| IDE / Ajan | Kurulum |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` ardından `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (etkileşimli çoklu seçim TUI) |

### 3. MCP Modunuzu Seçin

```bash
bs mcp --mode lean                         # Varsayılan: search + fetch (2 araç)
bs mcp --mode discover                     # Tüm 43 araç için meta-yönlendirici (2 araç, -%96.5 karakter)
bs mcp --mode full --compact-schemas       # Sıkıştırılmış tüm 43 araç (-%49.6 karakter)
bs mcp --mode full                         # Tam 43 araç kataloğu
bs mcp --mode custom --tools search,fetch,research,git
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

Her hata, hem insanların hem de AI ajanlarının bir sonraki denemede temiz biçimde toparlanması için yapılandırılmış kendi kendini onaran bir zarf (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) döndürür.

---

## Mimari

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Beast Search 14-crate Rust çalışma alanı mimarisi" width="100%" />
</p>

---

## Özellik Kataloğu ve Dokümantasyon

Her yetenek, **[`docs/README.md`](../../docs/README.md)** (`62` rehber) içinde kendi **Pazarlama Özeti**, **Teknik Referans**, **Mermaid mimari diyagramı** ve kopyala-yapıştır CLI/MCP örnekleriyle birlikte gelir:

| Kategori | Rehberler | Ana İş Akışları |
| :--- | :---: | :--- |
| **Temel Web, Araştırma ve Yapılandırma** | `12` | Web arama, gizli sayfa getirme, Markdown çıkarımı, site tarama ve haritalama, toplu DAG'ler, iş akışı reçeteleri (`recipes/*.json`), derin araştırma, özel katmanlar, SDK'lar |
| **Geliştirici, Güvenlik ve Tasarım** | `11` | Canlı dokümantasyon, git mimarisi, paket denetimleri, yetenek güvenliği, Kimlik Sorgulama, SEO/GEO/AEO denetimleri, tasarım sistemleri, UI, yazı tipleri, renkler, API'ler ve ücretsiz katmanlar |
| **Veri, Ticaret ve Keşif** | `30` | Alışveriş ve kuponlar, halka açık potansiyel müşteriler (`prospects`), hukuk araması (`legal`), geri çağırma ve gıda güvenliği (`safety`), etkinlik hesaplayıcıları (`events-calc`), iş ilanları, girişimler, yatırımcılar, hibeler, sponsorlar, üniversiteler ve burslar, seyahat ve vizeler, makaleler, kitaplar, patentler, veri setleri, haberler, topluluklar, müzik ve SFX, medya, haritalar ve sosyal platformlar |
| **Yerel Dosyalar, MCP ve Operasyonlar** | `9` | Salt okunur dosya istihbaratı, fiyat ve sayfa değişikliği izleme (`watch`), AI oturum geçmişi, MCP sunucu modları, ajan yetenekleri, yükleyici, kıyaslamalar, otomatik güncelleme, etkileşimli kabuk |

---

## SDK'lar ve Paketler

Beast Search'ü doğrudan kendi uygulamalarınıza, ajanlarınıza veya CI hatlarınıza gömün — aynı ikili dosya, tipli istemciler, sıfır satıcı bağımlılığı:

| Ekosistem | Paket | En Uygun Olduğu Alan |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.3.0"` ([rehber](../../docs/sdk.md)) | Yerel tipli oluşturucular, kancalar, SSRF korumalı webhook'lar veya doğrudan crate gömme |
| **Python** | [`sdk/python/`](../../sdk/python/) (`beast-search`) | Yapay zekâ hatları, veri iş akışları ve isteğe bağlı yerel sidecar yapılandırması |
| **TypeScript** | [`sdk/ts/`](../../sdk/ts/) (`@priaansh-gupta/beast-search-sdk`) | Node.js servisleri, web uygulamaları ve ajan araç zincirleri (ESM ve CJS) |
| **Go** | [`sdk/go/`](../../sdk/go/) | Yerel `bs` CLI'ını saran hafif arka uç servisleri |
| **npm CLI** | `@priaansh-gupta/beast-search` | Otomatik SHA-256 ikili dosya doğrulamasıyla anında kurulum (Rust araç zinciri gerekmez) |

---

## Güvenlik, Gizlilik ve Lisanslama

- **Bellek ve Bağımlılık Güvenliği:** Tüm 14 çalışma alanı crate'inde ve `bs-cli/src/main.rs` dosyasında `#![forbid(unsafe_code)]` (`0` `unsafe {` blok); `cargo-audit` **`0` CVE** bildirir (geçişli bakımsız uyarı notu için [`SECURITY.md`](../../SECURITY.md) dosyasına bakın).
- **SSRF ve DNS Sabitleme:** HTTP(S) dışı şemaları, kimlik bilgilerini, `localhost`u, özel/loopback/link-local/CGNAT/ULA IPv4 ve IPv6, NAT64 ve 6to4 adreslerini reddeder; doğrulanan IP'leri sabitler ve her yönlendirmeyi yeniden kontrol eder (`MAX_REDIRECTS = 5`).
- **Çevrimdışı QuickJS-NG Sanal Alanı:** `16 MiB` yığın (heap), `256 KiB` stack, `5s` kesme; sıfır dosya sistemi, ağ, süreç veya ortam erişimi.
- **Sahtecilik Karşıtı Resmî Vize Koruması:** `bs visas`, portalları doğrulanmış resmî hükümet alan adlarıyla sınırlar ve eski sabit kodlanmış ücretlerden kaçınır.
- **Salt Okunur `bs local`:** `allow_local_roots` açıkça yapılandırılmadığı sürece MCP'de varsayılan olarak kapalıdır; `.git`, `.ssh`, `.env*` ve kimlik bilgisi dosyalarını engeller.
- **İsteğe Bağlı Sosyal BYOK:** Gizli anahtarlar `Debug` günlüklerinde sansürlenir, ayarlanmamış `${...}` şablonları anonim moda geri döner ve kişisel tarayıcı profilleri asla okunmaz veya otomatikleştirilmez.
- **Lisans:** **[`AGPL-3.0-only`](../../LICENSE)** altında yayınlanmıştır. `AGPL-3.0-only` lisansını benimseyemeyen kuruluşlar için **Ticari Çift Lisans** mevcuttur ([`CLA.md`](../../CLA.md) dosyasına bakın). Üçüncü taraf `CC BY 4.0` veri atıfları [`NOTICE`](../../NOTICE) dosyasındadır.

---

[Katkıda Bulunma](../../CONTRIBUTING.md) · [Davranış Kuralları](../../CODE_OF_CONDUCT.md) · [Güvenlik Politikası](../../SECURITY.md) · [Erişilebilirlik](../../ACCESSIBILITY.md) · [SSS](../../FAQ.md) · [Değişiklik Günlüğü](../../CHANGELOG.md) · [CLA](../../CLA.md) · [LLM Dizini](../../llms.txt) · [Tam LLM Referansı](../../llms-full.txt)

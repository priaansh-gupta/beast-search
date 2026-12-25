# Beast Search (`bs`) Sıkça Sorulan Sorular

Beast Search (`bs`) `v0.4.0` kullanan geliştiriciler, ekipler ve AI ajanları için doğrudan, yanıt odaklı başvuru rehberi.

Geri dön: [README.md](../../README.md) · [Dokümantasyon Dizini](../../docs/README.md) · [Özellikler](../../FEATURES.md) · [Kıyaslamalar](../../BENCHMARKS.md) · [Kurulum](../../INSTALLATION.md)

---

## 1. Kurulum ve Çalışma Zamanı

### Beast Search (`bs`) aracını `npx`, `npm`, `cargo` veya Docker ile nasıl kurarım?

Hemen başlatmak ve etkileşimli `bs install` sihirbazını açmak için `npx @priaansh-gupta/beast-search` (Node.js 18+) çalıştırın. Ayrıca `npm install -g @priaansh-gupta/beast-search` ile genel olarak kurabilir, `cargo install bs-cli` (Rust 1.98+) ile kaynaktan derleyebilir, GitHub Releases sayfasından statik arşiv indirebilir veya `ghcr.io/priaansh-gupta/beast-search:latest` imajını çalıştırabilirsiniz. Bkz. [INSTALLATION.md](../../INSTALLATION.md).

### `bs` çalışma zamanında Python, Node.js, Deno, Docker veya Chromium gerektirir mi?

Hayır. Derlenen `bs` ikili dosyası bağımsızdır; Python, Node.js, Deno, Docker veya headless Chromium olmadan çalışır. Bir tarayıcı filosu başlatmak yerine BoringSSL TLS taklidi ve yalıtılmış çevrimdışı QuickJS-NG sanal alanı kullanır.

### `bs` sürüm ikili dosyasının boyutu nedir ve sıcak başlangıç ne kadar hızlıdır?

Sadeleştirilmiş Fat-LTO `bs.exe` (`v0.4.0`) sürüm ikili dosyası `27.774 MiB` (`29,123,072` bayt) boyutundadır ve `93.57 ms` medyan sıcak başlangıç süresine sahiptir (`bs --version`, `86.45`–`130.43 ms` arasında 5 sıcak çalıştırma).

### `bs install` hangi AI kodlama IDE'lerini ve MCP istemcilerini otomatik olarak yapılandırır?

`bs install`, Google Antigravity, Claude Code, Claude Desktop, OpenAI Codex CLI, Cursor, OpenCode, VS Code Copilot, Gemini CLI, Windsurf, Cline ve Zed dahil kurulu istemcileri algılar ve yapılandırır. Yalnızca makinenizde algılanan istemcileri listeler.

### `bs install --dry-run` ile IDE yapılandırma değişikliklerini nasıl önizlerim?

Hiçbir dosya yazmadan eklenecek veya güncellenecek tam MCP yapılandırma girdilerini yazdırmak için `bs install --dry-run` (veya `bs install-mcp --dry-run`) çalıştırın. Farkı inceledikten sonra uygulamak için `bs install` çalıştırın.

### Diğer MCP sunucularını değiştirmeden `bs` aracını nasıl kaldırırım?

`bs uninstall` (takma ad `bs uninstall-mcp`) çalıştırın. Diğer tüm MCP sunucularını ve yorumları bozmadan yalnızca her istemcinin yapılandırma dosyasındaki `beast-search` girdisini cerrahi biçimde kaldırır.

### `bs mcp` için minimal salt okunur GHCR konteynerini nasıl çalıştırırım?

`docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp` çalıştırın. Tüm 45 araçta aşamalı keşif için sonuna `--mode discover` ekleyin.

### `bs update --check` ile güncellemeleri nasıl doğrular ve kurarım?

İkili dosyanızı değiştirmeden en son GitHub Release etiketini ve sağlama toplamlarını incelemek için `bs update --check` çalıştırın. İkili dosyayı doğrulanmış bir sürüm derlemesiyle indirip değiştirmek için `bs update` çalıştırın.

---

## 2. Sıfır Anahtar Sözü ve İsteğe Bağlı BYOK

### Hangi Beast Search komutları sıfır API anahtarıyla tamamen ücretsiz çalışır?

Temel web meta-arama, gizli sayfa getirme, çıkarım, tarama, haritalama, 4 aşamalı derin araştırma, `Alışveriş ve Kuponlar` (`bs shop`, `bs deals`), yetenek güvenlik taraması, `jobs`, `Kimlik Sorgulama` (`bs hunter`/`bs osint`), geliştirici dokümantasyonu, paket güvenlik danışma taramaları, `Makaleler, Kitaplar ve Patentler` (yasal açık erişim), veri setleri, `Üniversiteler ve Burslar`, `Seyahat, Vizeler ve Haritalar`, `Girişimler, Yatırımcılar ve Hibeler`, `Etkinlikler, Tedarikçiler ve Sponsorlar`, 258 haber akışı, sıfır anahtarlı `Medya, Müzik ve Ses`, `Yazı Tipleri ve Renkler`, tasarım spesifikasyonları, `SEO`/`GEO`/`AEO`/`a11y` denetimleri ve salt okunur yerel dosya istihbaratı tamamen sıfır API anahtarıyla çalışır.

### İsteğe bağlı BYOK token'ları ne zaman gerekir ve temel arama için zorunlu mudur?

İsteğe bağlı Kendi Anahtarını Getir (BYOK) token'ları temel arama veya sayfa getirme için hiçbir zaman zorunlu değildir. Yalnızca katı sosyal platformlarda (X, LinkedIn, Instagram, TikTok, Reddit OAuth) daha derin kimlik doğrulamalı kapsam veya isteğe bağlı ticari medya sağlayıcıları (Unsplash, Pexels, Pixabay, Freesound, Tenor, Giphy, Sketchfab) için gerekir.

### İsteğe bağlı sosyal ve medya anahtarlarını sohbete yapıştırmadan nasıl güvenle iletirim?

İsteğe bağlı anahtarları (`required: false`) ana uygulama destekli maskelenmiş alanlar (`mcpb/manifest.json` `user_config`, `.claude-plugin/plugin.json` `userConfig`, `.cursor-plugin/plugin.json` `variables`) veya yerel ortam değişkenleri aracılığıyla yapılandırın. API anahtarlarını, çerezleri veya OTP'leri asla LLM sohbetine yapıştırmayın.

### MCP yapılandırmasında isteğe bağlı bir `${VAR}` şablon token'ı ayarlanmamışsa ne olur?

Ayarlanmamış veya genişletilmemiş `${...}` şablon dizeleri yok sayılır ve temiz biçimde atlanır. Beast Search bozuk başlık göndermek veya başlangıçta çökmek yerine otomatik olarak anonim/sıfır anahtar moduna geri döner.

### `bs` hata ayıklama günlüklerinde gizli anahtarları ve çerezleri sansürler mi?

Evet. Tüm token, API anahtarı ve çerez değerleri `Debug` uygulamalarında ve yapılandırılmış tanılama günlüklerinde `[REDACTED]` olarak sansürlenir.

### `bs` kişisel tarayıcı profilimi okur, değiştirir veya otomatikleştirir mi?

Hayır. Beast Search asla tarayıcı çerez depolarını okumaz, kullanıcı profillerini değiştirmez veya kişisel masaüstü tarayıcılarını yönetmez. Oturum çerezleri yalnızca `--cookie-file` veya açık ortam değişkenleriyle isteğe bağlı olarak kabul edilir.

### Özel `sources/` katmanları ve OPML 2.0 içe aktarımları sıfır anahtarlı akışları nasıl genişletir?

Beast Search, yeniden derleme gerektirmeden özel kayıt defterleri, RSS akışları, iş panoları ve yatırımcı/topluluk dizinleri eklemek için **14 hata korumalı `sources/` katmanını** ve `bs news` içinde **OPML 2.0** içe aktarmayı destekler. Geçersiz katman girdileri güvenli uyarı verir ve yerleşik kaynakları bozmaz. Bkz. [docs/sources.md](../../docs/sources.md).

---

## 3. MCP Modları, Bağlam Bütçeleri ve `ErrorEnvelope`

### `lean`, `discover`, `full` ve `custom` MCP modları arasındaki fark nedir?

- `--mode lean` *(varsayılan)*: ultra düşük bağlam yükü için `search` ve `fetch` araçlarını sunar.
- `--mode discover`: tüm **45** araç üzerinde dinamik meta-yönlendirici olarak `search_tools` ve `call_tool` araçlarını sunar.
- `--mode full`: tüm **45** aracı doğrudan sunar (açıklamaları kısaltmak için `--compact-schemas` ekleyin).
- `--mode custom --tools <list>`: yalnızca ihtiyacınız olan virgülle ayrılmış izin listesini (veya `config.toml` içindeki `enabled_tools`) sunar.

### `discover` modu `full` moduna kıyasla kaç araç ve karakter kullanır?

`discover`, `1,022` RPC karakteri (`941` araç JSON, `~235` token) kullanan `2` araç sunar — `full` moduna (`43` araç, `25,680` RPC karakter, `25,599` araç JSON, `~6,400` token) kıyasla **`-%96.3`** azalma. `lean` ise `2` araç ve `1,033` RPC karakteri (`989` araç JSON, `~247` token) kullanır ve `1,100` karakter sınırının altında kalır.

### `discover` modu ilk turda (Turn 0) MCP araç şişmesini nasıl önler?

Her sohbet istemine 43 ayrıntılı JSON şeması eklemek yerine `discover` yalnızca `search_tools` ve `call_tool` araçlarını duyurur. Ajan ilgili araçları ihtiyaç anında arar, yalnızca gerekli şemayı çeker ve hemen çağırır.

### `bs mcp --mode full --compact-schemas` komutunu ne zaman kullanmalıyım?

İstemciniz bir meta-yönlendiriciyi kolayca çağıramıyorsa ve tüm 43 aracın yarı token maliyetiyle hemen görünür olmasını istiyorsanız `--mode full --compact-schemas` kullanın. Tam ayrıntılı şemalara göre **`-%49.7`** azalmayla `12,952` RPC karakteri (`12,871` araç JSON, `~3,218` token) kullanır.

### `--mode custom` ile yalnızca belirli MCP araçlarını nasıl etkinleştiririm?

CLI'da `--mode custom --tools search,fetch,docs,pkg,research` verin veya `config.toml` içinde `mcp_mode = "custom"` ve `enabled_tools = [...]` ayarlayın. Bu, ekiplere en az ayrıcalık ilkesiyle sıkı kontrol sağlar (`Özelleştirilebilirlik`).

### `bs mcp` sunucusunu Bearer kimlik doğrulaması ve `Host`/`Origin` korumalarıyla Streamable HTTP üzerinden nasıl çalıştırırım?

`BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080` çalıştırın. `/mcp` uç noktası `1 MiB` istek gövdesi sınırı, kayan pencere hız sınırlayıcı (IP başına `60` saniyede `120` istek), DNS-rebinding `Host`/`Origin` kontrolleri ve loopback dışı bağlantılarda Bearer kimlik doğrulaması uygular.

### Bir MCP yanıtı bağlam sınırını aştığında ne olur?

Aşırı büyük araç çıktıları yerinde sıkıştırılır ve yerel bir taşma (spill) dosyasına kaydedilir (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`). Yanıt, hiçbir bilginin sessizce kaybolmaması için bir kesme ipucu (`[Truncated — Full output saved: <path>]`) içerir.

### `ErrorEnvelope` nedir ve ajanlar `isError: true` durumundan nasıl kendini onarır?

Bir araç başarısız olduğunda `bs mcp`, kendini onaran `ErrorEnvelope` biçiminde `structuredContent` ile birlikte `isError: true` döndürür. Ajanlar karmaşık yığın izleri yerine tek denemede toparlanmak için makine tarafından okunabilir tanılar (`blocked_captcha`, `rate_limited`, `upstream_timeout`, `not_found`, `network_error`, `invalid_query`) alır.

### Otomatik yeniden denemeleri hangi `ErrorEnvelope` alanları yönlendirir?

Her `ErrorEnvelope`, `code`, `message`, `retryable`, `did_you_mean`, `retry_example` ve `hint` alanlarını içerir. Ajanlar `retryable` değerini kontrol edebilir, `did_you_mean` önerisini kullanabilir veya sözdizimi tahmin etmeden tam `retry_example` komutunu çalıştırabilir.

### `--text-only`, `--max-chars`, `--budget-tokens` ve `--wrap-untrusted` nasıl token tasarrufu sağlar?

Bu genel bayraklar LLM bağlamını kısa ve güvenli tutmak için her CLI komutunda ve MCP çağrısında çalışır. `--text-only` biçimlendirme yükünü temizler, `--max-chars <N>` ve `--budget-tokens <N>` UTF-8 ve kod bloğu güvenli kesme yapar, `--wrap-untrusted` ise prompt enjeksiyonunu etkisiz kılmak için haricî metni sınır etiketleriyle sarar.

---

## 4. Web Arama ve Bot Korumalı Getirme

### `bs search` hangi arama motorlarını birleştirir ve RRF (`k=60`) sonuçları nasıl sıralar?

`bs search` eşzamanlı olarak DuckDuckGo (ayrıca Lite yedeği), Bing, Yahoo, Startpage, Mojeek ve Wikipedia'ya, ayrıca isteğe bağlı `BS_SEARXNG_URL` örneğine sorgu gönderir. Sonuçlar yinelenenlerden arındırılır, izleyiciler temizlenir, `site:` sorguları için sıkı biçimde filtrelenir ve Reciprocal Rank Fusion (`k=60`) ile birleştirilir.

### `bs bench --search` içinde canlı web arama doğruluğu nedir?

Doğrulanmış `v0.4.0` canlı `bs bench --search` çalıştırmasında Beast Search **`29 / 30` (`%96.67`)** sorguyu `0.7565 s` medyan gecikme, `1.3159 s` p95 ve `20.57 MiB` RSS ile geçti. Tek kaçan sorgu `arch linux wiki` oldu (beklenen `archlinux.org`; birkaç motor bekleme süresindeyken `bing`/`wikipedia`/`yahoo` geçici hata döndürdü ve `ddg_instant`/`wiby` `en.wikipedia.org/wiki/Arch_Linux` döndürdü).

### Kendi barındırdığım SearXNG örneğini `BS_SEARXNG_URL` ile `bs` içine bağlayabilir miyim?

Evet. Meta-arama birleştirmesi sırasında yerleşik motorların yanında SearXNG'yi de dahil etmek için `BS_SEARXNG_URL=http://127.0.0.1:8888` ayarlayın. Boş bırakırsanız Docker kurulumu gerekmez.

### `bs fetch` headless Chromium olmadan TLS/HTTP2 parmak izini nasıl yönetir?

`bs fetch`, isteklerin doğrudan Rust'tan tutarlı modern tarayıcı TLS el sıkışmaları, şifre takımları ve ALPN/başlık sıralaması sunması için BoringSSL TLS/HTTP2 istemci kimliklerini (`--preset`) kullanır. Chromium'un sekme başına yüzlerce megabaytlık bellek yükünden kaçınır.

### `bs bench --bots` testini hangi bot koruma sağlayıcıları geçer ve ölçülen oranlar nelerdir?

Doğrulanmış `v0.4.0` çalıştırması **`44 / 61` (`%72.13`)** siteyi `1.4579 s` medyan gecikme, `5.1848 s` p95 ve `41.42 MiB` RSS ile geçti. Dağılım: Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, In-house `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`.

### `bs fetch` Anubis PoW veya hafif JS meydan okumalarını çevrimdışı nasıl çözer?

`bs-challenge`, Anubis tarzı meydan okumalar için yerel saf Rust SHA-256 Proof-of-Work çözücüsü (`pow_challenge.rs`) ve hafif ara JS meydan okumaları için gömülü çevrimdışı QuickJS-NG çalışma zamanı içerir. Haricî tarayıcı veya ağ geri çağrısı gerekmez.

### Çevrimdışı QuickJS-NG sanal alanının güvenlik sınırları nelerdir?

Güvenilmeyen meydan okuma JavaScript'i, `16 MiB` yığın, `256 KiB` stack ve `5 s` kesme zaman aşımıyla sınırlı yalıtılmış bir çevrimdışı QuickJS-NG sanal alanında çalışır. Dosya sistemi erişimi, ağ erişimi ve ana bilgisayar süreç çalıştırma yetkisi sıfırdır.

### `bs fetch --preset` temiz Markdown, metin veya `@eN` referanslarını nasıl çıkarır?

`bs fetch` Markdown yanıtlarını müzakere eder, hızlı saf Rust HTML ayrıştırması çalıştırır (`bs_5000` kıyaslaması: `1.1084 ms` ort., `37.70 ms` Python'dan `34.0×` daha hızlı), CSS seçici budamayı destekler ve sonraki ajan eylemleri için `@eN` öğe referansları üretebilir.

### `bs crawl` (`redb` taşma) ve `bs map` (`/llms.txt`, site haritaları) kontrolden çıkan taramaları nasıl önler?

`bs crawl`, büyük sitelerde bellek kullanımını sabit tutmak için sınırını `redb` disk taşması, `AutoThrottle` ve RFC 9309 `robots.txt` uyumluluğuyla kısıtlar. `bs map`, kör özyineleme olmadan `/llms.txt`, `/robots.txt` ve XML site haritaları üzerinden URL'leri temiz biçimde keşfeder.

### `bs` SSRF korumasını, DNS sabitlemesini ve yönlendirme doğrulamasını nasıl uygular?

Her giden istek URL'leri HTTP(S) dışı şemalara, gömülü kimlik bilgilerine, `localhost`a, özel/loopback/link-local/CGNAT/ULA IPv4 ve IPv6, NAT64 ve 6to4 adreslerine karşı doğrular. Soketler DNS rebinding saldırısını önlemek için doğrulanan IP'yi sabitler ve her yönlendirme adımını yeniden doğrular (`MAX_REDIRECTS = 5`).

---

## 5. Derin Araştırma ve 4 Aşamalı Yönlendirici

### `bs research` bir LLM API'si çağırmadan 4 aşamalı derin araştırmayı nasıl çalıştırır?

`bs research` belirlenimci saf Rust 4 aşamalı yönlendirici çalıştırır: (1) niyet sınıflandırması ve sorgu planlaması, (2) eşzamanlı çok kaynaklı arama ve getirme, (3) yinelenenleri kaldırma, sıralama ve 2 adımlı bağlantı genişletme ve (4) satır içi `[1]..[N]` atıflarla kanıt sentezi. Ücretli LLM anahtarı gerekmez.

### `ResearchIntent` ve `FreshnessWindow` (`24h..5y` güncellik azalması) nedir?

`ResearchIntent` sorguları (ör. haber, teknik, karşılaştırma, zamansız) sınıflandırarak sıralamayı otomatik uyarlar. `FreshnessWindow` ise `24h` ile `5y` arasında bir zaman azalma eğrisi uygular; böylece son dakika sorguları güncel kaynakları öne çıkarırken temel konular yetkin başvuruları korur.

### `score_with_confidence` RRF, doğrulama ve alan adı otoritesini nasıl birleştirir?

Puanlama; Reciprocal Rank Fusion (`k=60`), çapraz kaynak doğrulama bonusları (bağımsız alan adlarınca doğrulanan iddialar), BM25F + `q-log` sözcüksel ilgililik ve alan adı otoritesi önsel puanlarını şeffaf bir güven skorunda birleştirir.

### Kanıt zayıf veya çelişkili olduğunda `FallbackMeta` ne bildirir?

Birincil kaynaklar az sonuç, hız sınırı veya çelişkili iddialar döndürdüğünde `FallbackMeta`, hangi yedeklerin çalıştığını ve güvenin nerede düştüğünü açıkça kaydeder. Ajanlar sessiz boşluklar yerine dürüst kaynak bilgisi alır.

### 2 adımlı genişletme satır içi `[1]..[N]` atıflarını nasıl üretir?

Aşama 1–2 başlangıç sonuçlarını aldıktan sonra `bs research` yüksek sinyalli dış bağlantıları takip eder (2 adımlı genişletme), destekleyici pasajları doğrular ve doğrudan kaynak URL'leriyle eşleşen numaralı atıflar (`[1]..[N]`) üretir.

### `bs research` çelişkili kaynakları ve yinelenen URL'leri nasıl yönetir?

Yakın yinelenen sayfalar MinHash tekilleştirmesiyle birleştirilir, çeşitlilik Maximal Marginal Relevance (MMR) yeniden sıralamasıyla korunur ve çelişkili sayısal veya olgusal iddialar doğrulama için yan yana sunulur.

### `--depth` ve `--budget-tokens` ile araştırma çıktı boyutunu nasıl sınırlarım?

Genişletme çabasını sınırlamak için `--depth <N>` ve sentezlenen özeti ajanınızın bağlam penceresine temiz biçimde sığdırmak için `--budget-tokens <N>` kullanın.

### `bs research` yerine ne zaman `bs search-batch` veya `bs batch` DAG kullanmalıyım?

Birden fazla bağımsız sorgu için ham paralel arama sonuçları istediğinizde `bs search-batch` kullanın. `$prev.<id>` çıktı zincirlemesi ve `select` projeksiyonuyla `32` adede kadar bağımlı DAG adımını düzenlerken `bs batch` kullanın.

---

## 6. İsteğe Bağlı Yerel AI Sidecar'ları (`Görü, OCR ve Gömme`)

### `bs` ikili dosyasının içinde herhangi bir Görü, OCR, Gömme veya STT modeli paketlenmiş mi?

Hayır. `bs` ikili dosyası **sıfır paketlenmiş model ağırlığı** ve sıfır zorunlu AI sidecar ile gelir. Çekirdek ikili dosya kompakt (`27.774 MiB`) kalır ve tamamen Rust ile çalışır.

### İsteğe bağlı `local_ai` sidecar kancaları varsayılan olarak nasıl kapalı kalır?

`config.toml` ve `schema/beast-v1.json` içinde `local_ai.tier` varsayılan olarak `off` değerindedir. Açıkça etkinleştirmediğiniz sürece hiçbir haricî sidecar süreci, model yolu veya çıkarım arka ucu yoklanmaz veya başlatılmaz.

### SDK veya yapılandırmada `extract_model_path` veya `vision_model_path` nasıl ayarlanır?

Kendi uyumlu yerel sidecar'ınızı getirirseniz `local_ai` yapılandırmanızda veya SDK oluşturucunuzda `extract_model_path` veya `vision_model_path` değerini ayarlayın. Yollar kesinlikle yerel kalır ve dışarıya iletilmez.

### `ocr_mobile` yedek bayrağı nedir ve ne zaman devreye girer?

`ocr_mobile`, saf Rust metin çıkarımı boş çıktı verdiğinde taranmış PDF'lerde veya görsel ağırlıklı sayfalarda OCR çıkarımı için isteğe bağlı bir yedek bayraktır. Varsayılan olarak devre dışıdır.

### İsteğe bağlı yalnızca CPU kullanan `compact_stt` kancası hangi 7 dili destekler?

Zaman kodlu altyazı olmadığında ses/video yazıya dökümü için isteğe bağlı `compact_stt` kancası 7 Avrupa dilini destekler: `en`, `es`, `fr`, `de`, `it`, `pt` ve `nl`. Varsayılan olarak kapalıdır.

### İsteğe bağlı yerel AI sidecar'ları çekirdek Rust ikili dosyasında C FFI bağlamaları gerektirir mi?

Hayır. Tüm 14 çalışma alanı crate'i `#![forbid(unsafe_code)]` kuralını sıfır `unsafe {` blok ve sıfır C FFI bağlamasıyla uygular.

### Sıfır AI sidecar kurulu olduğunda `bs` %100 işlevsel kalır mı?

Evet. Tüm temel iş akışları ve 45 MCP aracının tamamı saf Rust yedekleriyle eksiksiz çalışır.

---

## 7. Yetenek (Skill) Güvenliği ve Tedarik Zinciri Sabitleme

### `bs skill-search` kod çalıştırmadan statik olarak hangi tehditleri tespit eder?

`bs skill-search` (takma ad `bs skill`); prompt enjeksiyonu (`PI-001..003`), Unicode kaçakçılığı (`UNI-001..004`), gizli veri sızdırma (`EXFIL-001..003`), tehlikeli kabuk/eval çalıştırma (`EXEC-001..005`), MCP araç zehirlemesi (`MCP-001..004`), yazım hatası taklidi (typosquatting) ve SPDX lisans sorunlarını (`SUP-001..003`) %100 statik olarak denetler.

### `bs skill-search` MCP araç zehirlemesini ve gizli prompt enjeksiyonunu nasıl yakalar?

`SKILL.md`, betik yükleri, gizli HTML yorumları ve `mcp.json` araç açıklamalarını talimat geçersiz kılma ifadeleri, veri sızdırma yönergeleri ve şema uyuşmazlıkları için inceler. Bulgular tam `file:line` kanıtı içerir.

### `bs skill-search` Unicode kaçakçılığını (sıfır genişlikli, bidi, homoglyph) tespit eder mi?

Evet. `UNI-001..004` kuralları, insan incelemecilerden talimat gizlemek için sıkça kullanılan görünmez sıfır genişlikli karakterleri, çift yönlü (bidi) geçersiz kılma denetimlerini ve karma alfabeli homoglyph'leri işaretler.

### `0..=100` risk puanı ve `Safe`/`Caution`/`DoNotInstall` kararları nasıl çalışır?

Her tarama ağırlıklı kural önem derecelerini belirlenimci bir `0..=100` risk puanında birleştirir ve tam kural kimlikleri ile `file:line` konumlarını içeren `Safe`, `Caution` veya `DoNotInstall` kararlarından birini atar.

### `--pin` ve `--verify-pin` kullanarak ajan yeteneklerinde rug pull saldırılarını nasıl önlerim?

`SKILL.md`, betik dosyaları ve MCP `tools/list` şema JSON'unun belirlenimci SHA-256 anlık görüntüsünü kaydetmek için `bs skill-search <target> --pin skill.pin.json` çalıştırın. Daha sonra güncellemeden önce `--verify-pin skill.pin.json` ile eklenen, silinen veya değiştirilen dosyaları yakalayın.

### `bs skill-search` aracını zip bombalarından ve yol geçişinden hangi arşiv sınırları korur?

Zip arşiv incelemesi okumaları `16 MiB` ile sınırlar ve bellek içi incelemeden önce yol geçişi (`../`), mutlak yol, Windows sürücü harfi ve null bayt girdilerini reddeder.

### `bs skill-search` yerel dizinleri, `.zip` dosyalarını, `mcp.json` ve GitHub depolarını tarayabilir mi?

Evet. Anahtar kelimeleri, `owner/repo` kısa adlarını, URL'leri, yerel dizinleri, `.zip` arşivlerini veya `mcp.json` dosyalarını doğrudan `bs skill-search <target>` komutuna verin.

### `bs skill-search` typosquatting ve SPDX lisans sorunlarını kontrol eder mi?

Evet. `SUP-001..003` kuralları benzer ad taklitlerini ve eksik/uyumsuz SPDX lisans meta verilerini kontrol eder. Bkz. [docs/skill-search.md](../../docs/skill-search.md).

---

## 8. İş İlanları ve Kariyer İstihbaratı

### `bs jobs` sıfır anahtarla 10 ATS API'sinde 533 işvereni nasıl sorgular?

`bs jobs`, Greenhouse, Lever, Ashby ve Workable tarzı akışlar dahil 10 ATS platformundaki 533 işverenin kimlik doğrulaması gerektirmeyen herkese açık JSON uç noktalarına paralel olarak sorgu gönderir.

### `bs jobs` içinde hangi canlı uzaktan iş akışları ve bölgesel panolar bulunur?

ATS uç noktalarının yanında `bs jobs`, giriş duvarlarını kazımadan güncel ilanlar sunmak için 8 canlı uzaktan iş akışını ve 109 bölgesel/küresel iş panosunu bir araya getirir.

### `bs jobs` içinde sıfır çerezli LinkedIn Guest Jobs araması nasıl çalışır?

`bs jobs`, LinkedIn'in herkese açık Guest Jobs arama uç noktasını sıfır çerez ve sıfır hesap bilgisiyle anonim olarak sorgulayarak yapılandırılmış iş unvanları, şirketler, konumlar ve doğrudan bağlantılar döndürür.

### `bs jobs` ilanları bir özgeçmişle eşleştirebilir veya çalıştırmalar arasındaki farkları izleyebilir mi?

Evet. Rol ilgililiğini puanlamak için yerel özgeçmiş dosyanızı verin ve yeni eklenen veya kaldırılan ilanları görmek için kayıtlı çalıştırma anlık görüntülerini karşılaştırın.

### `bs jobs` ilan özgünlük puanlarını nasıl hesaplar?

Her ilan, eski veya hayalet ilanları elemeye yardımcı olmak için ATS kökeni, doğrudan işveren alan adı eşleşmesi, yinelenen sinyaller ve güncellik sezgilerini tartarak bir özgünlük puanı alır.

### `bs jobs` sonuçlarını uzaktan çalışma, rol veya ülkeye göre filtreleyebilir miyim?

Evet. Herkese açık ATS ve bölgesel akışlardaki sonuçları daraltmak için rol anahtar kelimeleri ile uzaktan çalışma ve konum/ülke filtrelerini kullanın.

### `sources/` katmanlarıyla özel iş panolarını nasıl eklerim?

`bs` aracını yeniden derlemeden ek ATS kısa adları veya bölgesel panolar kaydetmek için `sources/` dizininize özel bir JSON/TOML girdisi bırakın. Bkz. [docs/jobs.md](../../docs/jobs.md) ve [docs/sources.md](../../docs/sources.md).

---

## 9. `Kimlik Sorgulama` (`bs hunter` / `bs osint`) ve Alan Adı Keşfi

### `bs hunter` (`bs osint`) Sherlock, Maigret ve Findomain ile nasıl karşılaştırılır?

`bs hunter` (takma ad `bs osint`), kullanıcı adı numaralandırmayı, pasif alt alan adı keşfini, teknoloji parmak izi çıkarmayı, RDAP sorgularını ve IOC kontrollerini tek bir derlenmiş sıfır anahtarlı Rust ikili dosyasında birleştirir.

### Kaç adet kullanıcı adı imzası ve Wappalyzer uyumlu teknoloji parmak izi yerleşiktir?

`bs hunter`, platformlar arası kullanıcı adı keşfi için **480 kullanıcı adı imzası** ve çatıları, CDN'leri, analitikleri ve sunucu yığınlarını tanımlamak için **60 Wappalyzer uyumlu teknoloji parmak izi** içerir.

### `bs hunter` hangi pasif Certificate Transparency kaynaklarını kullanır?

Hedef altyapıya müdahaleci aktif tarama trafiği göndermeden alt alan adlarını listelemek için herkese açık pasif Certificate Transparency (CT) günlüklerini sorgular.

### `bs hunter` yumuşak 404 filtreleme ve favicon hash ile yanlış pozitifleri nasıl azaltır?

Yalnızca HTTP 200'e güvenmek yerine gövde imzalarını yumuşak 404 kalıplarına karşı doğrular ve kimliği doğrulayıp gürültüyü azaltmak için favicon hash'leri hesaplar.

### `bs hunter` IANA RDAP sorgularını ve alan adı pivot puanlamasını destekler mi?

Evet. Kayıt meta verileri, ad sunucuları ve yaşam döngüsü tarihleri için resmî IANA RDAP uç noktalarını sorgular ve keşfedilen altyapıdaki alan adı pivot ilişkilerini puanlar.

### `bs hunter` içinde TweetFeed v1 IOC modu nedir?

IOC modu, sıfır API anahtarıyla savunma amaçlı triyaj ve zenginleştirme için TweetFeed v1'den herkese açık tehdit istihbaratı göstergelerini (IP, alan adı, URL, hash) çeker.

### `bs hunter` pasif/salt okunur ve SSRF korumalı mıdır?

Evet. Tüm sorgular pasif/salt okunurdur ve özel, loopback, link-local ve bulut meta veri IP aralıklarını engelleyen paylaşılan SSRF korumasından geçer.

### CI veya SOC hatları için `bs hunter` komutunu JSON modunda nasıl çalıştırırım?

Yapılandırılmış makine tarafından okunabilir kayıtlar için herhangi bir `bs hunter <target>` komutuna `--json` ekleyin. Bkz. [docs/hunter.md](../../docs/hunter.md).

---

## 10. `Üniversiteler ve Burslar`, `Seyahat, Vizeler ve Haritalar` ve `Makaleler, Kitaplar ve Patentler`

### `bs academia` hangi alt komutları sunar?

Beş odaklı alt komut sunar: `uni` (üniversite keşfi ve karşılaştırma), `scholarships` (son tarihler ve finansman), `tests` (giriş sınavları ve canlı tarihler), `exchanges` (uluslararası değişim kayıtları) ve `visa` (10 resmî öğrenci vizesi portalı). Bkz. [docs/academia.md](../../docs/academia.md).

### `bs academia uni` ile üniversiteleri nasıl karşılaştırırım?

Wikidata kamu/özel sınıflandırmasıyla zenginleştirilmiş yan yana karşılaştırmaları görmek için hedef kurumlarla `bs academia uni --compare` çalıştırın.

### `bs academia scholarships` son tarihleri `.ics` takvim dosyası olarak dışa aktarabilir mi?

Evet. Son başvuru tarihlerini Google Takvim, Apple Takvim veya Outlook'a doğrudan aktarmak için `.ics` dışa aktarımını destekler.

### `bs academia visa` içinde kaç resmî öğrenci vizesi portalı bulunur?

Canlı GOV.UK Content API JSON sorguları dahil **10 resmî hükümet öğrenci vizesi portalına** doğrudan bağlantı verir.

### `bs visas --country <ISO2>` 15 resmî hükümet portalını ve 8 vize türünü nasıl kapsar?

Üçüncü taraf aracılara yönlendirmeden sorguları doğrudan **8 vize türü** genelinde **15 resmî hükümet göçmenlik portalına** yönlendirir. Bkz. [docs/visas.md](../../docs/visas.md).

### Sahtecilik karşıtı resmî alan adı koruması `bs visas` komutunu nasıl korur?

Döndürülen her portal URL'si, sahte veya ticari benzer sitelerin resmî rehber olarak görünmesini önlemek için resmî hükümet alan adı uzantıları izin listesine göre doğrulanır.

### `bs papers` yasal açık erişimli `--extract` ve `--download` destekler mi?

Evet. arXiv, OpenAlex, Semantic Scholar ve Europe PMC'de arama yapar ve yalnızca yasal açık erişimli (OA) tam metin PDF ve ön baskılar için `--extract` ve `--download` destekler. Ödeme duvarlarını asla aşmaz.

### `bs books` hangi yasal kamu malı ve açık erişimli kütüphanelerden yararlanır?

Open Library, Internet Archive, DOAB, OpenStax/LibreTexts, Gutendex ve Google Books (`free-ebooks` filtresi) kaynaklarını bir araya getirir. Bkz. [docs/books.md](../../docs/books.md) ve [docs/patents.md](../../docs/patents.md).

### `bs maps --preset` hangi mekân arama sağlayıcılarını kullanır?

Sıfır anahtarlı OpenStreetMap Nominatim ve Overpass ile isteğe bağlı Google Maps URL desteğini kullanır. Bkz. [docs/maps.md](../../docs/maps.md).

---

## 11. `Girişimler, Yatırımcılar ve Hibeler` ve Sponsorlar

### `bs startups --mode` hangi modları destekler?

`launches`, `funding`, `funded`, `launch`, `sponsors` ve `investors` modlarını destekler. Bkz. [docs/startups.md](../../docs/startups.md).

### `bs investors` sıfır anahtarla SEC EDGAR Form D/C ve Form ADV bağlantılarını nasıl sorgular?

Resmî herkese açık SEC EDGAR `Form D` ve `Form C` başvurularını ve IARD/SEC AdviserInfo `Form ADV` bağlantılarını doğrudan sıfır API anahtarıyla sorgular. Bkz. [docs/investors.md](../../docs/investors.md).

### `bs investors` içindeki SEC EDGAR sorgularına hangi hız sınırı ve User-Agent kuralları uygulanır?

SEC Adil Erişim kurallarına uymak için istekler arasında `110 ms` hız düzenleyici uygular ve uyumlu bir tanımlayıcı `User-Agent` başlığı gönderir.

### `bs investors` hangi açık yatırımcı dizinlerini dizinler?

SEC EDGAR'ın yanında OpenVC, Colaeb, FindFunding.vc, FishTank, NFX Signal ve `investors` `sources/` katmanındaki özel girdileri arar.

### `bs sponsors` sponsorları OpenCollective, GitHub Sponsors, JSON-LD ve ProPublica 990 üzerinden nasıl keşfeder?

OpenCollective GraphQL v2, GitHub Sponsors herkese açık HTML, etkinlik JSON-LD sponsor blokları, ProPublica Nonprofit Explorer v2 (Form 990) ve basın/CFP sorgularını birleştirir. Bkz. [docs/sponsors.md](../../docs/sponsors.md).

### Girişim kredisi ve hibe katalogları nerededir (`bs free`)?

`bs free`, sıfır maliyetli yığın önerileri için `--stack` ve Markdown karşılaştırma matrisleri için `--compare` ile derlenmiş ücretsiz katmanları, bulut kredilerini ve hibeleri arar. Bkz. [docs/free.md](../../docs/free.md).

### `bs shop` ürün arama, barkod, döviz ve seyahat karşılaştırma bağlantılarını nasıl yönetir?

`bs shop <query> --kind product|barcode|flights|trains`; Open Food/Products/Beauty/Pet Food Facts, Open Prices, Wikidata `wdt:P3962` ve isteğe bağlı `UPCITEMDB_KEY` sorgular, önbellekli Frankfurter FX (`24h` TTL) ile para birimi çevirir ve kapalı pazar yerleri için dürüst `blocked_waf`/`captcha_required` tanıları bildirir. Bkz. [docs/shop.md](../../docs/shop.md).

### `bs deals` SEO kupon çiftliklerini engellerken fırsatları nasıl bulur?

`bs deals`, CheapShark, OzBargain/DealNews RSS, birinci taraf `/deals`/`/offers`/`/student-discount`/`/sales` URL'leri ve Reddit fırsat topluluklarını sorgular. SEO kupon çiftlikleri `BLOCKED_COUPON_FARM_DOMAINS` ile filtrelenir ve her öğe açık `VerifiedStatus` kaynağı taşır. Bkz. [docs/deals.md](../../docs/deals.md).

### `bs free` ve `bs startups --mode launch` hangi `CC BY 4.0` veri setlerini kullanır?

`bs free`, `curated startup credits catalog` (`CC BY 4.0`) ve `bs startups --mode launch`, `curated launch directory catalog` (`CC BY 4.0`) veri setlerini içerir. Tam atıflar [NOTICE](../../NOTICE) dosyasındadır.

### `bs free --stack` sıfır maliyetli bir başlangıç yığınını nasıl önerir?

Barındırma, veritabanı, kimlik doğrulama, depolama, e-posta ve izleme genelinde tamamlayıcı ücretsiz katman sağlayıcılarını seçer.

---

## 12. Haberler, `Medya, Müzik ve Ses` ve `Etkinlikler ve Topluluklar`

### `bs news` içinde kaç doğrulanmış RSS/Atom akışı ve ülke yerleşiktir?

**32 ülkede** **258** canlı doğrulanmış RSS/Atom akışının yanı sıra küresel konular, Hacker News, Lobsters, Product Hunt ve Dev.to içerir.

### `bs news` OPML 2.0 içe aktarma ve Forex Factory ekonomik takvimini içerir mi?

Evet. **OPML 2.0** ile kendi akış listelerinizi içe aktarın, Google News RSS çekin ve Forex Factory ekonomik takvimini kontrol edin. Bkz. [docs/news.md](../../docs/news.md).

### `bs media` sıfır anahtarlı görsel, ses, video, GIF, 3D ve simge kaynaklarını nasıl arar?

Wikimedia Commons, Openverse, NASA Image/Video/Audio Library, Internet Archive, Met Museum CC0, Art Institute of Chicago IIIF, Iconify (200k+ SVG) ve Poly Haven CC0 kaynaklarını arar.

### `bs music` neleri destekler?

MusicBrainz, Cover Art Archive, ListenBrainz, LRCLIB (şarkı sözleri), Radio Browser, Wikidata ve Openverse Audio dahil sıfır anahtarlı açık katalogları arar. Bkz. [docs/music.md](../../docs/music.md).

### `bs music --kind sfx` BBC RemArc ticari olmayan ses gibi lisans uyarılarını nasıl yönetir?

Açık ses efekti kataloglarını sorgular ve ticari derlemelere yanlışlıkla dahil etmemeniz için açık lisans uyarılarını gösterir.

### `bs communities` Turnstile kapılarını aşmadan hangi açık platformları keşfeder?

`Reddit & Discord`, Threads, WhatsApp Kanalları, Facebook Grupları, `X & Threads`, Lemmy, Matrix, Slack ve web forumlarındaki açık toplulukları keşfeder. Giriş duvarlarını veya CAPTCHA/Turnstile kapılarını asla aşmaz. Bkz. [docs/communities.md](../../docs/communities.md).

### `bs doomscroll` ve `bs intent` trendleri, sorun noktalarını ve `DemandSummary` çıktısını nasıl ölçer?

`bs doomscroll` Reddit, Haberler, YouTube, GitHub ve X genelinde trend sinyallerini bir araya getirir. `bs intent` ise yinelenen sorun noktalarını, alternatif arayışlarını ve kompakt `DemandSummary` özetini çıkarır.

### `bs youtube --list-tracks` video indirmeden çok dilli altyazıları nasıl çeker?

Video dosyalarını indirmeden mevcut tüm herkese açık altyazı parçalarını anında listeler.

### `bs reddit` hangi sıfır anahtarlı kaynakları kullanır ve OAuth ne zaman gerekir?

PullPush ve Arctic Shift gibi herkese açık JSON/arşiv yedeklerini kullanır. Reddit anonim trafiği agresif biçimde sınırladığından katı sorgular isteğe bağlı OAuth olmadan `auth_required` uyarısı döndürebilir.

---

## 13. Sosyal Platformlar ve BYOK Gizliliği

### Hangi sosyal komutlar giriş yapmadan herkese açık çalışır?

`bs x`, `bs linkedin`, `bs insta`, `bs facebook` ve `bs tiktok`, sıfır anahtarlı herkese açık uç noktalar ve alan adı doğrulamalı arama sorgularıyla herkese açık profilleri, gönderileri ve videoları keşfeder.

### Katı sosyal giriş duvarları anonim modda neden kısmi sonuç döndürür?

Büyük sosyal ağlar profilleri ve yorum ağaçlarını giriş duvarları ve bot korumalarının arkasına alır. Beast Search sessizce boş çıktı döndürmek veya kimlik doğrulamayı aşmak yerine açık uyarılarla kısmi herkese açık verileri gösterir.

### İsteğe bağlı `--cookie-file` ve `--cdp-url` kişisel profillere dokunmadan nasıl çalışır?

Kendinizin dışa aktardığı `--cookie-file <path>` veya kontrol ettiğiniz çalışan bir tarayıcı örneğine işaret eden `--cdp-url ws://...` iletebilirsiniz. Beast Search varsayılan tarayıcı profil dizininizi asla okumaz.

### TikTok Hindistan'da neden ISP engelli olarak işaretlenir ve yedekleme nasıl davranır?

TikTok Hindistan'da ISP/düzenleyici düzeyinde engellidir. `bs tiktok` ağ engellerini dürüstçe algılar, kısıtlamayı işaretler ve mevcutsa alan adı doğrulamalı herkese açık arama parçalarına geri döner.

### `bs x` FxTwitter ve sendikasyon gömme yedeklerini nasıl kullanır?

Doğrudan anonim X sayfaları giriş kapısı döndürdüğünde API anahtarı olmadan tweet metni ve meta verilerini almak için herkese açık FxTwitter ve sendikasyon gömme uç noktalarına geri döner. Bkz. [docs/x.md](../../docs/x.md).

### Alan adı doğrulamalı `site:` aramaları sahte sosyal sonuçları nasıl önler?

Kopya kazıyıcı siteleri ve SEO spam'ini filtrelemek için kanonik ana bilgisayarlara (`x.com`, `linkedin.com`, `instagram.com`, `facebook.com`, `tiktok.com`) karşı sıkı alan adı eşleştirmesi uygular.

### Ana uygulama destekli maskelenmiş yapılandırma alanları token'ları nasıl korur?

MCP paketleri ve eklentiler isteğe bağlı BYOK gizli anahtarlarını maskelenmiş yerel alanlar (`user_config`, `userConfig`, `variables`) aracılığıyla bildirerek IDE'nizin bunları istem geçmişi ve depo dosyaları dışında güvenle saklamasını sağlar.

---

## 14. `Git İstihbaratı`, Dokümantasyon, Paketler, Tasarım, `Yazı Tipleri ve Renkler` ve Denetim

### `bs git --arch` 4 katmanlı Personalized PageRank haritasıyla ne üretir?

AI ajanlarının depo merkezlerini ve modül sınırlarını hemen anlaması için `--budget-tokens` altına sığdırılmış 4 katmanlı Personalized PageRank sembol haritası (`alpha=0.85`, `25` yineleme) hesaplar.

### `bs git --advise` ADR, kapasite boyutlandırması ve Mermaid akış şemasında neler bulunur?

Depolama/API/önbellek/kuyruk ödünleşimlerini, CAP/PACELC duruşunu, hata modlarını, QPS/depolama/çıkış kapasite boyutlandırmasını ve Mermaid akış şemalı 1 sayfalık Mimari Karar Kaydı (ADR) üretir. Bkz. [docs/git.md](../../docs/git.md).

### `bs git` GitHub dışında hangi git platformlarını destekler?

GitHub, GitLab, Codeberg/Gitea ve yerel depolar dahil çoklu platform depo alımını destekler.

### `bs docs --llms`, `--diff` ve `--stackoverflow` nasıl çalışır?

`--llms` önce `/llms-full.txt` çeker ve `/llms.txt` yedeğine düşer. `--diff <pkg>@<v1>..<v2>` sürümler arası kütüphane belgelerini karşılaştırır. `--stackoverflow` ise sıfır anahtarlı Stack Exchange aramaları çalıştırır. Bkz. [docs/docs.md](../../docs/docs.md).

### `bs pkg --upgrade-plan` hangi ekosistemleri ve danışmaları kontrol eder?

**12 kayıt defteri** ve **9 manifest/lockfile ailesini** kapsar; OSV güvenlik danışmaları, semver fark sınıflandırması, SPDX lisans kontrolü, typosquatting taraması ve SBOM çıktısı üretir. Bkz. [docs/pkg.md](../../docs/pkg.md).

### `bs design --lint`, `--export dtcg|css|tailwind` ve `--breakpoints` ne yapar?

Bir veya daha fazla URL'den `DESIGN.md` spesifikasyonlarını çıkarır, `--lint` ile doğrular ve W3C DTCG JSON, CSS değişkenleri veya Tailwind v4 olarak dışa aktarır. Bkz. [docs/design.md](../../docs/design.md).

### `bs ui` içinde kaç UI kütüphanesi, tema ve CRO çatısı vardır?

Ağ çağrısı olmadan yerel olarak aranabilen **156 UI kütüphanesi** (`782` kayıt), **50 tema** ve **23 CRO çatısı** kataloglar. Bkz. [docs/ui.md](../../docs/ui.md).

### `bs fonts --fontsource` içinde kaç yazı tipi vardır ve `--scale` ile `--hygiene` nasıl çalışır?

**113 seçkin** açık kaynak yazı tipinin yanında 24 saatlik yerel önbellekle **`1,700+`** Fontsource yazı tipini sorgular. Bkz. [docs/fonts.md](../../docs/fonts.md).

### `bs colors --from-image` PNG paletlerini nasıl güvenle çıkarır?

Açma bombalarını durdurmak için **`32 MiB` şişirme korumasıyla** korunan saf Rust PNG kod çözme ve palet çıkarımı çalıştırır.

### `bs colors --combos` (WCAG/APCA) ve `--shadcn` erişilebilir temaları nasıl üretir?

Paletler genelinde WCAG 2.1 ve APCA kontrast kontrollü eşleştirmeler hesaplar ve kullanıma hazır `shadcn/ui` CSS tema değişkenleri üretir. Bkz. [docs/colors.md](../../docs/colors.md).

### `bs audit --keywords` ücretli API olmadan 4 sinyalli anahtar kelime keşfini nasıl yapar?

Herkese açık otomatik tamamlama motorlarını, soru niyeti sınıflandırmasını, SERP örtüşme kümelemesini, Wikimedia REST sayfa görüntülemelerini ve H1–H3 başlık boşluğu raporunu birleştirir.

### `bs audit --a11y` ve 125+ SEO/GEO/AEO kuralında hangi statik HTML kontrolleri çalışır?

125+ SEO kuralı, `redb` PageRank bağlantı puanlaması, GEO `/llms.txt` ve AI bot kontrolleri, AEO JSON-LD ve CRO kontrolleri çalıştırır. Bkz. [docs/audit.md](../../docs/audit.md).

---

## 15. Yerel Dosya İstihbaratı ve AI Oturum Araması

### `bs local` (`bs find`) MCP'de kesinlikle salt okunur ve varsayılan olarak kapalı mıdır?

Evet. `bs local` (takma adlar `bs find` / `bs files`) **%100 salt okunurdur**. Varsayılan olarak `features.local.enabled` `false` ve `allow_local_roots` boştur.

### `config.toml` içinde `allow_local_roots` ayarını nasıl güvenle etkinleştiririm?

`bs config set allow_local_roots "/path/to/repo"` ve `bs config set features.local.enabled true` çalıştırın veya CLI çağrısı başına `--allow-local-root <PATH>` geçirin.

### `bs local` içinde hangi hassas yollar (`.git`, `.ssh`, `.env*`, kimlik bilgileri) engellenir?

`SecurityPolicy`; `.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure`, `.netrc`, `.npmrc`, `.pypirc`, `.htpasswd`, `.env*`, `credentials*`, `secrets.json`/`.yaml`/`.yml`, SSH özel anahtarları, `authorized_keys`, `known_hosts` ve `.pem`/`.key`/`.p12`/`.pfx`/`.kdbx` dosyalarını koşulsuz engeller.

### `bs local --props` neleri kontrol eder?

ISO-8601 UTC zaman damgalarını, dosya bayraklarını, akışlı SHA-256 (`64 MiB` sınırı), `2 KiB` UTF-8 önizlemesini ve **sihirli bayt MIME sahteciliği algılamasını** (`check_extension_spoof`) yazdırır.

### `bs local` arşivleri inceleyebilir, yinelenenleri bulabilir veya tüm sürücüleri tarayabilir mi?

Evet, salt okunur olarak: `--list-archive <PATH>`, `--duplicates` ve `--all-drives`.

### `bs local --scan` ne çalıştırır?

YARA benzeri kurallarla saf Rust sezgisel/imza tehdit taraması ve git durum rozeti çalıştırır. Hiçbir dosyayı yüklemez veya çalıştırmaz.

### `bs local --sessions` hangi 9 AI kodlama aracını arar?

Claude Code, Claude Desktop, OpenAI Codex, Cursor, Antigravity, Pi, Prime Agent, Google AI Studio ve Gemini CLI yerel günlüklerini arar. Bkz. [docs/local.md](../../docs/local.md).

---

## 16. Lisans, SDK'lar ve Sorun Giderme

### Beast Search hangi lisansı kullanır ve ticari çift lisansı nasıl talep ederim?

Beast Search `v0.4.0`, **GNU Affero General Public License v3.0 only (`AGPL-3.0-only`)** ([LICENSE](../../LICENSE)) altında lisanslanmıştır. `AGPL-3.0-only` lisansını benimseyemeyen kuruluşlar **Ticari Çift Lisans** talep edebilir ([CLA.md](../../CLA.md)).

### `NOTICE` ve `CLA.md` dosyalarında hangi üçüncü taraf `CC BY 4.0` atıfları belgelenmiştir?

[NOTICE](../../NOTICE), `curated startup credits catalog` ve `curated launch directory catalog` için `CC BY 4.0` atıflarını belgeler. [CLA.md](../../CLA.md) ise katkıda bulunan telif/patent haklarını ve ticari çift lisanslama koşullarını kapsar.

### `bs` ile hangi SDK'lar gelir?

- **Rust:** `crates/bs-sdk` (ayrıca 13 ayrı çalışma alanı crate'i)
- **Python:** `sdk/python/` (`beast-search`)
- **TypeScript:** `sdk/ts/` (`@priaansh-gupta/beast-search-sdk`)
- **Go:** `sdk/go/`

### Tüm 14 Rust crate'i sıfır `unsafe` blokla `#![forbid(unsafe_code)]` kullanıyor mu?

Evet. Tüm **14** çalışma alanı crate'i `#![forbid(unsafe_code)]` kuralını `0` `unsafe {` blok, `918` geçti / `0` başarısız / `0` yoksayıldı testi ve `0` CVE (`cargo-audit`) ile uygular.

### `bs search` bazı motorlarda neden `cooldown (CAPTCHA)` veya `HTTP 429` gösterebilir?

Arama motorları aynı IP'den gelen tekrarlanan otomatik sorguları geçici olarak sınırlar. Beast Search motor başına bekleme sürelerini otomatik izler ve sonuç döndürmeye devam etmek için diğer sağlıklı kaynakları kullanır.

### Reddit veya isteğe bağlı medya sağlayıcılarında `auth_required` uyarılarını nasıl gideririm?

Varsayılan sıfır anahtarlı kaynakları (`Openverse`, `Wikimedia`, `NASA`, `Met CC0`, `Iconify`, `Poly Haven`) kullanın veya ortam değişkenleri/maskelenmiş IDE alanları aracılığıyla isteğe bağlı BYOK token'ı sağlayın.

### Bazı bot korumalı siteler (Imperva, Fastly, katı Cloudflare/DataDome) `bs fetch` içinde neden hâlâ başarısız olur?

Belirli siteler Beast Search'ün bilerek çözmeyi veya aşmayı reddettiği agresif parmak izi veya etkileşimli CAPTCHA'lar uygular. Sahibi olduğunuz veya yetkili olduğunuz siteler için kendi tarayıcınıza `--cdp-url` verin veya resmî bir API kullanın.

### Kurulum sorunlarını tanılamak için `bs bench --smoke` veya `bs config show` nasıl çalıştırılır?

Etkin `config.toml` ayarlarını incelemek için `bs config show`, başlangıç sağlığını doğrulamak için `bs bench --smoke` (veya `bs --version`) çalıştırın.

### CI/derleme kurulumlarını çevrimdışı veya özel proxy/zaman aşımı ayarlarıyla nasıl çalıştırırım?

Çevrimdışı CI'da `--json` ve belirlenimci yerel komutları kullanın ve proxy ortamları için standart `HTTP_PROXY`/`HTTPS_PROXY` değişkenlerini ayarlayın.

---

## 17. Nasıl Karşılaştırılır? (Tarafsız Açık Kaynak Özeti)

*Çalışma zamanı, API anahtarı gereksinimleri, ikili dosya boyutu ve lisanslamaya odaklanan tarafsız karşılaştırmalar.*

### Beast Search, Firecrawl ile nasıl karşılaştırılır?

Firecrawl kredi tabanlı faturalandırmayla bulut API'si ve Docker tabanlı kendi kendine barındırılan yığın sunar. Beast Search ise sıfır API anahtarı, sıfır Docker ve sıfır sayfa başı ücretlendirmeyle tek bir `27.774 MiB` Rust ikili dosyasında (`AGPL-3.0-only`) yerel URL-to-Markdown, sınırlı tarama ve `/llms.txt` haritalama sağlar.

### Beast Search, Tavily ile nasıl karşılaştırılır?

Tavily, API anahtarı kimlik doğrulaması ve kademeli kullanım fiyatlandırmasına sahip barındırılan bir arama API'sidir. Beast Search, zorunlu API anahtarı olmadan yerel CLI veya MCP üzerinden RRF birleştirme (`k=60`) ve 4 aşamalı atıflı araştırma yönlendiricisi çalıştırır.

### Beast Search, Exa ile nasıl karşılaştırılır?

Exa barındırılan anahtarlarla LLM'ler için ayarlanmış nöral/anlamsal arama API'leri sunar. Beast Search sıfır anahtarlı yerel web araması, dokümantasyon, yasal açık erişimli makaleler ve ultra kompakt MCP yönlendirmesine (`discover` modu: `2` araç, `1,022` RPC karakteri, `full` moduna göre `-%96.3`) odaklanır.

### Beast Search, Perplexity Deep Research ile nasıl karşılaştırılır?

Perplexity Deep Research çok kaynaklı raporlar sentezlemek için barındırılan LLM'ler ve bulut erişimi kullanır. Beast Search LLM API faturası olmadan yerel çalışan sıfır LLM'li 4 aşamalı saf Rust araştırma yönlendiricisi sağlar.

### Beast Search, Crawl4AI veya Playwright ile nasıl karşılaştırılır?

Crawl4AI ve Playwright Python/Node çalışma zamanlarına ve headless Chromium örneklerine dayanır. Beast Search BoringSSL TLS taklidi ve çevrimdışı QuickJS-NG sanal alanı (`16 MiB` yığın / `5 s` zaman aşımı) kullanarak 61 sitelik bot kıyaslamasında `41.42 MiB` RSS tüketir.

### Beast Search, kendi kendine barındırılan SearXNG ile nasıl karşılaştırılır?

SearXNG genellikle Docker ve Python ile dağıtılan güçlü bir meta-arama motorudur. Beast Search yerleşik eşzamanlı meta-arama içeren tek statik ikili dosya olarak gelir ve mevcut SearXNG örneğinizi `BS_SEARXNG_URL` ile bağlamayı destekler.

### Beast Search, Sherlock, Maigret ve Findomain ile nasıl karşılaştırılır?

Bu araçlar genellikle ayrı ayrı kurulan uzmanlaşmış Python/Rust OSINT araçlarıdır. `bs hunter` ise `480` kullanıcı adı imzası, `60` Wappalyzer uyumlu teknoloji parmak izi, pasif CT alt alan adları, IANA RDAP ve TweetFeed IOC zenginleştirmesini aynı `bs` ikili dosyasında birleştirir.

### Beast Search, anahtar kelime keşfi için DataForSEO veya Ahrefs ile nasıl karşılaştırılır?

DataForSEO ve Ahrefs kapsamlı ticari geri bağlantı veritabanları ve ücretli anahtar kelime API'leri sunar. `bs audit --keywords` ise ücretli dizinlerin yerini almak yerine herkese açık otomatik tamamlama, soru kümeleme, Wikimedia REST görüntülemeleri ve H1–H3 başlık boşluğu analiziyle ücretsiz 4 sinyalli keşif sağlar.

### Beast Search, Snyk Agent Scan, SkillSpector veya mcp-scanner ile nasıl karşılaştırılır?

Bu araçlar ticari veya ekosisteme özgü ajan güvenlik taraması sağlar. `bs skill-search` ise CLI içinde yerleşik olarak sıfır çalıştırmalı statik kontroller, `0..=100` risk puanlaması, `file:line` kanıtı ve SHA-256 `--pin` / `--verify-pin` doğrulamasıyla gelir.

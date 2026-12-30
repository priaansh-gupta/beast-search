# Beast Search (`bs`) v0.5.0: Sıkça Sorulan Sorular

Beast Search (`bs`) `v0.5.0` sürümü için tüm 500 sıkça sorulan soruyu kapsayan kapsamlı referans (14 saf güvenli Rust crate, 53 salt okunur `bs_run` MCP eylemi, MSRV `1.101`, `AGPL-3.0-only`).

---

## 1. Temel Özellikler ve Sıfır Anahtar

### Beast Search (`bs`) tek paragrafta nedir?

Beast Search (`bs`); web araması, gizli sayfa getirme, yapılandırılmış çıkarım, araştırma, piyasalar, güvenlik kontrolleri ve yerel dosya istihbaratı için saf güvenli Rust ile yazılmış bir komut satırı aracı, 1 araçlı MCP sunucusu (`bs_run`) ve 4 dilli SDK'dır. `0.5.0` sürümü, MSRV `1.101` (`AGPL-3.0-only`) üzerinde sıfır zorunlu API anahtarı, sıfır Node.js/Python/Docker çalışma zamanı bağımlılığı ve sıfır headless tarayıcı gereksinimiyle tek bir bağımsız ikili dosya olarak derlenir.

### Beast Search neden zorunlu API anahtarı olmamasını şart koşuyor?

Zorunlu API anahtarları kayıt zorluğu, kredi başına faturalandırma endişesi ve AI kodlama ajanları içinde gizli anahtar yönetimi riski yaratır. Doğrudan halka açık uç noktalara, derlenmiş açık veri paketlerine, saf Rust ayrıştırıcılarına ve çoklu motor arama geri dönüşlerine dayanarak `bs`, kurulumdan hemen sonra kutudan çıktığı gibi çalışır. Yalnızca kısıtlı platformlara yönelik isteğe bağlı sosyal okumalar, `bs auth` aracılığıyla manuel bir geçici (burner) hesap oturumundan yararlanır.

### Beast Search için Python, Node.js, Deno, Docker veya Chromium gerekiyor mu?

Hayır. `bs` ikili dosyası Windows, macOS ve Linux üzerinde hiçbir haricî betik çalışma zamanı, konteyner motoru veya tarayıcı kurulumu olmadan yerel olarak çalışır. `npx @priaansh-gupta/beast-search` veya `uvx --from beast-search-cli bs` gibi dil başlatıcıları, çalıştırmadan önce yalnızca önceden derlenmiş Rust ikili dosyasını indirir ve SHA-256 doğrulamasından geçirir.

### Beast Search `v0.5.0` çalışma alanı kaç crate'ten oluşuyor?

Çalışma alanı **14** saf güvenli Rust kütüphane ve ikili crate'inden oluşur (`bs-core`, `bs-extract`, `bs-challenge`, `bs-search`, `bs-crawl`, `bs-mcp`, `bs-cli`, `bs-social`, `bs-dev`, `bs-local`, `bs-jobs`, `bs-research`, `bs-osint` ve `bs-sdk`). Eski bağımsız `bs-news` crate'i `bs-social::news` içine birleştirilmiştir; böylece haber akışları, RSS/Atom ayrıştırma ve sosyal sinyaller tek bir tutarlı ağ ve güvenlik katmanını paylaşır.

### Çalışma alanı genelinde `#![forbid(unsafe_code)]` ne anlama geliyor?

Her kütüphane crate kökü ve `bs-cli/src/main.rs`, `Cargo.toml` içindeki `unsafe_code = "forbid"` çalışma alanı kuralının yanında `#![forbid(unsafe_code)]` bildirir. Derleyici tarafından zorlanan bu garanti, Beast Search'ün kendi kaynak kodunun hiçbir yerinde ham işaretçi başvurularını, manuel bellek takma ad hatalarını ve rastgele FFI bloklarını engeller.

### `bs` `v0.5.0` hangi Rust sürümünü ve edition'ını gerektirir?

Beast Search `v0.5.0`, Rust Edition `2024` kullanır ve `rust-version = "1.101"` (`rustc 1.101.0` üzerinde doğrulandı) ayarını yapar. Sürüm derlemelerinde `trim-paths = "object"`, `#[optimize(size)]` ve `#[optimize(speed)]` ipuçları, `field_with` ile sansürlü `Debug` biçimlendirmesi, `String::into_chars` ve `Vec::try_remove` gibi modern Rust `1.101` özelliklerinden yararlanır.

### Sürüm profilindeki `trim-paths = "object"` nedir?

`[profile.release]` içinde `trim-paths = "object"` ayarlanması, Cargo ve `rustc`'ye derlenen sürüm nesnelerinden ve panik mesajlarından yerel mutlak dosya sistemi yollarını temizleme talimatı verir. Bu, derleme tekrarlanabilirliğini artırır ve dağıtılan `bs` ikili dosyalarında geliştirici kullanıcı adlarının veya çalışma alanı dizinlerinin sızmasını önler.

### Beast Search yeni zorunlu C FFI bağımlılıkları içeriyor mu?

Hayır. Başlıca `v0.5.0` alt sistemlerini saf Rust crate'leri yönetir: paket açma için `ruzstd`, AEAD kimlik doğrulama depolaması için `chacha20poly1305` ve `getrandom`, bildirim imza doğrulaması için `ed25519-dalek`, özetleme için `hmac` ve `sha2`, akışlı XML/OPML için `quick-xml`, beslemeler için `feed-rs`, yerel arama için `grep-searcher`/`grep-regex`, JSON dilimleme için `jaq-core`, okunabilirlik budaması için `dom_smoothie` ve SARIF raporları için `serde-sarif`. Bağımlılık grafiğinde yalnızca `deny.toml` içinde belgelenen üç önceden var olan geçişli `zstd-sys` zinciri kalır.

### `static-embed` bulut API çağrıları olmadan nasıl çalışır?

Kurulduğunda `bs`, özel paketlenmiş yerel bir anlamsal indeksleme varlığını destekler (`static-embed`, diskte önbelleğe alınmış yaklaşık `29 MiB` ve paketlenmiş `~3.7 MiB`, SHA-256 ile bütünlük doğrulamalı). Sıfır giden gömme isteğiyle tamamen yerel CPU'nuzda çalışır ve çevrimdışı çalışırken veya önbelleğe alınmış varlıklar yokken deterministik puanlamaya sorunsuzca geri döner.

### `compact-extract` yapılandırılmış çıkarımı nasıl yönetir?

`compact-extract`, sıfır sinirsel çıkarım indirmesiyle hızlı, saf Rust deterministik ayrıştırıcıları çalıştırır, buna `JSON-LD`, hidrasyon blokları, HTML tabloları, DOM metin yoğunluğu ve PDF/biçimlendirme çıkarıcıları dâhildir. Diske yüzlerce megabaytlık model ağırlığı taşımadan öngörülebilir gecikme, tekrarlanabilir çıktı ve temiz çevrimdışı çalışma elde edersiniz.

### 10 Tier-A `ruzstd` veri paketi nedir?

Tier-A paketleri, saf Rust `ruzstd` ile sıkıştırılmış ve `sources/pack_manifest.toml` içindeki SHA-256 sabitlemelerine göre doğrulanmış, izin verici lisanslı referans veri setleridir (`CC0-1.0`, `Unlicense` veya `US-Gov-PD`). Toplam sıkıştırılmış boyutları `636,640` bayttır; bu da katı `15 MiB` (`15,728,640` bayt) toplam sınırının oldukça altındadır ve açma bombası sınırlarıyla çevrimdışı olarak güvenle yüklenirler.

### Tier-B çalışma zamanı veri paketleri Tier-A paketlerinden nasıl farklıdır?

Tier-B paketleri, çekirdek ikili dosya içine paketlenmemesi gereken daha büyük veya farklı lisanslı topluluk kataloglarını (çalışma zamanı URL temizleme kuralları, genişletilmiş ATS slug'ları veya OSINT kullanıcı adı kural listeleri gibi) barındırır. Bunun yerine `bs sources sync`, bunları talep üzerine HTTPS üzerinden `PinnedResolver` SSRF koruması, SHA-256 doğrulaması ve kullanılamadığında temiz `--offline` geri dönüşüyle indirir.

### Beast Search'te katmanlar (overlays) ve BYO özel kaynaklar nedir?

Katmanlar, `sources/` altında (örneğin `finance.toml`, `legal.toml`, `safety.toml`, `leads.toml`, `markets.toml`, `trade.toml`, `ats.toml`, `feeds.toml`, `threat_feeds.toml`, `privacy_grades.toml` ve `startup-directories.toml`) seçilmiş herkese açık uç noktaları ve ayrıştırma ipuçlarını tanımlayan bildirim amaçlı TOML dosyalarıdır. Ayrıca `bs auth` ile `source:<id>` altında saklanan isteğe bağlı kapsamlı kimlik bilgileriyle kendi özel kaynaklarınızı (BYO custom sources) ekleyerek URL listelerini koda gömmeden komutları genişletebilirsiniz.

### Neden ana bilgisayara özgü talimat dosyaları yerine `AGENTS.md` kullanılıyor?

Beast Search araçtan bağımsız kalır; böylece desteklenen 12 MCP istemcisinin tamamında (`antigravity`, `claude`, `claude-code`, `claude-desktop`, `cursor`, `codex`, `gemini`, `vscode`, `windsurf`, `cline`, `zed` ve `opencode`) aynı şekilde çalışır. Kanonik ajan kılavuzunu `AGENTS.md` ve `rules/beast-search.md` içine yerleştirmek, her IDE satıcısı için birbirinden uzaklaşan kural dosyaları tutma zorunluluğunu ortadan kaldırır.

### `recipes/` altında kaç iş akışı reçetesi birlikte gelir?

`recipes/` içinde kullanıma hazır on JSON iş akışı ön ayarı bulunur: `consumer-vet-company.json`, `event-planner.json`, `expat-city-brief.json`, `founder-launch-scan.json`, `last30days-pulse.json`, `paper-code-audit.json`, `parent-recall-check.json`, `security-advisory-brief.json`, `storm-brief.json` ve `travel-brief.json`. Her ön ayar, özelleştirebileceğiniz veya inceleyebileceğiniz tekrarlanabilir çok adımlı bir brifing için gerçek `bs` adımlarını zincirler.

### `docs/` içinde kaç rehber var?

Depoda [docs/README.md](../../docs/README.md) adresinden indekslenen **68** Markdown rehberi bulunur. Bunlar temel web arama ve getirme, geliştirici/güvenlik/tasarım araçları, veri/piyasa/ticaret/keşif iş akışları, yerel dosya arama, 1 araçlı `bs_run` MCP kullanımı, `auth`, `analytics`, `hooks`, `runtime`, `monitoring` ve 4 SDK'nın tamamını kapsar.

### `v0.5.0` sürümünü kaç otomatik test doğruluyor?

Beast Search `v0.5.0`, **5,099** Rust testi (artı **53** doküman testi) ve **71** Go/Python/TypeScript SDK testi olmak üzere toplam **5,170** otomatik testle `0` başarısız ve `0` yoksayılmış test sonucuyla doğrulanmıştır. Kapsam birim testlerini, 53 eylemli `bs_run` sözleşme matrisini, `assert_cmd` CLI kontrollerini, `wiremock` HTTP hata enjeksiyonunu, `proptest` özellik testlerini ve `insta` altın anlık görüntülerini içerir.

### `bs` kurulumumun çevrimdışı çalıştığını doğrulamanın en hızlı yolu nedir?

Önce `bs --version`, ardından `bs status --json` çalıştırın. Her iki komut da sıfır ağ çağrısıyla tamamen çevrimdışı çalışır ve derlenmiş ikili sürümü, kanonik veri/önbellek yollarını, etkin çalışma zamanı varlık durumunu, paket sağlığını ve `redb` deposu durumunu temiz JSON olarak döndürür.

### `BS_OFFLINE=1` ayarlandığında `bs` nasıl davranır?

`BS_OFFLINE=1` ayarlamak Beast Search'e ve çalışma zamanı getiricisine giden indirmeleri ve uzak güncelleme kontrollerini atlamasını söyler. Çevrimdışı çalışabilen eylemler (`status`, `help`, `local`, `git`, `fonts`, `colors`, `apis`, `free`, `design` denetimi ve önbelleğe alınmış `PageCache` okumaları) çalışmaya devam ederken ağa bağımlı komutlar takılmak yerine temiz, açık çevrimdışı hata zarfları döndürür.

### `bs config` neyi kontrol eder?

`bs config`, ilk çalıştırma kapatma (`first_run_seen`), oturum hatırlatma eşikleri (`remind_after_sessions`) ve politika varsayılanları gibi kalıcı yerel tercihleri yönetir. Ayarları `bs-core::paths` tarafından çözümlenen tek kanonik işletim sistemi yapılandırma dizini altında saklar; böylece CLI, MCP ve yükleyici durumun nerede bulunduğunda mutabık kalır.

### Beast Search tam bir headless tarayıcının yerini alır mı?

Hayır. `bs`, Chromium'un bellek ayak izinin küçük bir kesriyle hızlı HTTP/TLS taklitli getirme, yapılandırılmış çıkarım, çoklu motor araması ve derlenmiş API sorgularında mükemmeldir. Gerçek DOM tıklamaları, çok adımlı görsel oturum açma akışları veya ekran görüntüsü piksel oluşturma gerektiren yoğun etkileşimli SPA'lar için `bs`'i özel bir tarayıcı otomasyon aracıyla eşleştirin.

### Beast Search betikler ve ajanlar için yapılandırılmış çıktıyı nasıl biçimlendirir?

Uyarılar ve tanılamalar `stderr` üzerinde kalırken `stdout` üzerinde makine tarafından okunabilir JSON yaymak için `--json` (veya `--json=true`) geçirin. Seçenek ön ayrıştırması `--` işaretinde durur ve tire ile başlayan düz sorguların CLI bayrağı yerine kullanıcı girdisi olarak ele alınmasını sağlar.

### Kullanıcı bilinmeyen bir alt komut veya yazım hatası girdiğinde ne olur?

Beast Search, Clap ve çalışma zamanı argüman hatalarını yakalar ve `code`, `message`, `retryable`, `did_you_mean`, `retry_example` ve `hint` içeren yapılandırılmış bir `ErrorEnvelope` döndürür. Hem insanlar hem de AI ajanları ham hata izlerinden bayrak sözdizimi tahmin etmek zorunda kalmadan hemen kendilerini düzeltebilir.

### `bs` bakımcıya herhangi bir telemetri gönderiyor mu?

Hayır. Beast Search'te sıfır eve telefon etme telemetrisi, sıfır çökme raporu işaretçisi ve sıfır arka plan analitik yüklemesi vardır. `bs analytics` aracılığıyla istenen isteğe bağlı kullanım ölçümleri, CSPRNG ile döndürülen günlük tuzlar ve 90 günlük saklama TTL'si ile yalnızca yerel olarak `redb` içinde saklanır.

### Neden `README.md` yanında `FEATURES.md`, `BENCHMARKS.md` ve `llms-full.txt` tutuluyor?

Farklı okuyucular farklı giriş noktalarına ihtiyaç duyar: [README.md](../../README.md) özlü bir genel bakış ve kurulum komutları sunar, [FEATURES.md](../../FEATURES.md) tüm iş akışlarını net tek satırlık satırlarda özetler, [BENCHMARKS.md](../../BENCHMARKS.md) `benchmarks/v0.5.0.json` içindeki yeniden üretilebilir ölçümleri belgeler ve [llms-full.txt](../../llms-full.txt) LLM indeksleme ve dokümantasyon araması için temiz bağlam paketler.

### `v0.5.0` sürümünde kullanımdan kaldırılmış eski cihaz içi yapay zekâ komutları veya sarmalayıcıları kaldı mı?

Önceki sürümlerden kalan eski bağımsız cihaz içi yardımcı modülü ve kullanımdan kaldırılmış SDK sarmalayıcıları `v0.5.0` sürümünde kaldırılmıştır. Eski bir yapılandırma veya betik hâlâ bu kaldırılan ayarlara başvuruyorsa `bs` başlatmayı başarısız kılmak yerine açık bir kullanımdan kaldırma uyarısı verir ve bunları yoksayar.

### Beast Search taranmış görüntü metin tanıma veya çok modlu görüntü çıkarımı yapar mı?

Hayır. Beast Search optik karakter tanıma motorları veya çok modlu görüntü anlama modelleri paketlemez. PDF'ler için `bs extract`, saf Rust metin ve düzen çıkarımı (`ToUnicode`/CMap metin katmanlarını temiz biçimde işleyerek) kullanır ve bir PDF taranmış göründüğünde onu özel bir araca yönlendirebilmeniz için bildirir.

### Beast Search 40'tan fazla iş akışını desteklerken ikili dosya boyutunu nasıl makul tutar?

Sürüm profili `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"` ve `trim-paths = "object"` ayarlarını etkinleştirir. Soğuk CLI yardımı, statik katalog oluşturucuları ve şema biçimlendiricileri de `#[optimize(size)]` ipuçları taşır; böylece nadiren çalıştırılan metinler sıcak komut önbelleklerini şişirmez.

### `bs` CLI komutları ile `bs_run` MCP eylemleri arasındaki fark nedir?

Her ikisi de aynı temel güvenli Rust alan crate'lerini (`bs-search`, `bs-extract`, `bs-dev`, `bs-jobs`, `bs-osint`, `bs-social`, `bs-local`, `bs-research`, `bs-crawl`) sunar. CLI insanlar ve kabuk betikleri için ergonomik alt komutlar, bayraklar ve terminal biçimlendirmesi sağlarken `bs mcp`, LLM araç çağırma token bütçeleri için optimize edilmiş **53** kanonik salt okunur eyleme sahip tek bir `bs_run` aracı sunar.

### Beast Search tamamen salt okunur bir dosya sistemi içinde çalışabilir mi?

Evet. Resmî Docker çağrısı, stdio MCP oturumları için `--read-only --cap-drop ALL --memory 64m` ile çalışır. Salt okunur eylemler ve `bs status --json`, veritabanı yolu diskte yokken asla SQLite/`redb` dosyaları oluşturmaya çalışmaz.

### `bs` getirilen web sayfalarından gelen istem enjeksiyonuna (prompt injection) karşı nasıl korur?

`wrap_untrusted` etkinleştirildiğinde (ajanlar için varsayılan öneri), getirilen ve aranan haricî metin `delimit_untrusted` aracılığıyla açık güvenilmeyen içerik sınır işaretçileri içine alınır. Bu, alt akıştaki AI ajanlarının pasif olarak alınan verileri güvenilir sistem veya kullanıcı talimatlarından ayırmasına yardımcı olur.

### `v0.5.0` sürümündeki `bs markets` (`#53`) eyleminin önemi nedir?

`markets`, `v0.5.0` sürümünde eklenen 53. kanonik eylemdir ve onlarca ülkede salt okunur küresel makro, merkez bankası, ticaret, SEC kayıtları, kripto/DeFi ve yaptırım listesi aramaları sunar. Çıktıların finansal tavsiye olmadığını hatırlatan zorunlu bir bilgilendirme feragatnamesiyle birlikte yapılandırılmış halka açık veriler döndürür.

### Beast Search crate'lerini doğrudan kendi Rust uygulamamın içine gömebilir miyim?

Evet. Çalışma alanı temiz kütüphane crate'leri ve oluşturucular, kancalar ve SSRF güvenli webhook yardımcıları içeren tipli `bs-sdk` crate'ini (`0.5.0`) sunar. Çalışma alanı lisansı `AGPL-3.0-only` olduğundan, türetilmiş ikili dosyaları veya barındırılan ağ hizmetlerini göndermeden önce alt akış dağıtım yükümlülüklerinizi doğrulayın.

### Bir özelliğin otomatik CI hattında kullanım için güvenli olup olmadığını nasıl kontrol ederim?

Çevrimdışı/salt okunur bayraklara (`--offline`, `--json`, `--quiet`, `--no-color`) bakın ve önce `bs status --json` kontrol edin. Tüm CLI komutları JSON `exit_code` alanıyla eşleşen deterministik çıkış kodları döndürür ve `bs audit --format sarif`, CI güvenlik panolarına uygun standart SARIF JSON yayar.

### README, dokümanlar ve SSS çevirilerini nerede bulabilirim?

Beast Search, `i18n/` içinde **19** dilde (`ar`, `bn`, `de`, `es`, `fr`, `hi`, `id`, `it`, `ja`, `ko`, `pl`, `pt-BR`, `ru`, `sw`, `ta`, `tr`, `ur`, `vi` ve `zh-CN`) senkronize dokümantasyon tutar. Her dil dizini temel dokümanları, `README.md` dosyasını ve 500 soruluk `FAQ.md` yapısını yansıtır.

## 2. Kurulum, TUI, 12 İstemci ve Kancalar

### Node.js olan bir makinede Beast Search kurmanın en hızlı yolu nedir?

Node.js 18 veya daha yenisinde `npx @priaansh-gupta/beast-search` (veya `npm install -g @priaansh-gupta/beast-search && bs install`) çalıştırın. npm başlatıcısı eşleşen platform sürüm arşivini indirir, SHA-256 sağlama toplamını kontrol eder ve Rust kurulu olmasına gerek kalmadan etkileşimli `bs install` kurulumunu başlatır.

### macOS veya Linux üzerinde Homebrew ile Beast Search nasıl kurulur?

`brew install priaansh-gupta/search/beast-search` çalıştırın. Homebrew `bs`'i doğrudan `PATH`'inize yerleştirir ve yükseltmelerin `brew upgrade beast-search` ile tekrarlanabilir kalması için formülde bildirilen sürüm arşivi sağlama toplamını izler.

### Windows üzerinde Scoop ile Beast Search nasıl kurulur?

`scoop bucket add search https://github.com/priaansh-gupta/search-scoop && scoop install beast-search` çalıştırın. Scoop tek `bs.exe` çalıştırılabilir dosyasını Yönetici ayrıcalıkları gerektirmeden veya sistem dizinlerini değiştirmeden kullanıcı profilinizde temiz biçimde yönetir.

### Cargo Binstall kullanarak Beast Search nasıl kurulur?

Halihazırda Rust araçları kullanıyorsanız hedef üçlünüz için önceden derlenmiş sürüm ikilisini almak üzere `cargo binstall bs-cli` çalıştırın. Bu, tüm 14 crate'lik çalışma alanını ve BoringSSL/TLS bağımlılıklarını sıfırdan derlemekten kurtarır.

### Python (`uvx` veya `pip`) ile Beast Search nasıl kurulur?

Node.js veya Rust kurmadan doğrulanmış ikili başlatıcıyı çağırmak için `uvx --from beast-search-cli bs --version` çalıştırın. Yerel `bs` CLI etrafında programatik Python sarmalayıcıları istediğinizde ayrı tipli Python SDK'sını (`pip install beast-search`) da kurabilirsiniz.

### Beast Search Docker üzerinden nasıl çalıştırılır?

Güçlendirilmiş bir stdio MCP sunucusu için `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp` çalıştırın. Konteyner tüm Linux yeteneklerini kaldırır, salt okunur kök dosya sistemini zorlar ve 64 MiB bellek sınırı içinde rahatça çalışır.

### Beast Search kaynaktan nasıl derlenir?

Rust `1.101.0` veya yenisini (önceden var olan geçişli TLS bağımlılığı için CMake, NASM ve platform C araç zincirinizle birlikte) kurun, ardından `cargo build --release -p bs-cli --locked` çalıştırın. Derlenen ikili dosya, fat LTO ve `trim-paths = "object"` etkin olarak `target/release/bs` (veya Windows'ta `target\release\bs.exe`) konumuna düşer.

### Önceden derlenmiş sürüm ikili dosyaları kurulum sırasında SHA-256 doğrulamasından geçiyor mu?

Evet. npm başlatıcısı (`@priaansh-gupta/beast-search`), Python CLI başlatıcısı (`beast-search-cli`), Homebrew formülü, Scoop bildirimi, Winget bildirimi ve AUR `PKGBUILD` tümü resmî sürüm yapıtlarına göre SHA-256 özetlerini sabitler. `bs update` ve `bs sources sync` içindeki çalışma zamanı indirmeleri de dosyaları değiştirmeden önce katı SHA-256 kontrolleri uygular.

### `bs install` hangi 12 AI kodlama istemcisini ve IDE'sini destekler?

`bs install` **12** istemciyi algılar ve yapılandırır: `antigravity`, `claude`, `claude-code`, `claude-desktop`, `cursor`, `codex`, `gemini`, `vscode`, `windsurf`, `cline`, `zed` ve `opencode`. Her istemci, kardeş MCP sunucularınızı değiştirmeden veya silmeden yalnızca beklediği yapılandırma biçimini alır.

### Dosya yazmadan önce `bs install`'ın neyi değiştireceğini nasıl önizlerim?

`bs install --dry-run` çalıştırın (isteğe bağlı olarak `--client <host>` ile birlikte). Dry-run modu dosya sisteminize dokunmadan her hedef yapılandırma yolunu ve önerilen değişikliği yazdırır; böylece onaylamadan önce düzenlemeleri denetleyebilirsiniz.

### Beast Search Google Antigravity'ye nasıl kurulur?

`bs install --client antigravity` çalıştırın. Yükleyici `bs_run` MCP sunucu yapılandırmasını kaydeder ve birleşik yetenek ile kural varlıklarını beklenen Antigravity eklenti düzenine kopyalar; böylece `bs` oturumlar genelinde hemen kullanılabilir olur.

### Beast Search `claude-code` CLI istemcisine nasıl kurulur?

`/plugin marketplace add priaansh-gupta/beast-search` ardından `/plugin install beast-search@beast-search` pazar yeri komutlarını kullanın veya `bs install --client claude-code` çalıştırın. `.claude-plugin/plugin.json` bildirimi `bs_run` MCP sunucusunu, birleşik yeteneği, kuralları ve fail-open kancaları temiz biçimde bağlar.

### Beast Search `claude-desktop` istemcisi için nasıl yapılandırılır?

`bs install --client claude-desktop` çalıştırın. Atomik yazmalarla `claude-desktop` JSON MCP sunucu yapılandırmasını güvenle günceller ve mevcut sunucuları olduğu gibi korur.

### Beast Search Cursor'a nasıl bağlanır?

`bs install --client cursor` çalıştırın. Bu, MCP sunucu girdisini `.cursor-plugin/plugin.json` ve `.cursor/rules/beast-search.mdc` ile birlikte kurar; böylece Cursor ajanları `bs_run`'ı keşfeder ve token bütçesi varsayılanlarını otomatik olarak izler.

### Beast Search `codex` CLI istemcisine nasıl bağlanır?

`bs install --client codex` çalıştırın. Codex CLI'ın beklediği yapılandırma biçimini kullanarak `.codex-plugin/plugin.json` bildirimini ve `bs_run` MCP komutunu kaydeder.

### Beast Search `gemini` CLI istemcisine nasıl bağlanır?

`bs install --client gemini` çalıştırın. `gemini-extension.json` dosyasını yapılandırır ve `bs_run` stdio sunucusunu bağlar; böylece `gemini` CLI istemcisi 53 kanonik salt okunur eylemin tamamını çağırabilir.

### Beast Search VS Code, OpenCode, Windsurf, Cline veya Zed'e nasıl bağlanır?

`bs install --client vscode` (veya `opencode`, `windsurf`, `cline` veya `zed`) çalıştırın ya da TUI içinde etkileşimli olarak birden fazla istemci seçmek için bayraksız `bs install` başlatın. Her istemci bağdaştırıcısı, o düzenleyicinin stdio MCP sunucuları için beklediği tam şemayı yazar.

### Renkler devre dışı bırakıldığında Clack tarzı etkileşimli TUI nasıl davranır?

`NO_COLOR` ayarlandığında veya `TERM=dumb` olduğunda Rusty TUI otomatik olarak ANSI kaçış kodları olmadan temiz düz ASCII istemlerine geçer. Ayrıca `allow_local_roots` ayarını örtük olarak genişletmeyi reddeder, siz açıkça izin vermedikçe yerel dosya sistemi erişimi fail-closed kalır.

### `bs install` mevcut MCP sunucularımın üzerine yazar mı?

Hayır. Yükleyici her istemcinin mevcut yapılandırmasını ayrıştırır, yalnızca `beast-search` girdisini birleştirir ve kardeş MCP sunucu tanımlarını, desteklenen yerlerde yorumları ve ilgisiz ortam değişkenlerini korur.

### Beast Search tüm yapılandırılmış IDE'lerden temiz biçimde nasıl kaldırılır?

`bs uninstall` çalıştırın. Yalnızca `bs install` tarafından oluşturulan girdileri geri alır; kardeş MCP sunucularına ve ilgisiz IDE ayarlarına dokunmaz.

### `bs install` CI veya dotfile betiklerinde etkileşimsiz olarak çalıştırılabilir mi?

Evet. `--client <name>` (veya `--dry-run` gibi açık bayraklar) geçmek etkileşimli terminal istemlerinde engellenmeyi önler; böylece yeni geliştirici dizüstü bilgisayarlarında veya devcontainer'larda kurulumu otomatikleştirebilirsiniz.

### `skills/beast-search/` altındaki birleşik yetenek düzeni nedir?

`v0.5.0`, ajan bağlam pencerelerine 31 ayrı yetenek klasörü dağıtmak yerine `skills/beast-search/references/` altında **7** tembel yüklemeli referans rehberiyle eşleştirilmiş **1** birleşik yetenek (`skills/beast-search/SKILL.md`) sunar: `academia-security.md`, `auth-safety.md`, `business-life.md`, `dev-design-audit.md`, `local-analytics.md`, `research-web.md` ve `social-media-news.md`. Bu, gerektiğinde derin alan kılavuzunu korurken boşta token ek yükünü minimumda tutar.

### Neden tek bir devasa `SKILL.md` yerine 7 tembel referans dosyası var?

Oturum başlangıcında her alan bayrağını ve örneğini yüklemek her turda binlerce bağlam tokenını boşa harcar. Derin kılavuzu 7 odaklı dosyaya bölmek, bir ajanın yalnızca kullanıcının mevcut isteğiyle ilgili referans dosyasını (`research-web.md` veya `dev-design-audit.md` gibi) okumasını sağlar.

### `hooks/hooks.json` ve `bs hook`'un amacı nedir?

`hooks/hooks.json`, kırılgan satır içi `node -e` betikleri yerine `bs hook`'u çağıran hafif yaşam döngüsü kancaları bildirir. `stdin` üzerinde JSON okur ve `stdout` üzerinde JSON yazar; böylece düzenleyiciler IDE başlatmalarını yavaşlatmadan tutarlı, Node'suz oturum başlangıç ipuçları alır.

### `bs hook` başarısız olursa, zaman aşımına uğrarsa veya ikili dosyayı bulamazsa ne olur?

`bs hook` fail-open olacak şekilde tasarlanmıştır: `0` ile çıkar ve `{}` çıktısı verir; böylece eksik bir ikili dosya, kısıtlı ortam veya beklenmeyen yük kodlama oturumunuzu asla engellemez veya bozmaz. Ayrıca `CI=1` değerini algılar ve otomatik hatlarda sessiz kalır.

### `bs hook` Linux, macOS ve Windows'ta ne kadar hızlıdır?

`bs hook` Linux/macOS'ta `50 ms`'nin oldukça altında ve Windows'ta `200 ms`'nin altında kalacak şekilde tasarlanmıştır. Sıfır Node.js VM başlangıcıyla küçük bir Rust çağrısı olarak doğrudan çalıştığı için IDE kancalarına ihmal edilebilir bir gecikme ekler.

### `bs hook` Windows'ta ikili dosya yolu boşluk içerdiğinde çalışır mı?

Evet. Windows kanca işleme yolları doğru biçimde tırnak içine alır ve Rust `1.101` `CommandExt::inherit_handles` ile `ExitCodeExt` iyileştirmelerini kullanır; böylece `C:\Program Files\` veya boşluk içeren kullanıcı klasörleri altındaki yollar kabuk bölme hataları olmadan güvenilir biçimde çalışır.

### Eski kök `hooks.json` dosyası `v0.5.0` sürümünde neden kaldırıldı?

Önceki sürümlerde farklı JSON şemalarına sahip iki çakışan kanca dosyası tutuluyordu. `bs hook` tarafından desteklenen `hooks/hooks.json` üzerinde birleşmek, eklentiler arasındaki şema sapmasını ortadan kaldırır ve satır içi JavaScript tek satırlıklarına duyulan ihtiyacı kaldırır.

### Depo kökündeki `server.json` nedir?

`server.json`, Beast Search'ün `bs_run` sunucusunu, sürümünü (`0.5.0`), depo URL'sini ve özlü açıklamasını (`<= 100` karakter) tanımlayan MCP Registry meta veri bildirimidir. Otomatik kontroller sürümünün `Cargo.toml` ve eklenti bildirimleriyle senkronize kaldığını doğrular.

### `mcpb/manifest.json` nedir?

`mcpb/manifest.json`, Beast Search'ü tek `bs_run` aracını sunan bir MCP Paketi (`.mcpb`) olarak paketler. MCP paketi uyumlu masaüstü istemcilerinin manuel JSON düzenlemesi olmadan meta verileri, sürüm uyumluluğunu ve başlatma argümanlarını incelemesini sağlar.

### `bs install` `local` dosya sistemi eylemini otomatik olarak etkinleştirir mi?

Hayır. Varsayılan olarak `allow_local_roots` boş bir dizi (`[]`) olarak yazılır ve siz izin verilen dizinleri açıkça yapılandırana kadar tüm yerel yollu MCP eylemlerini fail-closed tutar. Bu, yeni bağlanan bir AI ajanının diskteki rastgele dosyaları beklenmedik biçimde okumasını önler.

### `bs` yerel yollu MCP eylemleri için izin verilen dizinleri nasıl geçiririm?

MCP sunucu argümanlarınızda veya istemci yapılandırmanızda `allow_local_roots` ayarını ajanın incelemesini istediğiniz tam mutlak dizinlerle (örneğin etkin proje çalışma alanınız) açıkça yapılandırın. Hassas sistem yolları ve kimlik bilgisi dosyaları izin verilen köklerin içinde bile engellenmeye devam eder.

### `bs update` ikili dosyayı güvenle nasıl yükseltir?

`bs update` en son sürüm bildirimini kontrol eder, indirilen arşivin SHA-256 özetini (ve geçerli olduğunda ayrılmış imzasını) doğrular ve çalıştırılabilir dosyanın atomik değişimini gerçekleştirir. `BS_OFFLINE=1` veya `--quiet` etkinse etkileşimli gürültüyü bastırır veya ağ kontrollerini temiz biçimde atlar.

### Kurulumdan sonra Tier-A/Tier-B veri paketlerini nasıl doğrular ve senkronize ederim?

Yerel paket bütünlüğünü, SHA-256 özetlerini ve lisans meta verilerini çevrimdışı kontrol etmek için `bs sources verify` veya güncellenmiş Tier-B çalışma zamanı paketlerini HTTPS üzerinden almak için `bs sources sync` çalıştırın. Çevrimdışıysanız `bs sources sync --offline` mevcut doğrulanmış önbellekleri önemli hata vermeden korur.

### Beast Search verilerini, önbelleğini ve yapılandırma dosyalarını nerede saklar?

`bs-core::paths` CLI, MCP ve yükleyici genelinde işletim sistemine uygun tek bir kanonik temel dizin çözümler: Windows'ta `%LOCALAPPDATA%`/`%APPDATA%`, macOS'ta `~/Library/Application Support` ve `~/Library/Caches`, Linux'ta `$XDG_DATA_HOME`/`$XDG_CACHE_HOME`/`$XDG_CONFIG_HOME` kurallarını kullanır. Eski dört dizin aramasının tamamını birleştirmek bölünmüş önbellekleri ve uyumsuz `status --json` çıktılarını önler.

### Beast Search'ün önbelleğini veya verilerini diskte sakladığı yeri geçersiz kılabilir miyim?

Evet, `bs-core::paths` tarafından dikkate alınan standart XDG/OS ortam değişkenleri, ana kullanıcı profilinizi kirletmeden önbellekleri taşımanıza veya geçici CI test çalıştırmalarını yalıtmanıza olanak tanır.

### Kurulu `bs` sürümünün IDE'min başlattığı MCP sunucusuyla eşleştiğini nasıl doğrularım?

Terminalinizde `bs --version` çalıştırın ve `bs status --json` veya IDE'nizin MCP denetçisinde bildirilen `version` ile karşılaştırın. `PATH` üzerinde birden fazla kopyanız varsa (örneğin hem Scoop hem Cargo), `which bs` (Linux/macOS) veya `Get-Command bs` (PowerShell) hangi ikili dosyanın öncelikli olduğunu gösterir.

### Antivirüsüm Windows'ta yeni derlenmiş bir Rust ikili dosyasını işaretlerse ne yapmalıyım?

Windows Defender bazen `target/` veya `.tmp/` içindeki yeni oluşturulan imzasız ikili dosyalarda sezgisel taramalar gerçekleştirir. Geliştirme `target/` dizininiz için yerel bir dışlama eklemek derlemeler sırasında tekrarlanan G/Ç duraklamalarını önler; resmî sürüm ikili dosyaları doğrulama için her zaman yeniden üretilebilir SHA-256 sağlama toplamlarıyla birlikte gelir.

### `bs install` zaten kurulu bir istemci yapılandırmasını güncellemeyi destekler mi?

Evet. `bs install --client <host>` komutunu yeniden çalıştırmak, mevcut `beast-search` bloğunu girdileri çoğaltmadan geçerli ikili dosya yolu ve `v0.5.0` varsayılanlarıyla idempotent olarak günceller.

### `bs` kabuk tamamlamaları kuruyor mu?

Evet, CLI standart tamamlama oluşturma seçenekleri sunar; böylece Bash, Zsh, Fish ve PowerShell kullanıcıları alt komutları ve bayrakları doğrudan terminallerinde sekmeyle tamamlayabilir.

### `bs install` neden artık MCP `--mode` veya `--tools` bayraklarını kabul etmiyor?

`v0.5.0` sürümünde MCP sunucusu, kullanıcılardan kafa karıştırıcı birden fazla araç gösterme modu arasında seçim yapmalarını istemek yerine her zaman tek birleşik `bs_run` aracını sunar. Bir ajanın hangi eylemleri çağırabileceğini kısıtlamak için sunucu ortamında `BS_POLICY_PROFILE`, `BS_ALLOW_ACTIONS` veya `BS_DENY_ACTIONS` ayarlayın.

### `extract --mode structured` gibi alan düzeyindeki `--mode` bayrakları hâlâ destekleniyor mu?

Evet. Yalnızca eski MCP sunucu gösterme `--mode` bayrağı kaldırılmıştır. `bs extract --mode structured` veya `bs prospects --mode ...` gibi alana özgü bayraklar etkin ve değişmeden kalır.

### `bs mcp`'yi stdio yerine Akışlı HTTP (Streamable HTTP) modunda nasıl çalıştırırım?

`bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"` başlatın. Açık bir taşıyıcı token ile geri döngüye (`127.0.0.1`) bağlanmak, yerel arama sunucunuzu bir LAN arayüzünde kimlik doğrulamasız açığa çıkarmayı önler.

### Birden fazla IDE penceresi aynı anda stdio üzerinden `bs mcp`'ye bağlanabilir mi?

Evet. Her IDE penceresi genellikle kendi hafif `bs mcp` stdio sürecini (boşta `~11–12 MiB` RSS) başlatır. `redb` deposu ve spooling katmanı eşzamanlı işlemler arası erişimi analitik veya önbellek durumunu bozmadan güvenle yönetir.

### Önceden derlenmiş ikili dosyası olmayan bir platformda `npm` aracılığıyla `bs` kurulursa ne olur?

npm başlatıcısı desteklenmeyen işletim sistemi/mimari üçlülerini temiz biçimde algılar, `cargo install` veya Rust `1.101+` ile kaynaktan derlemeye işaret eden bilgilendirici bir hata yazdırır ve bozuk bir saplama kurmak yerine sıfır olmayan bir çıkış koduyla çıkar.

### Beast Search kurulumu yönetici veya `sudo` ayrıcalıkları gerektirir mi?

Hayır. npm genel kullanıcı önekleri, Homebrew (Apple Silicon), Scoop, `cargo binstall`, `uvx` ve `bs install` tümü kullanıcı tarafından yazılabilir dizinlerde çalışır.

### `claude-code` veya `cursor`'ın okuduğu tam JSON bildirimini nasıl incelerim?

Depo kökünde doğrudan `.claude-plugin/plugin.json`, `.cursor-plugin/plugin.json`, `.codex-plugin/plugin.json`, `gemini-extension.json` veya `plugin.json` dosyalarını inceleyin. Tüm bildirimler `the manifest sync check` tarafından `0.5.0` sürümüne kilitlenir.

### `bs install` kurulumdan sonra neden `bs status --json` veya sürüm uyumluluğunu kontrol eder?

Kurulumdan hemen sonra ikili dosyanın temiz çalıştığını doğrulamak, düzenleyicinize geri dönmeden önce eksik `PATH` girdilerini, izin sorunlarını veya uyumsuz çalıştırılabilir dosya yollarını yakalar.

### Beast Search'ün `bs_run`'ını bir IDE'de kurulu tutup diğerinden kaldırabilir miyim?

Evet. Aynı makinede yapılandırılmış diğer IDE'lere dokunmadan yalnızca o istemcinin kaydını kaldırmak için `bs uninstall --client <host>` kullanın.

### TUI aynı anda birden fazla istemci seçmeyi destekler mi?

Evet. `bs install` komutunu etkileşimli olarak çalıştırmak, makinenizde algılanan istemcileri gösteren Clack tarzı çoklu seçim kontrol listesini açar; böylece tek seferde birkaç düzenleyiciyi açıp kapatabilirsiniz.

### Önceki `v0.4.x` kurulumundan `v0.5.0` sürümüne nasıl yükseltme yaparım?

Paket yöneticiniz veya `bs update` aracılığıyla ikili dosyayı güncelleyin, ardından eski çok araçlı MCP yapılandırmasından ve eski `node -e` kancalarından birleşik `bs_run` sunucusuna ve `bs hook` ikili dosyasına geçmek için `bs install` komutunu yeniden çalıştırın. Kaldırılan eski bayrakların tam listesi için [UPGRADING.md](../../UPGRADING.md) dosyasına bakın.

### Yükseltmeden sonra eski `hooks.json` girdilerine ne olur?

`bs install` komutunu yeniden çalıştırmak, eski kanca kayıtlarını doğrudan `bs hook`'a işaret eden yeni `hooks/hooks.json` tanımıyla değiştirir. Artık yalnızca oturum başlangıç kancalarını çalıştırmak için Node.js kurulu olması gerekmez.

### `bs`, `libdbus-1-dev` olmadan Linux `musl` statik derlemelerini destekler mi?

Evet. Anahtarlık entegrasyonu, `x86_64-unknown-linux-musl` üzerinde `sync-secret-service` / `libdbus-1-dev` C bağımlılıklarını çekmeden `keyring` v4 modüler yerel arka uçlarını kullanır. Çalışma zamanında işletim sistemi anahtarlık deposu yoksa `bs auth`, `KEYRING_UNAVAILABLE` ile fail-closed olur.

### `bs mcp` stdio sunucumun PowerShell veya Bash'ten temiz başladığını nasıl test ederim?

`stdin` üzerinden `bs mcp`'ye bir JSON-RPC `initialize` isteği ve ardından `tools/list` gönderin veya [docs/mcp.md](../../docs/mcp.md) içindeki hızlı Python duman kontrolünü çalıştırın. `readOnlyHint: true` ve `0` stderr hatasıyla döndürülen tam olarak bir araç (`bs_run`) görmelisiniz.

### Windows, macOS ve Linux ikili dosyaları işlevsel olarak aynı mıdır?

Evet. 14 crate'in tamamı aynı `bs_run` şemaları, 53 kanonik eylem, paket yükleyicileri ve JSON hata zarflarıyla üç işletim sisteminin tamamında derlenir. Küçük farklılıklar işletim sistemine özgü anahtarlık arka uçları, kanonik önbellek dizinleri ve Windows'a özgü yol/tanıtıcı hijyeni (`inherit_handles`, 8.3 engelleme listesi kontrolleri ve yeniden adlandırma deneme gecikmesi) ile sınırlıdır.

## 3. `bs_run` MCP, `batch` ve Token Bütçeleri

### 1 araçlı `bs_run` MCP mimarisi nedir?

`bs mcp`, her LLM istemine onlarca ayrı MCP araç şeması kaydetmek yerine `bs_run` adlı tek bir araç sunar. Çağıranlar `action` (**53** kanonik eylemden biri) ve kompakt tipli parametreler veya `params_json` geçirir; bu da her alan crate'inde tam yeteneği korurken boşta araç tanımı token ek yükünü çarpıcı biçimde azaltır.

### Beast Search neden 48 ayrı MCP aracını `bs_run` ile değiştirdi?

48 ayrıntılı JSON şeması kaydetmek, bir ajan çoğu aracı hiç çağırmasa bile her turda binlerce token tüketir. Tek bir `bs_run` tanımı bağlamda kompakt kalır, isteğe bağlı tembel `action: "help"` kartlarıyla (`<350` token) eşleşir ve daha küçük veya hızlı modellerde araç seçimi kafa karışıklığını ortadan kaldırır.

### `bs_run` hangi MCP araç açıklamalarını (annotations) bildirir?

`bs_run`, `readOnlyHint: true`, `destructiveHint: false` ve `idempotentHint: true` bildirir. 53 eylemin tamamı MCP modunda salt okunur çalıştırma anlamını zorlar (örneğin `watch` ve `analytics` yalnızca durumu inceler ve `skill_search` açıkça izin verilmedikçe beklenmeyen disk yazmalarını reddeder).

### `bs_run` JSON şeması `strict: true` işlev çağırma doğrulayıcılarıyla uyumlu mu?

Evet. Otomatik `jsonschema` doğrulaması, `bs_run` şemasının katı yapılandırılmış çıktı doğrulayıcıları tarafından reddedilen `oneOf`, `anyOf` ve `maxItems` yapılarından kaçındığını doğrular. Bildirilen her özellik öngörülebilir JSON Schema türlerini izler; böylece katı işlev çağırma API'leri onu değiştirmeden kabul eder.

### `bs mcp` hangi MCP protokol sürümlerini bildirir?

`bs mcp`, `initialize` sırasında varsayılan olarak `2025-11-25` kullanır ve `server/discover` üzerinden hem `2026-07-28` hem de `2025-11-25` sürümlerini bildirir. Statik keşif ve araç listesi yanıtları gereksiz yeniden yüklemeleri önlemek için bir önbellek TTL ipucu (`DEFAULT_CACHE_TTL_MS = 300_000`) içerir.

### `action="help"` token kullanımını nasıl düşük tutar?

`action: "help"` (ve isteğe bağlı bir `topic` / eylem adı) ile `bs_run` çağırmak, eylemin amacını, temel bayraklarını ve minimal bir örneği açıklayan `350` tokenın altında özlü bir kart döndürür. Ajanlar ayrıntılı parametre dokümanları için yalnızca çalıştırmak üzere oldukları belirli eylemin maliyetini öder.

### `BS_POLICY_PROFILE`, `BS_ALLOW_ACTIONS` ve `BS_DENY_ACTIONS` nedir?

Bunlar `bs_run` için `ActionPolicy`'yi yapılandıran sunucu taraflı başlangıç ortam değişkenleridir. `BS_POLICY_PROFILE=read-only` ayarlamak `watch`, `analytics` ve `local` eylemlerini hariç tutar; `BS_ALLOW_ACTIONS` virgülle ayrılmış bir izin listesi alır ve `BS_DENY_ACTIONS` virgülle ayrılmış bir engelleme listesi alır.

### `ActionPolicy` ortam değişkenleri arasındaki öncelik sırası nedir?

Öncelik kesinlikle `deny_actions` > `allow_actions` > `profile` şeklindedir. Bir eylem `BS_DENY_ACTIONS` içinde yer alıyorsa, `BS_ALLOW_ACTIONS` içinde görünse veya `BS_POLICY_PROFILE` tarafından izin verilse bile engellenir.

### `v0.5.0` sürümünde `bs_config`'e ne oldu?

`bs_config`, çalışma zamanı politika değişikliğini bir AI ajanına açmak en az ayrıcalık sınırlarını zedeleyeceği için MCP yüzeyinden kaldırıldı. Politika filtreleme artık yalnızca başlangıç ortam değişkenleri (`BS_POLICY_PROFILE`, `BS_ALLOW_ACTIONS`, `BS_DENY_ACTIONS`) aracılığıyla ana bilgisayar tarafından kontrol edilmektedir.

### `DEFAULT_MCP_MAX_CHARS` nedir ve neden vardır?

`DEFAULT_MCP_MAX_CHARS`, `120_000` karakterdir. Çağıranlar açık `max_chars` ve `budget_tokens` değerlerini atladığında `bs mcp` bu giden tavanı uygular; böylece büyük sayfalar stdio JSON-RPC çerçeve sınırlarını taşırmadan önce sıkıştırma ve diske taşma (spill-to-disk) temiz biçimde devreye girer.

### `budget_tokens` `bs_run` eylemlerinde nasıl çalışır?

`budget_tokens` geçmek `bs`'e araç çıktısını yaklaşık olarak o token ödeneğine sığacak şekilde sıkıştırmasını, sıralı paketlemesini veya kırpmasını söyler. Arama, getirme, çıkarım, araştırma ve toplu iş akışlarında tutarlı biçimde uygulanır; böylece ajanlar tek bir gürültülü web sayfasında bağlam pencerelerini patlatmaz.

### `max_chars` ile `budget_tokens` arasındaki fark nedir?

`max_chars` karakter cinsinden kesin bir sert tavan belirlerken `budget_tokens` yaklaşık bir LLM token sayısını hedefler ve daha akıllı yapısal sıkıştırmayla (başlıkları, kod bloklarını ve sondaki imleç meta verilerini koruyarak) eşleşir. Her ikisi de UTF-8 karakter sınırlarına uyar; böylece çıktı asla çok baytlı bir karakteri bölmez.

### `text_only: true` ne yapar?

`text_only: true` etkinleştirildiğinde araç yanıtlarındaki dekoratif işaretlemeler, gereksiz meta veri kalıpları ve düşük sinyalli biçimlendirmeler temizlenir. Bir ajanın yalnızca temiz okunabilir gerçeklere ihtiyaç duyduğu araştırma ve arama döngüleri için önerilen varsayılandır.

### `wrap_untrusted: true` ne yapar?

`wrap_untrusted: true` etkinken web aramalarından, getirilen sayfalardan, beslemelerden veya yerel belgelerden döndürülen haricî metinler `delimit_untrusted` aracılığıyla açık sınır ayırıcılarıyla sarılır. Bu, LLM istemcilerine pasif olarak alınan verileri yürütülebilir talimatlardan ayıran net bir yapısal sinyal verir.

### `PageCache` büyük getirilen belgeleri nasıl sayfalar?

`PageCache` aşırı büyük yanıtları UTF-8 güvenli karakter ofsetlerinde (sayfa başına `PAGE_CHARACTERS = 40_000`) dilimler ve çağıranların uzak sunucudan yeniden istekte bulunmadan sonraki dilimleri alabilmesi için bir imleç döndürür. Sayfalama, sondaki imleç alt bilgisini kırpma dışında korur; böylece ajanlar yerlerini asla kaybetmez.

### `css_selector` hâlâ `PageCache`'ten yararlanır mı?

Evet. `v0.5.0` sürümünde `tools_exec.rs`, `css_selector` çıkarımlarını önbelleği atlamak yerine `PageCache` üzerinden yönlendirir. Bu, ajanların aynı getirilen belgenin birden fazla dilimini veya seçicisini sıfır yinelenen ağ trafiğiyle hızla incelemesini sağlar.

### `PageCache` yanıtlarındaki `snapshot_hash` nedir?

`snapshot_hash`, önbelleğe alınmış sayfa anlık görüntülerine eklenen deterministik bir içerik özetidir. Ajanların sayfalanmış iki okumanın tam olarak aynı yakalanmış belgeden gelip gelmediğini veya temel sayfanın çağrılar arasında yenilenip yenilenmediğini doğrulamasına yardımcı olur.

### `SessionDedup` çok turlu arama oturumlarında ne yapar?

`SessionDedup`, geçerli MCP oturumunda halihazırda yüzeye çıkan URL'leri izler; böylece tekrarlanan `search` veya `search_batch` çağrıları yinelenen URL'leri otomatik olarak filtreleyebilir. Bu, bağlam tokenlarından tasarruf sağlar ve keşfi yeni doğrulayıcı kaynaklara yönlendirir.

### `coerce.rs` nedir ve daha küçük modellere nasıl yardımcı olur?

`coerce.rs`, sahip olan Rust crate'ine yönlendirmeden önce dizeye dönüştürülmüş tam sayılar/mantıksal değerler, eski araç takma adları veya biraz yanlış adlandırılmış sarmalayıcı alanları gibi küçük argüman tuhaflıklarını normalleştirir. Ayrıca çakışan argümanları algılar ve bir çağrı güvenle onarılamadığında kendi kendini onaran hata mesajları üretir.

### 12 `params_json` grubu nasıl çalışır?

`strict: true` JSON şema modunda üst düzey `bs_run` şemasını düz ve kompakt tutmak için alana özgü isteğe bağlı parametreler bir JSON dizesi olarak `params_json` içinde geçirilebilir. Dağıtıcı ayrıştırılan nesneyi hedef eylemin beklenen şemasına göre kesinlikle doğrular ve bilinmeyen veya çakışan anahtarları net tanılamalarla reddeder.

### Bir ajan `params_json` içinde hatalı biçimlendirilmiş JSON geçirirse ne olur?

Dağıtıcı hatalı JSON'u `code`, `message`, `did_you_mean` ve `expected_schema` içeren yapılandırılmış bir `ErrorEnvelope` ile hemen reddeder. Parametre ayrıştırması başarısız olduğunda hiçbir kısmi ağ çağrısı veya yan etki yürütülmez.

### `bs_run` `batch` nedir ve kaç adım çalıştırabilir?

`batch` eylemi tek bir çağrıda **32** adıma kadar (`MAX_BATCH_STEPS = 32`) bir yönlendirilmiş döngüsüz grafiği (DAG) yürütür. Bağımsız adımlar eşzamanlı çalışırken bağımlı adımlar `depends_on` ve `$prev.<id>` aracılığıyla başvurulan yukarı akış çıktılarını bekler.

### `batch` içinde kaç yaprak eyleme izin verilir?

53 kanonik eylemin **52**'sine `batch` adımları içinde izin verilir. Sınırsız iç içe geçmeyi, yığın tükenmesini veya güçlendirme saldırılarını önlemek için `batch` içinde özyinelemeli `batch` açıkça yasaktır.

### `$prev.<id>` enterpolasyonu `batch` DAG'lerinde nasıl çalışır?

Önceki bir adıma benzersiz bir `id` atayın, sonraki bir adımın `depends_on` listesinde bildirin ve çıktısına `$prev.<id>` ile başvurun. Enterpolasyon, uygun JSON kaçışıyla JSON AST düzeyinde çalışır; böylece adım 1 tarafından döndürülen düşmanca web metni adım 2'ye rastgele JSON anahtarları veya sözdizimi enjekte edemez.

### `batch`'in gizli anahtar sızdırmasını veya güven sınırlarını aşmasını ne engeller?

`batch`, araç bazlı kirlenme (taint) engellemesini (`is_taint_blocked_arg`) zorlar: güvenilmeyen uzak adımlardan türetilen çıktılar `local.*`, `pkg.manifest`, `colors.from_image`, `design.lint`, `skill_search.{target,verify_pin}` ve `git.{target,subpath}` genelinde yerel yol veya hassas parametrelere (`params_json` dâhil) enjekte edilemez. Gizli anahtar temizleme ayrıca toplanmış adım çıktılarını döndürmeden önce hassas kimlik bilgisi kalıplarını temizler.

### Güvenilmeyen bir `fetch` sonucu neden bir `batch` DAG içinde `local`'e beslenemez?

Uzak web sayfası içeriğinin yerel dosya sistemi yollarını seçmesine izin vermek doğrudan bir istem enjeksiyonundan dosya sızdırma zinciri oluşturur. Sunucu operatörü `allow_local_roots` ayarını açıkça yapılandırmış olsa bile kirlenme izleme bu veri akışını koşulsuz olarak engeller.

### `batch` ve `fetch_batch` içindeki `MAX_CONCURRENT_PER_HOST` nedir?

`MAX_CONCURRENT_PER_HOST`, `2`'dir. Bir çağıran daha yüksek genel `max_concurrency` istese bile `bs`, kaynak sunuculara aşırı yüklenmekten veya anında `429` hız sınırlarını tetiklemekten kaçınmak için aynı ana bilgisayar adını hedefleyen eşzamanlı istekleri kısıtlar.

### Bir `batch` DAG yürütmesi için toplam zaman aşımı nedir?

`total_timeout_ms` varsayılan olarak `120_000` milisaniyedir (`2` dakika). Bu, tek bir takılan yukarı akış ana bilgisayarının veya uzun bir bağımlılık zincirinin bir ajan turunu süresiz olarak kilitlemesini önler.

### Bir `batch` çalıştırması içinde `outputs_by_id` ne kadar büyüyebilir?

Bellek içi `outputs_by_id` haritası toplam `1 MiB` ile sınırlıdır. Bu, alt akış `$prev.<id>` adımları için cömert yapılandırılmış özetleri korurken ağır 32 adımlı DAG'ler altında belleği sınırlı tutar.

### Bir `batch` adımının içinde `select` ve `compact` ne yapar?

`select`, ileriye aktarmadan veya modele döndürmeden önce bir adımın sonucundan yalnızca ihtiyacınız olan JSON alanlarını çıkarır ve `compact` ayrıntılı düz metin gövdelerini kırpar. Her ikisini birleştirmek, 32 adımlı araştırma iş akışlarını hızlı ve token bütçelerinin oldukça içinde tutar.

### `batch` yerine ne zaman `search_batch` kullanmalıyım?

Basitçe en fazla **5** bağımsız arama sorgusunu (`MAX_BATCH_QUERIES = 5`) paralel çalıştırmak ve sıralı sonuçları birlikte incelemek istediğinizde `search_batch` kullanın. Heterojen eylemlere (`search` → `fetch` → `extract` → `audit` gibi) veya `$prev.<id>` bağımlılık zincirlemesine ihtiyacınız olduğunda `batch` kullanın.

### `batch` yerine ne zaman `fetch_batch` kullanmalıyım?

Ana bilgisayar başına eşzamanlılık sınırları altında paralel olarak indirilip çıkarılacak en fazla **8** somut URL'niz (`MAX_BATCH_URLS = 8`) zaten olduğunda `fetch_batch` kullanın. URL'ler önceki bir adıma bağlı olduğunda veya birden fazla alanı karıştırdığında `batch` kullanın.

### `fetch_batch` kendi CLI alt komutu olarak sunuluyor mu?

Hayır, `fetch_batch` bir MCP `bs_run` eylemidir (ve betiklerin genellikle `bs fetch`'i paralel olarak çağırdığı veya `bs batch` kullandığı bağımsız CLI yüzeyinde belgelenmiş bir eksiktir). 4 SDK eşlik matrisinin tamamı bu ayrımı açıkça belgeler.

### `search` için varsayılan ve maksimum `limit` nedir?

Sorgu başına `DEFAULT_LIMIT` `8` sonuç ve `MAX_LIMIT` `20` sonuçtur. Sıkı sıralanmış 8 sonuç döndürmek, çoğu kodlama ve araştırma sorgusu için geri çağırma ve token verimliliği arasındaki en iyi dengeyi yakalar.

### Bir arama parçacığı kırpılmadan önce ne kadar uzun olabilir?

`MAX_SNIPPET` `500` karakterdir; bundan sonra `bs` bir karakter sınırında temiz biçimde `"…"` ekler. Bu, sorgu terimlerini içeren temel cümleyi kaybetmeden arama listelerini taranabilir tutar.

### `map` üzerindeki `MAX_MAP_URLS` ve `MAX_MAP_TIMEOUT_MS` nedir?

Çağrı başına keşfedilen URL'ler için `MAX_MAP_URLS` `100` ve `MAX_MAP_TIMEOUT_MS` `30_000` milisaniyedir (`30` saniye). Bu varsayılanlar, site haritalamanın tüm alan adlarını sonsuza kadar taramadan yapılandırılmış site haritalarını ve bağlantı grafiklerini hızla döndürmesini sağlar.

### `bs_run`, Markdown sıkıştırırken kod bloklarını temizler mi yoksa korur mu?

`bs-core::compact.rs`, beş çit tarayıcısının tamamında dinamik çit genişliklerini izler; böylece kod blokları asla alt akış Markdown işlemesini bozacak şekilde çit ortasından dilimlenmez. Bilgi dizeleri güvenli tanımlayıcı karakterlere (`[a-zA-Z0-9_+#.-]`, maks. 32 karakter) temizlenir.

### `bs mcp`, `no_fallbacks` seçeneğini nasıl yönetir?

`McpConfig` üzerinde `no_fallbacks` etkinleştirildiğinde `bs`, bir kaynak birincil getirme denemesini engellediğinde alternatif bağlantı önizleme kullanıcı aracılarını atlar. Uyumluluğa duyarlı ortamlarda katı tek stratejili HTTP davranışı istediğinizde kullanın.

### `bs mcp` haricî bir WebSocket CDP uç noktasına bağlanabilir mi?

`McpConfig`, kendi tarayıcı DevTools uç noktasını açıkça sağlayan çağıranlar için isteğe bağlı bir `cdp_url` (`ws://` veya `wss://`) içerir. Varsayılan olarak `None` değerindedir ve Beast Search %100 tarayıcısız çalışır.

### `bs mcp` stdio üzerinden hatalı biçimlendirilmiş bir JSON-RPC mesajı aldığında ne olur?

Sunucu döngüsünü çökertmeden veya aynı stdio akışındaki sonraki istekleri bozmadan doğru biçimlendirilmiş bir JSON-RPC hata nesnesi döndürür. Stdout kesinlikle geçerli JSON-RPC çerçeveleri için ayrılmış kalır.

### `bs_run` araç çağrısı dağıtım ek yükü ne kadar hızlıdır?

`v0.5.0` çevrimdışı MCP kıyaslamasında (`benchmarks/v0.5.0.json` içinde `200` sıralı `bs_run` çağrısı), `bs mcp` başlatmayı `42.77 ms` ve `tools/list` çağrısını `0.84 ms` içinde tamamladı ve tüm `200` çağrıyı `11.83 MiB` RSS ve `0` hatayla `0.19 ms` medyan (`p50`) ve `0.27 ms` `p95` gecikmeyle sundu.

### `bs mcp` boşta ne kadar RAM kullanır?

`initialize` sonrasında `bs mcp` kabaca `10.86 MiB` RSS tutar (`tools/list` sonrasında `11.05 MiB` ve `200` çevrimdışı `bs_run` çağrısı sonrasında `11.83 MiB`). Bu, tipik bir Chromium destekli tarayıcı MCP sunucusunun çok küçük bir kesridir.

### `bs mcp`, `tools/list` veya salt okunur `bs_run` çağrılarında diske bir şey yazar mı?

Hayır. `tools/list`, `status`, `help` ve salt okunur aramalar diskte yokken durum dosyaları oluşturmaktan kaçınır, `readOnlyHint: true` ilkesine uyar ve `--read-only` Docker konteynerleri içinde çalışır.

### Çok büyük HTML tablolarını kazırken `DEFAULT_LIMIT` ile `max_chars` arasındaki fark nedir?

Büyük tablolar hizalı Markdown boru başlıklarını (`| --- |`) korur, yalnızca düzen amaçlı sarmalayıcı tabloları reddeder, çok satırlı `<thead>` başlıklarını işler ve `max_chars` veya `budget_tokens` uygulamadan önce aşırı büyük satır aralıklarını (`>200` karakter) sınırlar. Bu, iç içe HTML dolgusu üzerinde binlerce token harcamadan tablo okunabilirliğini korur.

### `bs mcp` yinelenen `bs_run` yanıtlarının stdio'yu taşırmasını nasıl önler?

Her giden gövde, çağıranlar açık sınırları atladığında `DEFAULT_MCP_MAX_CHARS` (`120_000` karakter) artı `compact_output` sıkıştırmasından geçer. Bir çağıranın devasa bir belgenin daha fazlasına açıkça ihtiyacı varsa `PageCache` deterministik karakter ofseti devam imleçleri sunar.

### `BS_POLICY_PROFILE=read-only` ile `readOnlyHint: true` arasındaki fark nedir?

`readOnlyHint: true`, 53 eylemin tamamında `bs_run`'ın değiştirmeyen sözleşmesini açıklayan MCP protokol açıklamasıdır. `BS_POLICY_PROFILE=read-only` bir adım daha ileri giderek `watch`, `analytics` ve `local` eylemlerini tamamen devre dışı bırakır; böylece ajan yerel dosyaları, izleme geçmişini veya kullanım analitiğini bile inceleyemez.

### Diğer 52 eylemi listelemeden tek bir gürültülü veya istenmeyen eylemi devre dışı bırakabilir miyim?

Evet. MCP sunucu ortamınızda `BS_DENY_ACTIONS=local,osint` (virgülle ayrılmış) ayarlayın. `deny_actions` varsayılan tam profili geçersiz kıldığı için diğer tüm eylemler otomatik olarak kullanılabilir kalır.

### Özelleştirilmiş bir alt ajana yalnızca küçük bir eylem alt kümesi açabilir miyim?

Evet. O alt ajanın MCP sunucu yapılandırmasında `BS_ALLOW_ACTIONS=search,fetch,extract,docs` ayarlayın. Yalnızca bu dört eylem yürütülür; diğer herhangi bir `action` temiz bir politika reddi `ErrorEnvelope` döndürür.

### `BS_ALLOW_ACTIONS` ve `BS_DENY_ACTIONS`, `batch` ile nasıl etkileşir?

Bir `batch` DAG içindeki her adım etkin `ActionPolicy`'ye göre tek tek kontrol edilir. Bir ajan başlangıç kısıtlamalarını atlamak için bir `batch` adım listesinin içine reddedilen bir eylemi gizleyemez.

### `bs_run` eski eylem adlarını otomatik olarak normalleştirir mi?

Evet. `normalize_tool_name`, eski ayırıcıları veya tireli CLI yazımlarını (`site-check` → `site_check` veya `skill-search` → `skill_search` gibi) temiz biçimde kanonik alt çizgili eylem adına eşler.

### `recipes/*.json` dosyaları `batch` DAG'leriyle nasıl ilişkilidir?

`recipes/` içindeki her dosya doğrudan `bs` ile yürütebileceğiniz veya bir `bs_run` `batch` DAG çağrısına uyarlayabileceğiniz derlenmiş, yeniden kullanılabilir çok adımlı bir iş akışı planıdır. Örnekler arasında `security-advisory-brief.json`, `founder-launch-scan.json` ve `paper-code-audit.json` yer alır.

### Localhost üzerinde Akışlı HTTP MCP sunucusunu güvenle nasıl çalıştırırım?

`bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"` geçirin. Önüne açıkça TLS sonlandırma ve güçlü kimlik doğrulama koymadığınız sürece her zaman `0.0.0.0` yerine `127.0.0.1` adresine bağlanın.

### `--auth-token` ayarlandığında `bs mcp --http` eşleşen bir taşıyıcı token olmayan istekleri kabul eder mi?

Hayır. Yapılandırılan taşıyıcı tokenı eksik olan veya eşleşmeyen istekler herhangi bir `bs_run` eylemini çağırmadan önce hemen reddedilir.

### Bir `batch` adımı 32 adımlı bir DAG'nin ortasında başarısız olursa ne olur?

Adım bağımlılıklarına bağlı olarak bağımsız dallar tamamlanırken başarısız `id`'ye bağlı alt akış adımları hataları sessizce yutmadan yukarı akış hatasını temiz biçimde bildirir. Her adım kendi yapılandırılmış durumunu ve hata zarfını korur.

### `WorkLimiter`, `bs mcp`'yi aşırı yüklenmeden nasıl korur?

`WorkLimiter`, MCP sunucu süreci içinde eşzamanlı pahalı işlemleri sınırlar; böylece bir paralel araç çağrısı patlaması işletim sistemi soketlerini, dosya tanıtıcılarını veya belleği tüketemez.

### Çevrimdışı kaynakları okurken `bs_run` yanıtları deterministik midir?

Evet. Çevrimdışı eylemler (`status`, `help`, `apis`, `free`, `fonts`, `colors`, `git`, `local` ve önbelleğe alınmış `PageCache` dilimleri) aynı girdiler için kararlı yapılandırılmış çıktılar üretir.

### `bs_run`, `fetch` içinde `extract` çıktı biçimi ipuçlarını destekler mi?

Evet. Çağıranlar `fetch` üzerinde Markdown, metin veya yapılandırılmış biçimler isteyebilir (veya doğrudan `extract`'e yönlendirebilir) ve `css_selector` filtrelemesini doğrudan önbelleğe alınmış HTML anlık görüntülerine uygulayabilir.

### Bir ajan bir eylemin çıktısının kırpılıp kırpılmadığını nasıl doğrulayabilir?

Kırpılan gövde diliminin dışında yayılan sondaki sayfalama/kırpma alt bilgisini kontrol edin. `PageCache` üzerinde kalan daha fazla içerik olduğunda alt bilgi okumaya devam etmek için tam sonraki ofset parametresini sağlar.

### `bs mcp` neden `onboarding_hint()`'i yalnızca istendiğinde içerir?

`show_onboarding_hint` seçeneğini isteğe bağlı tutmak, her otomatik CI veya üretim ajan oturumuna tekrarlanan hoş geldiniz metni enjekte etmeyi önler. İlk çalıştırmada etkinleştirildiğinde sıfır anahtar/OTP istemli dört özlü seçenek yazdırır ve `bs config set first_run_seen true` ile nasıl kapatılacağını gösterir.

### Bir istemcinin tam olarak hangi `bs_run` eylem şemasını gördüğünü nasıl hata ayıklarım?

`bs mcp` başlatın, bir `tools/list` JSON-RPC isteği gönderin ve `bs_run` için döndürülen `inputSchema` nesnesini inceleyin. Bu şemayı istediğiniz zaman standart Python `jsonschema` ile `strict: true` JSON şema kurallarına göre çevrimdışı doğrulayabilirsiniz.

## 4. Tüm 53 Kanonik Eylem

### `search` eylemi ne yapar?

`search` eylemi API anahtarları olmadan birden fazla halka açık arama motorunu sorgular ve başlıklar, URL'ler ve özlü parçacıklarla sıralanmış, tekilleştirilmiş sonuçlar döndürür. Varsayılan olarak `8` sonuç (`MAX_LIMIT = 20`) verir ve yanıtların ajan bağlam pencerelerinde sıkı kalması için parçacıkları `500` karakterle sınırlar.

### `search` ile hangi parametreler ve filtreler çalışır?

İsteğe bağlı `limit`, `text_only`, `max_chars`, `budget_tokens` ve `wrap_untrusted` ile birlikte `query` ayrıca güncellik, dil veya site kapsamı gibi alan filtrelerini (`params_json` aracılığıyla) geçirirsiniz. MCP içinde `SessionDedup` etkinken tekrarlanan sorgular, oturumda daha önce gösterilen URL'leri otomatik olarak bastırır.

### `search` boş sonuçları, hız sınırlarını veya çevrimdışı modu nasıl yönetir?

Bir yukarı akış motoru `429 Retry-After` veya yumuşak bir engel döndürürse `search` hemen başarısız olmak yerine sağlıklı kardeş motorlara geri döner. `BS_OFFLINE=1` altında ağ soketlerinde takılmak yerine temiz bir çevrimdışı hata zarfı döndürür.

### `search_batch` eylemi ne yapar?

`search_batch`, en fazla `5` bağımsız arama sorgusunu (`MAX_BATCH_QUERIES = 5`) paralel olarak yürütür ve sıralı sonuçlarını tek bir MCP çağrısı altında toplar. Bir konunun çok açılı kapsamına (örneğin dokümanlar, sorunlar ve değişiklik günlükleri aynı anda) ihtiyaç duyduğunuzda gidiş-dönüşlerden tasarruf sağlar.

### `batch` yerine ne zaman `search_batch` seçmeliyim?

Her adım yalnızca sonuçlar arasında hiçbir bağımlılık olmayan bağımsız bir web arama sorgusu olduğunda `search_batch` kullanın. Sonraki adımlar `$prev.<id>` kullanarak önceki aramalarla keşfedilen URL'leri getirmeliyse `batch`'e geçin.

### `fetch` eylemi ne yapar?

`fetch`, TLS taklidi ve SSRF güvenli `PinnedResolver` DNS sabitlemesi kullanarak bir hedef HTTP/HTTPS URL'sini indirir, ardından temiz Markdown, düz metin veya ham HTML döndürür. Çapraz kaynak atlamalarında hassas başlıkları temizleyerek ve her atlamayı engellenen özel/meta veri CIDR'lerine göre yeniden kontrol ederek yönlendirmelere güvenle uyar.

### `fetch`, `PageCache` ve `css_selector` ile nasıl etkileşir?

Getirilen sayfalar `PageCache` içinde saklanır ve deterministik bir `snapshot_hash` ile UTF-8 güvenli `40_000` karakterlik dilimler halinde sayfalanır. `css_selector` geçmek doğrudan `PageCache`'e vurur; böylece aynı sayfanın farklı DOM bölümlerini ağ üzerinden yeniden getirmeden sorgulayabilirsiniz.

### `fetch` engellenen veya özel bir IP adresiyle karşılaştığında ne olur?

`bs-core::ssrf`, geri döngü, RFC 1918 özel ağları, bağlantı yerel meta veri uç noktalarını (`168.63.129.16/32` dâhil), ayrılmış dokümantasyon aralıklarını (`3fff::/20`, `2001:20::/28`) ve IPv4 eşlemeli IPv6 atlamalarını reddeder. Engellenen hedefe bir soket açmadan önce açık bir SSRF hata zarfı döndürür.

### `fetch_batch` eylemi ne yapar?

`fetch_batch`, `MAX_CONCURRENT_PER_HOST = 2` kuralını zorlarken tek bir `bs_run` çağrısı içinde en fazla `8` URL'yi (`MAX_BATCH_URLS = 8`) eşzamanlı olarak alır. Her girdi kendi çıkarılan gövdesini veya hata zarfını bildirir; böylece tek bir yavaş veya `404` sayfası diğer yedi sonucu atmaz.

### `fetch_batch` neden 8 URL ve ana bilgisayar başına 2 eşzamanlı istekle sınırlıdır?

Toplu boyutu ve ana bilgisayar başına eşzamanlılığı sınırlamak, hem yerel dosya tanıtıcısı bütçenizi hem de uzak kaynak sunucuları yanlışlıkla yapılan istek fırtınalarından korur. Ayrıca birleştirilmiş yanıtları `DEFAULT_MCP_MAX_CHARS` içinde yönetilebilir tutar.

### `extract` eylemi ne yapar?

`extract`, saf Rust deterministik ayrıştırıcıları kullanarak HTML sayfalarını, JSON, XML, CSV, TOML, YAML ve metin katmanlı PDF'leri temiz Markdown'a veya yapılandırılmış veriye dönüştürür. Tek bir okunabilirlik budama motoru (`prune.rs` ile entegre `dom_smoothie`) çalıştırır, kod çiti bütünlüğünü korur ve `jaq-core` JSON dilimlemeyi destekler.

### `extract --mode structured` ne döndürür?

`--mode structured` geçmek yapılandırılmış meta verileri, `JSON-LD`, Open Graph/Twitter kartlarını, tabloları, hidrasyon bloklarını ve güven puanlı alanları (`0.0..1.0`) çıkarır. Sıfır sinirsel çıkarım indirmesiyle yerel içerik veya satır içi HTML anlık görüntüleri üzerinde çevrimdışı olarak aynı şekilde çalışır.

### `extract`, `jaq` ifadelerini güvenle nasıl yönetir?

`jaq-core`/`jaq-std`/`jaq-json` değerlendirmesi sınırsız döngüleri (`while`, `until`, `repeat`), özyineleme bombalarını ve G/Ç işlevlerini yasaklayan katı bir AST izin listesi uygular. Kötü amaçlı ifadelerin takılmasını veya belleği tüketmesini önlemek için girdi boyutları, çıktı sayıları ve çıktı baytları sınırlıdır.

### `map` eylemi ne yapar?

`map`, site haritalarını, `robots.txt` ipuçlarını ve sınırlı bağlantı geçişini `MAX_MAP_TIMEOUT_MS = 30_000` içinde `MAX_MAP_URLS = 100` değerine kadar birleştirerek bir sitenin URL hiyerarşisini keşfeder. İzleme parametrelerini ve tarayıcı tuzaklarını atlamak için URL'leri agresif biçimde normalleştirirken varsa `AGENTS.md` dosyalarını tanır.

### `map` keşfedilen yönlendirme hedeflerinde SSRF kontrollerini uygular mı?

Evet. Her site haritası getirmesi ve yönlendirme atlaması tarama sınırına girmeden önce `PinnedResolver` ve URL normalleştirmesinden geçer; böylece düşmanca bir site haritası `bs`'i dahili ana bilgisayar adreslerini yoklamaya ikna edemez.

### `research` eylemi ne yapar?

`research`, hibrit BM25F ve karşılıklı sıra füzyonu (RRF), MinHash tekilleştirme ve token duyarlı paketleme kullanarak birden fazla doğrulanmış web sorgusunda yapılandırılmış, atıflı bir brifing düzenler. Tek bir düşük kaliteli blog gönderisini yankılamak yerine birincil, güncel ve tutarlı iddialara öncelik verir.

### `research`, `--budget-tokens` ve `--offline` seçeneklerini nasıl yönetir?

`--budget-tokens` geçmek, sıkı sınırlar altında atıfların bozulmadan kalması için baş-orta-son koruması ve blok kapsamlı `source_refs` kullanarak en yüksek değerli kanıtları paketler. `--offline` altında `research` sıfır giden ağ trafiğiyle yalnızca zaten önbelleğe alınmış veya sağlanan kaynaklar üzerinde çalışır.

### `research`'ü tek bir `search` çağrısından farklı kılan nedir?

`search` tek bir sorgu için düz bir bağlantı ve parçacık listesi döndürür. `research` açıları genişletir, neredeyse aynı sayfaları tekilleştirir, kaynaklar arası fikir birliğini kontrol eder, gereksiz içerik gürültüsünü temizler ve hemen akıl yürütmeye hazır atıf destekli bir araştırma paketi sentezler.

### `batch` eylemi ne yapar?

`batch`, `id`, `depends_on`, `$prev.<id>` JSON kaçışlı enterpolasyonu, `select` ve `compact` ile bir DAG olarak en fazla `32` iş akışı adımını yürütür. Bağımsız adımlar `MAX_CONCURRENT_PER_HOST = 2` ve `120_000 ms` toplam zaman aşımı içinde paralel çalışır.

### `batch` kendisini özyinelemeli olarak çağırabilir mi?

Hayır. Özyinelemeli `batch`, `BS_RUN_BATCH_ACTIONS` içindeki `52` izin verilen yaprak eylemden hariç tutulmuştur. Bir `batch` adımı içinde `batch` çağırmak hemen temiz bir doğrulama hatası döndürür.

### `batch`, `allow_local_roots` ve kirlenme engellemesine uyar mı?

Evet. Uzak adımlardan gelen çıktılar kirlenmiş olarak işaretlenir; böylece yerel yol argümanlarına (`local.*`, `pkg.manifest`, `colors.from_image`, `design.lint`, `skill_search.{target,verify_pin}`, `git.{target,subpath}`) enterpole edilemezler. Her adım ayrıca `ActionPolicy`'ye göre bağımsız olarak kontrol edilir.

### `git` eylemi ne yapar?

`git`, mimari anatomi, PageRank dosya önemi, ADR ipuçları, anlamsal varlık farkları (`skeleton.rs`, sıfır C FFI), commit geçmişi sorguları (`--since`, `--author`, `--path`) ve `estimated_tokens_saved` makbuzları için depoları yerel olarak veya halka açık meta veriler aracılığıyla inceler. Ayrıca `AGENTS.md` ve değişiklik günlüğü/SemVer kılavuz kontrollerini de yüzeye çıkarır.

### MCP modunda `git`, `allow_local_roots` tarafından kapılanır mı?

Evet. `ingest`, `diagram` ve `wiki`, bir yol izin verilen köklerin dışında kaldığında sıfır `.exists()` kâhin sızıntısıyla yerel yolları `allow_local_roots` karşısında doğrular. Varsayılan olarak (`allow_local_roots = []`), izin verilene kadar MCP modunda yerel depo incelemesi temiz biçimde reddedilir.

### `git` sansürlemeyi ve eksik yazarları nasıl yönetir?

`git`, CLI (`--no-redact`) aracılığıyla açıkça geçersiz kılınmadıkça algılanan gizli anahtarları varsayılan olarak sansürler ve `author: null` commit'lerini paniklemeden savunmacı biçimde işler.

### `docs` eylemi ne yapar?

`docs`, eski model eğitim kesintilerine güvenmek yerine resmî kayıtlardan ve canlı doküman dizinlerinden güncel çatı (framework), kütüphane, dil ve API dokümantasyonunu alır. Sorguya uyarlanmış özlü Markdown parçacıkları ve kod örnekleri çıkarır.

### Hangi çevrimdışı veya derlenmiş referanslar canlı `docs` aramalarını tamamlar?

Canlı kaynakların yanında `docs`, `tldr-pages` tarzı özlü örnekler, tarayıcı uyumluluk meta verileri ve standart kütüphane referansları dâhil geliştirici dokümantasyon ekosistemleri için kalıpları ve meta verileri bütünleştirir. Her haricî getirme SSRF kontrollerine (`PinnedResolver`) uyar.

### `docs` tam bir paket eşleşmesi bulamazsa ne olur?

Var olmayan API imzaları uydurmak yerine temiz aday önerileri ve kendi kendini onaran `did_you_mean` ipuçları döndürür. Bu sayede hem insanlar hem de ajanlar bir sonraki denemede doğru paket veya modül adına kolayca geçiş yapabilir.

### `pkg` eylemi ne yapar?

`pkg`, ekosistemler genelinde yazılım paketi meta verilerini, lisansları, güncel olmayan/güvenlik sinyallerini ve politika uyumluluğunu kontrol eder. CLI üzerinde depo tedarik zinciri hijyeni için `--sbom`, `--policy`, `--allow-copyleft` ve `--lint-actions` kontrollerini destekler.

### `allow_local_roots` boşken `pkg` `manifest` neden engellenir?

Yerel bir bildirim dosyasını (`package.json`, `Cargo.toml`, `pyproject.toml`) okumak ana bilgisayar dosya sistemine dokunur; bu nedenle MCP modu `allow_local_roots` ve kirlenme engellemesini `local` ile aynı şekilde uygular.

### `pkg` yerel bildirim incelemesi için çevrimdışı temiz çalışır mı?

Evet, `allow_local_roots` proje dizinini içerdiğinde statik bildirim ve lisans politika kontrolleri haricî kayıtları çağırmadan çevrimdışı yürütülür.

### `dataset` eylemi ne yapar?

`dataset`, kaynaklar arası yeniden sıralama, lisans görünürlüğü, önizleme parçacıkları ve modern veri kataloğu meta veri şemalarından (sahip, şema alanları, güncellik) esinlenen sezgisel kalite kontrolleriyle halka açık portallarda açık veri setlerini arar.

### `dataset` devasa çok gigabaytlık eğitim dosyalarını otomatik olarak indirir mi?

Hayır. `dataset` salt okunur ve meta veri öncelikli kalır, tam dosyaları indirip indirmeyeceğinize ve nereye indireceğinize açıkça karar vermeniz için URL'leri, lisansları, şemaları ve kompakt önizlemeleri yüzeye çıkarır.

### `apis` eylemi ne yapar?

`apis`, kimlik doğrulama gereksinimleri, HTTPS durumu, CORS ipuçları ve kategori filtrelemesiyle binlerce uç noktayı kapsayan derlenmiş halka açık API dizinlerini arar. Yerel katalog verilerini kullanarak hızlı ve salt okunur çalışır; bu nedenle keşif sıfır ağ gecikmesine mal olur.

### `apis` prototipleme için sıfır anahtarlı API'ler bulmaya yardımcı olabilir mi?

Evet. Betikler, ajanlar veya hackathon'lar için hızla sıfır maliyetli başlangıç yığınları oluşturmak üzere doğrudan API anahtarı gerektirmeyen (`auth: none`) API'leri filtreleyebilirsiniz.

### `free` eylemi ne yapar?

`free`, derlenmiş ücretsiz katmanlı geliştirici araçlarına, barındırma sağlayıcılarına, veritabanlarına, CI hizmetlerine ve açık kaynaklı alternatiflere göz atar. Ekiplerin güncel olmayan fiyatlandırma blog gönderilerini kazımadan sıfır maliyetli mimariler oluşturmasına yardımcı olur.

### `free` internet erişimi olmadan çevrimdışı çalışır mı?

Evet. Derlenmiş paketlenmiş katalogları sorguladığı için `free` anında çevrimdışı çalışır ve deterministik yapılandırılmış çıktı üretir.

### `ui` eylemi ne yapar?

`ui`, derlenmiş UI bileşen kütüphanelerini, tema ön ayarlarını, düzen kalıplarını ve dönüşüm odaklı tasarım yapı taşlarını arar. Ajanların ve geliştiricilerin ön yüz kodu yazmadan önce erişilebilir, tutarlı bileşen reçeteleri seçmesine yardımcı olur.

### `ui` salt okunur ve çevrimdışı uyumlu mu?

Evet. Projenize dosya yazmadan veya giden ağ istekleri yapmadan paketlenmiş tasarım kataloglarını yerel olarak sorgular.

### `fonts` eylemi ne yapar?

`fonts`, açık kaynaklı tipografi eşleştirmelerini, değişken yazı tipi meta verilerini ve akışkan CSS tip ölçeği önerilerini keşfeder. Kesinlikle hemen üretim kullanımına hazır izin verici lisanslı web yazı tiplerine odaklanır.

### `fonts` makinemde yazı tipi ikili dosyaları indirir mi?

Hayır. `fonts` diske `.woff2` veya `.ttf` dosyaları yazmadan meta veriler, CSS `@import`/eşleştirme ipuçları ve ölçek oranları döndürür.

### `colors` eylemi ne yapar?

`colors`, erişilebilir renk paletleri oluşturur, WCAG kontrast oranlarını doğrular ve uyumlu gölge ölçekleri hesaplar. Renk incelemesini ve palet kontrollerini kesinlikle yerel olarak destekler.

### `colors` `from_image` neden `allow_local_roots` tarafından kapılanır?

`from_image` diskten bir görüntü dosyası yolu okuduğu için MCP modu bu yolu `allow_local_roots` karşısında doğrular ve `batch` kaynaklı güvenilmeyen `$prev` kirlenme enjeksiyonunu engeller.

### `design` eylemi ne yapar?

`design`, canlı sitelerden boşluk, renk token'ları, tipografi hiyerarşisi ve tasarım sistemi sinyallerini yakalar veya yerel tasarım token girdilerini yapılandırılmış spesifikasyonlara dönüştürmek üzere denetler. Tasarım denetimleri ile Tailwind/CSS token yazımı arasında temiz bir köprü kurar.

### MCP modunda `design` `lint` nasıl güvence altına alınır?

Yerel bir dosya yolunu denetlerken `design`, uzak URL içeriğinin rastgele yerel dosyaları yoklayamaması için `allow_local_roots` ve `batch` kirlenme engellemesini uygular.

### `design` headless Chromium gerektirir mi?

Hayır. Tarayıcı başlangıç gecikmesinden ve gigabayt ölçekli bellek kullanımından kaçınarak getirilen HTML/CSS'yi doğrudan saf güvenli Rust içinde inceler.

### `audit` eylemi ne yapar?

`audit`, web sayfaları ve site yapıları üzerinde SEO, GEO (üretken motor optimizasyonu), AEO (yanıt motoru optimizasyonu), erişilebilirlik, anahtar kelime boşluğu ve statik güvenlik kontrol listesi denetimleri gerçekleştirir. CLI üzerinde `--format sarif`, `serde-sarif` aracılığıyla standart SARIF JSON dışa aktarır.

### `audit` pasif ön yüz ve API güvenlik kontrol listesi kurallarını içerir mi?

Evet. Kataloğu, yıkıcı yükler göndermeden Schema.org/GEO hazırlığı, HTML/meta en iyi uygulamaları, erişilebilirlik ipuçları ve yaygın API güvenlik anti-kalıpları için yapılandırılmış kurallar içerir.

### `audit` sahip olmadığınız sitelerde çalıştırmak için güvenli midir?

Evet. `audit` kesinlikle pasiftir, tıpkı normal bir tarayıcı veya tarayıcı robotu gibi halka açık HTML, başlıklar ve meta verileri okur ve asla istismar girişimleri veya aktif fuzzing yürütmez.

### `news` eylemi ne yapar?

`news`, saf Rust `quick-xml` (DTD/varlık reddedildi, derinlik `<= 16`) ve `feed-rs` kullanarak akışlı RSS, Atom ve JSON beslemelerini ayrıca trend özetlerini ve derlenmiş haber beslemesi listelerini toplar. `bs-social::news` içinde eski `bs-news` crate'inin yerini alır.

### `news` OPML besleme yayılımını nasıl sınırlar?

OPML yükleme akışlı tembel indeksleme kullanır ve geri dönüş URL'lerini açıkça işaretlerken (`url_is_fallback: true`) sorguları `25` beslemeyle sınırlar (`truncated_feed_cap: 25`). Bu, dev bir OPML kataloğunun tek bir arama çağrısını durdurmasını önler.

### `news` XML varlık genişletme (milyar gülüş) bombalarına karşı güvenli midir?

Evet. `quick-xml` ayrıştırması `Event::DocType`'ı açıkça reddeder, varlık genişletmeyi engeller ve her besleme ile OPML kaynağında katı bir iç içe geçme derinlik tavanı (`<= 16`) uygular.

### `reddit` eylemi ne yapar?

`reddit`, eşzamanlı geri dönüş kademelerini (`MAX_CONCURRENT_PER_HOST = 2`) kullanarak halka açık Reddit gönderilerini, dizilerini ve yorum tartışmalarını alır. Boş bir sonuç listesi (`[]`) ile başarısız/engellenmiş bir getirme (`None`) arasındaki ayrımı temiz biçimde yapar.

### `reddit` Reddit API anahtarları gerektirir mi?

Halka açık okuma yolları için zorunlu API anahtarı gerekmez. Bir uç nokta kimlik doğrulamasız bir isteği kısıtlarsa veya engellerse `reddit` izin verilen halka açık geri dönüş rotalarında ilerler ve tüm rotalar kapılıysa dürüst bir hata zarfı sunar.

### `reddit` çok uzun yorum dizilerini nasıl yönetir?

Tipli `Comment` girdilerini tekilleştirir, en yüksek sinyalli gövdeyi ve iç içe yorumları korur ve büyük mega dizilerin ajan bağlamını taşırmaması için `budget_tokens` ve `max_chars` değerlerine uyar.

### `youtube` eylemi ne yapar?

`youtube`, headless tarayıcı çalıştırmadan halka açık video meta verilerini, `oEmbed` bilgilerini, bölümleri, `heatMarkers`'ı, Shorts/embed/canlı kimlik normalleştirmesini ve altyazı parçalarını alır. Altyazı URL'leri Rust `1.101` `field_with` biçimlendirmesi aracılığıyla hata ayıklama günlüklerinde sansürlenir.

### Bir YouTube videosu kimlik doğrulama veya PO tokenı gerektirdiğinde ne olur?

Sessizce başarısız olmak veya bot karşıtı kapıları aşmaya çalışmak yerine `youtube`, `auth_or_challenge_gated` veya `potoken_required` gibi açık durum bayrakları bildirir; böylece çağıranlar altyazıların veya meta verilerin neden kullanılamadığını hemen bilir.

### `youtube` video veya ses medya dosyalarını otomatik olarak indirir mi?

Hayır. `youtube` eylemi MCP modunda meta veri ve transkript öncelikli kalır; isteğe bağlı herhangi bir medya-sidecar iş akışı CLI üzerinde yalnızca isteğe bağlıdır ve varsayılan salt okunur çağrıların dışındadır.

### `social` eylemi ne yapar?

`social`, Bluesky, Mastodon, Lemmy, PieFed, Mbin, Misskey ve halka açık Telegram `/s/` kanalları gibi açık mikroblog ve federe platformlardaki halka açık sohbetleri okur. Platformlar arası izleme için gönderileri tutarlı bir şemaya normalleştirir.

### `social` oturum açma duvarlarını veya özel hesapları hiç atlar mı?

Hayır. Halka açık uç noktalar sıfır anahtarla çalışır ve kullanıcı `bs auth` aracılığıyla açıkça isteğe bağlı bir manuel geçici oturum yapılandırmadıkça kapılı platformlar dürüst kapılı/kimlik doğrulaması gerekli durumları döndürür.

### `doomscroll` eylemi ne yapar?

`doomscroll`, bir konu için son halka açık teknoloji, sosyal ve topluluk tartışmaları genelinde hızlı, yüksek sinyalli bir nabız özeti üretir. Çapraz gönderilen bağlantıları tekilleştirir ve LLM sentezi gerektirmeden yükselen temaları sıralar.

### `doomscroll` gürültülü konu dışı spam döndürmekten nasıl kaçınır?

Tek bir çağrıda net bir genel bakış elde etmeniz için çok kaynaklı güncellik filtrelemeyi URL normalleştirme, alan adı çeşitlilik sınırları ve kompakt parçacık kırpmayla eşleştirir.

### `intent` eylemi ne yapar?

`intent`, deterministik duygu ve niyet sinyalleri (`BuyingIntent`) kullanarak halka açık forumlarda ve topluluklarda alıcı niyeti taşıyan tartışmaları, özellik şikâyetlerini, sorun noktalarını ve ürün karşılaştırmalarını tanımlar. Ürün doğrulama ve rekabetçi araştırma için kullanışlıdır.

### `intent` açık kaynaklı alternatifleri bulmak için iyi çalışır mı?

Evet. Kullanıcıların bir araç hakkında neyi beğenmediğini ve hangi alternatifleri önerdiğini yüzeye çıkarmak için derlenmiş açık kaynaklı alternatifler dizini ve topluluk şikâyet sinyalleriyle temiz biçimde eşleşir.

### `communities` eylemi ne yapar?

`communities`, bir niş veya anahtar kelimeyle ilgili aktif halka açık toplulukları, forumları, subreddit'leri ve halka açık sunucuları keşfeder. Özlü açıklamalar, etkinlik sinyalleri ve doğrudan URL'ler döndürür.

### `communities` sonuçlarının halka açık ve salt okunur olduğu garanti edilir mi?

Evet. `communities` yalnızca herkese açık keşfedilebilir topluluk dizinlerini ve meta verilerini indeksler; asla sunuculara katılmaz, mesaj göndermez veya özel davetli gruplara dokunmaz.

### `media` eylemi ne yapar?

`media`, web siteleri, slaytlar ve prototipler için izin verici lisanslı ücretsiz stok fotoğraflar, videolar, vektörler ve simgeler arar. Her sonuç bir varlığı göndermeden önce kullanım haklarını doğrulayabilmeniz için atıf/kaynak meta verilerini korur.

### `media` MCP modunda diske görüntü veya video dosyaları yazar mı?

Hayır. Yapılandırılmış meta verileri, boyutları, lisans notlarını ve URL'leri kesinlikle salt okunur olarak döndürür.

### `music` eylemi ne yapar?

`music`, derlenmiş kaynaklarda açık/halka açık müzik parçalarını, şarkı sözü referanslarını, internet radyo istasyonlarını ve ücretsiz ses efektlerini (SFX) arar. Ses dosyalarını otomatik olarak indirmeden meta verileri ve kaynak bağlantılarını döndürür.

### `music` sonuçları otomatik olarak ticari kullanım için lisanslı mıdır?

Hayır. Lisanslar parçaya ve sağlayıcıya göre değiştiği için (örneğin CC0, CC-BY veya yalnızca önizleme), ticari bir sürüme ses gömmeden önce her zaman döndürülen lisans/atıf bağlantısını kontrol edin.

### `papers` eylemi ne yapar?

`papers`, arXiv, bioRxiv, medRxiv, Crossref ve OpenAlex dâhil akademik ön baskıları ve bilimsel dizinleri arar; özetler, yazarlar, DOI'ler ve köken bağlantıları döndürür. BibTeX ve RIS gibi temiz atıf dışa aktarım yardımcılarını destekler.

### `papers` ön baskıları ve yayınlanmış dergi sürümlerini nasıl tekilleştirir?

Bir ön baskı ve ilgili Crossref kaydının sıkı bir token bütçesinde yinelenen sonuç yuvalarını tüketmemesi için kaynaklar genelinde DOI'leri, başlıkları ve yazar listelerini normalleştirir.

### Bir makale ödeme duvarının arkasında olduğunda `papers` eylemi ne yapar?

Yayıncı ödeme duvarlarını veya oturum açma duvarlarını asla aşmaya çalışmadan resmî meta verileri, özeti, DOI'yi ve (varsa) açık erişim bağlantılarını dürüstçe döndürür.

### `patents` eylemi ne yapar?

`patents`, önceki teknik taraması, devralan aramaları ve dosyalama zaman çizelgeleri için halka açık patent kayıtlarını ve meta verilerini arar. Özel patent veritabanı abonelikleri gerektirmeden temiz yapılandırılmış özetler ve kanonik kaynak URL'leri döndürür.

### `patents` hukuki faaliyet serbestliği tavsiyesi verir mi?

Hayır. `patents` yalnızca halka açık araştırma kayıtlarını yüzeye çıkarır; ihlal veya izin kararları vermeden önce her zaman nitelikli patent vekiline danışın.

### `books` eylemi ne yapar?

`books`, başlıklar, yazarlar, ISBN'ler, yayın yılları ve açık erişim önizlemeleri için halka açık kitap kataloglarını ve açık kütüphane tarzı meta verileri arar. Ajan iş akışları içinde özlü ve meta veri öncelikli kalır.

### `books` telif hakkıyla korunan tam metin e-kitapları indirir mi?

Hayır. Kesinlikle bibliyografik meta verileri, tanımlayıcıları ve meşru halka açık veya açık erişim bağlantılarını döndürür.

### `academia` eylemi ne yapar?

`academia`, üniversiteleri, araştırma kurumlarını (ROR aracılığıyla), bursları, giriş sınavlarını, değişim programlarını ve açık erişim dergilerini (DOAJ/OpenAIRE) keşfeder. Programları küresel olarak karşılaştıran aday öğrenciler, araştırmacılar ve hibe planlayıcıları için kullanışlıdır.

### `academia` kaynakları halka açık ve sıfır anahtarlı olarak doğrulandı mı?

Evet. Tüm varsayılan `academia` uç noktaları ücretli API anahtarı gerektirmeyen açık halka açık kayıtlara ve derlenmiş kataloglara dayanır.

### `jobs` eylemi ne yapar?

`jobs`, saf Rust ATS ayrıştırıcıları (`quick-xml` XML beslemeleri, JSON-LD iş ilanları ve çoklu pano slug katalogları dâhil), LLM'siz fasetler ve `bs jobs --analyze` özet dökümleri kullanarak canlı halka açık iş panolarını arar.

### `jobs` ATS pano sorgularını nasıl hızlı ve sınırlı tutar?

Pano slug'larını doğrulanmış kataloglardan ve `sources/ats.toml`'dan tembel olarak yükler, ana bilgisayar başına eşzamanlılığı sınırlar ve `workable.xml` gibi XML beslemelerinde DTD/varlık bombalarını reddeder.

### `jobs` işlere başvurur mu veya özgeçmiş saklar mı?

Hayır. `jobs` kesinlikle salt okunur halka açık ilan keşfidir; asla başvuru göndermez, hesap oluşturmaz veya kişisel özgeçmişleri işlemez.

### `startups` eylemi ne yapar?

`startups`, derlenmiş `sources/startup-directories.toml` tanımlarını kullanarak yeni ürün lansmanlarını, halka açık girişim dizinlerini, lansman platformlarını ve erken aşama şirket profillerini izler.

### `startups` ücretli girişim veritabanı aboneliği gerektirir mi?

Hayır. Halka açık dizinleri, lansman beslemelerini ve açık meta veri kaynaklarını sıfır zorunlu API anahtarıyla doğrudan sorgular.

### `investors` eylemi ne yapar?

`investors`, kurucuların özel iletişim veritabanlarını kazımadan ilgili tez eşleşmelerini araştırabilmesi için halka açık yatırımcı listelerini, VC/melek odak alanlarını ve halka açık düzenleyici kayıtları arar.

### `investors` salt okunur halka açık veri kurallarıyla uyumlu mu?

Evet. Yalnızca herkese açık yayınlanmış firma profillerini, kayıtları ve dizinleri yüzeye çıkarır, asla oturum açma kapılarını aşmaz veya özel kişisel e-posta adreslerini tahmin etmez.

### `sponsors` eylemi ne yapar?

`sponsors`, halka açık sponsorluk sayfaları ve geçmiş sponsor listeleriyle birlikte aktif etkinlik, bülten, açık kaynak ve konferans sponsorlarını keşfeder. Organizatörlerin gerçekçi ortak adaylarını verimli biçimde belirlemesine yardımcı olur.

### `sponsors` giden soğuk e-postaları otomatikleştirir mi?

Hayır. Kesinlikle salt okunur keşiftir; her türlü iletişim kendi gözden geçirilmiş iş akışınız kullanılarak Beast Search dışında gerçekleşir.

### `maps` eylemi ne yapar?

`maps`, konum ayrıntıları, kategoriler ve web sitesi kontrolleriyle (listelenmiş sitesi olmayan yerel işletmeleri tespit etmek için CLI üzerinde `--missing-website` gibi) halka açık yerel mekân ve işletme keşfi yapar.

### `maps` özel haritalama API faturalandırma anahtarları gerektirir mi?

Hayır. Varsayılan `maps` sorguları açık halka açık coğrafi/mekân kaynaklarını kullanır; böylece yerel keşif sıfır anahtarla hemen çalışır.

### `visas` eylemi ne yapar?

`visas`, resmî hükümet sayfalarına (`is_official_gov_url`) öncelik vererek seyahat ve vize gereksinimi referanslarını alır. İkincil blog özetlerinden önce yetkili elçilik ve göçmenlik bağlantılarını öne çıkarır.

### Uluslararası seyahat rezervasyonu yapmadan önce yalnızca `visas`'a güvenmeli misiniz?

Hayır. Vize kuralları sık değişir; doğrudan resmî hükümet portallarına atlamak için `visas` kullanın ve nihai giriş gereksinimlerini her zaman hedef elçilik veya havayoluyla teyit edin.

### `shop` eylemi ne yapar?

`shop`, döviz uyarlamalı fiyatlandırma, bulunabilirlik sinyalleri ve kapılı pazar yeri algılama (`detect_gated_marketplace`) ile bölgeler genelinde halka açık ürün listelerini karşılaştırır. Ayrıca halka açık arama kaynakları aracılığıyla özel elektronik parça aramalarını da destekler.

### `shop` bot karşıtı zorluklara sahip pazar yerlerini nasıl yönetir?

Bot karşıtı korumaları aşmaya çalışmak yerine `detect_gated_marketplace` kapılı sayfaları temiz biçimde işaretler ve açık, okunabilir ürün listelerine ve meta veri beslemelerine odaklanır.

### `shop` sipariş verir mi veya ödeme bilgilerini saklar mı?

Hayır. `shop` kesinlikle salt okunur fiyat ve ürün araştırmasıdır, asla ödeme akışlarına, sepetlere veya kredi kartlarına erişmez.

### `deals` eylemi ne yapar?

`deals`, `BLOCKED_COUPON_FARM_DOMAINS` aracılığıyla düşük güvenilirlikli kupon çiftliklerini filtrelerken halka açık indirimleri, promosyonları ve fiyat düşüşlerini bulur. CLI üzerinde sonuçları `--max-price` gibi bayraklarla sınırlayabilirsiniz.

### `deals` bilinen kupon çiftliği alan adlarını neden engeller?

Kupon çiftliği siteleri, bağlam tokenlarını boşa harcayan süresi dolmuş veya uydurma promosyon kodlarıyla arama sonuçlarını doldurur. Bunları filtrelemek, bunun yerine daha yüksek sinyalli perakendeci sayfalarını ve toplulukça doğrulanmış indirimleri yüzeye çıkarır.

### `watch` eylemi ne yapar?

`watch`, `WatchStateStore` kullanarak izlenen URL'lerdeki değişiklikleri, fiyatları, stok dönüş durumlarını ve JSONPath/CSS sayfa farklarını takip eder. CLI üzerinde çoklu kural ifadelerini destekler; MCP `bs_run` modunda izleme durumunu salt okunur inceler.

### `WatchStateStore` Windows'ta dosya bozulması yarışlarından nasıl kaçınır?

`WatchStateStore::save()`, sabit bir `.tmp` adı yerine benzersiz PID/sıra kapsamlı bir geçici dosyaya yazar ve Windows yeniden adlandırma deneme gecikmesi uygular; böylece eşzamanlı güncellemeler veya antivirüs taramaları durumu bozmaz.

### `watch`, `BS_POLICY_PROFILE=read-only` altında devre dışı bırakılır mı?

Evet. `bs_run` `watch` yalnızca mevcut izleme durumunu okusa bile `BS_POLICY_PROFILE=read-only` ayarlamak minimal yüzeyli dağıtımlar için `watch`, `analytics` ve `local` eylemlerini tamamen hariç tutar.

### `prospects` eylemi ne yapar?

`prospects`, `sources/leads.toml` içinde tanımlanan etik halka açık B2B/B2C şirket sinyallerini, satın alma niyetini ve halka açık dizin potansiyel müşterilerini yüzeye çıkarır. İstilacı kişisel profil oluşturma yerine halka açık şirket etkinliğine odaklanır.

### `prospects` alan düzeyindeki `--mode` bayrağını hâlâ destekliyor mu?

Evet. `v0.5.0` sürümünde yalnızca eski MCP sunucu gösterme `--mode` bayrağı kaldırıldı. `prospects` içindeki alan düzeyindeki bayraklar desteklenmeye ve etkilenmeden kalmaya devam eder.

### `safety` eylemi ne yapar?

`safety`, `sources/safety.toml` içinde yapılandırılan `26` derlenmiş halka açık kaynak genelinde küresel tüketici geri çağırmalarını, ilaç etiketlerini, fiyatlandırma referanslarını ve gıda güvenliği uyarılarını kontrol eder. Hızlı tüketici, ebeveyn ve uyumluluk nokta kontrolleri için tasarlanmıştır.

### `safety` önbelleğe alınmış `200 OK` HTML hata sayfalarını nasıl yönetir?

`bs-social::safety`, hükümet portalları tarafından döndürülen yanıltıcı yumuşak 404 ve önbelleğe alınmış `200-OK` HTML hata sayfalarına karşı koruma sağlar; böylece bozuk yanıtlar temiz "geri çağırma bulunamadı" sonuçları olarak yanlış okunmaz.

### `safety` tıbbi veya düzenleyici tavsiyenin yerini alır mı?

Hayır. Bilgilendirici doğrulama için halka açık resmî geri çağırma ve etiketleme beslemelerini toplar; acil güvenlik kararları için bir sağlık uzmanına veya resmî kurum bildirimine danışın.

### `legal` eylemi ne yapar?

`legal`, `sources/legal.toml` (EUR-Lex SPARQL ve yapılandırılmış HUDOC JSON uç noktaları dâhil) kullanarak `7` yargı bölgesinde resmî mevzuatı, yönetmelikleri ve halka açık içtihatları arar. Doğrudan yasal/dava atıfları ve bağlantılar döndürür.

### `legal` dava atıfları veya hukuki özetler uydurur mu?

Hayır. Her sonuç doğrudan alınan halka açık hukuk uç noktalarından gelir ve tam metni bağımsız olarak doğrulayabilmeniz için kanonik URL'leri ve tanımlayıcıları korur.

### `legal` lisanslı bir avukatın yerini alır mı?

Hayır. `legal` eylemini resmî hukuki tavsiye olarak değil, hızlı birincil kaynak keşfi ve atıf arama için kullanın.

### `v0.5.0` sürümüne eklenen `markets` (`#53`) eylemi nedir?

`markets`, `v0.5.0` sürümünde tanıtılan 53. kanonik `bs_run` eylemidir. `sources/{finance,markets,trade}.toml` kullanarak `48–70+` ülke ve `6` kıtada salt okunur küresel makro, merkez bankası, ticaret, SEC kayıtları, hisse senedi tanımlayıcısı, kripto/DeFi, tahmin piyasası ve yaptırım listesi aramaları sağlar.

### `markets` hangi bayrakları ve özel yukarı akış tuhaflıklarını yönetir?

CLI üzerinde `bs markets`; `--country`, `--category`, `--limit` ve `--offline` kabul eder. Altta `BNM` `Accept` başlıkları, `BCRP` `text/html` yanıtları, `CBR` `windows-1251` kod çözme, `PortWatch` HTTP-`200` hız sınırı yükleri, `SEC EDGAR` User-Agent/10 req/s kuralları ve akışlı yaptırım listeleri (`OFAC`, `UN SC`, `UK FCDO`) gibi gerçek dünya yukarı akış tuhaflıklarını işler.

### Her `markets` yanıtı neden bir feragatname içerir?

`markets` finansal, makro, kripto ve yaptırım referans verilerini açığa çıkardığı için salt okunur çalıştırmayı zorlar ve çıktıların finansal veya yatırım tavsiyesi değil halka açık veri aramaları olduğunu belirten zorunlu bir bilgilendirme feragatnamesi ekler.

### `osint` eylemi ne yapar?

`osint`; kullanıcı adları, alan adları, RDAP, sertifika şeffaflık günlükleri, pasif DNS, BGP/ASN meta verileri, Wayback anlık görüntüleri ve IOC/özet sınıflandırması (`lemmeknow` kalıpları) genelinde pasif halka açık kimlik ve altyapı aramaları çalıştırır. Kesinlikle pasif ve yıkıcı olmayan biçimde kalır.

### `osint` üçüncü taraf kullanıcı adı kural listelerini doğrudan ikili dosyaya paketler mi?

Hayır. Devasa topluluk kural setleri, çekirdek ikili dosyayı kompakt ve lisanslamayı temiz tutmak için SHA-256 doğrulaması ve temiz `--offline` geri dönüşüyle `bs sources sync` aracılığıyla Tier-B çalışma zamanı paketleri olarak dinamik biçimde yüklenir.

### `osint` gerçek gizli anahtarları sızdırmadan gizli anahtar algılama içerir mi?

Evet. Temel izin listesi tarayıcılarından esinlenen statik gizli anahtar kuralları, `redact.rs` ve güvenlik raporlarında yanlışlıkla oluşan kimlik bilgisi kalıplarını ham gizli değerleri hata ayıklama günlüklerine geri yansıtmadan güvenle işaretler.

### `vuln` eylemi ne yapar?

`vuln`, NVD 2.0 (CVSS v4.0 desteğiyle), CISA KEV, EPSS, OSV, GHSA, CIRCL, ENISA EUVD, `deps.dev` ve `endoflife.date` dâhil güvenlik açığı ve tavsiye beslemelerini sorgular. CLI üzerinde proje bağımlılıklarını bilinen CVE'lerle ilişkilendirmek için `--sbom-file` destekler.

### `vuln` kritik güvenlik açıklarını nasıl önceliklendirir?

CVSS önem derecesini CISA KEV (bilinen istismar edilen) bayrakları ve EPSS istismar olasılık puanlarıyla birleştirerek `vuln`, ekiplerin düşük riskli teorik tavsiyelerden önce aktif olarak istismar edilen kusurlara öncelik vermesine yardımcı olur.

### `vuln` hedef sunucuları istismar eder mi veya aktif olarak tarar mı?

Hayır. Halka açık güvenlik açığı veritabanları üzerinde kesinlikle salt okunur tavsiye ve SBOM ilişkilendirmesidir.

### `site_check` eylemi ne yapar?

`site_check`, bir web sitesini HTTP güvenlik başlıkları, TLS ayrıntıları, DoH DNS kayıtları, gizlilik/izleyici sinyalleri (çalışma zamanı önbellekli URL temizleme kurallarını kullanarak) ve `sources/threat_feeds.toml` içinde yapılandırılan (`16 MiB` ile sınırlı) halka açık tehdit engelleme listeleri için pasif olarak inceler.

### `site_check` güvenilmeyen URL'lere karşı pasif ve güvenli kalır mı?

Evet. Her giden kontrol `PinnedResolver` SSRF korumasına, doğrusal ReDoS olmayan düzenli ifade eşleştirmesine ve gerektiğinde devre dışı bırakılmış yönlendirme açmaya uyar; böylece düşmanca hedefler tarayıcıyı ele geçiremez.

### `skill_search` eylemi ne yapar?

`skill_search`, `20+` halka açık kayıtta AI ajan yeteneklerini ve MCP sunucularını keşfeder ve kurulumdan önce riskli izinler, şüpheli betikler veya kurcalama için bunları pasif olarak inceler.

### `skill_search` MCP modunda beklenmedik biçimde sabitleme dosyaları yazar mı?

Hayır. `v0.5.0` sürümünde MCP `skill_search`, `readOnlyHint: true` ilkesine uyar ve beklenmeyen disk yazmalarını reddeder. Yerel hedefler (`verify_pin`, `LocalDir`, `ZipArchive`, `target` üzerinden `McpJson`) de kesinlikle `allow_local_roots` ve `batch` kirlenme engellemesiyle kapılanır.

### Bir yeteneği kurmadan önce neden `skill_search` ile incelemeliyim?

Üçüncü taraf ajan yetenekleri kodlama ortamınızda talimatlar ve bazen kabuk komutları yürütür. Statik inceleme, gizlenmiş yükleri, geniş dosya sistemi varsayımlarını ve beklenmeyen haricî uç noktaları IDE'nize ulaşmadan önce yakalar.

### `local` eylemi ne yapar?

`local`, saf Rust `grep-searcher` ve `grep-regex`, `tantivy` `0.27` indeksleme, dosya meta verileri/EXIF/XMP/ICC `--props`, yinelenen algılama, çevrimdışı birim anlık görüntüleri, IOC `--scan` ve yerel AI oturum geçmişi incelemesi (`sessions=true`) kullanarak diskteki dosyaları arar ve inceler.

### `local` MCP modunda neden varsayılan olarak devre dışıdır?

`allow_local_roots` varsayılan olarak `[]` (boş) olduğu için `props`, `scan` ve `sessions` dâhil her `local` MCP çağrısı, ana bilgisayar operatörü belirli dizinlere açıkça izin verene kadar `LOCAL_ROOT_DENIED` ile fail-closed olur. İzin verilen köklerin içinde bile hassas OS/kimlik bilgisi yolları ve Windows 8.3 atlamaları engellenmeye devam eder.

### `local` BoringSSL veya ağ bağımlılıkları çeker mi?

Hayır. `bs-local`, yerel dosya sistemi aramasının kompakt, hızlı ve kesinlikle çevrimdışı kalması için kasıtlı olarak `wreq`/BoringSSL'den arındırılmıştır.

### `analytics` eylemi ne yapar?

`analytics`, CSPRNG ile döndürülen günlük tuzlar, `HMAC-SHA256` özetleme ve 90 günlük TTL ile `redb` içinde saklanan yerel komut/araç kullanım sayılarını, gecikmelerini ve saklama durumunu inceler. MCP `bs_run` modunda `analytics` kesinlikle salt okunurdur.

### `analytics` hiç yoksa bir veritabanı dosyası oluşturur mu?

Hayır. Salt okunur `analytics` kontrolleri diskte yokken `redb` dosyaları oluşturmaktan kaçınır; böylece `--read-only` Docker konteynerleri ve yeni kurulumlar tertemiz kalır.

### `status` eylemi ne yapar?

`status`, ikili sürüm, kanonik veri/önbellek yolları, Tier-A/Tier-B paket doğrulama durumu, `redb` kullanılabilirliği ve **7 alanlı `RuntimeAssetsStatus`** (`probe_runtime_assets_status`) dâhil `bs status --json` ile eşleşen kompakt bir çevrimdışı sağlık anlık görüntüsü döndürür.

### `status` herhangi bir ağ isteği yapar mı?

Hayır. `status` ~34 ms medyanda (`benchmarks/v0.5.0.json`) kesinlikle çevrimdışı çalışır ve asla gizli anahtarları veya kimlik doğrulama tokenlarını yazdırmaz.

### `help` eylemi ne yapar?

`help`, ya `bs_run` eylem kataloğunu ya da istenen bir eylem için tam parametreleri ve minimal örneği açıklayan kompakt bir keşif kartı (`<350` token) döndürür.

### Ajanlar neden parametre tahmin etmek yerine `action="help"` çağırmalıdır?

`help` çağırmak hatalı biçimlendirilmiş bir çağrıyı yeniden denemekten daha az tokena mal olur ve ajanın geçerli `v0.5.0` ikili dosyası için tam kanonik parametre adlarını, `params_json` anahtarlarını ve salt okunur kısıtlamalarını görmesini sağlar.

## 5. Güvenlik, SSRF, Gizlilik ve `bs auth`

### Beast Search çalışma alanı genelinde bellek güvenliğini nasıl zorlar?

14 kütüphane crate kökünün tamamı ve `bs-cli/src/main.rs`, `Cargo.toml` içindeki `[workspace.lints.rust] unsafe_code = "forbid"` ile güçlendirilmiş `#![forbid(unsafe_code)]` bildirir. Bu, Beast Search'ün kendi kodundaki ham işaretçi tanımsız davranışlarını ortadan kaldırır ve projeyi Edition 2024 ve MSRV `1.101` altında denetlenebilir tutar.

### Sürüm profilindeki `trim-paths = "object"` nedir ve neden önemlidir?

Beast Search sürüm ikili dosyalarını Rust `1.101.0` ve `[profile.release]` içinde `trim-paths = "object"` ile derler. Yerel derleme dizini yollarını nesne dosyalarından temizlemek, ana bilgisayar kullanıcı adlarının veya mutlak çalışma alanı yollarının gönderilen ikili dosyalara sızmasını önler ve derleme tekrarlanabilirliğini artırır.

### SSRF koruması giden HTTP isteklerini nasıl korur?

Giden getirmeler için yalnızca `http://` ve `https://` şemaları kabul edilir ve `bs_core::ssrf` geri döngü, özel, bağlantı yerel, CGNAT, benzersiz yerel IPv6, IPv4 eşlemeli IPv6, NAT64, 6to4 ve bulut meta veri aralıklarını reddeder. Her URL bir soket açılmadan önce doğrulanır; böylece bir sorgu veya sayfa düşmanca bir bağlantı sağlasa bile dahili ağ kaynaklarına ulaşılamaz.

### Beast Search DNS yeniden bağlama (rebinding) saldırılarına karşı savunma sağlar mı?

Evet. DNS yanıtları bağlantıdan önce çözümlenir ve kontrol edilir ve doğrulanan IP adresleri doğrudan HTTP istemci bağlantısına sabitlenir. Bir ana bilgisayar adı halka açık ve özel adresleri karıştırıyorsa istek ikinci bir DNS aramasıyla yarışmak yerine doğrudan reddedilir.

### HTTP yönlendirmeleri SSRF'ye karşı nasıl doğrulanır?

Her yönlendirme atlaması yakalanır ve ilk URL ile aynı şema, ana bilgisayar adı ve sabitlenmiş IP kontrollerinden yeniden geçirilir. Yönlendirme zincirleri ayrıca `MAX_REDIRECTS = 5` ile sınırlıdır; bu da sonsuz yönlendirme döngülerini ve geri döngü veya meta veri uç noktalarına doğru sınır ötesi atlamaları durdurur.

### `bs-sdk` içindeki webhook hedefleri de SSRF için kontrol edilir mi?

Evet. `WebhookHook`, `WebhookTransport`'unu çağırmadan önce `bs_core::ssrf::validate_url` çağırır ve `bs_core::ssrf::is_public_ip` hem CLI/MCP getirme hem de SDK webhook teslimi genelinde paylaşılır. Bu, giden kanca bildirimlerinin dahili servisleri yoklamak için kötüye kullanılmasını önler.

### SSRF filtresi hangi IPv6 geçiş aralıklarını engeller?

Standart geri döngü (`::1`) ve benzersiz yerel (`fc00::/7`) ötesinde filtre, IPv4 eşlemeli IPv6 adreslerini (`::ffff:0:0/96`), NAT64 (`64:ff9b::/96`) ve 6to4 öneklerini (`2002::/16`) inceler. Gömülü IPv4 adresleri çıkarılır ve kodlanmış özel hedeflerin sızmaması için tam IPv4 engelleme listesine göre doğrulanır.

### `file://`, `gopher://` ve `data:` gibi HTTP dışı şemalar neden reddedilir?

Rastgele şemalara izin vermek bir web arama veya getirme aracını yerel dosya okuyucusuna veya protokol kaçakçısına dönüştürür. Ağ getiricilerini kesinlikle `http://` ve `https://` ile sınırlamak, uzak almayı yerel dosya sistemi eylemlerinden temiz biçimde ayrı tutar.

### `allow_local_roots = []` varsayılan olarak nasıl çalışır?

Varsayılan olarak MCP sunucusu boş bir `allow_local_roots` listesiyle gelir; bu da her yerel yollu MCP eyleminin `LOCAL_ROOT_DENIED` ile fail-closed olacağı anlamına gelir. Yapılandırmada belirli dizinlere açıkça izin verene kadar dosya sisteminizdeki hiçbir şey `bs_run` aracılığıyla okunamaz.

### Hangi MCP eylemleri `allow_local_roots` tarafından kapılanır?

Her yerel yol dalı tekdüze olarak kapılanır: `local` (`props`, `scan` ve `sessions` dâhil), `git` (`ingest`, `diagram`, `wiki`), `skill_search` (`target`, `verify_pin`), `pkg.manifest`, `colors.from_image` ve `design.lint`. Hiçbir gizli geri dönüş izin listesi kontrolünü atlamaz ve `git` reddedilen yollarda `.exists()` yan kanal kâhinlerini açığa çıkarmaktan kaçınır.

### `batch` içindeki araç bazlı kirlenme (taint) engellemesi neyi önler?

Bir `batch` DAG güvenilmeyen web getirmelerini alt akış eylemleriyle karıştırdığında araç bazlı kirlenme kontrolleri, dolaylı yerel yol argümanlarının (`manifest`, `from_image`, `verify_pin`, `local_dir`, `zip`, `mcp_json`, `lint`, `target`, `subpath`, `props`, `scan`) kirlenmiş girdiler almasını engeller. Bu, istem enjeksiyonlu web içeriğinin aynı DAG içinde yerel dosya incelemesine sıçramasını durdurur.

### Hangi hassas dosya adları ve dizinler her zaman reddedilir?

İzin verilen bir dizinin içinde bile katı bir engelleme listesi `.git`, `.ssh`, `.env*` ve yaygın kimlik bilgisi depolarını `SENSITIVE_PATH_DENIED` ile engeller. Yol kontrolleri ayrıca hedefleri kanonikleştirir ve sembolik bağlantı döngülerine, NTFS alternatif veri akışlarına (ADS) ve TOCTOU takaslarına karşı savunma sağlar.

### Beast Search Windows ve Unix'te sembolik bağlantı kaçışlarını nasıl yönetir?

Yerel yol korumaları sembolik bağlantıları çözümler ve kanonik hedefin hâlâ `allow_local_roots` içinde açıkça yapılandırılmış bir kökün içinde bulunduğunu doğrular. Kökün dışına işaret eden bağlantılar veya kendi üzerine dönen zincirler dosya içerikleri açılmadan önce reddedilir.

### Windows'ta NTFS alternatif veri akışları (ADS) engellenir mi?

Evet. Yerel yol doğrulayıcıları Windows NTFS alternatif veri akışı sözdizimini (`file.txt:stream` gibi) reddeder; böylece çağıranlar gizli akış okumalarını kaçıramaz veya NTFS birimlerinde uzantı tabanlı engelleme listesi kurallarını aşamaz.

### Beast Search zorluklar için neden bir QuickJS-NG sanal alanı içerir?

Bazı halka açık web sayfaları HTML sunmadan önce hafif JavaScript doğrulama zorlukları döndürür. Bu zorlukları yalıtılmış bir QuickJS-NG çalışma zamanı içinde çalıştırmak, `bs`'in ağır bir tarayıcı süreci başlatmadan veya ana makineyi riske atmadan desteklenen kontrolleri temiz biçimde çözmesini sağlar.

### QuickJS-NG zorluk sanal alanını hangi kaynak sınırları kısıtlar?

Gömülü QuickJS-NG motoru `16 MiB` yığın (heap) sınırı, `256 KiB` yığın (stack) sınırı ve sert `5 s` kesme zaman aşımıyla çalışır. Dosya sistemine, ağ soketlerine, alt süreçlere veya ana bilgisayar ortam değişkenlerine sıfır erişimi vardır.

### `--wrap-untrusted` istem enjeksiyonunu nasıl hafifletir?

`--wrap-untrusted` etkinleştirildiğinde getirilen web metni açık güvenilmeyen veri sınır ayırıcıları içine alınır ve uzak içerikteki ayırıcı kaçış dizileri etkisizleştirilir. Alt akış dil ajanları araç talimatlarını üçüncü taraf web sayfası düz metninden çok daha güvenilir biçimde ayırt edebilir.

### Ajan yapılandırmalarında `wrap_untrusted: true` etkin kalmalı mı?

Evet, getirilen sayfalar bir ajan bağlam penceresine ne zaman girerse `bs_run` isteklerinde `wrap_untrusted: true` varsayılanını korumak şiddetle önerilir. Dolaylı istem enjeksiyonuna karşı net bir yapısal savunma sağlarken minimum token ek yükü ekler.

### Beast Search HTTP gzip ve deflate açmayı nasıl sınırlar?

Akışlı HTTP yanıtları gzip açmayı `64 MiB` ile sınırlar; böylece küçük bir sıkıştırılmış yük (açma bombası) ana bilgisayar belleğini tüketemez. Uzak bir sunucu bu tavanı aştığında kod çözme hemen durur ve yapılandırılmış bir boyut sınırı hatası döndürür.

### `bs skill-search` zip arşivlerini incelerken ne korur?

Zip incelemesi, yol geçişi (`..`), mutlak yollar ve Windows sürücü harfi girdilerinin katı reddinin yanında `16 MiB` sıkıştırılmamış çıkarım sınırını zorlar. Şüpheli arşivler çıkarılan dosyaları yazmadan veya aşırı büyük yükleri ayrıştırmadan önce başarısız olur.

### `bs colors --from-image` içinde PNG ve görüntü yükleri nasıl korunur?

Renk çıkarımı görüntü yüklerini `32 MiB` şişirme koruması altında okur ve kesilmiş `FDICT` zlib başlıklarını kontrol eder. Bu, hatalı biçimlendirilmiş veya kötü amaçlı hazırlanmış görüntülerin palet analizi sırasında CPU veya belleği kilitlemesini önler.

### `bs update` arşivlerini doğrularken ve açarken hangi boyut sınırları geçerlidir?

Otomatik güncelleme indirilen `.sha256` sağlama toplamı dosyalarında `16 KiB` sınırı ve sürüm tarball/zip arşivlerinde `128 MiB` çıkarım sınırı uygular. Atomik ikili takas yapılmadan önce özetler kontrol edilir; böylece bozuk veya kesilmiş güncellemeler asla çalışan çalıştırılabilir dosyanızın yerini almaz.

### `quick-xml` XML varlık saldırılarına karşı nasıl korur?

Beast Search `overlapped-lists` devre dışı bırakılmış akışlı `quick-xml` kullanır ve `Event::DocType` bildirimlerini, varlık genişletme hilelerini ve `16`'nın ötesindeki iç içe geçme derinliklerini açıkça reddeder. Bu, RSS/Atom beslemelerini, site haritalarını ve XML kataloglarını milyar gülüş genişlemesinden ve derin özyineleme duraklamalarından korur.

### `ruzstd` Tier-A veri paketleri nasıl güvenle çözülür?

Paketlenen `10` Tier-A veri paketi, özel C bağlamaları yerine saf Rust `ruzstd` (`dict_builder` devre dışı) tarafından çözülür. `15 MiB` toplam paket sınırıyla (`v0.5.0` içinde gerçek `636,640 B`) birleştirildiğinde paket yükleme deterministik ve bellek güvenli kalır.

### Yapılandırılmış verileri dilimlerken `jaq-core` nasıl sanal alanda tutulur?

`jaq-core` yerel bir komut yakıt sınırı sunmadığı için Beast Search `while`, `until`, `repeat` ve sınırsız özyinelemeyi yasaklayan bir AST izin listesi uygular. Ayrıca G/Ç işlevlerini temizler ve katı girdi bayt sınırları, çıktı sayı/bayt sınırları ve özyineleme derinlik sınırları uygular.

### `bs mcp --http` varsayılan olarak kimlik doğrulama gerektirir mi?

Evet. `bs mcp --http` çalıştırmak varsayılan olarak geri döngüye bağlanır ve `--no-auth` ile açıkça vazgeçmediğiniz sürece Bearer kimlik doğrulaması gerektirir. Yerel bir arama sunucusunun güvenilmeyen LAN eşlerine veya çapraz kaynaklı tarayıcı betiklerine yanlışlıkla açılmasını önlemek için tasarlanmıştır.

### `bs mcp --http` hangi HTTP güçlendirme başlıkları ve sınırlarıyla korunur?

HTTP MCP aktarımı beklenmeyen `Origin` başlıklarını `403` ile reddeder, DNS yeniden bağlamaya karşı `Host` izin listelerini uygular, gelen istekleri `1 MiB` ile sınırlar, hız sınırlaması uygular ve akışlı yanıt gövdelerini `2 MiB` değerinde keser. Aşırı büyük araç çıktıları kırpma ipuçlarıyla yalıtılmış geçici dosyalara taşar.

### `bs_run` neden `readOnlyHint: true` ve `destructiveHint: false` ile bildirilir?

`bs_run` tarafından sunulan `53` kanonik eylemin tamamı kullanıcı depolarını veya sistem durumunu değiştirmeden salt okunur arama, çıkarım, analiz veya yerel izin listeli inceleme gerçekleştirir. `readOnlyHint: true`, `destructiveHint: false` ve `idempotentHint: true` bildirmek, MCP istemcilerinin yazma ayrıcalıkları vermeden okuma iş akışlarını güvenle otomatik onaylamasına olanak tanır.

### Beast Search eve telemetri, analitik veya kullanım pingi gönderiyor mu?

Varsayılan olarak makinenizden hiçbir uzak telemetri çıkmaz. Beast Search sıfır anahtarlı ve yerel önceliklidir ve giden HTTP isteklerini yalnızca çağırdığınız komutu yerine getirmek için gereken halka açık API'lere, beslemelere veya URL'lere (veya devre dışı bırakılmadıkça isteğe bağlı sabitlenmiş çalışma zamanı varlık getirmelerine) gönderir.

### Yerel analitik spool ve CSPRNG günlük tuzları nedir?

Diskte kaydedilen yerel analitik olaylar, CSPRNG tarafından oluşturulan `daily_salts` kullanılarak özetlenir; böylece tanımlayıcılar temiz biçimde döner ve halka açık sabit kodlanmış bir anahtardan tersine çevrilemez. Spool şeması `redb` deposuyla birleştirilmiştir; böylece boşaltılan kayıtlar sessiz düşüşler olmadan tutarlı biçimde işlenir.

### Beast Search sıfır anahtarlıysa `bs auth` neden var?

Temel arama, getirme, dokümanlar, makaleler, yerel arama, iş ilanları, OSINT ve YouTube sıfır anahtar ve sıfır oturum açmayla çalışır. `bs auth`, oturum açma kapılı YouTube dışı sosyal okumalar için özel bir geçici hesap kimlik bilgisi sağlamayı seçen kullanıcılar için yalnızca isteğe bağlı, fail-closed bir yardımcıdır.

### `bs auth` hangi platformları destekler?

`bs auth`, beş isteğe bağlı salt okunur platform slug'ını kabul eder: `x`, `instagram`, `linkedin`, `facebook` ve `tiktok`. Başka bir ad geçmek çıkış kodu `2` ile `UNSUPPORTED_PLATFORM` döndürür.

### `bs auth` kullanmanın Hizmet Şartları riskleri nelerdir?

Resmî olmayan salt okunur sosyal kimlik doğrulama platform Hizmet Şartlarını ihlal edebilir, hız sınırlarını tetikleyebilir veya hesap askıya alınmasına yol açabilir. Asla birincil kişisel veya iş hesabı çerezinizi saklamayın; [`docs/auth.md`](../../docs/auth.md) içinde belgelendiği gibi katılmaya karar verirseniz yalnızca tek kullanımlık bir geçici hesap kullanın.

### `bs auth set` neden `--accept-tos` gerektirir?

`--accept-tos` gerektirmek, platform riskinin açık bir insan onayı olmadan resmî olmayan sosyal kimlik bilgilerinin yanlışlıkla veya otomatik olarak saklanmasını önler. Bayrağı atlamak `TOS_NOT_ACCEPTED` (çıkış kodu `2`) ile fail-closed olur.

### Çerezimi veya tokenımı doğrudan CLI argümanı olarak neden geçiremiyorum?

Ham CLI argümanları kabuk geçmişi dosyalarına ve diğer süreçler veya günlükler tarafından okunabilen işletim sistemi süreç listelerine (`ps`, Görev Yöneticisi) sızar. `bs auth set`, kimlik bilgilerini kesinlikle `--stdin` veya `--from-env <ENV_VAR>` aracılığıyla kabul eder ve her ikisini de geçmeyi veya hiçbirini geçmemeyi `INVALID_ARGS` ile reddeder.

### `bs auth set` tarafından kabul edilen maksimum kimlik bilgisi boyutu nedir?

Kimlik bilgisi yükleri `64 KiB` ile sınırlıdır ve boş veya yalnızca boşluk içeren girdiler reddedilir. Sınırı aşmak `CREDENTIAL_TOO_LARGE` (`exit_code: 2`) döndürürken boş girdi `EMPTY_CREDENTIAL` döndürür.

### Beast Search kullanıldığında isteğe bağlı kimlik doğrulama dosyalarını nasıl şifreler?

Şifreli geri dönüş depolaması (`auth.enc`), CSPRNG tarafından oluşturulan anahtarlar ve tek kullanımlık sayılarla saf Rust `chacha20poly1305` AEAD şifrelemesi kullanır. Şifreli metin, nonce veya etiketlerle kurcalama, sessizce bozulmuş gizli anahtarları döndürmek yerine kimlik doğrulamayı hemen başarısız kılar.

### Hiçbir işletim sistemi anahtarlık arka ucu mevcut olmadığında ne olur?

`bs auth set`, kimlik bilgilerini diske düz metin olarak sessizce bırakmak yerine `KEYRING_UNAVAILABLE` (çıkış kodu `2`) ile fail-closed olur. Çalışan bir anahtarlık hizmeti olmayan headless Linux konteynerlerinde veya CI kutularında açıkça katılmadığınız sürece hiçbir dosya yazılmaz.

### Headless bir ana bilgisayarda yerel dosya depolamasına kasıtlı olarak nasıl katılırım?

`--stdin` veya `--from-env` yanında hem `--accept-tos` hem de `--allow-plaintext-auth-file` geçirin. Beast Search izinleri geçerli kullanıcıyla sınırlar (en iyi çaba POSIX `0600` veya Windows `icacls` SID ACL) ve hem `set` hem de `status` üzerinde yüksek sesli bir düz metin depolama uyarısı verir.

### Gizli anahtarlar bellekte ve hata ayıklama günlüklerinde nasıl korunur?

Kimlik bilgileri bırakıldığında belleğin üzerine yazılması için `zeroize` ile `SecretString` içine sarılır. Rust `1.101` sansürlü `Debug` yardımcıları gizli anahtarları `[REDACTED]` olarak işler ve `serde::Serialize`'i atlar; böylece tokenlar asla `{:?}` günlüklerine veya JSON dökümlerine sızmaz.

### `bs auth status` yapılandırılmış bir platform için ne görüntüler?

`bs auth status`, bir platformun yapılandırılıp yapılandırılmadığını, etkin `storage_mode` değerini ve kesilmiş 16 karakterlik küçük harf onaltılık `account_hash` (alan ayrımlı) bilgisini bildirir. Altta yatan çerezi veya tokenı asla yazdırmaz, yankılamaz veya yeniden oluşturmaz.

### `bs auth verify` neyi kontrol eder?

`bs auth verify <platform>`, kimlik bilgisinin şifresinin çözülebildiğini veya alınabildiğini ve bütünlüğünün ile `account_hash` değerinin eşleştiğini doğrulamak için saklanan meta verileri ve arka uç kaydını okur. Doğrulama başarısız olursa `AUTH_VERIFICATION_FAILED` (`exit_code: 1`) ile çıkar.

### `bs auth remove` saklanan kimlik bilgilerini nasıl siler?

`bs auth remove <platform>` meta veri girdisini siler, etkinken işletim sistemi anahtarlık yuvasını temizler ve herhangi bir yerel kimlik bilgisi dosyasının bağlantısını kaldırmadan önce en iyi çaba sıfır üzerine yazma (`1 MiB`'a kadar) yapar. Bu, önbellek dizininizde eski gizli anahtarların kalma olasılığını azaltır.

### `bs auth` bir ağ API'si veya MCP eylemi sunar mı?

Hayır. `bs_run` salt okunurdur ve asla `bs auth` kaynaklı ham kimlik bilgilerini kabul etmez, saklamaz, listelemez veya döndürmez. Kimlik bilgisi yönetimi kesinlikle yerel CLI üzerinde kalır; böylece bir AI ajanı sunucudan token sızdırmasını isteyemez.

### `bs` indirilen `static-embed` çalışma zamanı varlıklarını nasıl doğrular?

Çalışma zamanı varlıkları `<models_dir>/<asset>/<sha256>/<filename>` içine indirilir ve atomik bir `current.json` işaretçi takasından önce sabitlenmiş SHA-256 özetlerine göre kontrol edilir. Ayrılmış bildirim imzaları saf Rust `ed25519-dalek` (gerekli imzalar eksik veya geçersiz olduğunda `fail-closed`) kullanır.

### Bir `static-embed` bildirim imzası hatalı biçimlendirilmiş veya güvenilmezse ne olur?

`FailClosedVerifier`, herhangi bir dosya etkinleşmeden önce eksik, kesilmiş, hatalı biçimlendirilmiş veya güvenilmez `ed25519-dalek` imzalarını reddeder. Mevcut doğrulanmış varlıklar dokunulmadan kalır ve `bs status --json` çalıştırıldığında hata `last_error` içinde görünür.

### `static-embed` indirmesinin tam URL'sini ve SHA-256'sını denetleyebilir miyim?

Evet. [`SECURITY.md`](../../SECURITY.md), `model.safetensors` (`30,236,760` bayt, SHA-256 `f65d0f325faadc1e121c319e2faa41170d3fa07d8c89abd48ca5358d9a223de2`) ve `vocab.txt` (`219,690` bayt) için tam halka açık, kimlik doğrulamasız URL'leri ve bayt boyutlarını listeler. Her iki dosya da oturum açma veya hesap tokenı gerektirmez.

### `bs visas` kullanıcıları sahte vize portallarından nasıl korur?

`bs visas` ve `bs academia visa`, portal kayıtlarını doğrulanmış resmî hükümet alan adlarıyla sınırlar ve sessizce güncelliğini yitiren sabit kodlanmış eski ücret çizelgelerini atlar. Kullanıcılar bağlantıları her zaman yetkili elçilik veya göçmenlik sitesine geri takip eder.

### `bs safety` çıktıları tıbbi, hukuki veya finansal tavsiye sayılır mı?

Hayır. Her `SafetyReport` ve Markdown işlemesi, kayıtların doğrudan halka açık hükümet ve açık veri beslemelerinden (`openFDA`, `CPSC`, `NHTSA`, `CFPB`, `DailyMed`, `Open Food Facts` ve küresel düzenleyiciler) geldiğini belirten `SAFETY_DISCLAIMER` içerir. Kritik kararları her zaman resmî kurumlarla veya lisanslı profesyonellerle teyit edin.

### Beast Search depoları denetlerken gizli anahtar tarama korumaları içerir mi?

Evet. Yerel depo incelemesi ve güvenlik kuralları yaygın kimlik bilgisi kalıplarını (`ghp_`, `github_pat_`, bulut anahtarları, taşıyıcı tokenlar) algılar ve özetleri yaymadan önce hassas değerleri sansürler. Tam kurumsal kapsam için `bs`'i özel CI gizli anahtar tarayıcılarıyla birleştirin.

### Beast Search geride geçici dosyalar veya kısmi indirmeler bırakmaktan nasıl kaçınır?

İndirmeler bir `.fetch.lock` dosyasıyla korunan kardeş geçici dosyalara akar ve yalnızca boyut ve SHA-256 kontrolleri geçtikten sonra atomik yeniden adlandırma aracılığıyla yükseltilir. Kesintiye uğrayan aktarımlar bilinen son iyi yapıtı bozmadan güvenle temizlenir.

### `v0.5.0` sürümünün `cargo-audit` ve `cargo-deny` durumu nedir?

`v0.5.0` bağımlılık grafiği `cargo-audit` testini `0` bilinen güvenlik açığıyla ve `cargo deny check` testini `AGPL-3.0-only` lisans politikası altında çıkış kodu `0` ile geçer. Saf Rust crate'leri (`ruzstd`, `ed25519-dalek`, `chacha20poly1305`, `jaq-core`, `quick-xml`, `serde-sarif`) çalışma alanını yeni zorunlu C FFI'den uzak tutar.

### `deny.toml` içinde belgelenen önceden var olan C FFI geçişli bağımlılıkları var mı?

Evet. `deny.toml` önceden var olan üç geçişli `zstd-sys` zincirini (`wreq`/`wreq-util`, `tower-http -> async-compression -> compression-codecs` ve `tantivy-sstable`) belgeler. Beast Search `v0.5.0` sürümünde sıfır yeni zorunlu C FFI kökü ekler ve `openssl-sys` bağımlılık grafiğinde yoktur.

### Beast Search çalışma alanı kodunda sıfır unsafe blokla `cargo geiger`'i geçiyor mu?

14 çalışma alanı crate'inin tamamı ve `bs-cli/src/main.rs`, `#![forbid(unsafe_code)]` uygulayarak birinci taraf kodunda `0` `unsafe {` bloğu üretir. Bu garanti her sürüm kapısında `clippy -- -D warnings` yanında otomatik olarak kontrol edilir.

### Beast Search'te bir güvenlik açığını nasıl bildirmeliyim?

Herkese açık bir GitHub sorunu açmayın. Etkilenen crate veya bayrağı, minimal yeniden üretme adımlarını, `bs --version` çıktısını ve işletim sisteminizi ekleyerek [`SECURITY.md`](../../SECURITY.md) içinde açıklandığı şekilde GitHub Security Advisories aracılığıyla özel bir rapor gönderin.

## 6. `local_runtime`, Çevrimdışı ve Performans

### Beast Search `v0.5.0` içinde `local_runtime` nedir?

`local_runtime`, `bs-core` içinde sınırlı cihaz içi anlamsal indekslemeyi (`static-embed`), deterministik yapılandırılmış çıkarım geri dönüşünü, doğrulanmış varlık önbelleğini ve salt okunur durum raporlamasını yöneten saf güvenli Rust alt sistemidir. Eski bağımsız `local_ai` tasarımının yerini açık sınırlar ve dürüst hazırlık raporlamasıyla alır.

### `static-embed` ile `compact-extract` arasındaki dürüst `W05` ayrımı nedir?

Deneysel `W05` değerlendirmesi sırasında `static-embed` kullanışlılık ve ayak izi hedeflerini geçti ve isteğe bağlı cihaz içi anlamsal indeksleme varlığı (diskte `~29 MiB` önbellekli, bellekte `~3.7 MiB` paketli) olarak sunulmaktadır. Sinirsel `compact-extract` dürüst bir `NO-GO` kararı (`compact_extract_ready: false`) aldı; bu nedenle yapılandırılmış çıkarım sıfır sinirsel çıkarım indirmesiyle hızlı saf Rust deterministik ayrıştırıcılarını kullanır.

### `v0.5.0` içinde `compact_extract_ready` neden her zaman `false` olur?

Bu alan şema uyumluluğu için `schema/runtime_assets_status_v050.json` içinde kalır ve hiçbir sinirsel çıkarım ağırlığı gönderilmediği veya indirilmediği için `false` (`disabled_no_go_deterministic_fallback`) bildirir. Zayıf veya yanıltıcı bir saplama göndermek yerine `bs` doğrudan deterministik `JSON-LD`, hidrasyon, tablo, DOM yoğunluğu ve belge ayrıştırıcılarını çalıştırır.

### Deterministik çıkarım geri dönüşü bir model yüklemeye kıyasla ne kadar hızlıdır?

Deterministik çıkarım tipik sayfalarda sıfır model indirmesi, sıfır ısınma gecikmesi ve sıfır GPU gereksinimiyle `1 ms`'nin altında tamamlanır. Güvenilmeyen veri sınır çerçevelemesi içinde başlıkları, en fazla `8` temel gerçeği, en fazla `8` sayısal satırı ve en fazla `16` tekilleştirilmiş HTTP(S) URL'sini çıkarır.

### `static-embed` indirmesi diskte ve bellekte ne kadar büyüktür?

Sabitlenmiş `model.safetensors` (`30,236,760` bayt / `28.84 MiB`) ve `vocab.txt` (`219,690` bayt / `214.5 KiB`) işletim sistemi önbellek dizininde diskte yaklaşık `29 MiB` yer kaplar. Çalışma zamanında Beast Search anlamsal tabloyu bellekte kabaca `3.7 MiB` (`EMBED_DIM = 256`, yarı duyarlıklı ölçekle girdi başına `130` bayt) olarak paketler.

### `static-embed` gömme veya indeksleme sırasında herhangi bir bulut API çağrısı yapar mı?

Hayır. Yerel olarak alınıp SHA-256 doğrulandıktan sonra (veya çevrimdışı geri dönüşte) her gömme araması ve kosinüs benzerlik hesaplaması tamamen cihaz üzerinde saf güvenli Rust içinde yürütülür. Gömme oluşturma için hiçbir belge metni veya sorgu tokenı makinenizden ayrılmaz.

### `static-embed` varlıkları henüz indirilmediğinde ne olur?

Beast Search yerleşik deterministik geri dönüş gömme tablosuna (`DEFAULT_FALLBACK_VOCAB = 4096`) sorunsuzca düşer. Arama, çıkarım ve yerel indeksleme çökmeden veya bir ağ getirmesinde engellenmeden çevrimdışı çalışmaya devam eder.

### Hangi sert yürütme sınırları `local_runtime`'ı kontrolden çıkmaktan korur?

`local_runtime` üç derleme zamanı sabitini zorlar: `MAX_CONTEXT_TOKENS = 2048`, `INFERENCE_TIMEOUT_MS = 5000` (`5 s` duvar saati son tarihi) ve süreç genelinde bir semafor aracılığıyla `MAX_CONCURRENT_INFERENCES = 2`. Bu sınırların aşılması takılmak veya belleği tüketmek yerine açık tipli `LocalRuntimeError` varyantları döndürür.

### Çalışma zamanı varlıklarının bulunduğu önbellek dizinini nasıl çözerim?

Öncelik tüm platformlarda kesinlikle birleştirilmiştir: önce `$BS_CACHE_DIR/models`, sonra `$XDG_CACHE_HOME/beast-search/models`, ardından Windows'ta `%LOCALAPPDATA%\beast-search\models`, macOS'ta `~/Library/Caches/beast-search/models` ve Linux'ta `~/.cache/beast-search/models`. `bs status --json` çalıştırmak hiçbir dizin oluşturmadan çözümlenen tam `cache_dir` yolunu yazdırır.

### `bs status --json` salt okunur ortamlarda çalıştırmak için güvenli midir?

Evet. `bs status --json` çözümlenen önbellek dizininin kesinlikle salt okunur bir yoklamasını yapar ve sıfır dosya oluşturur veya değiştirir. `schema/runtime_assets_status_v050.json` ile uyumlu 7 alanın tamamını döndürür: `ready`, `version`, `bytes`, `cache_dir`, `compact_extract_ready`, `static_embed_ready` ve `last_error`.

### Otomatik `static-embed` varlık getirmesini ne devre dışı bırakır?

`--no-fetch-runtime` veya `--offline` geçtiğinizde ya da `BS_OFFLINE=1` veya doğru (truthy) bir `CI` ortam değişkeni (`CI=1` veya `CI=true` gibi) ayarladığınızda getirme otomatik olarak atlanır. `--quiet`, `--json`, `CI` veya TTY olmayan stderr üzerinde getirme ilerleme bildirimleri de yapılandırılmış stdout'un temiz kalması için bastırılır.

### `bs` tamamen hava boşluklu veya çevrimdışı ağlarda nasıl davranır?

`--offline` veya `BS_OFFLINE=1` ile Beast Search çalışma zamanı varlıkları veya çevrimiçi arama API'leri için sıfır uzak getirme yapar. Yine de `bs status --json`, `bs local` tam metin/düzenli ifade/EXIF/trigram aramaları, `bs git` depo analizi, yerel girdiler üzerinde `bs extract` çalıştırabilir ve paketlenmiş `10` Tier-A veri paketini (`636,640 B`) sorgulayabilirsiniz.

### Paketlenmiş `10` Tier-A veri paketi nedir ve neden bu kadar küçüktür?

Tier-A paketleri, doğrudan depo ve derleme hattı içinde saf Rust `ruzstd` ile sıkıştırılmış derlenmiş açık veri kataloglarını (kesinlikle `CC0-1.0` veya `Unlicense`) sunar. Tüm `10` paket genelinde toplam sıkıştırılmış boyutları `636,640 B`, `15,728,640 B` (`15 MiB`) sert bütçe sınırının yalnızca `%4.05`'idir.

### İki `bs` süreci aynı çalışma zamanı varlık önbelleğini güvenle paylaşabilir mi?

Evet. Varlık indirmeleri geçici bir hazırlama yoluna akmadan önce kardeş bir `.fetch.lock` dosyası alır, SHA-256 özetlerini doğrular ve `current.json` dosyasını yeniden denemeli atomik yeniden adlandırmalarla günceller. Eşzamanlı çağıranlar ya kısaca bekler ya da yarım yazılmış dosyaları görmeden son doğrulanmış `current.json` anlık görüntüsünü okur.

### `static-embed` bir GPU, CUDA, ROCm veya NPU gerektirir mi?

Hayır. `static-embed`, sıfır GPU sürücüsü, CUDA araç seti veya dinamik yerel ML çalışma zamanı gerektiren saf Rust CPU aritmetiği (`EMBED_DIM = 256`) kullanır. Dizüstü bilgisayarlarda, minimal konteynerlerde, CI çalıştırıcılarında ve geliştirici iş istasyonlarında aynı şekilde çalışır.

### `DEFAULT_ASSET_MAX_BYTES` ile `DEFAULT_MANIFEST_MAX_BYTES` arasındaki fark nedir?

`DEFAULT_ASSET_MAX_BYTES` tek tek indirilen çalışma zamanı varlık bloblarını `64 MiB` ile sınırlar, `DEFAULT_MANIFEST_MAX_BYTES` ise JSON bildirim meta verilerini `256 KiB` ile sınırlar. Her iki sınır da yanlış yapılandırılmış veya düşmanca bir uç noktanın disk alanını doldurmasını önler.

### `bs` `v0.5.0` sürümünün kaydedilen ikili dosya boyutu nedir?

PGO öncesi `benchmarks/v0.5.0.json` anlık görüntüsünde `target/release/bs.exe`, `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"` ve `trim-paths = "object"` ile derlenmiş olarak `30.98 MiB` (`32,488,960` bayt) ölçüldü. Nihai LLVM PGO `v0.5.0` sürüm anlık görüntüsü bu sayıyı doğrudan [`BENCHMARKS.md`](../../BENCHMARKS.md) içinde yeniler.

### `bs --version` ve `bs status --json` için soğuk başlangıç ne kadar hızlıdır?

Kaydedilen PGO öncesi Windows 11 anlık görüntüsünde (`n = 15`), `bs --version` `33.57 ms` medyana (`MAD 2.52 ms`, ortalama `38.46 ms`, p95 `57.19 ms`) ve `bs status --json` `33.76 ms` medyana (`MAD 1.75 ms`, ortalama `34.59 ms`, p95 `40.17 ms`) sahipti. `bs` tek bir yerel Rust ikili dosyası olduğu için yorumlayıcı başlangıç cezası yoktur.

### MCP `bs_run` gecikmesi ve RSS ayak izi nedir?

Kaydedilen anlık görüntüde `200` çevrimdışı `bs_run` çağrısı (`MCP 2025-11-25`) genelinde `bs_run`, `0` hatayla ortalama `0.19 ms` `p50` ve `0.27 ms` `p95` sundu. Tepe RSS, başlatma sonrası `10.86 MiB` ve `tools/list` sonrası `11.05 MiB` değerinden yalnızca `11.83 MiB` (`12,402,688` bayt tepe) değerine yükseldi.

### Beast Search uzun süreli MCP oturumlarında bellek sızdırır mı?

Kaydedilen `1,000` istekli RSS dayanıklılık testinde bellek, `< %5` sapma kapısının oldukça içinde kalarak çalışma boyunca `-%1.14` sapmayla `18.59 MiB` düzeyinde sabitlendi. Sınırlı önbellekler, aşırı büyük yanıtlar için taşma dosyaları ve katı eşzamanlılık sınırları sınırsız yığın büyümesini önler.

### Rust `1.101.0` `#[optimize(size)]` ve `#[optimize(speed)]` performansa nasıl yardımcı olur?

Sıcak ayrıştırma, URL normalleştirme, BM25F/RRF/SimHash sıralama ve yerel arama döngüleri verimliliğe öncelik vermek için `#[optimize(speed)]` ile etiketlenmiştir. Soğuk CLI yardım ekranları, statik kataloglar ve TUI biçimlendirme yardımcıları `#[optimize(size)]` kullanır; böylece soğuk yollar komut önbelleklerini veya ikili boyutunu şişirmez.

### `v0.5.0` sürüm derlemelerinde LLVM PGO ve fat LTO'nun rolü nedir?

Üretim sürümleri `[profile.release]` (`lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`, `trim-paths = "object"`) ayarlarını profil güdümlü optimizasyonla (`-Cprofile-generate` → temsili iş yükleri → `llvm-profdata merge` → `-Cprofile-use`) birleştirir. PGO, çalışma zamanı bağımlılıkları eklemeden sıcak çıkarım, sıralama ve MCP dağıtım yollarında dal düzenini iyileştirir.

### `Cargo.toml` içinde neden ayrı bir `[profile.ci-release]` profili var?

`[profile.ci-release]`, `[profile.release]` profilini devralır ancak `lto = "thin"` ve `codegen-units = 16` değerlerine geçer. Bu, PR ve CI derleme sürelerini hızlı tutarken tam fat-LTO tek codegen-unit derlemelerini nihai sürüm ikili dosyalarına ayırır.

### `bs local` büyük kod tabanlarında ve not kasalarında nasıl hızlı kalır?

`bs local`, isteğe bağlı trigram gönderim hızlandırması ve katı filtre bayrakları (`--ext`, `--min-size`, `--max-size`, `--mime`) ile eşleşmeleri `grep-searcher` ve `grep-regex` aracılığıyla akışlı olarak tarar. `bs-local` ağır HTTP/BoringSSL bağımlılıklarından arındırıldığı için yerel arama hafif ve duyarlı kalır.

### `bs_run` boşta MCP token maliyetini nasıl düşük tutar?

Onlarca ayrı MCP araç şeması yerine tek bir `bs_run` aracı sunmak, ana bilgisayarın başlangıç istem ek yükünü her turda çok küçük tutar. `text_only: true`, `budget_tokens` ve kompakt taşma özetleriyle birleştirildiğinde ajanlar bağlam bütçelerini tüketmeden çok adımlı araştırma DAG'leri çalıştırabilir.

### Bir yanıt yapılandırılan çıktı veya token bütçesini aştığında ne olur?

Yapı ortasında körü körüne kırpmak veya ajan bağlamına megabaytlarca veri dökmek yerine Beast Search, sıralı sonuçları `budget_tokens`'a sığacak şekilde paketler ve aşırı büyük yükleri açık bir kırpma ipucu ve takip yoluyla yalıtılmış taşma dosyalarına yazar.

### `bs` taranmış PDF'lerde OCR veya Vision çıkarımı yapar mı?

Hayır. `v0.5.0` OCR veya Vision modelleri göndermez. `pdf_oxide` bir PDF sayfasıyla karşılaştığında `bs` taranmış ve metin taşıyan sayfaları dürüstçe algılar; böylece çağıranlar gömülü metnin ne zaman kullanılabilir olduğunu ve bir sayfanın yalnızca raster görüntü içerdiğini bilir.

### Beast Search her getirme için headless tarayıcı başlatmaktan nasıl kaçınır?

Çoğu modern dokümantasyon, blog, makale ve API doğrudan HTTP üzerinden kullanılabilir HTML, JSON-LD, hidrasyon blokları veya RSS döndürür. `wreq` TLS parmak izini, `dom_smoothie`/CETD çıkarımını ve sanal alanlı QuickJS-NG zorluk çözücüsünü birleştirerek `bs`, rutin okumalar için Chromium süreçlerinin yüzlerce megabaytlık RAM ve başlangıç maliyetinden kaçınır.

### `BS_CACHE_DIR`'i ne zaman temizlemeli veya taşımalıyım?

CI çalıştırıcılarının, konteynerlerin veya çok kullanıcılı ana bilgisayarların çağrılar arasında kalıcı bir önbellek birimini paylaşmasını istiyorsanız `BS_CACHE_DIR` ayarlayın. Disk alanı kazanmak için çalışan `bs` süreçlerini durdurun ve `models/` alt dizinini kaldırın; `bs` çevrimdışı moda temiz biçimde geri döner veya bir sonraki çevrimiçi çalıştırmada doğrulanmış varlıkları yeniden alır.

### `bs status --json` her çağrıda `static-embed`'in her baytını doğrular mı?

Hayır, `bs status --json` hızlı (`~33.76 ms` medyan) ve salt okunur olacak şekilde tasarlanmıştır; bu nedenle derinlik sınırlı (`STATUS_SCAN_MAX_DEPTH = 4`) bir dizin meta veri taraması yapar ve `current.json` bildirim okunabilirliğini kontrol eder. Tam SHA-256 doğrulaması indirme/yükseltme sırasında ve yeni bir varlık dizinini etkinleştirmeden önce gerçekleşir.

## 7. Karşılaştırmalar ve Alternatifler

<!-- sanitize:comparison-start -->

### Beast Search, AI ajan araması için Tavily ile nasıl karşılaştırılır?

Tavily; API anahtarı, aylık kota yönetimi ve her sorguyu üçüncü taraf bir SaaS uç noktasından göndermeyi gerektiren barındırılan ticari bir arama API'sidir. Beast Search, sorgu başına fatura olmadan web araması, çıkarım, dokümanlar, makaleler, OSINT, yerel dosyalar ve 53 MCP eylemini kapsayan sıfır anahtarlı tek bir Rust ikili dosyası olarak yerel çalışır. Sıfır yerel ikili ayak iziyle tamamen yönetilen bir bulut uç noktası istiyorsanız Tavily'yi seçin; sıfır anahtarlı gizlilik, çevrimdışı yerel arama ve deterministik yapılandırılmış çıkarım istediğinizde `bs`'i seçin.

### Beast Search, anlamsal web araması için Exa ile nasıl karşılaştırılır?

Exa, API çağrısı başına faturalandırılan özel bir bulut web dizini üzerinde barındırılan sinirsel gömmeler ve benzerlik aramasında uzmanlaşır. Beast Search, çoklu motor halka açık web aramasını yerel `static-embed` anlamsal indeksleme, BM25F/RRF sıralama ve API anahtarı gerektirmeyen derin dikey alanlarla (makaleler, patentler, hukuk, iş ilanları, güvenlik) eşleştirir. Özellikle özel barındırılan tarama dizinine ihtiyaç duyduğunuzda Exa'yı eşleştirin; birincil sıfır anahtarlı iş gücünüz olarak `bs` kullanın.

### Beast Search, Brave Search API ile nasıl karşılaştırılır?

Brave Search API, hâlâ bir hesap kaydetmeyi ve bir API anahtarı yönetmeyi gerektiren ücretsiz katmanlı bağımsız bir barındırılan arama dizini sunar. Beast Search sıfır kayıt, sıfır anahtar döndürmeyle kutudan çıktığı gibi çalışır ve tek bir ikili dosyada çıkarım, tarama, RSS, git analizi, paket aramaları ve yerel arama ekler.

### Beast Search, Serper veya SerpAPI ile nasıl karşılaştırılır?

Serper ve SerpAPI ticari arama motoru sonuçlarını ücretli kredi planlarının arkasında JSON olarak vekil sunar. Beast Search kredi veya API anahtarı gerektirmez ve arama sonuçlarını tam sayfa çıkarımı, `JSON-LD` ayrıştırma, PDF metin çıkarımı ve tek bir `bs_run` MCP çağrısında 32 adımlı `batch` DAG düzenlemesiyle birleştirir.

### Beast Search, Perplexity API ile nasıl karşılaştırılır?

Perplexity API, token ücretleri oluşturan ve getirmeyi belirli bir model sağlayıcısına bağlayan bulutta oluşturulmuş LLM sentezli yanıtlar satar. Beast Search kasıtlı olarak ham, temellendirilmiş, atıflı, güvenilmeyen çerçeveli kanıtlar döndürür; böylece *kendi* ajanınız veya LLM'iniz sıfır çifte faturalandırma ve sıfır satıcı kilidiyle sentezi gerçekleştirir.

### Beast Search, web kazıma ve Markdown çıkarımı için Firecrawl ile nasıl karşılaştırılır?

Firecrawl, yönetilen kullanım için bulut altyapısına veya headless tarayıcı kümelerine ve API anahtarlarına dayanan barındırılan/kendi kendine barındırılabilen bir tarama platformudur. Beast Search, yerleşik SSRF/DNS sabitlemesi, `dom_smoothie` budaması, `pdf_oxide` PDF çıkarımı ve QuickJS-NG zorluk işleme içeren tek hafif bir Rust ikili dosyasıdır (`~31 MiB`, `#![forbid(unsafe_code)]`), sıfır Docker yığını veya Chromium filosu gerekir. Gerçekten tam tarayıcı etkileşimi gerektiren yoğun JavaScript işlenen tek sayfa uygulamaları için `bs`'i özel bir tarayıcı aracıyla eşleştirin.

### Beast Search, Jina Reader ile nasıl karşılaştırılır?

Jina Reader URL'leri barındırılan bir HTTP vekil uç noktası (`r.jina.ai`) aracılığıyla Markdown'a dönüştürür; bu da haricî sunucuların getirdiğiniz her URL'yi gördüğü ve ücretli bir anahtar olmadan hız sınırlarının uygulandığı anlamına gelir. Beast Search Markdown, tablolar, dipnotlar, hidrasyon JSON ve PDF'leri SSRF sabitlemesi, yerel önbellekleme ve sıfır haricî vekil günlüğüyle doğrudan ana bilgisayarınızdan çıkarır.

### Beast Search, Crawl4AI ile nasıl karşılaştırılır?

Crawl4AI, ağır dinamik tarayıcı taraması ve LLM destekli çıkarım kancaları için Playwright/Chromium etrafında oluşturulmuş bir Python çerçevesidir. Beast Search sıfır Python ortamı, sıfır Chromium kurulumu, `~34 ms` soğuk başlangıç ve `~12 MiB` MCP tepe RSS ile anında CLI/MCP ergonomisini hedefler. Karmaşık etkileşimli DOM akışları için zaten bir Playwright hattı tutuyorsanız Crawl4AI kullanın.

### Beast Search, Scrapy ile nasıl karşılaştırılır?

Scrapy, Twisted hatlarıyla özel, uzun süreli, projeye özgü web tarayıcıları yazmak için tasarlanmış olgun bir Python örümcek çerçevesidir. Beast Search, yaygın arama, tarama, site haritası, RSS, çıkarım ve dikey araştırma görevlerinin tek bir komut veya MCP eylemiyle hemen çalıştığı kullanıma hazır bir ajan aracı ve CLI'dır.

### Beast Search, SearXNG ile nasıl karşılaştırılır?

SearXNG, genellikle isteğe bağlı Redis önbelleğiyle Docker içinde çalışan web arayüzlü kendi kendine barındırılan bir Python meta arama motorudur. Beast Search, Docker konteynerlerini, YAML motor yapılandırmalarını veya yerel bir web hizmetini yönetmeden tek bir ikili dosyadan doğrudan sıfır anahtarlı çoklu motor araması sağlar, ayrıca `bs extract`, `bs local`, `bs git`, `bs research` ve `bs_run` MCP ekler.

### Beast Search, yalnızca DuckDuckGo MCP sunucularıyla nasıl karşılaştırılır?

Tek motorlu DuckDuckGo MCP sarmalayıcıları hız sınırları vurduğunda bozulur ve çıkarım, PDF ayrıştırma, yerel arama veya alan dikeyleri sunmaz. Beast Search, tek bir salt okunur `bs_run` aracı içinde RRF tekilleştirme, devre kesiciler, geri dönüş yönlendirmesi ve 53 kanonik eylemle birden fazla sıfır anahtarlı motoru bir araya getirir.

### Beast Search, Playwright MCP veya Puppeteer MCP ile nasıl karşılaştırılır?

Playwright MCP ve Puppeteer MCP tıklama, form doldurma, ekran görüntüleri ve durumlu UI testi için tam tarayıcı örnekleri başlatarak oturum başına yüzlerce megabayt RAM tüketir. Beast Search içerik okuma, arama, çıkarım ve araştırma için büyüklük mertebesi daha hafif ve daha hızlıdır. Tarayıcı MCP'lerini yalnızca gerçekten etkileşimli tıklamalara, oturum açmalara veya görsel ekran görüntülerine ihtiyacınız olduğunda kullanın; diğer her şey için bunları `bs` ile eşleştirin.

### Beast Search, kütüphane dokümantasyonu için Context7 ile nasıl karşılaştırılır?

Context7, bir API/MCP sunucusu aracılığıyla barındırılan, önceden indekslenmiş kütüphane dokümantasyon parçacıklarını sunmaya odaklanır. Beast Search'ün `bs docs` aracı canlı resmî dokümantasyonu, paket kayıtlarını, Markdown `llms.txt` spesifikasyonlarını ve depo meta verilerini sıfır zorunlu API anahtarıyla doğrudan alır; böylece dokümantasyon aramaları ekosistemler genelinde yerel ve güncel kalır.

### Beast Search, yerel arama için ripgrep (`rg`) ile nasıl karşılaştırılır?

`rg` ultra hızlı terminal düzenli ifade araması için altın standarttır ve Beast Search aslında yerel metin/düzenli ifade aramasını aynı `grep-searcher` ve `grep-regex` Rust crate'leri üzerine kurar. `bs local` ajan dostu JSON çıktısı, meta veri filtreleri (`--ext`, `--min-size`, `--max-size`, `--mime`), EXIF/XMP/ICC `--props`, çevrimdışı birim anlık görüntüleri ve `allow_local_roots` fail-closed MCP kapılaması ekler.

### Beast Search, `fd` veya `fselect` ile nasıl karşılaştırılır?

`fd` hızlı etkileşimli dosya adı bulmada mükemmeldir ve `fselect` dosya sistemi sorgularına SQL benzeri yüklemler getirir. `bs local`, içerik araması, trigram araması ve belge çıkarımıyla birlikte aynı birleşik CLI ve `bs_run` MCP arayüzüne yapılandırılmış dosya özniteliği filtrelemesini dâhil eder.

### Beast Search, JSON dilimleme için `jq` ile nasıl karşılaştırılır?

`jq` yaygın bir C komut satırı JSON işlemcisidir. Beast Search, haricî ikili dosyalar çağırmadan veya sınırsız döngü riskine girmeden yapılandırılmış filtrelemenin platformlar genelinde aynı şekilde çalışması için katı bir AST izin listesi sanal alanıyla saf Rust `jaq-core`/`jaq-std`/`jaq-json` kütüphanesini doğrudan `bs extract` içine gömer.

### Beast Search, `curl` + `html2text` ile nasıl karşılaştırılır?

`curl`'ü `html2text`'e borulamak SSRF/DNS sabitlemesi, TLS parmak izi profilleri, yönlendirme yeniden doğrulaması, açma sınırları, QuickJS-NG zorluk işleme, `JSON-LD`/hidrasyon çıkarımı ve istem enjeksiyonu çerçevelemesinden yoksundur. Beast Search tüm bu savunmaları ve ayrıştırıcıları tek bir deterministik komut içine sarar.

### Beast Search, YouTube için yt-dlp ile nasıl karşılaştırılır?

`yt-dlp`, Python ve ffmpeg aracılığıyla video/ses akışlarını indirmek ve yüzlerce medya sitesini desteklemek için rakipsiz güçlü araçtır. Beast Search, gigabaytlarca video dosyası indirmeden hızlı ajan araştırmasına uygun hafif, sıfır anahtarlı meta veri, arama ve altyazı/transkript almaya kesinlikle odaklanır.

### Beast Search, GitHub araştırması için gh CLI ile nasıl karşılaştırılır?

GitHub'ın `gh` CLI'ı PR açma, farkları inceleme, birleştirme ve sürümleri yönetme gibi kimlik doğrulamalı depo iş akışları için vazgeçilmezdir. Beast Search kesinlikle salt okunurdur (`bs git`, `bs dev`) ve kimlik doğrulamasız keşif, yerel git analitiği (`--since`/`--author`/`--path`), depo wiki'leri/diyagramları ve ekosistemler arası paket karşılaştırmalarını yönetir. Değişiklikler için `gh` tutun; salt okunur araştırma için `bs` kullanın.

### Beast Search, güvenlik ve SBOM kontrolleri için Trivy ile nasıl karşılaştırılır?

Trivy, tam DevSecOps CI hatları için oluşturulmuş kapsamlı bir Go güvenlik açığı, konteyner görüntüsü, IaC ve SBOM tarayıcısıdır. Beast Search'ün `bs osint` ve `bs pkg` araçları, Trivy gibi özel bir konteyner veya IaC tarayıcısının yerini alma iddiasında olmadan hızlı geliştirici/ajan bağlamı için salt okunur CycloneDX/SPDX ve tavsiye arama kalıplarını ödünç alır.

### Beast Search, detect-secrets veya gitleaks ile nasıl karşılaştırılır?

`detect-secrets` ve `gitleaks` gibi özel gizli anahtar tarayıcıları, sızdırılan kimlik bilgilerini engellemek için yetkili pre-commit ve CI kapılarınız olarak kalmalıdır. Beast Search, ajan çıktıları içinde salt okunur denetim ve sansürleme hijyeni için hafif gizli anahtar/IOC kalıp kontrolleri içerir.

### Beast Search, Scopus veya Web of Science gibi ücretli akademik veritabanlarıyla nasıl karşılaştırılır?

Scopus ve Web of Science pahalı kurumsal abonelikler gerektirir. Beast Search'ün `bs papers` ve `bs academia` araçları açık bilimsel API'leri (`OpenAlex`, `Semantic Scholar`, `Crossref`, `arXiv` ve daha fazlası) sıfır API anahtarıyla sorgulayarak herhangi bir araştırmacıya veya ajana atıflar, DOI'ler, özetler ve açık erişim bağlantıları sunar.

### Beast Search, ücretli patent veritabanlarıyla nasıl karşılaştırılır?

Ticari patent platformları yüksek yıllık koltuk ücretlerinin arkasında derin hukuki iş akışı analitiği sunar. Beast Search, resmî patent vekili araçlarını tamamlayarak hızlı önceki teknik keşfi ve teknik literatür önceliklendirmesi için sıfır anahtarlı halka açık patent araması ve alma sunar.

### Beast Search, Ahrefs veya Semrush gibi ticari SEO paketleriyle nasıl karşılaştırılır?

Ahrefs ve Semrush kurumsal fiyatlandırmayla devasa özel geri bağlantı grafikleri ve geçmiş sıralama izleyicileri tutar. Beast Search'ün `bs audit` aracı abonelik ücreti olmadan doğrudan canlı sayfalara karşı hızlı, yerel, teknik sayfa içi SEO/AEO/GEO, Schema.org, erişilebilirlik ve başlık kontrollerine odaklanır.

### Beast Search, Apollo veya ZoomInfo gibi ticari B2B potansiyel müşteri bulma araçlarıyla nasıl karşılaştırılır?

Apollo ve ZoomInfo özel telefon/e-posta kayıtlarıyla zenginleştirilmiş abonelikli iletişim veritabanları satar. Beast Search'ün `bs prospects` ve `bs startups` araçları sıfır gizli veri komisyonculuğuyla yalnızca halka açık web sinyallerine, açık kayıtlara ve resmî beslemelere dayanır.

### Beast Search, ücretli iş panosu toplayıcılarıyla nasıl karşılaştırılır?

Ücretli iş API'leri koltuk başına veya bin ilan başına ücret alırken genellikle şirket kariyer sayfalarının gerisinde kalır. Beast Search'ün `bs jobs` aracı derlenmiş slug kataloglarını kullanarak halka açık ATS uç noktalarını ve RSS beslemelerini doğrudan okur ve sıfır API maliyetiyle taze ilanlar verir.

### Beast Search, OpenAI'ın yerleşik web arama aracıyla nasıl karşılaştırılır?

OpenAI'ın yerleşik web araması yalnızca OpenAI'ın barındırılan API'si içinde çalışır, çağrı başına araç ücreti oluşturur ve yerel dosya araması, git incelemesi veya dikey API'ler sunmaz. Beast Search 12'den fazla IDE ve ajan istemcisinde çalışır, yerel aramayı ve çıkarımı cihazda tutar ve seçtiğiniz herhangi bir model sağlayıcısıyla çalışır.

### Beast Search, Anthropic'in yerel web getirme / aramasıyla nasıl karşılaştırılır?

Anthropic'in barındırılan arama ve getirme araçları Claude API oturumlarına sıkıca bağlıdır ve Anthropic sunucularında çalışır. Beast Search birleşik 53 eylem kapsamı, SSRF sabitlemesi ve çevrimdışı yeteneklerle standart MCP (`bs_run`) üzerinden Claude Code, Cursor, Codex, Gemini CLI, OpenCode, Windsurf ve daha fazlasına takılır.

### Beast Search, Google Search ile Gemini temellendirmesiyle (grounding) nasıl karşılaştırılır?

Gemini temellendirmesi getirmeyi Google'ın bulut uç noktasına ve faturalandırma katmanına sıkıca bağlar. Beast Search size herhangi bir IDE, CLI veya CI çalıştırıcısında yeniden üretilebilir JSON/Markdown yapıtları üreten satıcıdan bağımsız, sıfır anahtarlı arama, çıkarım ve araştırma sağlar.

### Beast Search, Mistral veya DeepSeek web eklentileriyle nasıl karşılaştırılır?

Sağlayıcıya özgü eklentiler araç katmanınızı tek bir satıcı ekosistemine kilitler ve nadiren yerel dosya sistemi araması, `bs papers`, `bs jobs`, `bs safety` veya `batch` DAG yürütmesini kapsar. Beast Search bugün çalıştırdığınız yerel veya bulut modeli hangisi olursa olsun taşınabilir bir araştırma alt katmanı olarak görev yapar.

### Beast Search, Qwen, Cohere veya Voyage gömme API'leriyle nasıl karşılaştırılır?

Cohere veya Voyage gibi bulut gömme API'leri token başına ücret alır ve özel notları veya kodu internet üzerinden iletir. Beast Search'ün isteğe bağlı `static-embed` varlığı sıfır token başına maliyet ve anında çevrimdışı geri dönüşle tamamen cihaz üzerinde `~3.7 MiB` RAM'de çalışır.

### Beast Search, Ollama veya llama.cpp ile nasıl karşılaştırılır?

Ollama ve llama.cpp sohbet ve tamamlama için gigabaytlarca RAM veya VRAM gerektiren tam üretken dil modelleri çalıştırır. Beast Search üretken LLM'inizin yerini almaya çalışmaz; Ollama, llama.cpp veya herhangi bir bulut modeline temiz, atıflı bağlam besleyen hafif getirme, çıkarım ve araç katmanıdır (`~31 MiB` ikili, `~12 MiB` MCP RSS).

### Beast Search, 50'den fazla ayrı araç sunan çok araçlı MCP paketleriyle nasıl karşılaştırılır?

50'den fazla ayrı MCP aracı sunmak her konuşma turuna binlerce şema tokenı enjekte ederek gecikmeyi artırır ve araç seçimini karıştırır. Beast Search, tam OpenAI `strict: true` şema uyumluluğunu korurken boşta istem ek yükünü minimumda tutarak `53` kanonik salt okunur eylemi yönlendiren tam olarak `1` MCP aracı (`bs_run`) sunar.

### Beast Search, Readability.js veya Trafilatura ile nasıl karşılaştırılır?

Readability.js Node.js gerektirir ve Trafilatura Python gerektirir; her ikisi de öncelikle makale HTML temizliğine odaklanır. Beast Search `dom_smoothie`, CETD metin yoğunluğu budaması, tablo/dipnot koruma, `JSON-LD` ayrıştırma ve `pdf_oxide`'ı tek bir bağımlılıksız yerel Rust ikili dosyasına derler.

### Beast Search, `pdfplumber` veya `pypdf` ile nasıl karşılaştırılır?

Python PDF araçları veri bilimi not defterleri içinde harikadır ancak bir Python çalışma zamanı ve ekstra yerel tekerlekler gerektirir. Beast Search saf Rust `pdf_oxide` (`icc-qcms` varsayılan, sıfır C FFI `icc-lcms2`) kütüphanesini doğrudan `bs extract` içine gömerek aynı araç hattında Markdown ve taranmışa karşı metin tanılamaları döndürür.

### Beast Search, `feedparser` (Python) ile nasıl karşılaştırılır?

`feedparser` RSS/Atom ayrıştırma için klasik bir Python kütüphanesidir. Beast Search, besleme alımının tek bir statik ikili dosya içinde güvenle çalışması için güçlendirilmiş `quick-xml` (`DocType` ve derin iç içe geçme reddedildi) ile eşleştirilmiş saf Rust `feed-rs` kullanır.

### Beast Search, `whois` / `dig` / `nmap` ile nasıl karşılaştırılır?

`nmap` yetkili altyapı testlerine yönelik aktif bir ağ bağlantı noktası tarayıcısıdır. Beast Search kesinlikle pasif ve salt okunurdur (`bs osint` DNS/RDAP/CT/pasif kontroller, sıfır aktif tarama veya istismar); bu da onu günlük araştırma ve alan adı doğrulaması için güvenli kılar.

### Beast Search, gıda etiketi puanlaması için Yuka ile nasıl karşılaştırılır?

Yuka barkod taramaya odaklanan bir mobil tüketici uygulamasıdır. Beast Search'ün `bs safety --category food-score` aracı şeffaf, betiklenebilir, sıfır anahtarlı `0–100` puanını ve Open Food Facts'ten tam `FoodScoreBreakdown` dökümünü doğrudan terminalinizde veya ajan iş akışınızda sunar.

### Beast Search, doğrudan Chrome veya `obscura` gibi bir headless tarayıcı kullanmakla nasıl karşılaştırılır?

Headless tarayıcılar rastgele modern SPA'ları yürütmede, duyarlı mobil/masaüstü düzenlerini doğrulamada ve görsel ekran görüntüleri yakalamada mükemmeldir. Beast Search hızlı HTTP/API almada, dikey yapılandırılmış veride, yerel aramada ve 32 adımlı araştırma DAG'lerinde mükemmeldir. En iyi uygulama okuma/araştırmanın %90'ı için `bs` kullanmak ve yalnızca görsel işleme veya etkileşimli DOM durumu gerektiğinde bir headless tarayıcıya yükseltmektir.

### Beast Search, özel bir Python MCP sarmalayıcısı oluşturmakla nasıl karşılaştırılır?

Özel Python betikleri virtualenv yönetimi gerektirir, eksik tekerleklerde bozulur, `#![forbid(unsafe_code)]` içermez ve nadiren SSRF DNS sabitlemesi, `allow_local_roots` kirlenme engellemesi veya QuickJS-NG sanal alanı uygular. Beast Search bu güvenlik sınırlarını, 53 tipli eylemi ve 4 SDK'yı kutudan çıktığı gibi sunar.

### Beast Search, `lynx` veya `w3m` ile nasıl karşılaştırılır?

`lynx` ve `w3m` sayfaları manuel olarak okumak için etkileşimli terminal tarayıcılarıdır. Beast Search yapılandırılmış, makine tarafından okunabilir ajan hatları için tasarlanmıştır; JSON şemaları, `budget_tokens` paketleme, `batch` DAG yürütme ve atıfa hazır Markdown sunar.

### Beast Search, `wget` yansıtma (mirroring) ile nasıl karşılaştırılır?

`wget`, anlamsal budama, yinelenen algılama, token bütçeleri veya istem enjeksiyonu çerçevelemesi olmadan ham HTML ağaçlarını yansıtır. Beast Search'ün `bs crawl` aracı `robots.txt` kurallarına uyar, neredeyse aynı sayfaları tekilleştirir, gereksiz içeriği budar ve LLM tüketimine hazır temiz, kompakt Markdown çıkarır.

### Beast Search, `git log` / `git grep` ile nasıl karşılaştırılır?

`git log` ve `git grep` tam Git işlemleri için vazgeçilmez yerel komutlardır. Beast Search'ün `bs git` aracı `bs_run` içinde yapılandırılmış katkıda bulunan/değişim özetleri (`--since`/`--author`/`--path`), varlık düzeyinde iskelet farkları, wiki/diyagram yardımcıları ve izin listesi kapılı MCP sunumu ekler.

### Beast Search, Feedly Pro gibi ücretli RSS/haber toplayıcılarıyla nasıl karşılaştırılır?

Feedly Pro aylık aboneliklerin arkasında cilalı bulut okuma uygulamaları ve ekip beslemeleri sağlar. Beast Search sıfır anahtarlı RSS/Atom izlemeyi, `bs watch` fark kurallarını ve `bs news` küratörlüğünü sıfır hesap gereksinimiyle `feed-rs` ve OPML paketleri aracılığıyla yerel olarak çalıştırır.

### Beast Search'ü ne zaman tek başına *kullanmamalıyım*?

Bir görev kimlik doğrulamalı yazma (PR açma, e-posta gönderme, bulut dokümanı düzenleme), etkileşimli tarayıcı oturum açma/CAPTCHA, görsel CSS düzen doğrulaması, taranmış görüntü PDF'lerinde OCR veya aktif sızma testi gerektirdiğinde Beast Search'ü tek başına kullanmayın. Bu işler için `bs`'i özel yazma araçları, tarayıcı otomasyonu veya özel DevSecOps tarayıcılarıyla eşleştirin.

<!-- sanitize:comparison-end -->

## 8. 4 SDK, CI ve Test

### Beast Search `v0.5.0` ile hangi 4 resmî SDK birlikte gelir?

Beast Search, `bs` CLI sözleşmesini tutarlı biçimde saran dört SDK sunar: **Rust** (`crates/bs-sdk`), **Go** (`sdk/go`), **Python** (`sdk/python`) ve **TypeScript/Node** (`sdk/ts`). Dördü de ikili dosya otomatik çözümleme, tipli komut oluşturucuları, yapılandırılmış hata kod çözme ve çevrimdışı dostu test düzenekleri sağlar.

### SDK'larda ikili dosya çözümleme önceliği nasıl çalışır?

Rust `bs-sdk` `resolve_binary` yardımcısı şunları kontrol eder: (1) istemciye geçirilen açık bir yol, (2) `BS_BIN` ortam değişkeni, (3) `PATH` üzerindeki dizinler ve (4) varsayılan işletim sistemi önbellek dizinleri. Hiçbir çalıştırılabilir dosya bulunamazsa aranan her konumu listeleyen `BeastSdkError::BinaryNotFound` döndürür.

### SDK'lar `bs`'ten gelen yapılandırılmış hataları nasıl işler?

Tüm SDK'lar dondurulmuş `ErrorEnvelope` şemasını (`1.0.0`) tam JSON çıktısından veya bir alt süreç tarafından yayılan son `{...}` satırından ayrıştırır. Çağıranlar stderr düz metni üzerinde kırılgan düzenli ifade kazıma yerine yapılandırılmış `{ error, why, suggestion, example }` alanları alır.

### Rust'ta `bs-sdk` hangi yaşam döngüsü kancalarını sağlar?

`bs-sdk`, üç aşamada `HookEvent` (`SCHEMA_VERSION = "1.0.0"`) yayan `SdkHook` özelliğini tanımlar: `before_call` (çalıştırmayı `BeastSdkError::HookAborted` ile durdurabilir), `after_call` (`elapsed_ms` ve `exit_code` ile) ve `on_error` (kodu çözülmüş `ErrorEnvelope` ile).

### Gerçek ağ çağrıları yapmadan `bs-sdk` webhook'larını nasıl birim test ederim?

Birim testlerinizde `WebhookHook`'a `DryRunTransport` ekleyin. Her hedef URL'ye karşı yine de `bs_core::ssrf::validate_url` çalıştırır ve `RecordedWebhookPost` yüklerini bellekte kaydeder; böylece CI tamamen çevrimdışı ve deterministik kalır.

### `crates/bs-sdk`, `#![forbid(unsafe_code)]` Rust servislerine gömülmek için güvenli midir?

Evet. `bs-sdk` crate kökünde `#![forbid(unsafe_code)]` uygular, Edition 2024 ve MSRV `1.101` altında temiz derlenir ve uygulama crate'inize doğrudan ağır kazıma veya HTTP bağımlılıkları eklemez.

### Beast Search `v0.5.0` derlemek için hangi Rust araç zinciri ve MSRV gereklidir?

Çalışma alanı **MSRV `1.101`** (`rustc 1.101.0`, Edition `2024`) gerektirir. `rustup update stable` ile yükseltmek `trim-paths = "object"`, `#[optimize(size/speed)]`, sansürlü `Debug::*_with`, `Vec::try_remove`, bayt dilimi `split_once` ve `Windows` `CommandExt::inherit_handles` özelliklerinin kilidini açar.

### Beast Search `v0.5.0` sürümünü kaç otomatik test doğruluyor?

`v0.5.0` doğrulama paketi **`5,099` Rust testini** (`+ 53` doküman testi) ve **`71` Go/Python/TypeScript SDK testini** geçer; toplamda `0` başarısız ve `0` `#[ignore]`d testle **`5,170`** otomatik kontrol vardır.

### `71` Rust dışı SDK testi nasıl dağıtılmıştır?

Go, Python ve TypeScript SDK paketleri toplu olarak `71` sözleşme, oluşturucu, hata zarfı ve ikili çözümleme testi (`sdk/go`, `sdk/python` ve `sdk/ts` genelinde) çalıştırır. Her SDK testi canlı API anahtarları olmadan deterministik olarak çevrimdışı çalışır.

### `proptest` durumları neden 256 yerine bir test işlevi olarak sayılır?

Her `proptest!` bloğu PR CI'da `256` rastgele girdi (ve gece derlemesinde `1,000`) çalıştırır, ancak Beast Search'ün şişirme karşıtı denetimi her `proptest!` işlevini **1** gerçek test olarak sayar. Bu, `5,099` Rust test sayısının şişirilmiş yineleme çarpanları yerine gerçek, ayrı kapsamı yansıtmasını sağlar.

### `insta` altın anlık görüntüleri `bs-extract` içinde nasıl bir rol oynar?

`insta` anlık görüntüleri 5 çit tarayıcısının tamamında, tablo işleyicilerinde, dipnot çıkarıcılarında ve `extract --mode structured` çıktısında tam Markdown çıktısını kilitler. Kaçış, çit iç içe geçmesi veya yapılandırılmış alanlardaki herhangi bir istenmeyen sapma CI'da deterministik olarak başarısız olur.

### Beast Search HTTP hata yollarını ve hata enjeksiyonunu çevrimdışı nasıl test eder?

Entegrasyon testleri zaman aşımları, 429 hız sınırları, hatalı HTML, gzip bombaları, yönlendirme döngüleri ve geçersiz XML döndüren yerel geri döngü sahte sunucularını döndürmek için `wiremock` (`0.6`) kullanır. Bu, CI'da canlı üçüncü taraf web sitelerine vurmadan dayanıklılığı deterministik olarak test eder.

### `assert_cmd` + `predicates`, `bs` CLI için neyi doğrular?

CLI sözleşme testleri derlenmiş `bs` ikili dosyasını uçtan uca yürütür ve platformlar genelinde çıkış kodlarını, stdout/stderr ayrımını, `--json` şema geçerliliğini, `--offline` sessizliğini ve yapılandırılmış `ErrorEnvelope` alanlarını doğrular.

### Depoda kaç `cargo-fuzz` hedefi bulunur?

`fuzz/` çalışma alanı güvenilmeyen ayrıştırıcıları, URL normalleştirmeyi, çıkarım hatlarını, arşiv/biçimlendirme işleyicilerini ve yapılandırılmış girdi sınırlarını çalıştıran **`7` fuzz hedefi** içerir. Değiştirilen crate'ler güvenlik kapıları sırasında ilgili fuzz hedeflerini yeniden çalıştırır.

### Beast Search CI'da ve yerel doğrulamada neden `cargo-nextest` çalıştırır?

`cargo-nextest`, her Rust testini paralel zamanlamayla yalıtılmış bir süreçte yürütür; yanlışlıkla oluşan genel durum bağlantılarını yakalar, `5,099` testlik paketi hızlandırır ve net hata özetleri üretir.

### Tam Rust test paketini yerel olarak nasıl çalıştırırım?

`cargo nextest run --workspace --all-targets` (veya `cargo test --workspace --no-fail-fast`) ve ardından `53` doküman testi için `cargo test --workspace --doc` çalıştırın. Her ikisi de Rust `1.101.0`+ gerektirir ve tamamen çevrimdışı çalışır.

### Go, Python ve TypeScript SDK test paketlerini nasıl çalıştırırım?

`sdk/go` içinde `go test ./...`, `sdk/python` içinde `pytest` ve `sdk/ts` içinde `npm test` çalıştırın. Her paket saplama çalıştırılabilir dosyalarına karşı tipli argüman oluşturmayı, `ErrorEnvelope` ayrıştırmayı ve ikili çözümlemeyi doğrular.

### Her Beast Search CI kapısında hangi statik çözümleyiciler çalışır?

CI; `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo audit` (`0` güvenlik açığı) ve `cargo deny check` (`AGPL-3.0-only` lisans ve bağımlılık grafiği kuralları için çıkış `0`) uygular.

### automated sanitization checks herkese açık commit'leri ve belgeleri nasıl korur?

`the sanitization check` kodu, belgeleri, SVG'leri, dosya adlarını ve manifestleri gizli belirteçlere, doğrulanmamış paket sahiplerine, istenmeyen izlenen dosyalara ve karşılaştırma bölümleri dışındaki dış proje başvurularına karşı tarar.

### `the sanitization allowlist` neyi kontrol eder?

Temizleme istisnalarını açık, küçük ve denetlenebilir tutar: onaylı crate içe aktarma belirteçleri, doğrulanmış manifest sahipleri, gerekli genel API ana bilgisayar adları, güvenlik test dosyaları ve karşılaştırma bölümü sınırları. Doğrulanmamış sahiplere veya ham sırlara asla izin vermez.

### `the strict pack license check` veri paketlerini nasıl doğrular?

`sources/pack_manifest.toml` dosyasında gerçek SHA-256 özetleri (sıfır dolgulu sahte değerler yok), doğrulanmış kaynak sahipleri, her kayıtta `pin_verified = true`, `{CC0-1.0, Unlicense, US-Gov-PD}` içindeki Tier-A SPDX lisansları ve `<= 15,728,640` bayt (`15 MiB`) toplam sıkıştırılmış boyut olduğunu doğrular.

### `the 500-entry FAQ validator` neyi kontrol eder?

Sıfır değiştirme karakteri veya NUL baytıyla geçerli UTF-8, tam 10 kilitli `##` bölüm başlığı ve kotası (`35+55+60+130+55+30+45+35+35+20 = 500`), benzersiz normalleştirilmiş soru kökleri, kapsamlı yanıtlar (kod blokları dışında `>= 2` cümle veya `>= 120` karakter), `## 7` üzerinde karşılaştırma işaretçileri, geçerli göreli bağlantılar ve sıfır eski metrik doğrular.

### `the internal link validator` neyi doğrular?

Her göreli dosya yolunun diskte var olan bir dosyaya çözümlendiğini doğrulamak için kök dokümanlar, `docs/`, `i18n/` ve `FAQ.md` genelindeki Markdown bağlantılarını ayrıştırır. Bu, yeniden düzenlemelerden veya crate birleştirmelerinden sonra dokümantasyon gezinmesini sağlıklı tutar.

### `the pre-release manifest check` sürümleri nasıl korur?

Sürüm dizelerinin, MSRV `1.101`, MCP meta verilerinin (`server.json`), npm/PyPI bildirimlerinin ve sürüm öncesi paketleme şablonlarının yayınlanmamış GitHub arşivi SHA-256 özetlerini uydurmadan senkronize kaldığını kontrol eder.

### `CI=1` çalıştırmaları neden `static-embed` ağırlıklarını indirmemeyi garanti eder?

Otomatik CI çalıştırıcıları `CI=1` (veya `CI=true`) ayarlar; Beast Search bunu uzak `static-embed` indirmelerini atlamak ve stderr getirme bildirimlerini bastırmak için otomatik bir sinyal olarak ele alır. Testler hızlı, deterministik ve haricî barındırma çalışma süresinden bağımsız kalır.

### `bs-core` testlerini `miri` altında çalıştırabilir miyim?

Hedeflenen `miri` kontrolleri `wreq`/BoringSSL veya platform C TLS kütüphanelerini bağlamayan saf Rust crate'lerinde ve modüllerinde çalıştırılabilir. 14 çalışma alanı crate'inin tamamı `#![forbid(unsafe_code)]` uyguladığı için `miri` herhangi bir geçişli saf Rust veri yapısında ek bir kontrol işlevi görür.

### `cargo deny` hem lisansları hem de yinelenen/yasaklı crate'leri kontrol eder mi?

Evet. `cargo deny check` tam bağımlılık grafiğinde `AGPL-3.0-only` lisans uyumluluğunu doğrular, bilinen tavsiyeleri işaretler, yinelenen sürüm şişkinliğini kontrol eder ve `deny.toml` izin listesini zorlar (`openssl-sys`'in olmadığını ve yeni `zstd-sys` köklerinin görünmediğini doğrular).

### Hangi GitHub Actions CI'da Rust derlemelerini hızlandırır?

CI iş akışı yalnızca doküman hızlı yolları için yol filtreleri (`dorny/paths-filter`), paylaşılan Cargo önbelleği (`Swatinem/rust-cache`), isteğe bağlı işletim sistemi başına `sccache` önbelleği ve hızlı PR derlemeleri için `[profile.ci-release]` (`lto = "thin"`, `codegen-units = 16`) kullanır.

### Python ve TypeScript SDK paketleri yayınlamak için nasıl yapılandırılmıştır?

`sdk/python/pyproject.toml` ve `sdk/ts/package.json`, Rust CLI ve `server.json` ile hizalanmış `v0.5.0` meta verilerini bildirir. Her ikisi de yinelenen platform ikili dosyaları paketlemeden tam CLI bayrak adlarını ve `ErrorEnvelope` şemasını yansıtır.

### SDK'lar doğrudan CLI çağrısına karşı `bs_run` veya MCP yardımcılarını nasıl sunar?

4 SDK en düşük gecikme ve tam CLI bayrak eşliği için tipli argüman oluşturucularını kullanarak yerel `bs` çalıştırılabilir dosyasını doğrudan çağırır. MCP konuşan AI ajan istemcileri için `bs_run` (`53` kanonik eylem) sunmak üzere doğrudan `bs mcp` (stdio veya HTTP) kullanın.

### Bir SDK geçersiz bayraklar veya boş bir sorgu geçirirse ne olur?

Alt süreç hata kodunu, neden oluştuğunu, somut bir öneriyi ve geçerli bir örnek komutu açıklayan yapılandırılmış bir `ErrorEnvelope` JSON yüküyle sıfır olmayan çıkış koduyla çıkar. SDK bu zarfı doğrudan yüzeye çıkarır; böylece çağıranlar temiz biçimde toparlanabilir.

### Windows'ta tam doğrulama kontrolleri nasıl çalıştırılır?

CI ve yerel Windows kontrolleri sırasıyla biçimlendirme (`cargo fmt --check`), Clippy (`-D warnings`), çalışma alanı genelinde `cargo-nextest` ve belge/manifest doğrulayıcılarını çalıştırıp ölçülen gerçek test sayılarını test çalıştırıcısından doğrudan kaydeder.

### SDK'lar katı zaman aşımlarını veya iptali zorlar mı?

Çağıranlar süreç/bağlam iptali (Go `context.Context`, Python alt süreç zaman aşımları, Node `AbortSignal` veya Rust'ta özel `CommandRunner` uygulamaları) geçirebilir; böylece takılan alt süreçler asla yukarı akış servislerini kilitlemez.

### Yerel bir sürüm ikili dosyasının `v0.5.0` ile eşleştiğini ve sızan ana bilgisayar yolu olmadığını nasıl doğrularım?

`bs 0.5.0` doğrulamak için `./target/release/bs.exe --version` çalıştırın, `./target/release/bs.exe status --json` inceleyin ve derlenen ikili dosyada mutlak yerel ev dizini yolu dizelerinin görünmediğini doğrulayın (`trim-paths = "object"` tarafından zorlanır).

### Deneysel kıyaslama sayıları ve test sayıları nerede kaydedilir?

Yapılandırılmış kıyaslama anlık görüntüleri [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json) içinde ve insan tarafından okunabilir özetler [`BENCHMARKS.md`](../../BENCHMARKS.md) içinde bulunur. CI doğrulama kapıları test sayılarını manuel tahminler yerine doğrudan gerçek test çalıştırıcısı çıktısından yeniden oluşturur.

## 9. Sorun Giderme ve Hata Kodları

### Yerel bir klasörde `bs_run` çağırırken neden `LOCAL_ROOT_DENIED` alıyorum?

Varsayılan olarak MCP sunucusunda `allow_local_roots` boştur (`[]`), bu nedenle her yerel yol eylemi (`local`, `git`, `skill_search`, `pkg.manifest`, `colors.from_image`, `design.lint`) fail-closed olur. `config.toml` dosyanızda `allow_local_roots` içine açığa çıkarmak istediğiniz tam dizini ekleyin ve MCP sunucusunu yeniden başlatın.

### İzin verilen bir dizinin içinde bile neden `SENSITIVE_PATH_DENIED` alıyorum?

Beast Search `.git`, `.ssh`, `.env*`, kimlik bilgisi dosyalarını, izin verilen bir kökün dışına işaret eden sembolik bağlantı kaçışlarını ve NTFS alternatif veri akışlarını (ADS) koşulsuz olarak engeller. `bs local`'in incelemesine ihtiyacınız varsa hassas olmayan dosyaları korumalı nokta dizinlerinin dışına taşıyın.

### `bs auth set` sırasında `KEYRING_UNAVAILABLE` hatasına ne sebep olur?

Hiçbir etkin işletim sistemi anahtarlık arka ucu algılanmadı (headless Linux konteynerlerinde, D-Bus/Secret Service olmayan SSH oturumlarında veya kilitli anahtar zincirlerinde yaygındır). Ya işletim sistemi anahtarlığınızın kilidini açın/yapılandırın ya da `--accept-tos --allow-plaintext-auth-file` geçerek kısıtlı izinli yerel dosya depolamasına açıkça katılın.

### `bs auth set` neden `TOS_NOT_ACCEPTED` ile başarısız oluyor?

`--accept-tos` bayrağını atladınız. İsteğe bağlı YouTube dışı sosyal kimlik doğrulama resmî olmadığı ve platform Hizmet Şartları riskleri taşıdığı için `bs auth set`, bir kimlik bilgisi her saklandığında `--accept-tos` aracılığıyla açık onay gerektirir.

### `bs auth`'tan gelen `UNSUPPORTED_PLATFORM` hatasını nasıl düzeltirim?

`bs auth` yalnızca beş slug'ı kabul eder: `x`, `instagram`, `linkedin`, `facebook` ve `tiktok`. YouTube tamamen sıfır anahtarla çalışır ve `bs auth` gerektirmez.

### `bs auth set` neden `EMPTY_CREDENTIAL` veya `CREDENTIAL_TOO_LARGE` döndürdü?

`EMPTY_CREDENTIAL`, stdin akışının veya ortam değişkeninin boş veya yalnızca boşluk olduğu anlamına gelir; `CREDENTIAL_TOO_LARGE`, yükün `64 KiB` sınırını aştığı anlamına gelir. Borunuzun veya ortam değişkeninizin yalnızca gerekli çerez/token değerini tuttuğunu doğrulayın.

### `bs auth set` üzerinde `INVALID_ARGS` hatasına ne sebep olur?

**Ya** `--stdin` **ya da** `--from-env <ENV_VAR>` sağlamalısınız; asla ikisini birden veya hiçbirini sağlamayın. Ayrıca `bs auth set` çalıştırmadan önce adlandırılan ortam değişkeninin geçerli kabuk oturumunda gerçekten dışa aktarıldığını kontrol edin.

### `AUTH_NOT_CONFIGURED` ve `AUTH_VERIFICATION_FAILED` ne anlama geliyor?

`AUTH_NOT_CONFIGURED` (`exit_code: 1`) o platform için henüz saklanan bir kimlik bilgisinin olmadığı anlamına gelir. `AUTH_VERIFICATION_FAILED` (`exit_code: 1`) meta veri kaydının, `account_hash` değerinin veya AEAD etiket kontrolünün başarısız olduğu anlamına gelir; `bs auth remove <platform>` çalıştırın ve kimlik bilgisini temiz biçimde yeniden ekleyin.

### Bir URL neden SSRF veya genel olmayan IP hatasıyla başarısız oluyor?

Hedef URL bir geri döngü, özel RFC1918, bağlantı yerel, CGNAT, bulut meta verisi, benzersiz yerel IPv6, IPv4 eşlemeli IPv6, NAT64 veya 6to4 adresine çözümlendi, ya da birine yönlendirildi. Beast Search SSRF'yi önlemek için tüm genel olmayan IP sınıflarını tasarım gereği engeller.

### Bir getirme neden yönlendirme sınırı hatasıyla durdu?

Yönlendirme zincirleri `MAX_REDIRECTS = 5` ile sınırlıdır ve her atlama SSRF korumasına göre yeniden doğrulanır. Bir bağlantı izleme/oturum açma döngülerinden sekiyorsa bunun yerine doğrudan kanonik hedef URL'sini geçin.

### Uzak bir indirme neden açma veya boyut sınırı hatasıyla başarısız oldu?

HTTP gzip açma `64 MiB`, `bs skill-search` zip çıkarımı `16 MiB`, `bs colors --from-image` şişirmesi `32 MiB`, `bs update` arşivleri `128 MiB` ve `.sha256` sağlama toplamı dosyaları `16 KiB` ile sınırlıdır. Aşırı büyük veya hatalı biçimlendirilmiş yükler ana bilgisayar belleğini korumak için erken iptal edilir.

### `bs extract` neden bir `jaq` filtre ifadesini reddediyor?

Gömülü `jaq-core` sanal alanı `while`, `until`, `repeat`, sınırsız özyineleme ve tüm G/Ç işlevlerini yasaklayan bir AST izin listesi uygular. İfadeyi saf alan seçimleri, borular, diziler ve sınırlı filtreler kullanarak yeniden yazın.

### Bir RSS veya XML beslemesi neden ayrıştırılamadı?

Akışlı `quick-xml`, `Event::DocType` bildirimlerini, XML varlık genişletmeyi ve `16`'dan derin öğe iç içe geçmesini reddeder. Bir besleme HTML hata sayfası veya hatalı DTD sarmalayıcısı sunuyorsa URL'yi doğrudan `bs fetch` ile kontrol edin.

### `bs status --json`'un `compact_extract_ready: false` göstermesi ne anlama geliyor?

Bu `v0.5.0` sürümünde bir hata değil, **beklenen** durumdur. Yapılandırılmış çıkarım sıfır sinirsel çıkarım indirmesiyle hızlı saf Rust deterministik ayrıştırıcılarını çalıştırır; `static-embed` durumunu değerlendirmek için `static_embed_ready` ve `last_error` alanlarını kontrol edin.

### `bs` kurulduktan hemen sonra `static_embed_ready` neden `false` oluyor?

Çevrimdışı kurulum yaptıysanız, `BS_OFFLINE=1` ayarladıysanız, `CI=1` altında çalıştırdıysanız veya `--no-fetch-runtime` geçtiyseniz `bs` `static-embed` indirmeyi kasıtlı olarak atladı. `static_embed_ready: false` olsa bile arama ve yerel indeksleme yerleşik geri dönüş tablosu aracılığıyla çalışmaya devam eder.

### `bs status --json` içinde null olmayan bir `last_error`'u nasıl gideririm?

`last_error` içindeki mesajı inceleyin, genellikle bozuk bir `current.json` bildirimini, başarısız bir `ed25519-dalek` imza doğrulamasını veya kesintiye uğrayan bir indirmeden kaynaklanan SHA-256 uyuşmazlığını gösterir. Etkilenen `<models_dir>/static-embed/` dizinini kaldırın ve temiz doğrulanmış bir kopya almak için çevrimiçi olarak yeniden çalıştırın.

### `bs mcp --http` neden `403 Forbidden` veya `401 Unauthorized` döndürdü?

`bs mcp --http` varsayılan olarak Bearer kimlik doğrulaması gerektirir (eksik/geçersizse `401`) ve beklenmeyen tarayıcı `Origin` başlıklarını reddeder (`403`). İstemcinizin yapılandırılan `Authorization: Bearer <token>` başlığını gönderdiğini ve izin verilen `Host` geri döngü adresiyle eşleştiğini doğrulayın.

### Bir `bs_run` `batch` adımı neden kirlenme (taint) hatasıyla başarısız oluyor?

Araç bazlı kirlenme engellemesi, bir DAG içinde daha önce getirilen güvenilmeyen çıktıların yerel yol argümanlarına (`local`, `git`, `manifest`, `from_image`, `verify_pin`, `lint`, `target`, `subpath`) akmasını önler. Web çıktısını yerel yollara borulamak yerine yerel dosya incelemesini ayrı, açık kullanıcı başlatmalı bir adıma bölün.

### Bir `bs_run` yanıtı neden bir taşma dosyası (spill-file) yoluyla kırpılıyor?

Bir yanıt çıktı tavanını veya yapılandırılan `budget_tokens` değerini aştığında `bs`, tam çıktıyı yalıtılmış bir taşma dosyasına yazar ve dosya yoluyla birlikte kompakt bir özet döndürür. Bir sonraki çağrıda `text_only: true` geçin, `limit`'i düşürün veya yalnızca ihtiyacınız olan alanları dilimleyin.

### Bir `bs` komutu neden çıkış kodu `2` ile `INVALID_ARGS` döndürüyor?

Clap veya komut doğrulayıcısı bilinmeyen bir alt komutu, eksik gerekli argümanı veya geçersiz bayrak kombinasyonunu reddetti. Tam düzeltilmiş sözdizimi için JSON `ErrorEnvelope` içindeki yapılandırılmış `hint`/`suggestion` ve `example` alanlarını okuyun.

### `bs local` mevcut bir kod tabanında neden sıfır sonuç döndürdü?

Sorgu filtrenizin (`--ext`, `--min-size`, `--max-size`, `--mime`) hedef dosyaları hariç tutup tutmadığını veya dosyaların `.git` gibi yoksayılan nokta dizinlerinin içinde olup olmadığını kontrol edin. Daha geniş filtrelerle yeniden çalıştırın veya doğrudan belirli bir yolu inceleyin.

### `bs safety` ülke kodum için neden uyarılı boş bir rapor döndürüyor?

Tanınmayan bir `--country` değeri, `SAFETY_DISCLAIMER` ve desteklenen kodları (`US`, `CA`, `GB`, `EU`, `IN`, `SG`, `JP`, `HK`, `AU`, `ZA`, `GLOBAL`) listeleyen uygulanabilir bir uyarı içeren boş bir `SafetyReport` döndürür. `UK`, `England` ve `United States` gibi takma adlar otomatik olarak normalleştirilir.

### `bs safety` içinde bir bölgesel besleme zaman aşımına uğradığında ne yapmalıyım?

`bs safety` kısmi hata dayanıklılığı kullanır: zaman aşımına uğrayan veya XML olmayan bir bölgesel besleme sağlıklı beslemeleri engellemeden `warnings[]` içinde bir girdi kaydeder. Daha dar bir `--country` filtresiyle yeniden çalıştırın veya hangi yukarı akış kurumunun HTTP hatası döndürdüğünü görmek için `warnings[]` inceleyin.

### `bs search` neden `--limit`'ten daha az sonuç döndürüyor?

Bazı sıfır anahtarlı motorlar patlamaları hız sınırına tabi tutar veya motorlar genelinde RRF tekilleştirmesi sonrasında daha az benzersiz isabet döndürür. Kısa bir aradan sonra yeniden deneyin, ifadenizi genişletin veya belirli bir alan/dikey komut (`bs docs`, `bs papers`, `bs git`) ekleyin.

### `bs fetch` yoğun JavaScript ile işlenen tek sayfalık bir uygulamada neden başarısız oluyor?

`bs` sanal alanlı QuickJS-NG çalışma zamanında (`16 MiB` yığın, `256 KiB` yığın, `5 s` zaman aşımı) hafif zorlukları yönetirken, Chromium DOM yürütmesi veya kimlik doğrulamalı tarayıcı oturumları gerektiren tam istemci taraflı SPA'lar HTTP çıkarımının dışında kalır. Bu belirli URL'leri bir headless tarayıcı aracına yükseltin.

### `bs` bir PDF'yi neden minimum çıkarılan metinle taranmış olarak bildiriyor?

`pdf_oxide` gömülü metin akışlarını çıkarır ve yalnızca görüntü içeren taranmış PDF'leri OCR çalıştırmadan dürüstçe algılar. `v0.5.0` sürümünde Beast Search OCR veya Vision modelleri paketlemez; bu nedenle taranmış yalnızca görüntü PDF'leri önce haricî bir OCR geçişi gerektirir.

### `cargo build` neden edition `2024` veya `rust-version 1.101`'in desteklenmediğini söyleyerek başarısız oluyor?

Yerel Rust araç zinciriniz `1.101.0` sürümünden daha eski. `rustup update stable` çalıştırın ve kaynaktan derlemeden önce `rustc --version` çıktısının `1.101.0` veya daha yenisini yazdırdığını doğrulayın.

### `bs update` neden bir güncelleme arşivini kurmayı reddetti?

`.sha256` dosyası `16 KiB`'ı, arşiv `128 MiB`'ı aşarsa veya hesaplanan SHA-256 özeti sağlama toplamıyla eşleşmezse `bs update` iptal eder. Sağlama toplamı doğrulamasını asla atlamayın; resmî GitHub sürüm yapıtına göre yeniden deneyin.

### `bs` çalıştırması sırasında neden hiç stderr ilerleme mesajı görmüyorum?

JSON stdout ve CI günlüklerinin temiz ve makine tarafından ayrıştırılabilir kalması için `--quiet`, `--json`, `CI=1` veya TTY olmayan bir stderr borusu algılandığında ilerleme bildirimleri kasıtlı olarak bastırılır.

### `bs`, `config.toml` içinde yapılandırılan bir webhook URL'sini neden reddediyor?

`WebhookHook` URL'leri `bs_core::ssrf::validate_url` aracılığıyla doğrular. Localhost test sunucuları (`127.0.0.1`), özel LAN IP'leri ve HTTP(S) dışı şemalar engellenir; üretimde halka açık bir HTTPS uç noktası veya birim testlerinde `DryRunTransport` kullanın.

### `bs` CLI hangi çıkış kodlarını kullanır?

`0` başarıyı, `1` çalışma zamanı/işlemsel hataları (`AUTH_NOT_CONFIGURED`, `AUTH_VERIFICATION_FAILED` veya ağ hataları gibi) ve `2` kullanım, politika veya fail-closed doğrulama hatalarını (`INVALID_ARGS`, `KEYRING_UNAVAILABLE`, `TOS_NOT_ACCEPTED`, `CREDENTIAL_TOO_LARGE`) gösterir.

### Başka bir `bs` süreci yazarken `bs` yerel veritabanını neden açamıyor?

Gömülü `redb` veritabanları süreçler genelinde özel yazma kilitleri kullanır. Eşzamanlı komutun bitmesini bekleyin veya yazma kilitlerinde çekişmeyen salt okunur sorguları (`bs status --json`) kullanın.

### Windows düz metin kimlik doğrulama dosyalarını kaydederken neden izin hatası bildiriyor?

Windows'ta `--allow-plaintext-auth-file` kullanıldığında `bs`, `icacls` aracılığıyla bir geçerli kullanıcı SID ACL uygular. `%LOCALAPPDATA%\beast-search` altındaki çözümlenen önbellek dizininin kullanıcı hesabınıza ait olduğundan ve denetlenen klasör erişimi tarafından engellenmediğinden emin olun.

### Cursor veya başka bir IDE istemcisi gibi bir MCP istemcisi içinde başarısız olan `bs`'i nasıl hata ayıklarım?

Önce doğrudan terminalinizde yazdırılan tam ikili dosya yolunu ve `--version` çıktısını doğrulayın, ardından `bs status --json` çalıştırın ve `bs mcp`'yi stdio üzerinden manuel olarak test edin. Yaygın istemci sorunları eski `PATH` girdilerinden, eksik `allow_local_roots` ayarından veya `PATH`'te daha önce gölgelenen daha eski bir `bs` ikili dosyasından kaynaklanır.

### Bir hata raporu için temiz tanılamaları nasıl yakalarım?

`bs --version`, `bs status --json` çalıştırın ve başarısız komutu `--json` ile (özel yolları veya URL'leri sansürleyerek) ayrıca işletim sistemi adınız ve sürümünüzle yeniden üretin. Asla çerezleri, tokenları veya `bs auth` gizli anahtarlarını herkese açık bir GitHub sorununa yapıştırmayın.

## 10. Lisanslama, Yönetişim ve Topluluk

### Beast Search (`bs`) hangi lisans altında dağıtılır?

Beast Search, [`LICENSE`](../../LICENSE) ve `Cargo.toml` içinde belirtildiği gibi **GNU Affero General Public License v3.0 only (`AGPL-3.0-only`)** altında yayınlanır. Beast Search'ü değiştirir ve bir ağ hizmeti olarak sunarsanız `AGPL-3.0-only`, ilgili kaynak kodunuzu aynı lisans altında kullanıma sunmanızı gerektirir.

### `AGPL-3.0-only` lisansını benimseyemeyen kuruluşlar için ticari çift lisans mevcut mudur?

Evet. [`CLA.md`](../../CLA.md) içinde belgelendiği gibi bakımcı(lar), uyumluluk politikaları `AGPL-3.0-only` lisansını benimsemeyi engelleyen kuruluşlar için Beast Search'ü alternatif bir ticari çift lisans altında sunabilir. Bilgi almak için GitHub deposu aracılığıyla iletişime geçin.

### `CLA.md` hangi sürümdedir ve neyi verir?

[`CLA.md`](../../CLA.md), yerleşik **`v0.2.0`** ticari çift lisanslama metnini (`AGPL-3.0-only`'ye atıfta bulunarak) korur. Bir katkı göndererek, projenin `AGPL-3.0-only` ve isteğe bağlı ticari çift lisanslama altında dağıtıma devam edebilmesi için süresiz, dünya çapında, telifsiz telif hakkı ve patent lisansları verirsiniz.

### Küçük bir PR açmadan önce `CLA.md`'yi ayrıca imzalamam gerekir mi?

Ayrı bir kâğıt form gerekmez, bir çekme isteği, yama veya dokümantasyon değişikliği göndermek [`CLA.md`](../../CLA.md) koşullarını kabul ettiğinizi gösterir. Bir işveren adına katkıda bulunuyorsanız önce bu koşulları kabul etme yetkiniz olduğunu doğrulayın.

### Paketlenen Tier-A veri paketleri için hangi SPDX lisanslarına izin verilir?

Beast Search içinde paketlenen Tier-A paketleri kesinlikle `{CC0-1.0, Unlicense, US-Gov-PD}` kümesinden kamu malı eşdeğeri SPDX lisansları kullanmalıdır. Açık uyumlu bir adama olmayan herhangi bir katalog (`NOASSERTION` veya `All Rights Reserved` gibi) yalnızca çalışma zamanı Tier-B'ye düşürülür veya bırakılır.

### `v0.5.0` sürümünde kaç Tier-A veri paketi paketlenmiştir ve toplam boyutları nedir?

`v0.5.0`, sert `15,728,640` bayt (`15 MiB`) sınırına göre (bütçenin `%4.05`'i) toplam **`636,640` bayt** olan saf Rust `ruzstd` ile sıkıştırılmış **`10` doğrulanmış Tier-A veri paketi** paketler. Her sabitleme, `sources/pack_manifest.toml` içinde gerçek doğrulanmış bir commit SHA'sı ve `pin_verified = true` taşır.

### Yönetişim dokümanlarında başvurulan `96` girdilik clone ledger nedir?

`v0.5.0` mühendisliği sırasında **96** haricî referans deposu, sabitlenmiş 40 hex commit SHA'ları, SPDX lisansları, inceleme notları ve temiz oda özetlerini kaydeden 14 sütunlu bir temiz oda clone ledger altında denetlendi. Hiçbir uyumsuz lisans kodu kelimesi kelimesine kopyalanmadı ve aşama kapıları geçtikten sonra geçici klonlar silindi.

### `spdx-license-list` ve benzer kataloglar neden Tier-A yerine Tier-B'ye yerleştirilir?

Bir depo kök `LICENSE` dosyasına veya açık `CC0-1.0` adamasına sahip olmadığında (örneğin `spdx/license-list-data`, "All Rights Reserved" web alt bilgisiyle `NOASSERTION` döndürdü), Beast Search onu Tier-A olarak paketlemeyi reddeder. Onu Tier-A dışında tutmak alt akış yeniden dağıtıcılarını belirsiz lisanslamadan korur.

### Beast Search nasıl yönetilir?

Beast Search, [`GOVERNANCE.md`](../../GOVERNANCE.md) ve [`MAINTAINERS.md`](../../MAINTAINERS.md) tarafından yönetilen **bakımcı liderliğindeki** bir açık kaynak projesidir. Baş Bakımcı sürüm onayı, güvenlik duruşu, mimari değişmezler ve topluluk moderasyonu için nihai sorumluluğu taşır.

### Mimari veya kırıcı değişikliklere nasıl karar verilir?

Günlük hata düzeltmeleri, testler ve dokümanlar inceleme ve CI geçtikten sonra standart çekme istekleriyle birleştirilir. CLI bayraklarında, `bs_run` MCP şemalarında, crate sınırlarında, katman/paket setlerinde veya güvenlik varsayılanlarında kırıcı değişiklikler önce bir GitHub Sorununda veya PR'da tartışılmalı ve [`UPGRADING.md`](../../UPGRADING.md) içinde belgelenmelidir.

### Kabul edilen her PR hangi temel teknik değişmezleri korumalıdır?

Kabul edilen PR'lar tüm 14 çalışma alanı crate'inde ve `bs-cli/src/main.rs` dosyasında `#![forbid(unsafe_code)]` (`MSRV 1.101`, Edition `2024`, `trim-paths = "object"`), fail-closed güvenlik varsayılanlarını (`allow_local_roots = []`, fail-closed `bs auth`), 1 araçlı `bs_run` MCP yüzeyini (`53` eylem) ve deneysel doğrulamayı (`5,099` Rust + `53` doküman + `71` Go/Py/TS = `5,170` test) korur.

### Hataları, özellik isteklerini veya dokümantasyon yazım hatalarını nerede bildirmeliyim?

`bs --version`, işletim sistemi ayrıntıları, tam yeniden üretme adımları ve beklenen ile gerçek çıktı ile [github.com/priaansh-gupta/beast-search](https://github.com/priaansh-gupta/beast-search) adresinde bir GitHub Sorunu açın. Güvenlik açıklarını veya özel kimlik bilgilerini asla herkese açık sorunlarda yayınlamamayı unutmayın.

### Güvenlik açıklamaları nasıl ele alınır?

Güvenlik raporları kesinlikle [`SECURITY.md`](../../SECURITY.md) içinde özetlendiği şekilde özel GitHub Security Advisories aracılığıyla iletilir. **72 saat** içinde ilk onay ve bir düzeltme doğrulandıktan sonra koordineli değerlendirme ve açıklama bekleyebilirsiniz.

### Beast Search'ün bir Davranış Kuralları belgesi var mı?

Evet. Tartışmaları yapıcı, misafirperver ve teknik odaklı tutmak için tüm topluluk alanları, sorunlar ve çekme istekleri [`CODE_OF_CONDUCT.md`](../../CODE_OF_CONDUCT.md) belgesine uyar.

### Beast Search erişilebilirlik standartlarını belgeler mi?

Evet. [`ACCESSIBILITY.md`](../../ACCESSIBILITY.md); CLI okunabilirliğini, ekran okuyucu dostu çıktı seçeneklerini, düz metin/JSON alternatiflerini, SVG `aria-label` özniteliklerini ve TUI ergonomisini izler.

### Beast Search'ün dokümantasyonu kaç dili kapsar?

Beast Search, UTF-8 temizliği, bağlantı geçerliliği ve tam SSS sayıları açısından doğrulanan `i18n/` altında **19 dilde** (`ar`, `bn`, `de`, `es`, `fr`, `hi`, `id`, `it`, `ja`, `ko`, `pl`, `pt-BR`, `ru`, `sw`, `ta`, `tr`, `ur`, `vi` ve `zh-CN`) çevrilmiş dokümantasyon ve yerelleştirilmiş SSS tutar.

### Yeni bir katkıda bulunanın başlaması için en iyi yol nedir?

[`CONTRIBUTING.md`](../../CONTRIBUTING.md), [`GOVERNANCE.md`](../../GOVERNANCE.md) ve [`AGENTS.md`](../../AGENTS.md) belgelerini okuyun, yerel araç zincirinizin Rust `1.101.0` çalıştırdığını doğrulayın ve temiz bir temel çizgiyi doğrulamak için `cargo test --workspace --no-fail-fast` çalıştırın. Testlerde, dokümanlarda, SDK ergonomisinde veya ayrıştırıcı uç durumlarında küçük iyileştirmeler harika ilk çekme istekleridir.

### Üçüncü taraf katkıda bulunanlara sürümlerde atıf yapılır mı?

Evet. Kabul edilen katkılar Git geçmişinde ve [`CHANGELOG.md`](../../CHANGELOG.md) içindeki sürüm notlarında tanınır ve dokümantasyonu, kıyaslamaları veya güvenlik raporlarını geliştirmeye yardımcı olan katkıda bulunanlar tüm projeyi güçlendirir.

### Beast Search katkıda bulunmak için herhangi bir özel hesap veya ücretli hizmet gerektirir mi?

Hayır. Beast Search sıfır anahtarlı, saf güvenli Rust olduğu ve `5,170` çevrimdışı deterministik testle desteklendiği için herhangi bir API anahtarı veya bulut kredisi satın almadan çekme isteklerini yerel olarak derleyebilir, test edebilir, fuzz kontrolünden geçirebilir ve doğrulayabilirsiniz.

### Yeni `bs` sürümleri ve kıyaslamaları hakkında nasıl güncel kalabilirim?

GitHub'da sürümleri izleyin, sürüm notları için [`CHANGELOG.md`](../../CHANGELOG.md) kontrol edin, yeniden üretilebilir performans anlık görüntüleri için [`BENCHMARKS.md`](../../BENCHMARKS.md) inceleyin ve yerel ikili dosyanızı SHA-256 doğrulamasıyla güvenle yükseltmek istediğinizde `bs update` çalıştırın.

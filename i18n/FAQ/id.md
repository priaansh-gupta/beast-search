# Pertanyaan yang Sering Diajukan (FAQ) Beast Search (`bs`)

Referensi langsung dan ringkas untuk pengembang, tim, dan agen AI yang menggunakan Beast Search (`bs`) `v0.4.0`.

Kembali ke [README.md](../README/id.md) · [Indeks Dokumentasi](../../docs/README.md) · [Fitur](../../FEATURES.md) · [Benchmark](../../BENCHMARKS.md) · [Instalasi](../../INSTALLATION.md)

---

## 1. Instalasi & Runtime

### Bagaimana cara menginstal Beast Search (`bs`) dengan `npx`, `npm`, `cargo`, atau Docker?

Jalankan `npx @priaansh-gupta/beast-search` (Node.js 18+) untuk langsung memulai dan membuka wizard `bs install`. Anda juga dapat menginstal secara global dengan `npm install -g @priaansh-gupta/beast-search`, membangun dari sumber dengan `cargo install bs-cli` (Rust 1.98+), mengunduh arsip statis dari GitHub Releases, atau menjalankan `ghcr.io/priaansh-gupta/beast-search:latest`. Lihat [INSTALLATION.md](../../INSTALLATION.md).

### Apakah `bs` memerlukan Python, Node.js, Deno, Docker, atau Chromium saat dijalankan?

Tidak. Biner `bs` yang sudah dikompilasi berdiri sendiri tanpa Python, Node.js, Deno, Docker, maupun Chromium headless. Ia memakai imitasi TLS BoringSSL dan sandbox QuickJS-NG offline terisolasi.

### Berapa ukuran biner rilis `bs` dan seberapa cepat warm startup?

Biner rilis Fat-LTO `bs.exe` (`v0.4.0`) hasil strip berukuran `27.774 MiB` (`29,123,072` byte) dengan median warm startup `93.57 ms` (`bs --version`, 5 kali warm run `86.45`–`130.43 ms`).

### IDE coding AI dan klien MCP mana saja yang dikonfigurasi otomatis oleh `bs install`?

`bs install` mendeteksi dan mengonfigurasi Google Antigravity, Claude Code, Claude Desktop, OpenAI Codex CLI, Cursor, OpenCode, VS Code Copilot, Gemini CLI, Windsurf, Cline, dan Zed. Hanya klien yang terdeteksi di mesin Anda yang ditampilkan.

### Bagaimana cara melihat pratinjau perubahan konfigurasi dengan `bs install --dry-run`?

Jalankan `bs install --dry-run` (atau `bs install-mcp --dry-run`) untuk menampilkan entri konfigurasi MCP tanpa menulis file. Setelah ditinjau, jalankan `bs install` untuk menerapkannya.

### Bagaimana cara mencopot `bs` tanpa mengubah server MCP lain?

Jalankan `bs uninstall` (alias `bs uninstall-mcp`). Perintah ini hanya menghapus entri `beast-search` dan menjaga server MCP lain serta komentar tetap utuh.

### Bagaimana cara menjalankan kontainer GHCR read-only minimal untuk `bs mcp`?

Jalankan `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp`. Tambahkan `--mode discover` untuk penemuan progresif atas seluruh 45 alat.

### Bagaimana cara memeriksa dan memasang pembaruan melalui `bs update --check`?

Jalankan `bs update --check` untuk melihat tag rilis terbaru dan checksum tanpa mengubah biner. Jalankan `bs update` untuk mengunduh dan mengganti biner dengan build terverifikasi.

---

## 2. Janji Zero-Key & BYOK Opsional

### Perintah Beast Search mana yang gratis sepenuhnya tanpa API key?

Meta-search web, stealth fetch, ekstraksi, crawl, map, riset mendalam 4 tahap, `Shopping & Coupons` (`bs shop`, `bs deals`), pemindaian keamanan skill, `jobs`, `Identity Lookup` (`bs hunter`/`bs osint`), dokumentasi developer, audit paket, `Papers, Books & Patents` (OA legal), dataset, `Universities & Scholarships`, `Travel, Visas & Maps`, `Startups, Investors & Grants`, `Events, Vendors & Sponsors`, 258 feed berita, `Media, Music & Sound`, `Fonts & Colors`, spesifikasi desain, audit `SEO`/`GEO`/`AEO`/`a11y`, dan intelijen file lokal read-only semuanya bekerja tanpa API key.

### Kapan token BYOK opsional diperlukan?

Token Bring-Your-Own-Key (BYOK) tidak pernah diwajibkan untuk pencarian atau fetch inti. Token hanya diperlukan untuk cakupan terautentikasi yang lebih dalam di platform sosial ketat (X, LinkedIn, Instagram, TikTok, Reddit OAuth) atau penyedia media komersial (Unsplash, Pexels, Pixabay, Freesound, Tenor, Giphy, Sketchfab).

### Bagaimana cara memasukkan key opsional dengan aman tanpa menempelkannya ke chat?

Gunakan kolom tersamar bawaan host — `mcpb/manifest.json` `user_config`, `.claude-plugin/plugin.json` `userConfig`, `.cursor-plugin/plugin.json` `variables` — atau variabel lingkungan lokal. Jangan pernah menempelkan API key, cookie, atau OTP di chat LLM.

### Apa yang terjadi jika template `${VAR}` opsional tidak diatur?

Template `${...}` yang tidak diatur diabaikan dengan aman dan Beast Search otomatis kembali ke mode anonim/zero-key. Nilai rahasia juga disamarkan menjadi `[REDACTED]` di log `Debug`, dan profil browser pribadi tidak pernah dibaca atau diotomatisasi.

### Bagaimana overlay `sources/` dan impor OPML 2.0 memperluas feed?

Beast Search mendukung **14 overlay `sources/`** yang aman dari kegagalan untuk menambah registri, feed RSS, papan kerja, dan direktori tanpa kompilasi ulang, serta impor **OPML 2.0** di `bs news`. Lihat [docs/sources.md](../../docs/sources.md).

---

## 3. Mode MCP, Anggaran Konteks & `ErrorEnvelope`

### Apa perbedaan antara mode `lean`, `discover`, `full`, dan `custom`?

- `--mode lean` *(default)* mengekspos `search` dan `fetch` dengan overhead sangat rendah.
- `--mode discover` mengekspos `search_tools` dan `call_tool` sebagai meta-router atas seluruh **45** alat.
- `--mode full` mengekspos seluruh **45** alat secara langsung (tambahkan `--compact-schemas` agar lebih ringkas).
- `--mode custom --tools <daftar>` hanya membuka daftar alat yang diizinkan (atau `enabled_tools` di `config.toml`).

### Berapa banyak karakter yang dipakai `discover` dibanding `full`?

`discover` menggunakan `2` alat dan `1,022` karakter RPC (`941` JSON alat, `~235` token) — penghematan **`-96.3%`** dibanding `full` (`43` alat, `25,680` karakter RPC, `~6,400` token). `lean` menggunakan `1,033` karakter RPC (`~247` token).

### Kapan saya sebaiknya memakai `bs mcp --mode full --compact-schemas`?

Saat klien Anda tidak dapat memanggil meta-router dengan mudah dan ingin seluruh 45 alat terlihat sekaligus: `12,952` karakter RPC (`~3,218` token, **`-49.7%`** dibanding `full`).

### Bagaimana cara menjalankan `bs mcp` melalui Streamable HTTP dengan autentikasi Bearer?

Jalankan `BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080`. Endpoint `/mcp` menerapkan batas body `1 MiB`, rate limiter (`120` permintaan per `60` detik per IP), pemeriksaan `Host`/`Origin`, dan Bearer auth pada binding non-loopback.

### Apa itu `ErrorEnvelope` dan bagaimana respons besar ditangani?

Output berlebih diringkas dan disimpan ke file lokal (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`). Saat gagal, `bs mcp` mengembalikan `isError: true` dengan `ErrorEnvelope` berisi `code`, `message`, `retryable`, `did_you_mean`, `retry_example`, dan `hint`. Flag global `--text-only`, `--max-chars`, `--budget-tokens`, dan `--wrap-untrusted` membantu menghemat token dan mencegah prompt injection.

---

## 4. Pencarian Web & Fetch Berproteksi Bot

### Mesin pencari mana yang digabungkan oleh `bs search`?

DuckDuckGo (plus fallback Lite), Bing, Yahoo, Startpage, Mojeek, Wikipedia, dan opsional `BS_SEARXNG_URL`. Hasil digabungkan dengan Reciprocal Rank Fusion (`k=60`). Pada `v0.4.0`, `bs bench --search` lulus **`29 / 30` (`96.67%`)** dengan median `0.7565 s`, p95 `1.3159 s`, dan `20.57 MiB` RSS.

### Bagaimana `bs fetch` menangani proteksi bot dan sandbox JS?

`bs fetch` memakai persona TLS/HTTP2 BoringSSL (`--preset`), solver PoW SHA-256 Rust murni (`pow_challenge.rs`), dan sandbox QuickJS-NG offline (heap `16 MiB`, stack `256 KiB`, timeout `5 s`, tanpa akses file/jaringan). Hasil `bs bench --bots` `v0.4.0`: **`44 / 61` (`72.13%`)** (Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, In-house `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`).

### Bagaimana `bs` menjaga keamanan crawling dan SSRF?

`bs crawl` memakai batas disk `redb`, `AutoThrottle`, dan RFC 9309 `robots.txt`. `bs map` memanfaatkan `/llms.txt`, `/robots.txt`, dan sitemap XML. Semua permintaan menolak skema non-HTTP(S), `localhost`, IP privat/loopback/link-local/CGNAT/ULA, NAT64, dan 6to4, mem-pin IP tervalidasi, serta memvalidasi ulang setiap redirect (`MAX_REDIRECTS = 5`).

---

## 5. Riset Mendalam & Router 4 Tahap

### Bagaimana `bs research` berjalan tanpa API LLM?

Router Rust deterministik 4 tahap: (1) klasifikasi niat & perencanaan, (2) pencarian & fetch paralel, (3) deduplikasi MinHash, MMR, & ekspansi 2-hop, (4) sintesis dengan sitasi `[1]..[N]`. Mendukung `ResearchIntent`, `FreshnessWindow` (`24h..5y`), `score_with_confidence`, `FallbackMeta`, `--depth`, dan `--budget-tokens`. Gunakan `bs search-batch` untuk pencarian paralel independen dan `bs batch` untuk hingga `32` langkah DAG.

---

## 6. Sidecar AI Lokal Opsional (`Vision, OCR & Embeddings`)

### Apakah ada bobot model yang dibundel di dalam `bs`?

Tidak. `local_ai.tier` bernilai `off` secara default dengan nol bobot bawaan dan nol C FFI di dalam 14 crate Rust aman. Hook opsional `compact_stt` mendukung `en`, `es`, `fr`, `de`, `it`, `pt`, dan `nl`. Seluruh alur kerja inti dan 45 alat MCP bekerja 100% tanpa sidecar.

---

## 7. Keamanan Skill & Pinning Rantai Pasok

### Apa yang dideteksi `bs skill-search` secara statis?

Prompt injection (`PI-001..003`), Unicode smuggling (`UNI-001..004`), eksfiltrasi rahasia (`EXFIL-001..003`), eksekusi shell/eval berbahaya (`EXEC-001..005`), peracunan alat MCP (`MCP-001..004`), typosquatting, dan lisensi SPDX (`SUP-001..003`) dengan skor risiko `0..=100` (`Safe`/`Caution`/`DoNotInstall`). Gunakan `--pin` dan `--verify-pin` dengan snapshot SHA-256 untuk mencegah rug pull. Arsip zip dibatasi `16 MiB`. Lihat [docs/skill-search.md](../../docs/skill-search.md).

---

## 8. Lowongan Kerja & Intelijen Karier

### Bagaimana `bs jobs` mencari tanpa API key?

`bs jobs` mengakses endpoint publik 533 perusahaan di 10 platform ATS, 8 feed remote langsung, 109 papan kerja regional, dan LinkedIn Guest Jobs tanpa cookie. Mendukung pencocokan CV, perbandingan snapshot, skor keaslian, dan overlay `sources/`. Lihat [docs/jobs.md](../../docs/jobs.md).

---

## 9. `Identity Lookup` (`bs hunter` / `bs osint`) & Recon Domain

### Apa saja isi `bs hunter` (`bs osint`)?

**480 tanda tangan handle**, **60 fingerprint teknologi kompatibel Wappalyzer**, subdomain Certificate Transparency (CT) pasif, filter soft-404, hashing favicon, IANA RDAP, dan mode IOC TweetFeed v1 — semuanya pasif/read-only, terlindungi SSRF, dan mendukung `--json`. Lihat [docs/hunter.md](../../docs/hunter.md).

---

## 10. `Universities & Scholarships`, `Travel, Visas & Maps` & `Papers, Books & Patents`

- `bs academia`: `uni` (`--compare`), `scholarships` (ekspor `.ics`), `tests`, `exchanges`, `visa` (**10 portal visa pelajar resmi**). Lihat [docs/academia.md](../../docs/academia.md).
- `bs visas --country <ISO2>`: **15 portal resmi pemerintah** untuk **8 jenis visa** dengan pelindung domain anti-spoofing. Lihat [docs/visas.md](../../docs/visas.md).
- `bs papers`: arXiv, OpenAlex, Semantic Scholar, Europe PMC (OA legal `--extract`/`--download`).
- `bs books`: Open Library, Internet Archive, DOAB, OpenStax/LibreTexts, Gutendex, Google Books (`free-ebooks`). Lihat [docs/books.md](../../docs/books.md) dan [docs/patents.md](../../docs/patents.md).
- `bs maps`: OpenStreetMap Nominatim & Overpass tanpa key. Lihat [docs/maps.md](../../docs/maps.md).

---

## 11. `Startups, Investors & Grants`, Sponsor, `bs shop` & `bs deals`

- `bs startups --mode`: `launches`, `funding`, `funded`, `launch`, `sponsors`, `investors` (memakai `curated launch directory catalog`, `CC BY 4.0`). Lihat [docs/startups.md](../../docs/startups.md).
- `bs investors`: SEC EDGAR `Form D`/`Form C` & `Form ADV` (jeda `110 ms`) plus OpenVC, Colaeb, FindFunding.vc, FishTank, NFX Signal. Lihat [docs/investors.md](../../docs/investors.md).
- `bs sponsors`: OpenCollective GraphQL v2, GitHub Sponsors, JSON-LD, ProPublica 990. Lihat [docs/sponsors.md](../../docs/sponsors.md).
- `bs free`: Katalog free tier & kredit startup (`curated startup credits catalog`, `CC BY 4.0`) dengan `--stack` & `--compare`. Lihat [docs/free.md](../../docs/free.md).
- `bs shop`: Lookup produk, barcode, kurs Frankfurter (`24h` TTL), tautan perbandingan penerbangan/kereta, dan aritmatika `Money` fixed-point Rust murni. Lihat [docs/shop.md](../../docs/shop.md).
- `bs deals`: CheapShark, OzBargain/DealNews RSS, dan halaman `/deals` resmi; memblokir situs kupon spam (`BLOCKED_COUPON_FARM_DOMAINS`). Lihat [docs/deals.md](../../docs/deals.md).

---

## 12. Berita, `Media, Music & Sound` & `Events & Communities`

- `bs news`: **258** feed RSS/Atom terverifikasi dari **32 negara**, impor OPML 2.0, dan kalender ekonomi Forex Factory. Lihat [docs/news.md](../../docs/news.md).
- `bs media`: Wikimedia Commons, Openverse, NASA, Internet Archive, Met CC0, Art Institute of Chicago IIIF, Iconify (200k+ SVG), Poly Haven CC0.
- `bs music`: MusicBrainz, Cover Art Archive, ListenBrainz, LRCLIB, Radio Browser, Wikidata, Openverse Audio; `--kind sfx` memberi peringatan lisensi non-komersial seperti BBC RemArc. Lihat [docs/music.md](../../docs/music.md).
- `bs communities`: Komunitas publik tanpa melewati Turnstile. Lihat [docs/communities.md](../../docs/communities.md).
- `bs youtube --list-tracks`: Subtitle multi-bahasa tanpa mengunduh video. `bs reddit`: arsip publik PullPush/Arctic Shift dengan opsi OAuth.

---

## 13. Platform Sosial & Privasi BYOK

`bs x`, `bs linkedin`, `bs insta`, `bs facebook`, dan `bs tiktok` memakai endpoint publik serta dork `site:` tervalidasi domain. Saat terkena login wall, peringatan eksplisit ditampilkan tanpa melewati autentikasi. TikTok ditandai terblokir ISP di India. `bs x` menggunakan fallback FxTwitter dan syndication embed. Lihat [docs/x.md](../../docs/x.md).

---

## 14. `Git Intelligence`, Dok, Paket, Desain, `Fonts & Colors` & Audit

- `bs git --arch`: Peta Personalized PageRank 4 lapis (`alpha=0.85`, `25` iterasi); `--advise` menghasilkan ADR, estimasi kapasitas, dan diagram Mermaid. Lihat [docs/git.md](../../docs/git.md).
- `bs docs`: `--llms`, `--diff`, `--stackoverflow`, `docs.rs`, MDN, PyPI, npm, Go, RFC, OpenAPI. Lihat [docs/docs.md](../../docs/docs.md).
- `bs pkg`: **12 registri**, **9 keluarga manifest/lockfile**, advisori OSV, `--upgrade-plan`, SPDX, SBOM. Lihat [docs/pkg.md](../../docs/pkg.md).
- `bs design`: `--lint`, `--export dtcg|css|tailwind`, `--patterns`, `--breakpoints`. Lihat [docs/design.md](../../docs/design.md).
- `bs ui`: **156 pustaka UI** (`782` entri), **50 tema**, **23 kerangka CRO**. Lihat [docs/ui.md](../../docs/ui.md).
- `bs fonts`: **113 pilihan** + **`1,700+`** font Fontsource, `--scale`, `--hygiene`. Lihat [docs/fonts.md](../../docs/fonts.md).
- `bs colors`: `--from-image` (penjaga inflate PNG `32 MiB`), `--combos` (WCAG/APCA), `--shadcn`. Lihat [docs/colors.md](../../docs/colors.md).
- `bs audit`: 125+ aturan SEO/GEO/AEO, PageRank `redb`, `--keywords` (4 sinyal), `--a11y`. Lihat [docs/audit.md](../../docs/audit.md).

---

## 15. Intelijen File Lokal & Pencarian Sesi AI

`bs local` (`bs find`) bersifat **100% read-only** dan fail-closed secara default (`features.local.enabled = false`, `allow_local_roots` kosong). Path sensitif (`.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure`, `.env*`, kunci, sertifikat) selalu diblokir. Mendukung `--props` (SHA-256 hingga `64 MiB` + deteksi spoof MIME), `--list-archive`, `--duplicates`, `--all-drives`, `--scan`, dan `--sessions` (9 alat coding AI, batas `20,000` file, kedalaman `12`, `8 MiB` per file). Lihat [docs/local.md](../../docs/local.md).

---

## 16. Lisensi, SDK & Pemecahan Masalah

Beast Search `v0.4.0` menggunakan lisensi **`AGPL-3.0-only`** ([LICENSE](../../LICENSE)). **Lisensi Ganda Komersial** tersedia (lihat [CLA.md](../../CLA.md)), dan atribusi `CC BY 4.0` tercatat di [NOTICE](../../NOTICE). Empat SDK: Rust (`crates/bs-sdk`), Python (`sdk/python/`), TypeScript (`sdk/ts/`), Go (`sdk/go/`). Semua **14** crate memakai `#![forbid(unsafe_code)]` (`0` blok `unsafe {`, `0` CVE). Gunakan `bs config show` dan `bs bench --smoke` untuk diagnostik.

---

## 17. Perbandingan (Ringkasan Open-Source Faktual)

- **Firecrawl:** API cloud/Docker berbasis kredit vs. biner Rust lokal `27.774 MiB` (`AGPL-3.0-only`) tanpa key.
- **Tavily / Exa / Perplexity:** API/LLM terkelola vs. meta-search lokal (`k=60`) dan router riset Rust 4 tahap dengan sitasi `[1]..[N]`.
- **Crawl4AI / Playwright:** Python/Node + Chromium vs. TLS BoringSSL & QuickJS-NG offline (`41.42 MiB` RSS).
- **SearXNG:** Server Docker/Python vs. biner statis dengan opsi `BS_SEARXNG_URL`.
- **Sherlock / Maigret / Findomain:** Alat terpisah vs. `bs hunter` (`480` handle, `60` fingerprint, CT, RDAP, IOC).
- **DataForSEO / Ahrefs:** Basis data backlink berbayar vs. `bs audit --keywords` 4 sinyal gratis.
- **Snyk Agent Scan / SkillSpector:** Pemindai eksternal vs. `bs skill-search` bawaan dengan skor `0..=100` dan SHA-256 `--pin`/`--verify-pin`.

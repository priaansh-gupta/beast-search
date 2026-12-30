<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs): Pencarian web Rust tanpa API key, stealth fetch, riset mendalam, belanja & kupon, Identity Lookup, dan server MCP 1-alat" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Rilis v0.5.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.101%2B-c74d33.svg" alt="Rust 1.101+" />
  <img src="https://img.shields.io/badge/crates-14%20pure%20safe%20Rust-1D1B1A.svg" alt="14 crate pure safe-Rust" />
  <img src="https://img.shields.io/badge/memory-~12%20MiB%20RSS-c7964d.svg" alt="~12 MiB RSS" />
  <img src="https://img.shields.io/badge/MCP-1%20tool%20%2F%2053%20actions-c7964d.svg" alt="MCP 1-alat bs_run (53 aksi)" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-68%20guides-839794.svg" alt="68 panduan" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="Lisensi: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Berhenti membayar biaya API per kredit atau menjalankan Chrome headless bergigabyte hanya untuk mencari di web.**
**Satu biner pure safe-Rust (`v0.5.0`, MSRV `1.101`) menghadirkan 40 alur kerja pencarian, riset, pasar, dan intelijen tanpa API key sebagai CLI, server MCP 1-alat (`bs_run`, `readOnlyHint: true`, `53` aksi kanonik), dan SDK 4 bahasa.**

Tanpa Python, Node.js, Deno, Docker, atau Chromium. Tanpa API key wajib. Saat instalasi, `bs` menyiapkan **runtime lokal terkemas khusus** (`static-embed` untuk pengindeksan semantik di perangkat, `~29 MiB` di cache disk / `~3.7 MiB` terkompresi, terverifikasi SHA-256) sehingga pengindeksan semantik berjalan **100% lokal di CPU Anda** tanpa panggilan cloud dan dengan fallback offline yang halus. Ekstraksi terstruktur (`compact-extract`) memakai parser deterministik pure-Rust yang cepat (`JSON-LD`, blob hidrasi, tabel HTML, kepadatan DOM, ekstraktor PDF/markup) tanpa unduhan model ekstraksi neural.

```bash
npx @priaansh-gupta/beast-search
```

*Langsung berjalan dan membuka wizard interaktif `bs install`. Lihat [semua opsi instalasi](#instalasi-cepat--hubungkan-agen-ai-anda) untuk Homebrew, Scoop, Cargo, Python (`uvx`), dan Docker.*

**[Instalasi Cepat](#instalasi-cepat--hubungkan-agen-ai-anda)** · **[Fitur](../../FEATURES.md)** · **[Dokumentasi (68 Panduan)](../../docs/README.md)** · **[Benchmark](../../BENCHMARKS.md)** · **[FAQ](../FAQ/id.md)** · **[SDK](#sdk--paket)** · **[Keamanan & Lisensi](#keamanan-privasi--lisensi)**

---

## Matriks Fitur

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Matriks fitur Beast Search 40 kartu (20 kiri, 20 kanan)" width="100%" />
</p>

| Web Inti, AI, Dev & Desain | Ekosistem, Penemuan & Kehidupan Sehari-hari |
| :--- | :--- |
| **Web Search**: Hasil bersih dan terperingkat dari berbagai mesin pencari tanpa API key | **Startups, Investors & Grants**: Lacak peluncuran baru, pendanaan aktif, dokumen investor, dan hibah non-dilutif |
| **Stealth Fetch**: Baca halaman web modern yang dilindungi dengan rapi tanpa memori browser berlebih | **Lead Finder**: Temukan sinyal beli B2B/B2C publik yang etis dari perusahaan dan komunitas |
| **Smart Extract**: Ubah halaman padat, PDF, dokumen, dan spreadsheet menjadi Markdown | **Events, Vendors & Sponsors**: Temukan lokasi acara, vendor lokal, komunitas publik, dan sponsor acara sebelumnya |
| **Document Index**: Pohon bagian tanpa embedding, skor boilerplate, dan ekstraksi tabel bersih | **Shopping & Coupons**: Bandingkan produk global, cek harga terkonversi mata uang, dan temukan promo jujur |
| **Site Crawl & Map**: Pindai seluruh struktur situs, sitemap, dan halaman penting dalam hitungan detik | **Legal & Finance**: Cari undang-undang resmi, regulasi, yurisprudensi, dan laporan publik di 7 yurisdiksi |
| **Deep Research**: Dapatkan ringkasan terstruktur dengan sitasi dari sumber terkonfirmasi dan terbaru | **Consumer Safety**: Cek penarikan produk global, label obat, harga, dan skor pangan di 26 sumber |
| **Multi-Step Workflows**: Rangkai workflow DAG 32 langkah dengan 10 preset `recipes/*.json` siap pakai | **APIs, Free Tiers & Alternatives**: Jelajahi API publik pilihan dan susun stack awal gratis untuk proyek apa pun |
| **Price & Page Watch**: Pantau harga terendah, stok kembali, dan diff JSONPath/CSS secara lokal | **Global Markets, Trade & Crypto**: Indikator makro, perdagangan, dan pasar read-only (`markets` #53) dengan disclaimer wajib |
| **On-Device Intelligence**: Pengindeksan semantik CPU `static-embed` (`~29 MiB` di cache) + ekstraksi terstruktur deterministik | **Jobs & Hiring**: Parser ATS pure-Rust, spesifikasi multi-papan, JSON-LD, facet tanpa LLM & `bs jobs --analyze` |
| **Skill Search**: Temukan skill agen AI dan pindai risikonya sebelum menyentuh sistem Anda | **Web & Identity Check**: `bs hunter --site` pasif (header, TLS, DNS DoH, daftar blokir) + jejak digital |
| **Live Docs**: Ambil dokumentasi framework, pustaka, dan bahasa terbaru tanpa tebakan usang | **Universities & Scholarships**: Bandingkan kampus global, beasiswa, ujian masuk, dan program pertukaran |
| **Open Datasets**: Reranker lintas sumber, lisensi & pratinjau HF, serta pemeriksaan kualitas heuristik | **Papers, Books & Patents**: arXiv, bioRxiv, medRxiv, Crossref, BibTeX/RIS & buku besar provenans |
| **Package Safety & Bugs**: `bs vuln`/`cve`/`sec` (NVD 2.0, KEV, EPSS, OSV, GHSA, MITRE) + ekspor SARIF | **News & Trends**: Feed RSS/Atom streaming via `quick-xml`/`feed-rs` (`bs-social::news`), kalender & tren |
| **Security Scanner**: Aturan rahasia statis pasif, tautan OWASP, PR diff-gating & skema triase | **Media, Music & Sound**: Temukan gambar, video, ikon, trek, lirik, radio, dan efek suara gratis |
| **Git Intelligence**: `bs git --anatomy`, peta PageRank, saran ADR & bukti `estimated_tokens_saved` | **Reddit & Discord**: Ungkap diskusi nyata, keluhan pengguna, dan server publik aktif |
| **SEO, GEO & AEO**: Temukan celah peringkat, kesiapan AI, kata kunci, dan perbaikan aksesibilitas | **X & Threads**: Pantau percakapan publik, pembaruan, dan diskusi di berbagai microblog |
| **Design Systems**: Ambil warna, spasi, dan token dari situs aktif ke dalam spesifikasi siap pakai | **YouTube, TikTok & IG**: ID Shorts/embed/live, `oEmbed`, subtitle & `--media-sidecar` opsional |
| **UI & Themes**: Pilih dari pustaka komponen pilihan, preset tema, dan pola konversi | **Travel, Visas & Maps**: Jelajahi panduan visa resmi pemerintah dan pencarian tempat lokal yang kaya |
| **Fonts & Colors**: Jelajahi font terbuka, buat skala tipografi responsif, dan cek palet aksesibel | **File Search**: Periksa file lokal aman dengan `grep-searcher`, duplikat, metadata, ancaman & chat AI |
| **Intent & Pain Points**: Temukan diskusi niat beli, keluhan, dan perbandingan dengan skor sentimen | **Analytics & Monitoring**: `bs status --json`, `bs analytics` (`redb`), `bs hook`, dan canary sumber mingguan |

---

## Benchmark & Fakta Terverifikasi `v0.5.0`

Angka benchmark akhir LLVM PGO `bs 0.5.0` dicatat di [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json) dan [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Metrik | Hasil Terverifikasi `v0.5.0` | Detail |
| :--- | :--- | :--- |
| **Workspace & toolchain** | **`14` crate pure safe-Rust** | MSRV **`1.101`** (Rust `1.101.0`, Edition `2024`, `trim-paths = "object"`) |
| **Pengujian otomatis** | **`6,414` Rust (+ `53` doc) + `75` Go/Py/TS = `6,489`** | `0` gagal, `0` diabaikan |
| **Keamanan & lisensi** | **`0` CVE · `cargo deny` exit `0`** | `#![forbid(unsafe_code)]`, `96` entri clone-ledger terverifikasi |
| **Paket data (`ruzstd`)** | **`10` paket Tier-A (`636,640 B`)** | Terkompresi terhadap batas `15 MiB` (`4.05%`) |
| **MCP `bs_run` (200 panggilan)** | **`0.18 ms` `p50` / `0.31 ms` `p95`** | `1` alat (`53` aksi), `11.71 MiB` RSS, `0` galat |
| **Cold start & biner (PGO `v0.5.0`)** | **`53.74 ms` median (`--version`)** | `55.86 ms` `status --json`, `44.74 MiB` (`46,909,440` B), `0.10%` drift 1k req |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Perbandingan Benchmark Beast Search v0.5.0" width="100%" />
  </picture>
</p>

<!-- sanitize:comparison-start -->
### Kapan Dipadukan / Perbandingan

Posisi faktual dibanding alur kerja open-source dan layanan hosted yang umum:

| Pendekatan | Beast Search (`bs`) | Alur Kerja Alternatif |
| :--- | :--- | :--- |
| **URL-to-Markdown & Crawling** | Satu biner Rust lokal, tanpa biaya per kredit, tanpa Docker | API hosted (mis. Firecrawl) menukar eksekusi lokal dengan antrean cloud terkelola |
| **Agent Search & Cited Research** | Pencarian multi-mesin tanpa key dan ringkasan riset 4 tahap bersitasi | Alat pencarian berbasis API (mis. Tavily, Exa, Perplexity) menawarkan indeks terkelola dan sintesis LLM |
| **Protected Page Fetching** | Imitasi TLS ringan dan JS terisolasi | Browser headless (mis. Crawl4AI, Playwright) menjalankan Chromium penuh untuk aplikasi klien berat |
| **Self-Hosted Meta-Search** | Mesin bawaan dalam satu biner, plus dukungan opsional SearXNG kustom | SearXNG self-hosted menyediakan UI web multi-pengguna dan server Python via Docker |
| **Identity Lookup** | Handle, domain, tech stack, RDAP, CT, dan cek IOC dalam satu perintah | Alat khusus (mis. Sherlock, Maigret, Findomain) fokus mendalam pada satu tugas rekognisi |
| **SEO, GEO & AEO Audits** | Penemuan kata kunci publik, audit halaman, dan cek aksesibilitas | Paket komersial (mis. DataForSEO, Ahrefs) menambahkan data clickstream dan grafik backlink berbayar |
| **Agent Skill Security** | Pemindaian statis dan pinning deteksi manipulasi sebelum instalasi | Pemindai enterprise (mis. Snyk Agent Scan, SkillSpector) terintegrasi dengan dasbor kebijakan |
<!-- sanitize:comparison-end -->

---

## Instalasi Cepat & Hubungkan Agen AI Anda

### 1. Instal CLI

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

**Biner pra-kompilasi Rust (Cargo Binstall):**

```bash
cargo binstall bs-cli
```

**Peluncur Python (tanpa Rust/Node):**

```bash
uvx --from beast-search-cli bs --version
```

**Docker (kontainer read-only):**

```bash
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Hubungkan IDE Coding AI Anda

Jalankan `bs install` (atau `bs install --dry-run`) untuk mengonfigurasi klien yang terpasang tanpa menyentuh server MCP lain. Hapus kapan saja dengan `bs uninstall`.

<!-- sanitize:comparison-start -->
| IDE / Agen | Pengaturan |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` lalu `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (TUI multi-pilih interaktif) |
<!-- sanitize:comparison-end -->

### 3. Jalankan Server MCP 1-Alat (`bs_run`)

```bash
bs mcp                                                                            # stdio: 1 alat (bs_run, 53 aksi)
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"  # Streamable HTTP /mcp
```

Setiap galat mengembalikan amplop pemulihan mandiri terstruktur (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) agar manusia maupun agen AI pulih dengan bersih di percobaan berikutnya.

---

## Arsitektur

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Arsitektur workspace pure safe-Rust 14-crate Beast Search" width="100%" />
</p>

---

## Katalog Fitur & Dokumentasi

Setiap kemampuan dilengkapi panduan di dalam **[`docs/README.md`](../../docs/README.md)** (`68` panduan Markdown):

| Kategori | Panduan | Alur Kerja Utama |
| :--- | :---: | :--- |
| **Web Inti, Riset & Konfigurasi** | `12` | Pencarian web, stealth fetch, ekstraksi Markdown, crawl & map situs, batch DAG, resep workflow (`recipes/*.json`), riset mendalam, overlay kustom, SDK |
| **Developer, Keamanan & Desain** | `11` | Dokumentasi langsung, arsitektur git, audit paket, keamanan skill, Identity Lookup, audit SEO/GEO/AEO, sistem desain, UI, font, warna, API & free tier |
| **Data, Pasar, Perdagangan & Penemuan** | `31` | Belanja & kupon, Lead Finder (`prospects`), hukum (`legal`), Keamanan Konsumen (`safety`), pasar global (`markets` #53), lowongan, startup, investor, hibah, sponsor, kampus & beasiswa, perjalanan & visa, jurnal, buku, paten, dataset, berita, komunitas, musik & SFX, media, peta, dan platform sosial |
| **File Lokal, MCP, Operasi & Platform** | `14` | Intel file read-only, watch, sesi AI, MCP `bs_run` 1-alat, skill terpadu (`1` + `7` ref), installer, benchmark, pembaruan mandiri, shell, [`auth`](../../docs/auth.md), [`analytics`](../../docs/analytics.md), [`hooks`](../../docs/hooks.md), [`runtime`](../../docs/runtime.md), [`monitoring`](../../docs/monitoring.md) |

---

## SDK & Paket

| Ekosistem | Paket | Cocok Untuk |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.5.0"` ([panduan](../../docs/sdk.md)) | Builder bertipe native, hook, webhook aman SSRF, atau penyematan crate langsung |
| **Python** | [`beast-search`](../../sdk/python/) (`pip install beast-search`) | Pipeline AI bertipe dan alur kerja data |
| **Python CLI** | [`beast-search-cli`](../../packaging/pypi-cli/) (`uvx --from beast-search-cli bs`) | Peluncur biner terverifikasi SHA-256 (tanpa Rust/Node) |
| **TypeScript** | [`@priaansh-gupta/beast-search-sdk`](../../sdk/ts/) (`npm install @priaansh-gupta/beast-search-sdk`) | SDK ESM tanpa dependensi untuk layanan Node.js, web app, dan toolchain agen |
| **Go** | [`github.com/priaansh-gupta/beast-search/sdk/go`](https://pkg.go.dev/github.com/priaansh-gupta/beast-search/sdk/go@v0.5.0) | Layanan backend ringan yang membungkus CLI `bs` lokal |
| **npm CLI** | `@priaansh-gupta/beast-search` | Instalasi instan dengan verifikasi biner SHA-256 otomatis (tanpa toolchain Rust) |

---

## Keamanan, Privasi & Lisensi

- **Keamanan Memori & Dependensi:** `#![forbid(unsafe_code)]` di seluruh `14` crate workspace dan `bs-cli/src/main.rs` (`0` blok `unsafe {`); `cargo audit` **`0` kerentanan**, `cargo deny` exit `0` (lihat [`SECURITY.md`](../../SECURITY.md)).
- **Default Fail-Closed:** `allow_local_roots = []` pada setiap aksi MCP path lokal dengan pemblokiran taint `batch` per alat; keyring OS `bs auth` fail-closed (`KEYRING_UNAVAILABLE` kecuali `--accept-tos --allow-plaintext-auth-file` eksplisit).
- **SSRF & DNS Pinning:** Menolak skema non-HTTP(S), kredensial, `localhost`, IPv4/IPv6 privat/loopback/link-local/CGNAT/ULA, NAT64, dan 6to4; mem-pin IP tervalidasi dan memeriksa ulang setiap redirect (`MAX_REDIRECTS = 5`).
- **Sandbox QuickJS-NG Offline:** Heap `16 MiB`, stack `256 KiB`, interrupt `5s`; tanpa akses filesystem, jaringan, proses, atau env.
- **Pelindung Visa Resmi Anti-Spoofing:** `bs visas` membatasi portal pada domain resmi pemerintah yang terverifikasi dan menghindari biaya usang hardcoded.
- **Lisensi:** Diterbitkan di bawah **[`AGPL-3.0-only`](../../LICENSE)**. **Lisensi Ganda Komersial** tersedia bagi organisasi yang tidak dapat mengadopsi `AGPL-3.0-only` (lihat [`CLA.md`](../../CLA.md)).

---

[Kontribusi](../../CONTRIBUTING.md) · [Kode Etik](../../CODE_OF_CONDUCT.md) · [Tata Kelola](../../GOVERNANCE.md) · [Maintainer](../../MAINTAINERS.md) · [Kebijakan Keamanan](../../SECURITY.md) · [Aksesibilitas](../../ACCESSIBILITY.md) · [Upgrade](../../UPGRADING.md) · [FAQ](../FAQ/id.md) · [Changelog](../../CHANGELOG.md) · [CLA](../../CLA.md) · [Indeks LLM](../../llms.txt) · [Referensi LLM Lengkap](../../llms-full.txt)

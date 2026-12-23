<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs) — Pencarian web Rust tanpa API key, stealth fetch, riset mendalam, belanja & kupon, Identity Lookup, dan server MCP" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Rilis v0.3.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/binary-26.92%20MiB-1D1B1A.svg" alt="Binary 26.92 MiB" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 blok unsafe" />
  <img src="https://img.shields.io/badge/MCP-43%20tools-c7964d.svg" alt="MCP 43 alat" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-62%20guides-839794.svg" alt="62 panduan" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="Lisensi: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Berhenti membayar biaya API per kredit atau menjalankan Chrome headless bergigabyte hanya untuk mencari di web.**
**Satu biner Rust sebesar 26.92 MiB memberi Anda 32+ alur kerja pencarian, riset, belanja, dan intelijen tanpa API key — siap dipakai sebagai plugin agen AI, CLI mandiri, maupun SDK multi-bahasa.**

Tanpa Python, Node.js, Deno, Docker, atau Chromium.

```bash
npx @priaansh-gupta/beast-search   # Jalankan langsung & buka wizard interaktif `bs install`
```

**[Instalasi Cepat](#instalasi-cepat--hubungkan-agen-ai-anda)** · **[Fitur](../../FEATURES.md)** · **[Dokumentasi (62 Panduan)](../../docs/README.md)** · **[Benchmark](../../BENCHMARKS.md)** · **[FAQ](id.md)** · **[SDK](#sdk--paket)** · **[Keamanan & Lisensi](#keamanan-privasi--lisensi)**

---

## Matriks Fitur

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Matriks fitur Beast Search 32 kartu (16 kiri, 16 kanan)" width="100%" />
</p>

| Web Inti, AI, Dev & Desain | Ekosistem, Penemuan & Kehidupan Sehari-hari |
| :--- | :--- |
| **Pencarian Web** — Hasil bersih dan terperingkat dari berbagai mesin pencari tanpa API key | **Startup, Investor & Hibah** — Lacak peluncuran baru, pendanaan aktif, dokumen investor, dan hibah non-dilutif |
| **Stealth Fetch** — Baca halaman web modern yang dilindungi dengan rapi tanpa memori browser berlebih | **Acara, Vendor & Sponsor** — Temukan lokasi acara, vendor lokal, komunitas publik, dan sponsor acara sebelumnya |
| **Smart Extract** — Ubah halaman padat, PDF, dokumen, dan spreadsheet menjadi Markdown yang bersih dan mudah dibaca | **Belanja & Kupon** — Bandingkan produk di seluruh dunia, cek harga sesuai mata uang, dan temukan promo jujur |
| **Site Crawl & Map** — Pindai seluruh struktur situs, sitemap, dan halaman penting dalam hitungan detik | **API & Free Tier** — Jelajahi API publik pilihan dan susun stack awal tanpa biaya untuk proyek apa pun |
| **Deep Research** — Dapatkan ringkasan terstruktur dengan sitasi dari sumber terkonfirmasi dan terbaru | **Kustomisasi** — Tambahkan feed, direktori, dan preferensi sendiri tanpa merusak konfigurasi bawaan |
| **Alur Kerja Batch** — Rangkai puluhan langkah sekaligus agar riset multi-bagian berjalan dalam satu eksekusi | **Lowongan Kerja** — Cari perusahaan terverifikasi, feed langsung, dan papan kerja regional dengan pencocokan peran cerdas |
| **Vision, OCR & Embeddings**\* — Add-on lokal opsional yang membaca gambar dan menghemat token AI | **Identity Lookup** — Periksa nama pengguna publik, domain, tech stack, dan jejak digital dalam satu kali jalan |
| **Pencarian Skill** — Temukan skill agen AI dan pindai risikonya sebelum menyentuh sistem Anda | **Universitas & Beasiswa** — Bandingkan kampus global, beasiswa, ujian masuk, dan program pertukaran |
| **Dokumentasi Langsung** — Ambil dokumentasi framework, pustaka, dan bahasa terbaru tanpa tebakan usang | **Jurnal, Buku & Paten** — Cari makalah open-access legal, buku domain publik, dan paten global |
| **Dataset Terbuka** — Temukan dataset publik bersih untuk riset, analitik, dan machine learning | **Berita & Tren** — Ikuti berita global dan lokal, kalender ekonomi, serta topik komunitas yang sedang naik |
| **Paket & Keamanan** — Audit dependensi, deteksi kerentanan yang diketahui, dan rencanakan upgrade aman | **Media, Musik & Suara** — Temukan gambar, video, ikon, trek, lirik, radio, dan efek suara gratis |
| **Git Intelligence** — Pahami repositori asing dengan cepat lewat peta arsitektur dan analisis perubahan | **Reddit & Discord** — Ungkap diskusi nyata, keluhan pengguna, dan server publik aktif |
| **SEO, GEO & AEO** — Temukan celah peringkat, kesiapan AI, kata kunci, dan perbaikan aksesibilitas | **X & Threads** — Pantau percakapan publik, pembaruan, dan diskusi di berbagai microblog |
| **Sistem Desain** — Ambil warna, spasi, dan token dari situs aktif ke dalam spesifikasi siap pakai | **YouTube, IG & Facebook** — Cari video, subtitle, transkrip, dan profil kreator publik |
| **UI & Tema** — Pilih dari pustaka komponen pilihan, preset tema, dan pola konversi | **Perjalanan, Visa & Peta** — Jelajahi panduan visa resmi pemerintah dan pencarian tempat lokal yang kaya |
| **Font & Warna** — Jelajahi font terbuka, buat skala tipografi responsif, dan cek palet ramah aksesibilitas | **Pencarian File** — Periksa file lokal dengan aman untuk duplikat, metadata, ancaman, dan riwayat chat AI |

*\*Hook **Vision, OCR & Embeddings** opsional mati secara default, tidak menyertakan bobot model bawaan, dan otomatis kembali ke mode biasa jika belum dikonfigurasi.*

---

## Benchmark

Semua angka di bawah berasal dari build rilis **`v0.3.0`** yang telah diverifikasi. Rincian lengkap 61 situs dan perintah reproduksi tersedia di [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Metrik | Hasil Terverifikasi `v0.3.0` | Detail |
| :--- | :--- | :--- |
| **Ukuran biner** | **`26.916 MiB`** (`28,223,488` B) | Satu executable hasil strip (`bs 0.2.0`) |
| **Warm startup** | **`61.28 ms`** median | 3 kali warm run (`59.64`–`90.36 ms`) |
| **Pencarian langsung (30 kueri)** | **`29 / 30` (`96.67%`)** | `0.7565 s` med, `1.3159 s` p95, `20.57 MiB` RSS |
| **Fetch situs berproteksi bot (61 situs)** | **`44 / 61` (`72.13%`)** | `1.4579 s` med, `5.1848 s` p95, `41.42 MiB` RSS |
| **Parsing HTML (`bs_5000`)** | **`1.0099 ms`** rata-rata | **`37.3×`** lebih cepat dari baseline Python `37.70 ms` |
| **MCP `discover` (2 alat)** | **`1,022` karakter RPC** | `~235` token (**`-96.5%`** dibanding katalog penuh) |
| **MCP `lean` (2 alat)** | **`1,033` karakter RPC** | `~247` token (mode ringan default) |
| **MCP `full --compact-schemas` (43)** | **`13,598` karakter JSON alat** | `~3,400` token (`-49.6%` dibanding katalog penuh) |
| **MCP `full` (43 alat)** | **`26,993` karakter JSON alat** | `~6,748` token (baseline) |
| **Pengujian & keamanan** | **`710` lulus / `0` gagal / `0` diabaikan** | `0` blok `unsafe`, `0` CVE yang diketahui |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Perbandingan Benchmark Beast Search v0.3.0" width="100%" />
  </picture>
</p>

### Perbandingan

Posisi faktual dibanding alur kerja open-source dan layanan hosted yang umum digunakan:

| Pendekatan | Beast Search (`bs`) | Alur Kerja Alternatif |
| :--- | :--- | :--- |
| **URL-ke-Markdown & Crawling** | Satu biner Rust lokal, tanpa biaya per kredit, tanpa Docker | API hosted (mis. Firecrawl) menukar eksekusi lokal dengan antrean cloud terkelola |
| **Pencarian Agen & Riset Bersitasi** | Pencarian multi-mesin tanpa key dan ringkasan riset 4 tahap dengan sitasi | Alat pencarian berbasis API (mis. Tavily, Exa, Perplexity) menawarkan indeks terkelola dan sintesis LLM |
| **Fetch Halaman Terlindungi** | Imitasi TLS ringan dan JS terisolasi (`41.42 MiB` Peak RSS) | Browser headless (mis. Crawl4AI, Playwright) menjalankan Chromium penuh untuk aplikasi klien berat |
| **Meta-Search Self-Hosted** | Mesin bawaan dalam satu biner, plus dukungan opsional SearXNG kustom | SearXNG self-hosted menyediakan UI web multi-pengguna dan server Python via Docker |
| **Identity Lookup** | Handle, domain, tech stack, RDAP, CT, dan cek IOC dalam satu perintah | Alat khusus (mis. Sherlock, Maigret, Findomain) fokus mendalam pada satu tugas rekognisi |
| **Audit SEO, GEO & AEO** | Penemuan kata kunci dari sinyal publik, audit halaman, dan cek aksesibilitas | Paket komersial (mis. DataForSEO, Ahrefs) menambahkan data clickstream dan grafik backlink berbayar |
| **Keamanan Skill Agen** | Pemindaian statis dan pinning deteksi manipulasi sebelum instalasi | Pemindai enterprise (mis. Snyk Agent Scan, SkillSpector) terintegrasi dengan dasbor kebijakan |

---

## Instalasi Cepat & Hubungkan Agen AI Anda

### 1. Instal CLI

```bash
# Jalankan langsung lewat npx (Node.js >= 18) atau instal secara global
npm install -g @priaansh-gupta/beast-search
bs install

# Atau instal dari crates.io (Rust 1.98+)
cargo install bs-cli
bs install

# Atau jalankan kontainer read-only minimal
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Hubungkan IDE Coding AI Anda

Jalankan `bs install` (atau `bs install --dry-run`) untuk mengonfigurasi klien yang terpasang tanpa menyentuh server MCP lain. Hapus kapan saja dengan `bs uninstall`.

| IDE / Agen | Pengaturan |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` lalu `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (TUI multi-pilih interaktif) |

### 3. Pilih Mode MCP Anda

```bash
bs mcp --mode lean                         # Default: search + fetch (2 alat)
bs mcp --mode discover                     # Meta-router untuk semua 43 alat (2 alat, -96.5% karakter)
bs mcp --mode full --compact-schemas       # Semua 43 alat terkompresi (-49.6% karakter)
bs mcp --mode full                         # Katalog lengkap 43 alat
bs mcp --mode custom --tools search,fetch,research,git
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

Setiap kesalahan mengembalikan amplop pemulihan mandiri terstruktur (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) agar manusia maupun agen AI dapat pulih dengan rapi pada percobaan berikutnya.

---

## Arsitektur

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Arsitektur workspace Rust 14 crate Beast Search" width="100%" />
</p>

---

## Katalog Fitur & Dokumentasi

Setiap kemampuan dilengkapi **Ringkasan Pemasaran**, **Referensi Teknis**, **diagram arsitektur Mermaid**, dan contoh CLI/MCP siap salin di **[`docs/README.md`](../../docs/README.md)** (`62` panduan):

| Kategori | Panduan | Alur Kerja Utama |
| :--- | :---: | :--- |
| **Web Inti, Riset & Konfigurasi** | `12` | Pencarian web, stealth fetch, ekstraksi Markdown, crawl & map situs, batch DAG, resep alur kerja (`recipes/*.json`), riset mendalam, overlay kustom, SDK |
| **Pengembang, Keamanan & Desain** | `11` | Dokumentasi langsung, arsitektur git, audit paket, keamanan skill, Identity Lookup, audit SEO/GEO/AEO, sistem desain, UI, font, warna, API & free tier |
| **Data, Niaga & Penemuan** | `30` | Belanja & kupon, prospek publik (`prospects`), pencarian hukum (`legal`), penarikan & keamanan pangan (`safety`), kalkulator acara (`events-calc`), lowongan, startup, investor, hibah, sponsor, universitas & beasiswa, perjalanan & visa, makalah, buku, paten, dataset, berita, komunitas, musik & SFX, media, peta, dan platform sosial |
| **File Lokal, MCP & Operasional** | `9` | Intelijen file read-only, pemantauan harga & perubahan halaman (`watch`), riwayat sesi AI, mode server MCP, skill agen, installer, benchmark, self-update, shell interaktif |

---

## SDK & Paket

Sematkan Beast Search langsung ke dalam aplikasi, agen, atau pipeline CI Anda — biner yang sama, klien bertipe, tanpa ketergantungan vendor:

| Ekosistem | Paket | Terbaik Untuk |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.3.0"` ([panduan](../../docs/sdk.md)) | Builder native bertipe, hook, webhook aman SSRF, atau penyematan crate langsung |
| **Python** | [`sdk/python/`](../../sdk/python/) (`beast-search`) | Pipeline AI, alur kerja data, dan konfigurasi sidecar lokal opsional |
| **TypeScript** | [`sdk/ts/`](../../sdk/ts/) (`@priaansh-gupta/beast-search-sdk`) | Layanan Node.js, aplikasi web, dan toolchain agen (ESM & CJS) |
| **Go** | [`sdk/go/`](../../sdk/go/) | Layanan backend ringan yang membungkus CLI `bs` lokal |
| **npm CLI** | `@priaansh-gupta/beast-search` | Instalasi instan dengan verifikasi biner SHA-256 otomatis (tanpa toolchain Rust) |

---

## Keamanan, Privasi & Lisensi

- **Keamanan Memori & Dependensi:** `#![forbid(unsafe_code)]` di seluruh 14 crate workspace dan `bs-cli/src/main.rs` (`0` blok `unsafe {`); `cargo-audit` melaporkan **`0` CVE** (lihat [`SECURITY.md`](../../SECURITY.md) untuk catatan peringatan transitif unmaintained).
- **SSRF & DNS Pinning:** Menolak skema non-HTTP(S), kredensial, `localhost`, IPv4 & IPv6 private/loopback/link-local/CGNAT/ULA, NAT64, dan 6to4; mem-pin IP yang tervalidasi dan memeriksa ulang setiap redirect (`MAX_REDIRECTS = 5`).
- **Sandbox QuickJS-NG Offline:** Heap `16 MiB`, stack `256 KiB`, interupsi `5s`; tanpa akses sistem file, jaringan, proses, atau variabel lingkungan.
- **Pelindung Anti-Spoofing Visa Resmi:** `bs visas` membatasi portal ke domain resmi pemerintah yang terverifikasi dan menghindari biaya usang yang di-hardcode.
- **`bs local` Read-Only:** Fail-closed di MCP kecuali `allow_local_roots` dikonfigurasi secara eksplisit; memblokir `.git`, `.ssh`, `.env*`, dan file kredensial.
- **BYOK Opsional Khusus Sosial:** Rahasia disamarkan di log `Debug`, template `${...}` yang tidak diatur kembali ke mode anonim, dan profil browser pribadi tidak pernah dibaca atau diotomatisasi.
- **Lisensi:** Diterbitkan di bawah **[`AGPL-3.0-only`](../../LICENSE)**. **Lisensi Ganda Komersial** tersedia bagi organisasi yang tidak dapat menggunakan `AGPL-3.0-only` (lihat [`CLA.md`](../../CLA.md)). Atribusi data pihak ketiga `CC BY 4.0` tersedia di [`NOTICE`](../../NOTICE).

---

[Berkontribusi](../../CONTRIBUTING.md) · [Kode Etik](../../CODE_OF_CONDUCT.md) · [Kebijakan Keamanan](../../SECURITY.md) · [Aksesibilitas](../../ACCESSIBILITY.md) · [FAQ](id.md) · [Changelog](../../CHANGELOG.md) · [CLA](../../CLA.md) · [Indeks LLM](../../llms.txt) · [Referensi LLM Lengkap](../../llms-full.txt)

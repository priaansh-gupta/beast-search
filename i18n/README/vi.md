<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs): Tìm kiếm web Rust không cần API key, fetch ẩn danh, nghiên cứu sâu, mua sắm & mã giảm giá, Tra cứu danh tính và máy chủ MCP 1 công cụ" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.5.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.101%2B-c74d33.svg" alt="Rust 1.101+" />
  <img src="https://img.shields.io/badge/crates-14%20pure%20safe%20Rust-1D1B1A.svg" alt="14 crate pure safe-Rust" />
  <img src="https://img.shields.io/badge/memory-~12%20MiB%20RSS-c7964d.svg" alt="~12 MiB RSS" />
  <img src="https://img.shields.io/badge/MCP-1%20tool%20%2F%2053%20actions-c7964d.svg" alt="MCP 1 công cụ bs_run (53 actions)" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-68%20guides-839794.svg" alt="68 hướng dẫn" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="Giấy phép: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Ngừng trả phí API theo từng lượt hoặc khởi chạy hàng gigabyte Chrome headless chỉ để tìm kiếm web.**
**Một tệp nhị phân pure safe-Rust duy nhất (`v0.5.0`, MSRV `1.101`) cung cấp 40 quy trình tìm kiếm, nghiên cứu, thị trường và tình báo không cần API key dưới dạng CLI, máy chủ MCP 1 công cụ (`bs_run`, `readOnlyHint: true`, `53` action chuẩn) và SDK 4 ngôn ngữ.**

Không cần Python, Node.js, Deno, Docker hay Chromium. Không yêu cầu API key bắt buộc. Khi cài đặt, `bs` thiết lập **runtime cục bộ đóng gói tùy chỉnh** (`static-embed` lập chỉ mục ngữ nghĩa trên thiết bị, `~29 MiB` lưu cache trên đĩa / `~3.7 MiB` nén trong bộ nhớ, xác minh toàn vẹn SHA-256) để việc lập chỉ mục ngữ nghĩa chạy **100% cục bộ trên CPU của bạn** với zero lời gọi đám mây và dự phòng ngoại tuyến linh hoạt. Trích xuất có cấu trúc (`compact-extract`) chạy các trình phân tích tất định pure-Rust tốc độ cao (`JSON-LD`, hydration blobs, bảng HTML, mật độ DOM, bộ trích xuất PDF/markup) mà không cần tải mô hình trích xuất nơ-ron.

```bash
npx @priaansh-gupta/beast-search
```

*Chạy ngay lập tức và khởi chạy trình thiết lập tương tác `bs install`. Xem [tất cả tùy chọn cài đặt](#cài-đặt-nhanh--kết-nối-ai-agent) cho Homebrew, Scoop, Cargo, Python (`uvx`) và Docker.*

**[Cài đặt nhanh](#cài-đặt-nhanh--kết-nối-ai-agent)** · **[Tính năng](../../FEATURES.md)** · **[Tài liệu (68 hướng dẫn)](../../docs/README.md)** · **[Benchmark](../../BENCHMARKS.md)** · **[FAQ](../FAQ/vi.md)** · **[SDK](#sdk--gói-cài-đặt)** · **[Bảo mật & Giấy phép](#bảo-mật-quyền-riêng-tư--giấy-phép)**

---

## Ma trận tính năng

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Ma trận tính năng 40 thẻ của Beast Search (20 trái, 20 phải)" width="100%" />
</p>

| Web cốt lõi, AI, Lập trình & Thiết kế | Hệ sinh thái, Khám phá & Đời sống |
| :--- | :--- |
| **Tìm kiếm web**: Kết quả sạch, có xếp hạng từ nhiều công cụ tìm kiếm mà không cần API key | **Startup, Nhà đầu tư & Tài trợ**: Theo dõi sản phẩm ra mắt, vòng gọi vốn, hồ sơ nhà đầu tư và tài trợ không pha loãng |
| **Fetch ẩn danh (Stealth Fetch)**: Đọc các trang web hiện đại, có bảo vệ gọn nhẹ mà không tốn bộ nhớ trình duyệt | **Tìm kiếm khách hàng tiềm năng (Lead Finder)**: Khai thác tín hiệu mua hàng B2B/B2C công khai, đúng đạo đức |
| **Trích xuất thông minh**: Biến trang web rườm rà, PDF, tài liệu và bảng tính thành Markdown | **Sự kiện, Nhà cung cấp & Nhà tài trợ**: Tìm địa điểm, nhà cung cấp địa phương, cộng đồng mở và nhà tài trợ sự kiện |
| **Chỉ mục tài liệu**: Cây phân mục không cần embedding, chấm điểm boilerplate và trích xuất bảng sạch | **Mua sắm & Mã giảm giá**: So sánh sản phẩm toàn cầu, kiểm tra giá quy đổi tiền tệ và tìm ưu đãi thực chất |
| **Thu thập & Bản đồ trang**: Khám phá toàn bộ cấu trúc, sitemap và các trang chính của website trong vài giây | **Pháp lý & Tài chính**: Tra cứu luật, quy định, án lệ và hồ sơ công khai tại 7 khu vực pháp lý |
| **Nghiên cứu sâu**: Nhận bản tóm tắt có cấu trúc, trích dẫn rõ ràng từ các nguồn được đối chiếu chéo và mới nhất | **An toàn tiêu dùng**: Kiểm tra thu hồi toàn cầu, nhãn thuốc, giá và điểm thực phẩm trên 26 nguồn |
| **Quy trình nhiều bước**: Xâu chuỗi DAG 32 bước với 10 preset `recipes/*.json` sẵn dùng | **API, Gói miễn phí & Thay thế**: Duyệt các API công khai tuyển chọn và dựng stack khởi đầu 0 đồng cho mọi dự án |
| **Theo dõi giá & trang**: Theo dõi giá thấp nhất lịch sử, trạng thái còn hàng và diff JSONPath/CSS cục bộ | **Thị trường toàn cầu, Thương mại & Crypto**: Chỉ số vĩ mô, thương mại và thị trường chỉ đọc (`markets` #53) kèm tuyên bố miễn trừ bắt buộc |
| **Trí tuệ trên thiết bị**: Lập chỉ mục ngữ nghĩa CPU `static-embed` (`~29 MiB` cache) + trích xuất có cấu trúc tất định | **Việc làm & Tuyển dụng**: Bộ phân tích ATS pure-Rust, nhiều bảng tuyển dụng, JSON-LD, facet không LLM & `bs jobs --analyze` |
| **Tìm kiếm kỹ năng (Skill Search)**: Khám phá kỹ năng cho agent và quét rủi ro trước khi chạm vào hệ thống | **Kiểm tra Web & Danh tính**: `bs hunter --site` thụ động (header, TLS, DoH DNS, danh sách chặn) + dấu vết trực tuyến |
| **Tài liệu trực tiếp**: Kéo tài liệu framework, thư viện và ngôn ngữ mới nhất thay vì đoán cũ | **Đại học & Học bổng**: So sánh trường đại học toàn cầu, học bổng, kỳ thi đầu vào và chương trình trao đổi |
| **Tập dữ liệu mở**: Bộ xếp hạng chéo nguồn, giấy phép HF & xem trước, kèm kiểm tra chất lượng heuristic | **Bài báo, Sách & Bằng sáng chế**: arXiv, bioRxiv, medRxiv, Crossref, BibTeX/RIS & sổ cái nguồn gốc |
| **An toàn gói & Lỗi bảo mật**: `bs vuln`/`cve`/`sec` (NVD 2.0, KEV, EPSS, OSV, GHSA, MITRE) + xuất SARIF | **Tin tức & Xu hướng**: Luồng RSS/Atom qua `quick-xml`/`feed-rs` (`bs-social::news`), lịch & xu hướng |
| **Trình quét bảo mật**: Quy tắc bí mật tĩnh thụ động, liên kết OWASP, cổng diff PR & schema phân loại | **Truyền thông, Âm nhạc & Âm thanh**: Tìm ảnh, video, biểu tượng, bản nhạc, lời bài hát, radio và hiệu ứng âm thanh miễn phí |
| **Tình báo Git**: `bs git --anatomy`, bản đồ PageRank, gợi ý ADR & biên nhận `estimated_tokens_saved` | **Reddit & Discord**: Khai thác thảo luận thực tế, điểm đau người dùng và máy chủ công khai đang hoạt động |
| **SEO, GEO & AEO**: Phát hiện lỗ hổng thứ hạng, vấn đề sẵn sàng cho AI, từ khóa và sửa lỗi khả năng tiếp cận | **X & Threads**: Theo dõi hội thoại công khai, cập nhật và thảo luận trên microblog |
| **Hệ thống thiết kế**: Thu thập màu sắc, khoảng cách và token từ trang thực thành đặc tả dùng ngay | **YouTube, TikTok & IG**: ID Shorts/embed/live, `oEmbed`, phụ đề & `--media-sidecar` tùy chọn |
| **UI & Giao diện**: Chọn từ các thư viện component tuyển chọn, preset giao diện và mẫu chuyển đổi | **Du lịch, Thị thực & Bản đồ**: Khám phá hướng dẫn thị thực chính thức của chính phủ và địa điểm phong phú |
| **Phông chữ & Màu sắc**: Khám phá phông chữ mở, tạo thang chữ linh hoạt và kiểm tra bảng màu đạt chuẩn tiếp cận | **Tìm kiếm tệp**: Kiểm tra tệp cục bộ an toàn với `grep-searcher`, bản trùng, siêu dữ liệu, mối đe dọa & chat AI |
| **Ý định & Điểm đau**: Khai thác thảo luận có ý định mua, phàn nàn và so sánh kèm chấm điểm cảm xúc | **Phân tích & Giám sát**: `bs status --json`, `bs analytics` (`redb`), `bs hook` và canary nguồn hàng tuần |

---

## Benchmark & Số liệu `v0.5.0` đã xác minh

Các số liệu benchmark LLVM PGO cuối cùng cho `bs 0.5.0` được theo dõi tại [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json) và [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Chỉ số | Kết quả `v0.5.0` đã xác minh | Chi tiết |
| :--- | :--- | :--- |
| **Workspace & toolchain** | **`14` crate pure safe-Rust** | MSRV **`1.101`** (Rust `1.101.0`, Edition `2024`, `trim-paths = "object"`) |
| **Kiểm thử tự động** | **`5,099` Rust (+ `53` doc) + `71` Go/Py/TS = `5,170`** | `0` lỗi, `0` bỏ qua |
| **Bảo mật & giấy phép** | **`0` CVE · `cargo deny` mã thoát `0`** | `#![forbid(unsafe_code)]`, `96` mục clone-ledger đã xác minh |
| **Gói dữ liệu (`ruzstd`)** | **`10` gói Tier-A (`636,640 B`)** | Nén so với giới hạn `15 MiB` (`4.05%`) |
| **MCP `bs_run` (200 lượt gọi)** | **`0.18 ms` `p50` / `0.31 ms` `p95`** | `1` công cụ (`53` actions), `11.71 MiB` RSS, `0` lỗi |
| **Khởi động lạnh & binary (PGO `v0.5.0`)** | **`53.74 ms` trung vị (`--version`)** | `55.86 ms` `status --json`, `44.74 MiB` (`46,909,440` B), trôi `0.10%` sau 1k req |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="So sánh Benchmark Beast Search v0.5.0" width="100%" />
  </picture>
</p>

<!-- sanitize:comparison-start -->
### Khi nào nên kết hợp / So sánh thực tế

Định vị khách quan giữa các quy trình mã nguồn mở và dịch vụ lưu trữ phổ biến:

| Hướng tiếp cận | Beast Search (`bs`) | Quy trình thay thế |
| :--- | :--- | :--- |
| **Chuyển URL sang Markdown & Crawl** | Một tệp Rust cục bộ, không phí theo lượt, không cần Docker | API lưu trữ (ví dụ: Firecrawl) đánh đổi thực thi cục bộ để lấy hàng đợi đám mây được quản lý |
| **Tìm kiếm Agent & Nghiên cứu có trích dẫn** | Tìm kiếm đa công cụ không cần key và báo cáo nghiên cứu 4 giai đoạn có trích dẫn | Công cụ tìm kiếm ưu tiên API (ví dụ: Tavily, Exa, Perplexity) cung cấp chỉ mục quản lý và tổng hợp LLM |
| **Fetch trang được bảo vệ** | Giả lập TLS nhẹ và JS trong sandbox | Trình duyệt headless (ví dụ: Crawl4AI, Playwright) chạy toàn bộ Chromium cho ứng dụng client nặng |
| **Meta-search tự lưu trữ** | Tích hợp sẵn công cụ trong một binary, hỗ trợ thêm SearXNG tùy chọn | SearXNG lưu trữ cung cấp giao diện web đa người dùng và máy chủ Python cắm rút qua Docker |
| **Tra cứu danh tính** | Kiểm tra handle, tên miền, tech stack, RDAP, CT và IOC trong một lệnh | Công cụ chuyên biệt (ví dụ: Sherlock, Maigret, Findomain) tập trung sâu vào từng tác vụ trinh sát đơn lẻ |
| **Kiểm toán SEO, GEO & AEO** | Khám phá từ khóa tín hiệu công khai, kiểm toán trang và kiểm tra khả năng tiếp cận | Bộ công cụ thương mại (ví dụ: DataForSEO, Ahrefs) bổ sung dữ liệu clickstream và biểu đồ backlink độc quyền |
| **Bảo mật kỹ năng Agent** | Quét tĩnh và ghim chống giả mạo trước khi cài đặt | Trình quét doanh nghiệp (ví dụ: Snyk Agent Scan, SkillSpector) tích hợp bảng điều khiển chính sách |
<!-- sanitize:comparison-end -->

---

## Cài đặt nhanh & Kết nối AI Agent

### 1. Cài đặt CLI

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

**Tệp nhị phân Rust dựng sẵn (Cargo Binstall):**

```bash
cargo binstall bs-cli
```

**Trình khởi chạy Python (không cần Rust/Node):**

```bash
uvx --from beast-search-cli bs --version
```

**Docker (container chỉ đọc):**

```bash
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Kết nối IDE lập trình AI

Chạy `bs install` (hoặc `bs install --dry-run`) để cấu hình các trình khách đã cài mà không ảnh hưởng đến máy chủ MCP khác. Gỡ cài đặt bất cứ lúc nào bằng `bs uninstall`.

<!-- sanitize:comparison-start -->
| IDE / Agent | Thiết lập |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` sau đó `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (giao diện TUI chọn nhiều tương tác) |
<!-- sanitize:comparison-end -->

### 3. Chạy máy chủ MCP 1 công cụ (`bs_run`)

```bash
bs mcp                                                                            # stdio: 1 tool (bs_run, 53 actions)
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"  # Streamable HTTP /mcp
```

Mọi lỗi đều trả về phong bì tự phục hồi có cấu trúc (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) để cả người dùng lẫn AI agent khắc phục gọn gàng ở lần thử kế tiếp.

---

## Kiến trúc

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Kiến trúc workspace pure safe-Rust 14 crate của Beast Search" width="100%" />
</p>

---

## Danh mục tính năng & Tài liệu

Mọi tính năng đều đi kèm hướng dẫn trong **[`docs/README.md`](../../docs/README.md)** (`68` tài liệu Markdown):

| Danh mục | Hướng dẫn | Quy trình chính |
| :--- | :---: | :--- |
| **Web cốt lõi, Nghiên cứu & Cấu hình** | `12` | Tìm kiếm web, fetch ẩn danh, trích xuất Markdown, crawl & map trang, DAG hàng loạt, công thức quy trình (`recipes/*.json`), nghiên cứu sâu, lớp phủ tùy chỉnh, SDK |
| **Lập trình viên, Bảo mật & Thiết kế** | `11` | Tài liệu trực tiếp, kiến trúc git, kiểm toán gói, bảo mật kỹ năng, Tra cứu danh tính, kiểm toán SEO/GEO/AEO, hệ thống thiết kế, UI, phông chữ, màu sắc, API & gói miễn phí |
| **Dữ liệu, Thị trường, Thương mại & Khám phá** | `31` | Mua sắm & mã giảm giá, Tìm kiếm khách hàng (`prospects`), tra cứu pháp lý (`legal`), An toàn tiêu dùng (`safety`), thị trường toàn cầu (`markets` #53), việc làm, startup, nhà đầu tư, tài trợ, nhà tài trợ, đại học & học bổng, du lịch & thị thực, bài báo, sách, bằng sáng chế, tập dữ liệu, tin tức, cộng đồng, âm nhạc & SFX, truyền thông, bản đồ và mạng xã hội |
| **Tệp cục bộ, MCP, Vận hành & Nền tảng** | `14` | Tình báo tệp chỉ đọc, watch, phiên AI, MCP `bs_run` 1 công cụ, kỹ năng hợp nhất (`1` + `7` refs), trình cài đặt, benchmark, tự cập nhật, shell, [`auth`](../../docs/auth.md), [`analytics`](../../docs/analytics.md), [`hooks`](../../docs/hooks.md), [`runtime`](../../docs/runtime.md), [`monitoring`](../../docs/monitoring.md) |

---

## SDK & Gói cài đặt

| Hệ sinh thái | Gói | Phù hợp nhất cho |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.5.0"` ([hướng dẫn](../../docs/sdk.md)) | Builder có kiểu dữ liệu gốc, hook, webhook an toàn SSRF hoặc nhúng crate trực tiếp |
| **Python** | [`beast-search`](../../sdk/python/) (`pip install beast-search`) | Pipeline AI có kiểu dữ liệu và quy trình dữ liệu |
| **Python CLI** | [`beast-search-cli`](../../packaging/pypi-cli/) (`uvx --from beast-search-cli bs`) | Trình khởi chạy binary xác minh SHA-256 (không cần Rust/Node) |
| **TypeScript** | [`@priaansh-gupta/beast-search-sdk`](../../sdk/ts/) (`npm install @priaansh-gupta/beast-search-sdk`) | SDK ESM không phụ thuộc cho dịch vụ Node.js, ứng dụng web và chuỗi công cụ agent |
| **Go** | [`github.com/priaansh-gupta/beast-search/sdk/go`](https://pkg.go.dev/github.com/priaansh-gupta/beast-search/sdk/go@v0.5.0) | Dịch vụ backend gọn nhẹ bọc quanh CLI `bs` cục bộ |
| **npm CLI** | `@priaansh-gupta/beast-search` | Cài đặt tức thì với xác minh binary SHA-256 tự động (không cần Rust toolchain) |

---

## Bảo mật, Quyền riêng tư & Giấy phép

- **An toàn bộ nhớ & phụ thuộc:** `#![forbid(unsafe_code)]` trên toàn bộ `14` crate trong workspace và `bs-cli/src/main.rs` (`0` khối `unsafe {`); `cargo audit` **`0` lỗ hổng**, `cargo deny` mã thoát `0` (xem [`SECURITY.md`](../../SECURITY.md)).
- **Mặc định đóng an toàn (Fail-Closed):** `allow_local_roots = []` trên mọi action MCP đường dẫn cục bộ kèm chặn nhiễm bẩn (taint) `batch` theo từng công cụ; keyring hệ điều hành `bs auth` đóng an toàn (`KEYRING_UNAVAILABLE` trừ khi truyền rõ `--accept-tos --allow-plaintext-auth-file`).
- **SSRF & Ghim DNS:** Từ chối lược đồ không phải HTTP(S), thông tin đăng nhập, `localhost`, IPv4 & IPv6 riêng tư/loopback/link-local/CGNAT/ULA, NAT64 và 6to4; ghim IP đã xác minh và kiểm tra lại mọi chuyển hướng (`MAX_REDIRECTS = 5`).
- **Sandbox QuickJS-NG ngoại tuyến:** Heap `16 MiB`, stack `256 KiB`, ngắt `5s`; không có quyền truy cập hệ thống tệp, mạng, tiến trình hoặc biến môi trường.
- **Bảo vệ thị thực chính thức chống giả mạo:** `bs visas` giới hạn cổng thông tin ở các tên miền chính phủ đã xác minh và tránh ghi cứng mức phí cũ.
- **Giấy phép:** Phát hành theo **[`AGPL-3.0-only`](../../LICENSE)**. Có sẵn **Giấy phép kép thương mại (Commercial Dual License)** cho các tổ chức không thể áp dụng `AGPL-3.0-only` (xem [`CLA.md`](../../CLA.md)).

---

[Đóng góp](../../CONTRIBUTING.md) · [Quy tắc ứng xử](../../CODE_OF_CONDUCT.md) · [Quản trị](../../GOVERNANCE.md) · [Người duy trì](../../MAINTAINERS.md) · [Chính sách bảo mật](../../SECURITY.md) · [Khả năng tiếp cận](../../ACCESSIBILITY.md) · [Nâng cấp](../../UPGRADING.md) · [FAQ](../FAQ/vi.md) · [Nhật ký thay đổi](../../CHANGELOG.md) · [CLA](../../CLA.md) · [Chỉ mục LLM](../../llms.txt) · [Tài liệu tham khảo LLM đầy đủ](../../llms-full.txt)

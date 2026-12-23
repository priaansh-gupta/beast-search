<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs) — Công cụ tìm kiếm web Rust không cần API key, fetch ẩn danh, nghiên cứu sâu, mua sắm & mã giảm giá, tra cứu danh tính và máy chủ MCP" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.3.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/binary-26.92%20MiB-1D1B1A.svg" alt="Binary 26.92 MiB" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 unsafe blocks" />
  <img src="https://img.shields.io/badge/MCP-43%20tools-c7964d.svg" alt="MCP 43 tools" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-62%20guides-839794.svg" alt="62 hướng dẫn" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="Giấy phép: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Hãy ngừng trả phí API theo từng lượt gọi hoặc chạy hàng gigabyte Chrome headless chỉ để tìm kiếm web.**
**Một tệp nhị phân Rust 26.92 MiB duy nhất cung cấp hơn 32 quy trình tìm kiếm, nghiên cứu, mua sắm và tình báo không cần API key — sẵn sàng làm Plugin cho AI Agent, CLI độc lập và SDK đa ngôn ngữ.**

Không cần Python, Node.js, Deno, Docker hay Chromium.

```bash
npx @priaansh-gupta/beast-search   # Chạy ngay và mở trình hướng dẫn tương tác `bs install`
```

**[Cài đặt nhanh](#cài-đặt-nhanh--kết-nối-ai-agent)** · **[Tính năng](../../FEATURES.md)** · **[Tài liệu (62 hướng dẫn)](../../docs/README.md)** · **[Benchmark](../../BENCHMARKS.md)** · **[FAQ](../../FAQ.md)** · **[SDK](#sdk--gói-cài-đặt)** · **[Bảo mật & Giấy phép](#bảo-mật-quyền-riêng-tư--giấy-phép)**

---

## Ma trận tính năng

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Ma trận tính năng 32 thẻ của Beast Search (16 trái, 16 phải)" width="100%" />
</p>

| Web cốt lõi, AI, Lập trình & Thiết kế | Hệ sinh thái, Khám phá & Đời sống |
| :--- | :--- |
| **Tìm kiếm web** — Kết quả sạch, có xếp hạng từ nhiều công cụ tìm kiếm mà không cần API key | **Startup, Nhà đầu tư & Tài trợ** — Theo dõi sản phẩm ra mắt, vòng gọi vốn, hồ sơ nhà đầu tư và các khoản tài trợ không pha loãng |
| **Fetch ẩn danh (Stealth Fetch)** — Đọc các trang web hiện đại, có bảo vệ một cách sạch sẽ mà không tốn bộ nhớ trình duyệt | **Sự kiện, Nhà cung cấp & Nhà tài trợ** — Tìm địa điểm, nhà cung cấp địa phương, cộng đồng mở và nhà tài trợ sự kiện |
| **Trích xuất thông minh** — Biến trang web rườm rà, PDF, tài liệu và bảng tính thành Markdown rõ ràng, dễ đọc | **Mua sắm & Mã giảm giá** — So sánh sản phẩm toàn cầu, quy đổi tiền tệ và tìm ưu đãi thực chất |
| **Thu thập & Bản đồ trang** — Khám phá toàn bộ cấu trúc, sitemap và các trang chính của website trong vài giây | **API & Gói miễn phí** — Duyệt các API công khai tuyển chọn và dựng stack khởi đầu 0 đồng cho mọi dự án |
| **Nghiên cứu sâu** — Nhận bản tóm tắt có cấu trúc, trích dẫn rõ ràng từ các nguồn được đối chiếu chéo | **Khả năng tùy biến** — Thêm nguồn cấp, danh mục và tùy chọn riêng mà không làm ảnh hưởng cấu hình mặc định |
| **Quy trình hàng loạt (Batch)** — Xâu chuỗi hàng chục bước để chạy nghiên cứu nhiều phần trong một lần | **Việc làm** — Tìm nhà tuyển dụng đã xác minh, nguồn tuyển dụng trực tiếp và bảng tin khu vực với khớp vai trò thông minh |
| **Thị giác, OCR & Embeddings**\* — Tiện ích cục bộ tùy chọn giúp đọc ảnh và tiết kiệm token AI | **Tra cứu danh tính** — Kiểm tra tên người dùng công khai, tên miền, tech stack và dấu vết trực tuyến trong một lượt |
| **Tìm kiếm kỹ năng (Skill Search)** — Khám phá kỹ năng cho agent và quét rủi ro trước khi cài vào hệ thống | **Đại học & Học bổng** — So sánh trường đại học toàn cầu, học bổng, kỳ thi đầu vào và chương trình trao đổi |
| **Tài liệu trực tiếp** — Kéo tài liệu framework, thư viện và ngôn ngữ mới nhất thay vì đoán cũ | **Bài báo, Sách & Bằng sáng chế** — Tìm bài báo truy cập mở hợp pháp, sách thuộc phạm vi công cộng và bằng sáng chế toàn cầu |
| **Tập dữ liệu mở** — Tìm tập dữ liệu công khai sạch cho nghiên cứu, phân tích và học máy | **Tin tức & Xu hướng** — Theo dõi tin tức toàn cầu và địa phương, lịch kinh tế và các chủ đề cộng đồng đang nổi |
| **Gói & Bảo mật** — Kiểm tra thư viện phụ thuộc, phát hiện lỗ hổng đã biết và lập kế hoạch nâng cấp an toàn | **Truyền thông, Âm nhạc & Âm thanh** — Tìm ảnh, video, biểu tượng, bản nhạc, lời bài hát, radio và hiệu ứng âm thanh miễn phí |
| **Tình báo Git** — Nắm bắt nhanh kho mã lạ với bản đồ kiến trúc và phân tích thay đổi | **Reddit & Discord** — Khai thác thảo luận thực tế, điểm đau người dùng và máy chủ công khai đang hoạt động |
| **SEO, GEO & AEO** — Phát hiện lỗ hổng thứ hạng, vấn đề sẵn sàng cho AI, từ khóa và cải thiện khả năng tiếp cận | **X & Threads** — Theo dõi hội thoại công khai, cập nhật và thảo luận trên nền tảng microblog |
| **Hệ thống thiết kế** — Thu thập màu sắc, khoảng cách và token từ website thực thành đặc tả dùng ngay | **YouTube, IG & Facebook** — Tìm video, phụ đề, bản chép lời và hồ sơ nhà sáng tạo công khai |
| **UI & Giao diện** — Chọn từ các thư viện component tuyển chọn, preset giao diện và mẫu tối ưu chuyển đổi | **Du lịch, Thị thực & Bản đồ** — Khám phá hướng dẫn thị thực chính thức của chính phủ và tìm kiếm địa điểm phong phú |
| **Phông chữ & Màu sắc** — Khám phá phông chữ mở, tạo thang chữ linh hoạt và kiểm tra bảng màu đạt chuẩn tiếp cận | **Tìm kiếm tệp** — Kiểm tra tệp cục bộ an toàn để tìm bản trùng, siêu dữ liệu, mối đe dọa và lịch sử chat AI |

*\*Các hook **Thị giác, OCR & Embeddings** tùy chọn được tắt theo mặc định, không đi kèm trọng số mô hình và sẽ tự động chuyển về chế độ mặc định khi chưa cấu hình.*

---

## Benchmark

Tất cả số liệu dưới đây lấy từ bản build phát hành **`v0.3.0`** đã xác minh. Chi tiết 61 trang web và lệnh tái tạo: [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Chỉ số | Kết quả `v0.3.0` đã xác minh | Chi tiết |
| :--- | :--- | :--- |
| **Kích thước tệp nhị phân** | **`26.916 MiB`** (`28,223,488` B) | Tệp thực thi đơn đã strip (`bs 0.2.0`) |
| **Khởi động nóng** | **`61.28 ms`** trung vị | 3 lần chạy nóng (`59.64`–`90.36 ms`) |
| **Tìm kiếm trực tiếp (30 truy vấn)** | **`29 / 30` (`96.67%`)** | Trung vị `0.7565 s`, p95 `1.3159 s`, RSS `20.57 MiB` |
| **Fetch trang chống bot (61 trang)** | **`44 / 61` (`72.13%`)** | Trung vị `1.4579 s`, p95 `5.1848 s`, RSS `41.42 MiB` |
| **Phân tích HTML (`bs_5000`)** | **`1.0099 ms`** TB | Nhanh hơn **`37.3×`** so với mức cơ sở Python `37.70 ms` |
| **MCP `discover` (2 công cụ)** | **`1,022` ký tự RPC** | `~235` token (**`-96.5%`** so với danh mục đầy đủ) |
| **MCP `lean` (2 công cụ)** | **`1,033` ký tự RPC** | `~247` token (chế độ nhẹ mặc định) |
| **MCP `full --compact-schemas` (43)** | **`13,598` ký tự JSON công cụ** | `~3,400` token (`-49.6%` so với danh mục đầy đủ) |
| **MCP `full` (43 công cụ)** | **`26,993` ký tự JSON công cụ** | `~6,748` token (mức cơ sở) |
| **Kiểm thử & an toàn** | **`710` đạt / `0` lỗi / `0` bỏ qua** | `0` khối `unsafe`, `0` CVE đã biết |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="So sánh Benchmark Beast Search v0.3.0" width="100%" />
  </picture>
</p>

### So sánh thực tế

Định vị khách quan giữa các quy trình mã nguồn mở và dịch vụ lưu trữ phổ biến:

| Hướng tiếp cận | Beast Search (`bs`) | Quy trình thay thế |
| :--- | :--- | :--- |
| **Chuyển URL sang Markdown & Crawl** | Một tệp Rust cục bộ, không phí theo lượt, không cần Docker | API lưu trữ (ví dụ: Firecrawl) đánh đổi thực thi cục bộ để lấy hàng đợi đám mây |
| **Tìm kiếm Agent & Nghiên cứu có trích dẫn** | Tìm kiếm đa công cụ không cần key và báo cáo nghiên cứu 4 giai đoạn có trích dẫn | Công cụ tìm kiếm ưu tiên API (ví dụ: Tavily, Exa, Perplexity) cung cấp chỉ mục quản lý và tổng hợp LLM |
| **Fetch trang được bảo vệ** | Giả lập TLS nhẹ và JS trong sandbox (`41.42 MiB` Peak RSS) | Trình duyệt headless (ví dụ: Crawl4AI, Playwright) chạy toàn bộ Chromium cho ứng dụng client nặng |
| **Meta-search tự lưu trữ** | Tích hợp sẵn công cụ trong một binary, hỗ trợ thêm SearXNG tùy chọn | SearXNG tự lưu trữ cung cấp giao diện web đa người dùng và máy chủ Python qua Docker |
| **Tra cứu danh tính** | Kiểm tra handle, tên miền, tech stack, RDAP, CT và IOC trong một lệnh | Công cụ chuyên biệt (ví dụ: Sherlock, Maigret, Findomain) tập trung sâu vào từng tác vụ trinh sát |
| **Kiểm toán SEO, GEO & AEO** | Khám phá từ khóa tín hiệu công khai, kiểm toán trang và kiểm tra tiếp cận | Bộ công cụ thương mại (ví dụ: DataForSEO, Ahrefs) bổ sung dữ liệu clickstream và biểu đồ backlink độc quyền |
| **Bảo mật kỹ năng Agent** | Quét tĩnh và ghim chống giả mạo trước khi cài đặt | Trình quét doanh nghiệp (ví dụ: Snyk Agent Scan, SkillSpector) tích hợp bảng điều khiển chính sách |

---

## Cài đặt nhanh & Kết nối AI Agent

### 1. Cài đặt CLI

```bash
# Chạy ngay qua npx (Node.js >= 18) hoặc cài đặt toàn cục
npm install -g @priaansh-gupta/beast-search
bs install

# Hoặc cài từ crates.io (Rust 1.98+)
cargo install bs-cli
bs install

# Hoặc chạy container chỉ đọc tối giản
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Kết nối IDE lập trình AI

Chạy `bs install` (hoặc `bs install --dry-run`) để cấu hình các trình khách đã cài mà không ảnh hưởng đến máy chủ MCP khác. Gỡ cài đặt bất cứ lúc nào bằng `bs uninstall`.

| IDE / Agent | Thiết lập |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` sau đó `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (giao diện TUI chọn nhiều tương tác) |

### 3. Chọn chế độ MCP

```bash
bs mcp --mode lean                         # Mặc định: search + fetch (2 công cụ)
bs mcp --mode discover                     # Meta-router cho tất cả 43 công cụ (2 công cụ, -96.5% ký tự)
bs mcp --mode full --compact-schemas       # Nén toàn bộ 43 công cụ (-49.6% ký tự)
bs mcp --mode full                         # Danh mục đầy đủ 43 công cụ
bs mcp --mode custom --tools search,fetch,research,git
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

Mọi lỗi đều trả về phong bì tự phục hồi có cấu trúc (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) để cả người dùng lẫn AI agent khắc phục gọn gàng ở lần thử kế tiếp.

---

## Kiến trúc

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Kiến trúc workspace Rust 14 crate của Beast Search" width="100%" />
</p>

---

## Danh mục tính năng & Tài liệu

Mọi tính năng đều đi kèm **Tổng quan tiếp thị**, **Tài liệu kỹ thuật**, **Sơ đồ kiến trúc Mermaid** và ví dụ CLI/MCP sao chép dùng ngay trong **[`docs/README.md`](../../docs/README.md)** (`62` hướng dẫn):

| Danh mục | Hướng dẫn | Quy trình chính |
| :--- | :---: | :--- |
| **Web cốt lõi, Nghiên cứu & Cấu hình** | `12` | Tìm kiếm web, fetch ẩn danh, trích xuất Markdown, crawl & map site, DAG hàng loạt, công thức quy trình (`recipes/*.json`), nghiên cứu sâu, lớp phủ tùy chỉnh, SDK |
| **Lập trình viên, Bảo mật & Thiết kế** | `11` | Tài liệu trực tiếp, kiến trúc git, kiểm toán gói, bảo mật kỹ năng, Tra cứu danh tính, kiểm toán SEO/GEO/AEO, hệ thống thiết kế, UI, phông chữ, màu sắc, API & gói miễn phí |
| **Dữ liệu, Thương mại & Khám phá** | `30` | Mua sắm & mã giảm giá, khách hàng tiềm năng công khai (`prospects`), tra cứu pháp lý (`legal`), thu hồi & an toàn thực phẩm (`safety`), máy tính sự kiện (`events-calc`), việc làm, startup, nhà đầu tư, tài trợ, nhà tài trợ, đại học & học bổng, du lịch & thị thực, bài báo, sách, bằng sáng chế, tập dữ liệu, tin tức, cộng đồng, âm nhạc & SFX, truyền thông, bản đồ và mạng xã hội |
| **Tệp cục bộ, MCP & Vận hành** | `9` | Tình báo tệp chỉ đọc, theo dõi giá & thay đổi trang (`watch`), lịch sử phiên AI, chế độ máy chủ MCP, kỹ năng agent, trình cài đặt, benchmark, tự cập nhật, shell tương tác |

---

## SDK & Gói cài đặt

Nhúng Beast Search trực tiếp vào ứng dụng, agent hoặc pipeline CI của bạn — cùng một binary, client có kiểu dữ liệu chặt chẽ, không khóa nhà cung cấp:

| Hệ sinh thái | Gói | Phù hợp nhất cho |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.3.0"` ([hướng dẫn](../../docs/sdk.md)) | Builder có kiểu dữ liệu gốc, hook, webhook an toàn SSRF hoặc nhúng crate trực tiếp |
| **Python** | [`sdk/python/`](../../sdk/python/) (`beast-search`) | Pipeline AI, quy trình dữ liệu và cấu hình sidecar cục bộ tùy chọn |
| **TypeScript** | [`sdk/ts/`](../../sdk/ts/) (`@priaansh-gupta/beast-search-sdk`) | Dịch vụ Node.js, ứng dụng web và chuỗi công cụ agent (ESM & CJS) |
| **Go** | [`sdk/go/`](../../sdk/go/) | Dịch vụ backend gọn nhẹ bọc quanh CLI `bs` cục bộ |
| **npm CLI** | `@priaansh-gupta/beast-search` | Cài đặt tức thì với xác minh SHA-256 tự động (không cần Rust toolchain) |

---

## Bảo mật, Quyền riêng tư & Giấy phép

- **An toàn bộ nhớ & phụ thuộc:** `#![forbid(unsafe_code)]` trên toàn bộ 14 crate trong workspace và `bs-cli/src/main.rs` (`0` khối `unsafe {`); `cargo-audit` báo cáo **`0` CVE** (xem [`SECURITY.md`](../../SECURITY.md) cho lưu ý cảnh báo phụ thuộc bắc cầu ngừng bảo trì).
- **Bảo vệ SSRF & Ghim DNS:** Từ chối lược đồ không phải HTTP(S), thông tin đăng nhập, `localhost`, IPv4 & IPv6 riêng tư/loopback/link-local/CGNAT/ULA, NAT64 và 6to4; ghim IP đã xác minh và kiểm tra lại mọi chuyển hướng (`MAX_REDIRECTS = 5`).
- **Sandbox QuickJS-NG ngoại tuyến:** Heap `16 MiB`, stack `256 KiB`, ngắt `5s`; không có quyền truy cập hệ thống tệp, mạng, tiến trình hoặc biến môi trường.
- **Bảo vệ thị thực chính thức chống giả mạo:** `bs visas` giới hạn cổng thông tin ở các tên miền chính phủ đã xác minh và tránh ghi cứng mức phí cũ.
- **`bs local` chỉ đọc:** Đóng an toàn theo mặc định trong MCP trừ khi cấu hình rõ `allow_local_roots`; chặn `.git`, `.ssh`, `.env*` và các tệp thông tin đăng nhập.
- **BYOK tùy chọn chỉ cho mạng xã hội:** Bí mật được ẩn trong log `Debug`, mẫu `${...}` chưa thiết lập tự động quay về chế độ ẩn danh, và hồ sơ trình duyệt cá nhân không bao giờ bị đọc hay tự động hóa.
- **Giấy phép:** Phát hành theo **[`AGPL-3.0-only`](../../LICENSE)**. Có sẵn **Giấy phép kép thương mại (Commercial Dual License)** cho các tổ chức không thể áp dụng `AGPL-3.0-only` (xem [`CLA.md`](../../CLA.md)). Ghi công dữ liệu bên thứ ba `CC BY 4.0` nằm trong [`NOTICE`](../../NOTICE).

---

[Đóng góp](../../CONTRIBUTING.md) · [Quy tắc ứng xử](../../CODE_OF_CONDUCT.md) · [Chính sách bảo mật](../../SECURITY.md) · [Khả năng tiếp cận](../../ACCESSIBILITY.md) · [FAQ](../../FAQ.md) · [Nhật ký thay đổi](../../CHANGELOG.md) · [CLA](../../CLA.md) · [Chỉ mục LLM](../../llms.txt) · [Tài liệu tham khảo LLM đầy đủ](../../llms-full.txt)

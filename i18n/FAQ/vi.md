# Câu hỏi thường gặp về Beast Search (`bs`)

Tài liệu tham khảo trực tiếp, đi thẳng vào câu trả lời cho lập trình viên, đội ngũ và AI agent sử dụng Beast Search (`bs`) `v0.4.0`.

Quay lại: [README.md](../../README.md) · [Chỉ mục tài liệu](../../docs/README.md) · [Tính năng](../../FEATURES.md) · [Benchmark](../../BENCHMARKS.md) · [Cài đặt](../../INSTALLATION.md)

---

## 1. Cài đặt & Môi trường chạy

### Làm thế nào để cài đặt Beast Search (`bs`) bằng `npx`, `npm`, `cargo` hoặc Docker?

Chạy `npx @priaansh-gupta/beast-search` (Node.js 18+) để khởi chạy ngay và mở trình hướng dẫn tương tác `bs install`. Bạn cũng có thể cài toàn cục bằng `npm install -g @priaansh-gupta/beast-search`, biên dịch từ mã nguồn bằng `cargo install bs-cli` (Rust 1.98+), tải bản tĩnh từ GitHub Releases hoặc chạy `ghcr.io/priaansh-gupta/beast-search:latest`. Xem [INSTALLATION.md](../../INSTALLATION.md).

### `bs` có cần Python, Node.js, Deno, Docker hay Chromium khi chạy không?

Không. Tệp nhị phân `bs` đã biên dịch chạy độc lập mà không cần Python, Node.js, Deno, Docker hay Chromium headless. Công cụ dùng giả lập TLS BoringSSL và sandbox QuickJS-NG ngoại tuyến cô lập thay vì khởi động trình duyệt.

### Tệp nhị phân phát hành của `bs` lớn bao nhiêu và khởi động nóng nhanh cỡ nào?

Tệp `bs.exe` (`v0.4.0`) đã strip Fat-LTO nặng `27.774 MiB` (`29,123,072` byte) với trung vị khởi động nóng là `93.57 ms` (`bs --version`, 5 lần chạy nóng từ `86.45` đến `130.43 ms`).

### `bs install` tự động cấu hình những IDE lập trình AI và client MCP nào?

`bs install` phát hiện và cấu hình Google Antigravity, Claude Code, Claude Desktop, OpenAI Codex CLI, Cursor, OpenCode, VS Code Copilot, Gemini CLI, Windsurf, Cline và Zed.

### Làm sao xem trước thay đổi cấu hình IDE bằng `bs install --dry-run`?

Chạy `bs install --dry-run` (hoặc `bs install-mcp --dry-run`) để in chính xác các mục MCP sẽ được thêm hoặc cập nhật mà không ghi tệp.

### Làm sao gỡ cài đặt `bs` mà không ảnh hưởng đến máy chủ MCP khác?

Chạy `bs uninstall` (bí danh `bs uninstall-mcp`). Lệnh chỉ xóa mục `beast-search` trong tệp cấu hình của từng client và giữ nguyên các máy chủ MCP khác.

### Làm sao chạy container GHCR chỉ đọc tối giản cho `bs mcp`?

Chạy `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp`. Thêm `--mode discover` để khám phá dần toàn bộ 45 công cụ.

### Làm sao kiểm tra và cài bản cập nhật qua `bs update --check`?

Chạy `bs update --check` để xem thẻ phát hành và checksum mới nhất trên GitHub Releases mà không thay đổi tệp nhị phân. Chạy `bs update` để tải và thay thế bằng bản đã xác minh.

---

## 2. Cam kết không cần API key & BYOK tùy chọn

### Những lệnh Beast Search nào hoạt động hoàn toàn miễn phí không cần API key?

Tìm kiếm meta web cốt lõi, fetch ẩn danh, trích xuất, crawl, map, nghiên cứu sâu 4 giai đoạn, `Mua sắm & Mã giảm giá` (`bs shop`, `bs deals`), quét bảo mật kỹ năng, `jobs`, `Tra cứu danh tính` (`bs hunter`/`bs osint`), tài liệu lập trình, quét lỗ hổng gói, `Bài báo, Sách & Bằng sáng chế` (OA hợp pháp), tập dữ liệu, `Đại học & Học bổng`, `Du lịch, Thị thực & Bản đồ`, `Startup, Nhà đầu tư & Tài trợ`, `Sự kiện, Nhà cung cấp & Nhà tài trợ`, 258 nguồn tin tức, `Truyền thông, Âm nhạc & Âm thanh` không cần key, `Phông chữ & Màu sắc`, đặc tả thiết kế, kiểm toán `SEO`/`GEO`/`AEO`/`a11y` và tình báo tệp cục bộ chỉ đọc đều chạy không cần API key.

### Khi nào cần token BYOK tùy chọn?

Token BYOK không bao giờ bắt buộc cho tìm kiếm hoặc fetch cốt lõi. Chúng chỉ cần khi muốn truy cập xác thực sâu hơn trên các nền tảng mạng xã hội nghiêm ngặt (X, LinkedIn, Instagram, TikTok, Reddit OAuth) hoặc nhà cung cấp truyền thông thương mại tùy chọn (Unsplash, Pexels, Pixabay, Freesound, Tenor, Giphy, Sketchfab).

### Làm sao truyền khóa mạng xã hội và truyền thông tùy chọn một cách an toàn?

Cấu hình qua trường ẩn gốc của host (`mcpb/manifest.json` `user_config`, `.claude-plugin/plugin.json` `userConfig`, `.cursor-plugin/plugin.json` `variables`) hoặc biến môi trường cục bộ. Không bao giờ dán API key, cookie hoặc OTP vào khung chat AI.

### Điều gì xảy ra khi biến mẫu `${VAR}` tùy chọn chưa được thiết lập trong cấu hình MCP?

Chuỗi mẫu `${...}` chưa thiết lập được bỏ qua và Beast Search tự động quay về chế độ ẩn danh/không cần key.

### `bs` có che giấu bí mật và cookie trong log debug không?

Có. Mọi token, API key và giá trị cookie đều được đổi thành `[REDACTED]` trong log `Debug` và nhật ký chẩn đoán.

### `bs` có bao giờ đọc, sửa hay tự động hóa hồ sơ trình duyệt cá nhân không?

Không. Cookie phiên chỉ được bật khi bạn truyền rõ `--cookie-file` hoặc biến môi trường.

### Lớp phủ `sources/` tùy chỉnh và nhập OPML 2.0 hoạt động thế nào?

Beast Search hỗ trợ **14 lớp phủ `sources/` an toàn** để thêm nguồn cấp RSS, bảng việc làm và danh bạ nhà đầu tư/cộng đồng mà không cần biên dịch lại, cùng với nhập **OPML 2.0** trong `bs news`. Xem [docs/sources.md](../../docs/sources.md).

---

## 3. Chế độ MCP, Ngân sách ngữ cảnh & `ErrorEnvelope`

### Sự khác biệt giữa `lean`, `discover`, `full` và `custom` là gì?

- `--mode lean` *(mặc định)*: chỉ mở `search` và `fetch`.
- `--mode discover`: mở `search_tools` và `call_tool` làm meta-router động cho cả **45** công cụ.
- `--mode full`: mở trực tiếp toàn bộ **45** công cụ (thêm `--compact-schemas` để nén mô tả).
- `--mode custom --tools <list>`: chỉ mở đúng danh sách công cụ bạn chọn.

### Chế độ `discover` tiết kiệm bao nhiêu so với `full`?

`discover` dùng `2` công cụ, `1,022` ký tự RPC (`941` JSON công cụ, `~235` token) — giảm **`-96.3%`** so với `full` (`43` công cụ, `25,680` ký tự RPC, `~6,400` token). `lean` dùng `2` công cụ và `1,033` ký tự RPC (`~247` token).

### `discover` ngăn phình to công cụ ở Turn 0 như thế nào?

Thay vì chèn 43 schema JSON vào mỗi lời nhắc, `discover` chỉ quảng bá `search_tools` và `call_tool`. Agent tìm và gọi công cụ đúng lúc cần.

### Khi nào nên dùng `bs mcp --mode full --compact-schemas`?

Khi client khó gọi meta-router nhưng vẫn muốn hiện cả 45 công cụ với chi phí token giảm một nửa (`12,952` ký tự RPC, **`-49.7%`**).

### Làm sao chỉ bật một số công cụ với `--mode custom`?

Truyền `--mode custom --tools search,fetch,docs,pkg,research` trên CLI hoặc đặt `mcp_mode = "custom"` và `enabled_tools = [...]` trong `config.toml`.

### Làm sao chạy `bs mcp` qua Streamable HTTP có xác thực Bearer và kiểm tra `Host`/`Origin`?

Chạy `BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080`. Điểm cuối `/mcp` giới hạn body `1 MiB`, giới hạn tốc độ (`120` yêu cầu mỗi `60` giây/IP), kiểm tra DNS-rebinding `Host`/`Origin` và xác thực Bearer.

### Điều gì xảy ra khi phản hồi MCP vượt quá giới hạn ngữ cảnh?

Kết quả quá lớn được rút gọn tại chỗ và lưu vào tệp spill cục bộ (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`) kèm gợi ý `[Truncated — Full output saved: <path>]`.

### `ErrorEnvelope` là gì và agent tự phục hồi từ `isError: true` như thế nào?

Khi công cụ lỗi, `bs mcp` trả `isError: true` kèm `ErrorEnvelope` có cấu trúc để agent tự phục hồi chỉ trong một lượt thử lại.

### Các trường nào của `ErrorEnvelope` hướng dẫn thử lại tự động?

`code`, `message`, `retryable`, `did_you_mean`, `retry_example` và `hint`.

### `--text-only`, `--max-chars`, `--budget-tokens` và `--wrap-untrusted` tiết kiệm token thế nào?

Loại bỏ định dạng thừa, cắt ngắn an toàn theo UTF-8/khối mã và bọc văn bản bên ngoài trong thẻ ranh giới để chống prompt injection.

---

## 4. Tìm kiếm web & Fetch chống bot

### `bs search` kết hợp những công cụ tìm kiếm nào và RRF (`k=60`) xếp hạng ra sao?

Truy vấn song song DuckDuckGo (kèm dự phòng Lite), Bing, Yahoo, Startpage, Mojeek, Wikipedia và `BS_SEARXNG_URL` tùy chọn; sau đó khử trùng lặp, làm sạch trình theo dõi, lọc chặt `site:` và hợp nhất bằng Reciprocal Rank Fusion (`k=60`).

### Độ chính xác của `bs bench --search` là bao nhiêu?

Trong lần chạy `v0.4.0` đã xác minh, **`29 / 30` (`96.67%`)** truy vấn đạt yêu cầu với trung vị `0.7565 s`, p95 `1.3159 s`, RSS `20.57 MiB`.

### Có thể kết nối SearXNG tự lưu trữ qua `BS_SEARXNG_URL` không?

Có. Đặt `BS_SEARXNG_URL=http://127.0.0.1:8888` để đưa SearXNG vào quá trình hợp nhất meta-search.

### `bs fetch` xử lý vân tay TLS/HTTP2 không cần Chromium như thế nào?

Dùng hồ sơ khách TLS/HTTP2 BoringSSL (`--preset`) trực tiếp từ Rust để tránh tốn hàng trăm MiB RAM cho mỗi tab Chromium.

### Tỷ lệ vượt qua bảo vệ bot trong `bs bench --bots` là bao nhiêu?

**`44 / 61` (`72.13%`)** trang web đạt với trung vị `1.4579 s`, p95 `5.1848 s`, RSS `41.42 MiB`. Chi tiết: Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, In-house `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`.

### `bs fetch` giải Anubis PoW hoặc thử thách JS nhẹ ngoại tuyến ra sao?

Dùng bộ giải SHA-256 Proof-of-Work thuần Rust (`pow_challenge.rs`) và QuickJS-NG ngoại tuyến nhúng sẵn.

### Giới hạn bảo mật của sandbox QuickJS-NG ngoại tuyến là gì?

Heap `16 MiB`, stack `256 KiB`, thời gian chờ `5 s`, không có quyền truy cập hệ thống tệp, mạng hay tiến trình.

### `bs fetch --preset` trích xuất Markdown, văn bản hay tham chiếu `@eN` thế nào?

Đàm phán phản hồi Markdown, phân tích HTML thuần Rust siêu nhanh (`bs_5000`: TB `1.1084 ms`, nhanh hơn `34.0×` so với Python `37.70 ms`), hỗ trợ cắt tỉa bộ chọn CSS và xuất tham chiếu `@eN`.

### `bs crawl` (`redb` spill) và `bs map` tránh crawl vô tận ra sao?

`bs crawl` dùng `redb` disk spill, `AutoThrottle` và tuân thủ RFC 9309 `robots.txt`. `bs map` khám phá URL qua `/llms.txt`, `/robots.txt` và sitemap XML.

### Bảo vệ SSRF, ghim DNS và kiểm tra chuyển hướng hoạt động thế nào?

Chặn lược đồ ngoài HTTP(S), thông tin đăng nhập nhúng, `localhost`, IP riêng tư/loopback/link-local/CGNAT/ULA, NAT64, 6to4; ghim IP đã xác minh và kiểm tra lại mọi chuyển hướng (`MAX_REDIRECTS = 5`).

---

## 5. Nghiên cứu sâu & Bộ định tuyến 4 giai đoạn

### `bs research` chạy nghiên cứu sâu không cần LLM API như thế nào?

Bộ định tuyến 4 giai đoạn thuần Rust: (1) phân loại ý định & lập kế hoạch truy vấn, (2) tìm kiếm/fetch đa nguồn đồng thời, (3) khử trùng lặp, xếp hạng & mở rộng 2 bước, (4) tổng hợp bằng chứng kèm trích dẫn `[1]..[N]`.

### `ResearchIntent` và `FreshnessWindow` (`24h..5y`) là gì?

Điều chỉnh xếp hạng theo ý định truy vấn và áp dụng đường cong suy giảm thời gian từ `24h` đến `5y`.

### `score_with_confidence` kết hợp RRF, đối chiếu chéo và độ uy tín tên miền ra sao?

Kết hợp RRF (`k=60`), điểm thưởng xác nhận từ tên miền độc lập, độ liên quan từ vựng BM25F + `q-log` và điểm uy tín tên miền.

### `FallbackMeta` báo cáo gì khi bằng chứng ít hoặc mâu thuẫn?

Ghi rõ các phương án dự phòng đã chạy và vị trí độ tin cậy giảm.

### Mở rộng 2 bước tạo trích dẫn `[1]..[N]` thế nào?

Theo dõi các liên kết ngoài tín hiệu cao, xác minh đoạn văn hỗ trợ và phát hành trích dẫn đánh số ánh xạ trực tiếp về URL nguồn.

### Xử lý nguồn mâu thuẫn và URL trùng lặp ra sao?

Dùng MinHash khử trùng lặp, MMR đảm bảo đa dạng và đặt các tuyên bố mâu thuẫn cạnh nhau để kiểm chứng.

### Làm sao giới hạn kích thước kết quả bằng `--depth` và `--budget-tokens`?

Dùng `--depth <N>` để giới hạn độ sâu mở rộng và `--budget-tokens <N>` để rút gọn bản tóm tắt vừa cửa sổ ngữ cảnh.

### Khi nào dùng `bs search-batch` hoặc `bs batch` DAG thay vì `bs research`?

Dùng `bs search-batch` cho nhiều truy vấn độc lập song song; dùng `bs batch` cho tối đa `32` bước DAG phụ thuộc nhau qua `$prev.<id>`.

---

## 6. Sidecar AI cục bộ tùy chọn (`Thị giác, OCR & Embeddings`)

### Có trọng số mô hình nào được đóng gói sẵn trong binary `bs` không?

Không. Binary có **0 trọng số mô hình đi kèm** và không bắt buộc bất kỳ sidecar AI nào.

### Hook `local_ai` tùy chọn tắt mặc định như thế nào?

`local_ai.tier` mặc định là `off` trong `config.toml` và `schema/beast-v1.json`.

### Cách cấu hình `extract_model_path` hoặc `vision_model_path`?

Thiết lập trong cấu hình `local_ai` hoặc SDK builder khi bạn tự mang theo sidecar cục bộ tương thích.

### Cờ dự phòng `ocr_mobile` kích hoạt khi nào?

Khi trích xuất văn bản thuần Rust trả về rỗng trên PDF quét hoặc trang nhiều ảnh (mặc định tắt).

### Hook `compact_stt` tùy chọn chỉ chạy CPU hỗ trợ 7 ngôn ngữ nào?

`en`, `es`, `fr`, `de`, `it`, `pt` và `nl`.

### Sidecar cục bộ có cần binding C FFI trong binary Rust cốt lõi không?

Không. Cả 14 crate đều bật `#![forbid(unsafe_code)]`.

### `bs` có hoạt động 100% khi không cài sidecar AI không?

Có. Mọi quy trình cốt lõi và cả 45 công cụ MCP đều hoạt động hoàn chỉnh bằng Rust thuần.

---

## 7. Bảo mật kỹ năng & Ghim chuỗi cung ứng

### `bs skill-search` phát hiện tĩnh những mối đe dọa nào?

Prompt injection (`PI-001..003`), buôn lậu Unicode (`UNI-001..004`), đánh cắp bí mật (`EXFIL-001..003`), thực thi shell/eval nguy hiểm (`EXEC-001..005`), đầu độc công cụ MCP (`MCP-001..004`), typosquatting và vấn đề giấy phép SPDX (`SUP-001..003`).

### Phát hiện đầu độc công cụ MCP và prompt injection ẩn ra sao?

Quét `SKILL.md`, script, bình luận HTML ẩn và mô tả trong `mcp.json`, trả bằng chứng chính xác `file:line`.

### Có phát hiện buôn lậu Unicode (zero-width, bidi, homoglyph) không?

Có, qua các quy tắc `UNI-001..004`.

### Điểm rủi ro `0..=100` và phán quyết `Safe`/`Caution`/`DoNotInstall` hoạt động thế nào?

Tổng hợp trọng số các quy tắc vi phạm thành điểm xác định `0..=100` kèm 3 mức phán quyết.

### Làm sao chống rug pull kỹ năng bằng `--pin` và `--verify-pin`?

Chạy `bs skill-search <target> --pin skill.pin.json` để lưu ảnh chụp SHA-256, sau đó dùng `--verify-pin skill.pin.json` để phát hiện thay đổi.

### Giới hạn nào bảo vệ trước zip bomb và path traversal?

Giới hạn đọc `16 MiB` và từ chối `../`, đường dẫn tuyệt đối, ký tự ổ đĩa Windows và byte null.

### Có thể quét thư mục cục bộ, `.zip`, `mcp.json` và repo GitHub không?

Có. Truyền trực tiếp vào `bs skill-search <target>`.

### Có kiểm tra typosquatting và giấy phép SPDX không?

Có, qua quy tắc `SUP-001..003`. Xem [docs/skill-search.md](../../docs/skill-search.md).

---

## 8. Việc làm & Tình báo nghề nghiệp

### `bs jobs` truy vấn 533 nhà tuyển dụng trên 10 ATS API không cần key như thế nào?

Truy vấn song song các endpoint JSON công khai không yêu cầu xác thực trên Greenhouse, Lever, Ashby và các nền tảng ATS khác.

### Những nguồn việc làm từ xa và bảng tin khu vực nào được tích hợp?

Gồm 8 nguồn việc làm từ xa trực tiếp và 109 bảng việc làm khu vực/toàn cầu.

### Tìm kiếm LinkedIn Guest Jobs không cookie hoạt động thế nào?

Truy vấn ẩn danh endpoint công khai Guest Jobs của LinkedIn mà không cần cookie hay tài khoản.

### Có hỗ trợ khớp CV và theo dõi thay đổi giữa các lần chạy không?

Có. Truyền tệp CV cục bộ để chấm điểm độ phù hợp và so sánh các bản chụp đã lưu.

### Điểm xác thực tin tuyển dụng được tính ra sao?

Dựa trên nguồn gốc ATS, độ khớp tên miền nhà tuyển dụng, tín hiệu đăng lại và độ mới.

### Có thể lọc theo làm việc từ xa, vai trò hoặc quốc gia không?

Có.

### Làm sao thêm bảng việc làm tùy chỉnh qua `sources/`?

Thêm tệp JSON/TOML vào thư mục `sources/`. Xem [docs/jobs.md](../../docs/jobs.md).

---

## 9. `Tra cứu danh tính` (`bs hunter` / `bs osint`) & Trinh sát tên miền

### `bs hunter` (`bs osint`) khác gì Sherlock, Maigret và Findomain?

Hợp nhất dò tên người dùng, khám phá tên miền phụ thụ động, nhận diện công nghệ, RDAP và kiểm tra IOC vào một binary Rust duy nhất không cần key.

### Có bao nhiêu chữ ký handle và vân tay Wappalyzer được tích hợp?

**480 chữ ký handle** và **60 vân tay công nghệ tương thích Wappalyzer**.

### Nguồn Certificate Transparency thụ động nào được dùng?

Truy vấn các nhật ký CT công khai thụ động mà không quét chủ động hạ tầng mục tiêu.

### Giảm dương tính giả bằng lọc soft-404 và băm favicon như thế nào?

Kiểm tra chữ ký nội dung chống mẫu soft-404 và tính hash favicon thay vì chỉ tin HTTP 200.

### Có hỗ trợ IANA RDAP và chấm điểm domain pivot không?

Có.

### Chế độ TweetFeed v1 IOC là gì?

Lấy chỉ số đe dọa công khai (IP, domain, URL, hash) từ TweetFeed v1 không cần API key.

### `bs hunter` có thụ động/chỉ đọc và bảo vệ SSRF không?

Có.

### Làm sao chạy chế độ JSON cho CI/SOC?

Thêm `--json` vào `bs hunter <target>`. Xem [docs/hunter.md](../../docs/hunter.md).

---

## 10. `Đại học & Học bổng`, `Du lịch, Thị thực & Bản đồ` và `Bài báo, Sách & Bằng sáng chế`

### `bs academia` có những lệnh con nào?

`uni`, `scholarships`, `tests`, `exchanges` và `visa`. Xem [docs/academia.md](../../docs/academia.md).

### Làm sao so sánh đại học bằng `bs academia uni`?

Chạy `bs academia uni --compare` để xem bảng so sánh kèm phân loại công lập/tư thục từ Wikidata.

### Có thể xuất hạn nộp học bổng ra tệp lịch `.ics` không?

Có.

### `bs academia visa` bao gồm bao nhiêu cổng thị thực sinh viên chính thức?

**10 cổng thông tin thị thực sinh viên chính thức của chính phủ**, bao gồm API JSON trực tiếp của GOV.UK.

### `bs visas --country <ISO2>` bao phủ 15 cổng chính thức và 8 loại thị thực ra sao?

Định tuyến trực tiếp đến **15 cổng di trú chính thức** trên **8 loại thị thực**. Xem [docs/visas.md](../../docs/visas.md).

### Cơ chế chống giả mạo tên miền chính thức bảo vệ `bs visas` như thế nào?

Mọi URL trả về đều được kiểm tra qua danh sách trắng hậu tố tên miền chính phủ.

### `bs papers` có hỗ trợ `--extract` và `--download` OA hợp pháp không?

Có, chỉ cho PDF/preprint truy cập mở hợp pháp và không bao giờ vượt tường thu phí.

### `bs books` dùng những thư viện công cộng và OA hợp pháp nào?

Open Library, Internet Archive, DOAB, OpenStax/LibreTexts, Gutendex và Google Books (`free-ebooks`). Xem [docs/books.md](../../docs/books.md).

### `bs maps --preset` dùng nhà cung cấp nào?

OpenStreetMap Nominatim và Overpass (không cần key) cùng tùy chọn URL Google Maps. Xem [docs/maps.md](../../docs/maps.md).

---

## 11. `Startup, Nhà đầu tư & Tài trợ` & Nhà tài trợ

### `bs startups --mode` hỗ trợ những chế độ nào?

`launches`, `funding`, `funded`, `launch`, `sponsors` và `investors`. Xem [docs/startups.md](../../docs/startups.md).

### `bs investors` truy vấn SEC EDGAR Form D/C và Form ADV không cần key ra sao?

Truy vấn trực tiếp hồ sơ công khai SEC EDGAR và liên kết IARD/SEC AdviserInfo `Form ADV`. Xem [docs/investors.md](../../docs/investors.md).

### Giới hạn tốc độ và User-Agent cho SEC EDGAR là gì?

Giới hạn `110 ms` giữa các yêu cầu kèm header `User-Agent` tuân thủ quy định của SEC.

### Những danh bạ nhà đầu tư mở nào được lập chỉ mục?

OpenVC, Colaeb, FindFunding.vc, FishTank, NFX Signal và lớp phủ `investors`.

### `bs sponsors` tìm nhà tài trợ bằng cách nào?

Kết hợp OpenCollective GraphQL v2, GitHub Sponsors HTML công khai, JSON-LD sự kiện và ProPublica Nonprofit Explorer v2 (Form 990). Xem [docs/sponsors.md](../../docs/sponsors.md).

### Danh mục credit startup và tài trợ nằm ở đâu (`bs free`)?

Trong `bs free` với `--stack` và `--compare`. Xem [docs/free.md](../../docs/free.md).

### `bs shop` xử lý tra cứu sản phẩm, mã vạch, tỷ giá và liên kết so sánh chuyến đi ra sao?

Truy vấn Open Food/Products/Beauty/Pet Food Facts, Open Prices, Wikidata `wdt:P3962`, quy đổi tỷ giá qua Frankfurter FX (`24h` TTL). Xem [docs/shop.md](../../docs/shop.md).

### `bs deals` tìm ưu đãi và chặn trang coupon SEO rác như thế nào?

Truy vấn CheapShark, OzBargain/DealNews RSS, URL khuyến mãi chính chủ và Reddit; chặn tên miền rác qua `BLOCKED_COUPON_FARM_DOMAINS`. Xem [docs/deals.md](../../docs/deals.md).

### Tập dữ liệu `CC BY 4.0` nào hỗ trợ `bs free` và `bs startups --mode launch`?

`curated startup credits catalog` và `curated launch directory catalog`. Xem [NOTICE](../../NOTICE).

### `bs free --stack` đề xuất stack khởi đầu 0 đồng như thế nào?

Chọn các nhà cung cấp miễn phí bổ trợ nhau cho hosting, cơ sở dữ liệu, auth, lưu trữ, email và giám sát.

---

## 12. Tin tức, `Truyền thông, Âm nhạc & Âm thanh` & `Sự kiện & Cộng đồng`

### `bs news` có sẵn bao nhiêu nguồn RSS/Atom và quốc gia?

**258** nguồn RSS/Atom đã xác minh trên **32 quốc gia** cùng các chủ đề toàn cầu, Hacker News, Lobsters, Product Hunt và Dev.to.

### `bs news` có hỗ trợ nhập OPML 2.0 và lịch kinh tế Forex Factory không?

Có. Xem [docs/news.md](../../docs/news.md).

### `bs media` tìm nguồn ảnh, âm thanh, video, GIF, 3D và icon không cần key ra sao?

Wikimedia Commons, Openverse, NASA Library, Internet Archive, Met Museum CC0, Art Institute of Chicago IIIF, Iconify (200k+ SVG) và Poly Haven CC0.

### `bs music` hỗ trợ gì?

MusicBrainz, Cover Art Archive, ListenBrainz, LRCLIB (lời bài hát), Radio Browser, Wikidata và Openverse Audio. Xem [docs/music.md](../../docs/music.md).

### `bs music --kind sfx` xử lý cảnh báo giấy phép như BBC RemArc ra sao?

Hiển thị rõ cảnh báo phi thương mại/giới hạn để tránh dùng nhầm trong sản phẩm thương mại.

### `bs communities` khám phá những nền tảng nào mà không vượt Turnstile?

`Reddit & Discord`, Threads, WhatsApp Channels, Facebook Groups, `X & Threads`, Lemmy, Matrix, Slack và diễn đàn web. Xem [docs/communities.md](../../docs/communities.md).

### `bs doomscroll` và `bs intent` đo xu hướng và `DemandSummary` thế nào?

Tổng hợp tín hiệu xu hướng từ Reddit, Tin tức, YouTube, GitHub, X và trích xuất các vấn đề lặp lại kèm `DemandSummary`.

### `bs youtube --list-tracks` lấy phụ đề đa ngôn ngữ không cần tải video ra sao?

Liệt kê tức thì toàn bộ track phụ đề công khai mà không tải tệp video.

### `bs reddit` dùng nguồn không cần key nào và khi nào cần OAuth?

Dùng PullPush và Arctic Shift; truy vấn nghiêm ngặt có thể trả cảnh báo `auth_required` nếu thiếu OAuth.

---

## 13. Mạng xã hội & Quyền riêng tư BYOK

### Những lệnh mạng xã hội nào chạy công khai không cần đăng nhập?

`bs x`, `bs linkedin`, `bs insta`, `bs facebook` và `bs tiktok`.

### Vì sao tường đăng nhập nghiêm ngặt trả về kết quả một phần ở chế độ ẩn danh?

Để hiển thị trung thực dữ liệu công khai có sẵn kèm cảnh báo rõ ràng thay vì im lặng hoặc vượt xác thực.

### `--cookie-file` và `--cdp-url` hoạt động thế nào mà không đụng hồ sơ cá nhân?

Chỉ dùng tệp cookie bạn tự xuất hoặc trình duyệt bạn đang tự điều khiển.

### Vì sao TikTok bị gắn cờ chặn ISP tại Ấn Độ và dự phòng hoạt động ra sao?

Do chặn cấp ISP/pháp lý tại Ấn Độ; `bs tiktok` báo trung thực và chuyển sang đoạn trích tìm kiếm công khai theo tên miền.

### `bs x` dùng dự phòng FxTwitter và syndication embed như thế nào?

Khi trang X ẩn danh yêu cầu đăng nhập, `bs x` quay về FxTwitter và endpoint nhúng công khai. Xem [docs/x.md](../../docs/x.md).

### Truy vấn `site:` xác thực tên miền ngăn kết quả giả mạo ra sao?

Khớp chặt tên miền chính thức (`x.com`, `linkedin.com`, `instagram.com`, `facebook.com`, `tiktok.com`).

### Các trường cấu hình ẩn gốc của host bảo vệ token thế nào?

Lưu trữ an toàn bên ngoài lịch sử prompt và kho mã nguồn.

---

## 14. `Tình báo Git`, Tài liệu, Gói, Thiết kế, `Phông chữ & Màu sắc` & Kiểm toán

### `bs git --arch` xuất ra gì với bản đồ Personalized PageRank 4 lớp?

Bản đồ ký hiệu 4 lớp (`alpha=0.85`, `25` vòng lặp) gọn trong `--budget-tokens`.

### `bs git --advise` gồm những gì trong ADR, ước tính dung lượng và Mermaid?

Phân tích đánh đổi lưu trữ/API/cache/queue, CAP/PACELC, chế độ lỗi, dung lượng QPS/lưu trữ/egress và ADR 1 trang kèm sơ đồ Mermaid. Xem [docs/git.md](../../docs/git.md).

### `bs git` hỗ trợ nền tảng git nào ngoài GitHub?

GitLab, Codeberg/Gitea và kho mã cục bộ.

### `bs docs --llms`, `--diff` và `--stackoverflow` hoạt động thế nào?

Tải `/llms-full.txt`/`/llms.txt`, so sánh tài liệu giữa hai phiên bản và tìm kiếm Stack Exchange không cần key. Xem [docs/docs.md](../../docs/docs.md).

### `bs pkg --upgrade-plan` kiểm tra những hệ sinh thái nào?

**12 registry** và **9 họ manifest/lockfile**, kèm OSV, phân loại semver, SPDX, typosquatting và SBOM. Xem [docs/pkg.md](../../docs/pkg.md).

### `bs design --lint`, `--export dtcg|css|tailwind` và `--breakpoints` làm gì?

Trích xuất, kiểm tra `DESIGN.md` và xuất token sang W3C DTCG JSON, CSS variables hoặc Tailwind v4. Xem [docs/design.md](../../docs/design.md).

### `bs ui` có bao nhiêu thư viện UI, theme và framework CRO?

**156 thư viện UI** (`782` mục), **50 theme** và **23 framework CRO** tra cứu cục bộ. Xem [docs/ui.md](../../docs/ui.md).

### `bs fonts --fontsource` có bao nhiêu phông chữ?

**113 phông chữ tuyển chọn** và hơn **`1,700+`** phông chữ Fontsource (cache 24 giờ). Xem [docs/fonts.md](../../docs/fonts.md).

### `bs colors --from-image` trích xuất bảng màu PNG an toàn thế nào?

Dùng bộ giải mã PNG thuần Rust có **bảo vệ inflate `32 MiB`** chống bom giải nén.

### `bs colors --combos` (WCAG/APCA) và `--shadcn` hoạt động ra sao?

Kiểm tra tương phản WCAG 2.1/APCA và xuất biến CSS `shadcn/ui` dùng ngay. Xem [docs/colors.md](../../docs/colors.md).

### `bs audit --keywords` khám phá từ khóa 4 tín hiệu không cần API trả phí thế nào?

Kết hợp tự động hoàn thành công khai, phân loại câu hỏi, phân cụm SERP, lượt xem Wikimedia REST và báo cáo khoảng trống H1–H3.

### `bs audit --a11y` và 125+ quy tắc SEO/GEO/AEO kiểm tra những gì?

125+ quy tắc SEO, PageRank `redb`, `/llms.txt`, AI bot, JSON-LD, CRO và kiểm tra HTML tĩnh về khả năng tiếp cận. Xem [docs/audit.md](../../docs/audit.md).

---

## 15. Tình báo tệp cục bộ & Tìm kiếm phiên AI

### `bs local` (`bs find`) có chỉ đọc và đóng an toàn mặc định trong MCP không?

Có, **100% chỉ đọc**; mặc định `features.local.enabled = false` và `allow_local_roots` rỗng.

### Làm sao bật `allow_local_roots` an toàn trong `config.toml`?

Chạy `bs config set allow_local_roots "/path/to/repo"` và `bs config set features.local.enabled true`, hoặc truyền `--allow-local-root <PATH>` cho từng lệnh.

### Những đường dẫn nhạy cảm nào bị chặn trong `bs local`?

`.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure`, `.netrc`, `.npmrc`, `.pypirc`, `.htpasswd`, `.env*`, `credentials*`, `secrets.json`/`.yaml`/`.yml`, khóa riêng SSH, `authorized_keys`, `known_hosts` và các tệp `.pem`/`.key`/`.p12`/`.pfx`/`.kdbx`.

### `bs local --props` kiểm tra gì?

Dấu thời gian ISO-8601 UTC, cờ tệp, SHA-256 dạng luồng (`64 MiB`), xem trước UTF-8 `2 KiB` và phát hiện giả mạo MIME theo magic byte.

### Có thể kiểm tra tệp nén, tìm tệp trùng và quét mọi ổ đĩa không?

Có, hoàn toàn chỉ đọc: `--list-archive <PATH>`, `--duplicates` và `--all-drives`.

### `bs local --scan` chạy gì?

Quét mối đe dọa theo chữ ký/heuristic thuần Rust với quy tắc giống YARA và trạng thái git.

### `bs local --sessions` tìm kiếm trong 9 công cụ lập trình AI nào?

Claude Code, Claude Desktop, OpenAI Codex, Cursor, Antigravity, Pi, Prime Agent, Google AI Studio và Gemini CLI. Xem [docs/local.md](../../docs/local.md).

---

## 16. Giấy phép, SDK & Khắc phục sự cố

### Beast Search dùng giấy phép nào và xin giấy phép kép thương mại ra sao?

**`AGPL-3.0-only`** ([LICENSE](../../LICENSE)). Tổ chức không thể áp dụng có thể yêu cầu **Giấy phép kép thương mại** (xem [CLA.md](../../CLA.md)).

### Những ghi công `CC BY 4.0` nào có trong `NOTICE` và `CLA.md`?

[NOTICE](../../NOTICE) ghi nhận `curated startup credits catalog` và `curated launch directory catalog`.

### Những SDK nào đi kèm `bs`?

- **Rust:** `crates/bs-sdk`
- **Python:** `sdk/python/` (`beast-search`)
- **TypeScript:** `sdk/ts/` (`@priaansh-gupta/beast-search-sdk`)
- **Go:** `sdk/go/`

### Cả 14 crate Rust đều có `#![forbid(unsafe_code)]` với 0 khối `unsafe`?

Có, cùng `918` test đạt / `0` lỗi / `0` bỏ qua và `0` CVE (`cargo-audit`).

### Vì sao `bs search` đôi khi hiện `cooldown (CAPTCHA)` hoặc `HTTP 429`?

Công cụ tìm kiếm giới hạn tạm thời truy vấn tự động; Beast Search tự động tránh các nguồn đang nghỉ và dùng các nguồn khỏe mạnh còn lại.

### Làm sao xử lý cảnh báo `auth_required` trên Reddit hoặc nguồn truyền thông tùy chọn?

Dùng nguồn mặc định không cần key hoặc cung cấp token BYOK tùy chọn.

### Vì sao một số trang chống bot mạnh (Imperva, Fastly) vẫn thất bại trong `bs fetch`?

Beast Search chủ động từ chối giải CAPTCHA tương tác hoặc vượt rào mạnh. Với trang bạn sở hữu/được phép, dùng `--cdp-url` hoặc API chính thức.

### Làm sao dùng `bs bench --smoke` hoặc `bs config show` để chẩn đoán?

Chạy `bs config show` để xem cấu hình đang hoạt động và `bs bench --smoke` để kiểm tra sức khỏe khởi động.

### Làm sao chạy CI ngoại tuyến hoặc qua proxy?

Dùng `--json` với các lệnh cục bộ và cấu hình biến môi trường `HTTP_PROXY`/`HTTPS_PROXY`.

---

## 17. So sánh (Tổng quan mã nguồn mở khách quan)

### So với Firecrawl?

Firecrawl cung cấp cloud API và Docker stack tính phí theo credit. Beast Search chạy cục bộ trong một binary Rust `27.774 MiB` (`AGPL-3.0-only`) không cần API key, Docker hay phí theo trang.

### So với Tavily?

Tavily là search API lưu trữ có key và tính phí theo mức dùng. Beast Search chạy meta-search RRF (`k=60`) và nghiên cứu 4 giai đoạn có trích dẫn ngay cục bộ.

### So với Exa?

Exa cung cấp API tìm kiếm ngữ nghĩa có key. Beast Search tập trung vào tìm kiếm cục bộ không cần key và định tuyến MCP siêu gọn (`discover`: `2` công cụ, `1,022` ký tự RPC, `-96.3%`).

### So với Perplexity Deep Research?

Perplexity dùng LLM lưu trữ và truy xuất đám mây. Beast Search chạy bộ định tuyến nghiên cứu 4 giai đoạn thuần Rust cục bộ không tốn chi phí LLM.

### So với Crawl4AI hay Playwright?

Crawl4AI/Playwright cần Python/Node và Chromium headless. Beast Search dùng giả lập TLS BoringSSL và QuickJS-NG với chỉ `41.42 MiB` RSS trong benchmark 61 trang.

### So với SearXNG tự lưu trữ?

SearXNG thường triển khai qua Docker/Python. Beast Search là một binary tĩnh duy nhất và vẫn hỗ trợ kết nối SearXNG qua `BS_SEARXNG_URL`.

### So với Sherlock, Maigret và Findomain?

`bs hunter` gói gọn `480` chữ ký handle, `60` vân tay Wappalyzer, CT thụ động, IANA RDAP và TweetFeed IOC trong cùng một binary `bs`.

### So với DataForSEO hay Ahrefs?

`bs audit --keywords` không thay thế chỉ mục backlink trả phí mà cung cấp khám phá từ khóa 4 tín hiệu miễn phí và phân tích khoảng trống H1–H3.

### So với Snyk Agent Scan, SkillSpector hay mcp-scanner?

`bs skill-search` tích hợp sẵn kiểm tra tĩnh không thực thi, điểm rủi ro `0..=100`, bằng chứng `file:line` và xác minh SHA-256 `--pin` / `--verify-pin`.

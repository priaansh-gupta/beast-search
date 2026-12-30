# Beast Search (`bs`) v0.5.0: Câu hỏi thường gặp (FAQ)

Tài liệu tham khảo toàn diện bao gồm tất cả 500 câu hỏi thường gặp cho Beast Search (`bs`) `v0.5.0` (`14` crate pure safe-Rust, `53` action MCP `bs_run` chỉ đọc, MSRV `1.101`, `AGPL-3.0-only`).

---

## 1. Cốt lõi & Không cần API key

### Beast Search (`bs`) là gì trong một đoạn văn?

Beast Search (`bs`) là công cụ dòng lệnh pure safe-Rust, máy chủ MCP 1 công cụ (`bs_run`) và SDK 4 ngôn ngữ phục vụ tìm kiếm web, fetch ẩn danh, trích xuất có cấu trúc, nghiên cứu, thị trường, kiểm tra bảo mật và tình báo tệp cục bộ. Phiên bản `0.5.0` biên dịch thành một tệp nhị phân độc lập duy nhất trên MSRV `1.101` (`AGPL-3.0-only`) với không API key bắt buộc, không phụ thuộc runtime Node.js/Python/Docker và không yêu cầu trình duyệt headless.

### Tại sao Beast Search áp dụng nguyên tắc không cần API key bắt buộc?

API key bắt buộc tạo ra rào cản đăng ký, nỗi lo thanh toán theo từng lượt và rủi ro quản lý bí mật trong các AI coding agent. Bằng cách dựa vào các endpoint công khai trực tiếp, gói dữ liệu mở tuyển chọn, bộ phân tích pure-Rust và dự phòng tìm kiếm đa công cụ, `bs` hoạt động ngay sau khi cài đặt. Chỉ các thao tác đọc mạng xã hội tùy chọn trên nền tảng có cổng đăng nhập mới cần phiên tài khoản phụ thủ công qua `bs auth`.

### Beast Search có yêu cầu Python, Node.js, Deno, Docker hay Chromium không?

Không. Tệp nhị phân `bs` chạy gốc trên Windows, macOS và Linux mà không cần bất kỳ runtime kịch bản, container engine hay trình duyệt bên ngoài nào. Các trình khởi chạy ngôn ngữ như `npx @priaansh-gupta/beast-search` hoặc `uvx --from beast-search-cli bs` chỉ tải về và xác minh SHA-256 tệp nhị phân Rust dựng sẵn trước khi thực thi.

### Workspace Beast Search `v0.5.0` gồm bao nhiêu crate?

Workspace bao gồm **14** crate thư viện và binary pure safe-Rust (`bs-core`, `bs-extract`, `bs-challenge`, `bs-search`, `bs-crawl`, `bs-mcp`, `bs-cli`, `bs-social`, `bs-dev`, `bs-local`, `bs-jobs`, `bs-research`, `bs-osint` và `bs-sdk`). Crate `bs-news` cũ tách rời đã được gộp vào `bs-social::news` để nguồn cấp tin tức, phân tích RSS/Atom và tín hiệu mạng xã hội dùng chung một lớp mạng và an toàn nhất quán.

### `#![forbid(unsafe_code)]` trên toàn workspace có ý nghĩa gì?

Mọi tệp gốc crate thư viện và `bs-cli/src/main.rs` đều áp đặt `#![forbid(unsafe_code)]` cùng lint workspace `unsafe_code = "forbid"` trong `Cargo.toml`. Đảm bảo do trình biên dịch thực thi này ngăn chặn giải tham chiếu con trỏ thô, lỗi aliasing bộ nhớ thủ công và các khối FFI tùy tiện trong mã nguồn của Beast Search.

### `bs` `v0.5.0` yêu cầu phiên bản và edition Rust nào?

Beast Search `v0.5.0` sử dụng Rust Edition `2024` và đặt `rust-version = "1.101"` (đã xác minh trên `rustc 1.101.0`). Dự án tận dụng các tính năng hiện đại của Rust `1.101` như `trim-paths = "object"` trong bản dựng release, gợi ý `#[optimize(size)]` và `#[optimize(speed)]`, định dạng `Debug` ẩn bí mật qua `field_with`, `String::into_chars` và `Vec::try_remove`.

### `trim-paths = "object"` trong cấu hình release là gì?

Thiết lập `trim-paths = "object"` trong `[profile.release]` hướng dẫn Cargo và `rustc` loại bỏ các đường dẫn hệ thống tệp tuyệt đối cục bộ khỏi tệp object release đã biên dịch và thông báo panic. Điều này cải thiện khả năng tái tạo bản dựng và tránh rò rỉ tên người dùng hoặc thư mục workspace của nhà phát triển bên trong binary `bs` được phân phối.

### Beast Search có thêm bất kỳ phụ thuộc C FFI bắt buộc mới nào không?

Không. Các crate pure-Rust đảm nhiệm những hệ thống con chính của `v0.5.0`: `ruzstd` để giải nén gói, `chacha20poly1305` và `getrandom` cho lưu trữ xác thực AEAD, `ed25519-dalek` để xác minh chữ ký manifest, `hmac` và `sha2` để băm, `quick-xml` cho XML/OPML dạng luồng, `feed-rs` cho nguồn cấp, `grep-searcher`/`grep-regex` cho tìm kiếm cục bộ, `jaq-core` để cắt lát JSON, `dom_smoothie` cho tinh gọn khả năng đọc và `serde-sarif` cho báo cáo SARIF. Chỉ có ba chuỗi `zstd-sys` bắc cầu có sẵn từ trước được ghi nhận trong `deny.toml` còn lại trong đồ thị phụ thuộc.

### `static-embed` hoạt động như thế nào mà không gọi API đám mây?

Khi được cài đặt, `bs` hỗ trợ tài nguyên lập chỉ mục ngữ nghĩa cục bộ đóng gói tùy chỉnh (`static-embed`, khoảng `29 MiB` lưu cache trên đĩa và `~3.7 MiB` nén trong bộ nhớ, xác minh toàn vẹn qua SHA-256). Tài nguyên này chạy hoàn toàn trên CPU cục bộ của bạn mà không phát sinh yêu cầu embedding ra ngoài, đồng thời tự động chuyển về chấm điểm tất định khi chạy ngoại tuyến hoặc chưa có tệp cache.

### `compact-extract` xử lý trích xuất có cấu trúc như thế nào?

`compact-extract` chạy các trình phân tích tất định pure-Rust tốc độ cao, bao gồm `JSON-LD`, hydration blobs, bảng HTML, mật độ văn bản DOM và bộ trích xuất PDF/markup, mà không tải xuống mô hình trích xuất nơ-ron. Bạn nhận được độ trễ ổn định, đầu ra có thể tái tạo và khả năng chạy ngoại tuyến sạch sẽ mà không phải mang hàng trăm megabyte trọng số mô hình lên đĩa.

### 10 gói dữ liệu Tier-A `ruzstd` là gì?

Gói Tier-A là các tập dữ liệu tham chiếu có giấy phép dễ dãi (`CC0-1.0`, `Unlicense` hoặc `US-Gov-PD`) được nén bằng `ruzstd` pure-Rust và xác minh theo ghim SHA-256 trong `sources/pack_manifest.toml`. Tổng cộng chúng chỉ chiếm `636,640` byte sau khi nén, thấp hơn nhiều so với giới hạn nghiêm ngặt `15 MiB` (`15,728,640` byte), và nạp an toàn khi ngoại tuyến kèm giới hạn chống bom giải nén.

### Gói dữ liệu runtime Tier-B khác gói Tier-A như thế nào?

Gói Tier-B chứa các danh mục cộng đồng lớn hơn hoặc có giấy phép khác (như quy tắc làm sạch URL lúc chạy, slug ATS mở rộng hoặc danh sách quy tắc tên người dùng OSINT) không được đóng gói bên trong binary cốt lõi. Thay vào đó, `bs sources sync` tải chúng theo yêu cầu qua HTTPS với bảo vệ SSRF `PinnedResolver`, xác minh SHA-256 và dự phòng `--offline` sạch sẽ khi không khả dụng.

### Lớp phủ (overlay) và nguồn tùy chỉnh BYO trong Beast Search là gì?

Lớp phủ là các tệp cấu hình TOML khai báo nằm trong `sources/` (ví dụ: `finance.toml`, `legal.toml`, `safety.toml`, `leads.toml`, `markets.toml`, `trade.toml`, `ats.toml`, `feeds.toml`, `threat_feeds.toml`, `privacy_grades.toml` và `startup-directories.toml`) mô tả các endpoint công khai và gợi ý phân tích cú pháp. Bạn cũng có thể tự thêm nguồn tùy chỉnh (BYO custom sources) với thông tin xác thực tùy chọn lưu qua `bs auth` dưới `source:<id>`, mở rộng lệnh mà không cần gán cứng URL hay làm lộ bí mật.

### Tại sao sử dụng `AGENTS.md` thay vì tệp hướng dẫn riêng cho từng trình chủ?

Beast Search giữ tính độc lập công cụ để hoạt động đồng nhất trên toàn bộ 12 máy chủ MCP được hỗ trợ (`antigravity`, `claude`, `claude-code`, `claude-desktop`, `cursor`, `codex`, `gemini`, `vscode`, `windsurf`, `cline`, `zed` và `opencode`). Đặt hướng dẫn chuẩn cho agent trong `AGENTS.md` và `rules/beast-search.md` tránh phải duy trì nhiều tệp quy tắc lệch nhau theo từng IDE.

### Có bao nhiêu công thức quy trình (recipe) đi kèm trong `recipes/`?

Mười preset quy trình JSON sẵn dùng đi kèm trong `recipes/`: `consumer-vet-company.json`, `event-planner.json`, `expat-city-brief.json`, `founder-launch-scan.json`, `last30days-pulse.json`, `paper-code-audit.json`, `parent-recall-check.json`, `security-advisory-brief.json`, `storm-brief.json` và `travel-brief.json`. Mỗi preset xâu chuỗi các bước `bs` thực tế thành một bản tóm tắt nhiều bước lặp lại được mà bạn có thể tùy chỉnh hoặc kiểm tra.

### Có bao nhiêu hướng dẫn bên trong `docs/`?

Kho mã cung cấp **68** hướng dẫn Markdown được lập chỉ mục từ [docs/README.md](../../docs/README.md). Các tài liệu bao phủ tìm kiếm và fetch web cốt lõi, công cụ lập trình/bảo mật/thiết kế, quy trình dữ liệu/thị trường/thương mại/khám phá, tìm kiếm tệp cục bộ, hướng dẫn sử dụng MCP `bs_run` 1 công cụ, `auth`, `analytics`, `hooks`, `runtime`, `monitoring` và cả 4 SDK.

### Có bao nhiêu bài kiểm thử tự động xác minh `v0.5.0`?

Beast Search `v0.5.0` được xác minh bởi **5,099** kiểm thử Rust (cộng thêm **53** kiểm thử doc) và **71** kiểm thử SDK Go/Python/TypeScript, tổng cộng **5,170** kiểm thử tự động với `0` lỗi và `0` bài bị bỏ qua. Phạm vi bao gồm kiểm thử đơn vị, ma trận hợp đồng `bs_run` 53 action, kiểm tra CLI `assert_cmd`, giả lập lỗi HTTP `wiremock`, kiểm thử thuộc tính `proptest` và ảnh chụp chuẩn `insta`.

### Cách nhanh nhất để xác minh bản cài `bs` hoạt động ngoại tuyến là gì?

Chạy `bs --version` rồi tiếp theo là `bs status --json`. Cả hai lệnh đều vận hành hoàn toàn ngoại tuyến mà không gọi mạng, trả về phiên bản binary đã biên dịch, đường dẫn dữ liệu/cache chuẩn, trạng thái tài nguyên runtime đang hoạt động, tình trạng gói và trạng thái kho `redb` dưới dạng JSON sạch.

### `bs` hoạt động ra sao khi đặt `BS_OFFLINE=1`?

Thiết lập `BS_OFFLINE=1` báo cho Beast Search và trình tải runtime bỏ qua mọi thao tác tải xuống ra ngoài và kiểm tra cập nhật từ xa. Các action chạy ngoại tuyến, như `status`, `help`, `local`, `git`, `fonts`, `colors`, `apis`, `free`, lint `design` và đọc `PageCache` đã lưu, vẫn tiếp tục hoạt động bình thường trong khi các lệnh phụ thuộc mạng trả về phong bì lỗi ngoại tuyến rõ ràng thay vì bị treo.

### `bs config` kiểm soát những gì?

`bs config` quản lý các tùy chọn cục bộ bền vững như tắt hướng dẫn lần đầu (`first_run_seen`), ngưỡng nhắc nhở theo phiên (`remind_after_sessions`) và mặc định chính sách. Công cụ lưu thiết lập dưới một thư mục cấu hình OS chuẩn duy nhất được phân giải bởi `bs-core::paths` để CLI, MCP và trình cài đặt thống nhất vị trí lưu trạng thái.

### Beast Search có thay thế hoàn toàn trình duyệt headless không?

Không. `bs` vượt trội ở tác vụ fetch giả lập HTTP/TLS nhanh, trích xuất có cấu trúc, tìm kiếm đa công cụ và tra cứu API tuyển chọn với mức bộ nhớ chỉ bằng một phần nhỏ của Chromium. Đối với các SPA tương tác nặng đòi hỏi nhấp chuột DOM thật, đăng nhập trực quan nhiều bước hoặc dựng pixel ảnh chụp màn hình, hãy kết hợp `bs` với công cụ tự động hóa trình duyệt chuyên dụng.

### Beast Search định dạng đầu ra có cấu trúc cho script và agent như thế nào?

Truyền `--json` (hoặc `--json=true`) để xuất JSON có thể đọc bằng máy ra `stdout`, trong khi cảnh báo và chẩn đoán vẫn nằm trên `stderr`. Bộ tiền phân tích tùy chọn dừng lại tại `--`, đảm bảo các truy vấn bắt đầu bằng dấu gạch ngang được xử lý như dữ liệu người dùng thay vì cờ CLI.

### Điều gì xảy ra khi người dùng nhập nhầm lệnh con hoặc gõ sai chính tả?

Beast Search chặn các lỗi đối số từ Clap và lúc chạy rồi phát ra một `ErrorEnvelope` có cấu trúc gồm `code`, `message`, `retryable`, `did_you_mean`, `retry_example` và `hint`. Cả người dùng lẫn AI agent đều có thể tự sửa ngay lập tức mà không cần đoán cú pháp cờ từ traceback thô.

### `bs` có gửi dữ liệu đo xa (telemetry) nào về cho người duy trì không?

Không. Beast Search không có telemetry gửi về máy chủ, không có beacon báo lỗi sự cố và không tải dữ liệu phân tích nền nào lên mạng. Các số liệu sử dụng tùy chọn được yêu cầu qua `bs analytics` chỉ được lưu cục bộ trong `redb` với salt xoay vòng hàng ngày bằng CSPRNG và TTL lưu giữ 90 ngày.

### Tại sao `FEATURES.md`, `BENCHMARKS.md` và `llms-full.txt` được duy trì song song với `README.md`?

Mỗi đối tượng độc giả cần một điểm vào khác nhau: [README.md](../../README.md) cung cấp tổng quan ngắn gọn và lệnh cài đặt, [FEATURES.md](../../FEATURES.md) tóm tắt mọi quy trình thành các dòng súc tích, [BENCHMARKS.md](../../BENCHMARKS.md) ghi nhận các phép đo có thể tái tạo từ `benchmarks/v0.5.0.json`, và [llms-full.txt](../../llms-full.txt) đóng gói ngữ cảnh sạch để lập chỉ mục LLM và tìm kiếm tài liệu.

### Còn bất kỳ lệnh hoặc wrapper AI cục bộ cũ nào đã ngừng dùng trong `v0.5.0` không?

Mô-đun trợ giúp trên thiết bị mồ côi cũ và các wrapper SDK cũ đã ngừng hỗ trợ từ các bản phát hành trước đều đã được gỡ bỏ trong `v0.5.0`. Nếu một cấu hình hoặc script cũ vẫn tham chiếu những thiết lập đã xóa đó, `bs` sẽ phát cảnh báo ngừng hỗ trợ rõ ràng và bỏ qua thay vì làm lỗi khởi động.

### Beast Search có nhận dạng văn bản trên ảnh quét (OCR) hoặc suy luận ảnh đa phương thức không?

Không. Beast Search không tích hợp bộ máy nhận dạng ký tự quang học (OCR) hay mô hình hiểu ảnh đa phương thức. Đối với PDF, `bs extract` sử dụng trích xuất văn bản và bố cục pure-Rust (xử lý lớp văn bản `ToUnicode`/CMap sạch sẽ) và báo cáo khi một tệp PDF có vẻ là bản quét để bạn chuyển sang công cụ chuyên biệt.

### Beast Search giữ kích thước binary hợp lý như thế nào dù hỗ trợ hơn 40 quy trình?

Cấu hình release bật `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"` và `trim-paths = "object"`. Phần trợ giúp CLI ít dùng, bộ dựng danh mục tĩnh và bộ định dạng schema cũng mang gợi ý `#[optimize(size)]` để văn bản hiếm khi chạy không làm phình bộ nhớ đệm lệnh nóng.

### Sự khác biệt giữa lệnh CLI `bs` và action MCP `bs_run` là gì?

Cả hai đều mở cùng một bộ crate miền safe-Rust nền tảng (`bs-search`, `bs-extract`, `bs-dev`, `bs-jobs`, `bs-osint`, `bs-social`, `bs-local`, `bs-research`, `bs-crawl`). CLI cung cấp các lệnh con, cờ và định dạng terminal tiện dụng cho người dùng và shell script, trong khi `bs mcp` chỉ mở một công cụ `bs_run` duy nhất với **53** action chuẩn chỉ đọc tối ưu cho ngân sách token gọi công cụ của LLM.

### Beast Search có thể chạy hoàn toàn bên trong hệ thống tệp chỉ đọc không?

Có. Lệnh gọi Docker chính thức chạy với `--read-only --cap-drop ALL --memory 64m` cho phiên MCP stdio. Các action chỉ đọc và `bs status --json` không bao giờ cố tạo tệp SQLite/`redb` khi đường dẫn cơ sở dữ liệu chưa tồn tại trên đĩa.

### `bs` bảo vệ chống prompt injection từ trang web đã tải như thế nào?

Khi bật `wrap_untrusted` (khuyến nghị mặc định cho agent), văn bản bên ngoài được tìm kiếm và fetch sẽ nằm trong các dấu phân cách ranh giới nội dung không đáng tin cậy rõ ràng qua `delimit_untrusted`. Điều này giúp các AI agent phía sau phân biệt dữ liệu truy xuất thụ động với chỉ dẫn hệ thống hoặc người dùng đáng tin cậy.

### Ý nghĩa của `bs markets` (`#53`) trong `v0.5.0` là gì?

`markets` là action chuẩn thứ 53 được thêm vào trong `v0.5.0`, cung cấp tra cứu chỉ đọc về vĩ mô toàn cầu, ngân hàng trung ương, thương mại, hồ sơ SEC, crypto/DeFi và danh sách trừng phạt trên hàng chục quốc gia. Lệnh trả về dữ liệu công khai có cấu trúc kèm tuyên bố miễn trừ thông tin bắt buộc nhắc rằng đầu ra không phải là lời khuyên tài chính.

### Tôi có thể nhúng trực tiếp các crate Beast Search vào ứng dụng Rust của mình không?

Có. Workspace cung cấp các crate thư viện rõ ràng và crate có kiểu dữ liệu `bs-sdk` (`0.5.0`) kèm builder, hook và helper webhook an toàn SSRF. Vì giấy phép workspace là `AGPL-3.0-only`, hãy kiểm tra nghĩa vụ phân phối phía sau của bạn trước khi phát hành binary phái sinh hoặc dịch vụ mạng lưu trữ.

### Làm sao để kiểm tra một tính năng có an toàn cho pipeline CI tự động không?

Hãy tìm các cờ ngoại tuyến/chỉ đọc (`--offline`, `--json`, `--quiet`, `--no-color`) và kiểm tra `bs status --json` trước. Mọi lệnh CLI đều trả về mã thoát tất định khớp với trường `exit_code` JSON, và `bs audit --format sarif` xuất JSON SARIF tiêu chuẩn phù hợp cho bảng điều khiển bảo mật CI.

### Tôi có thể tìm bản dịch của README, tài liệu và FAQ ở đâu?

Beast Search duy trì tài liệu đồng bộ trên **19** ngôn ngữ bên trong `i18n/` (`ar`, `bn`, `de`, `es`, `fr`, `hi`, `id`, `it`, `ja`, `ko`, `pl`, `pt-BR`, `ru`, `sw`, `ta`, `tr`, `ur`, `vi` và `zh-CN`). Mỗi thư mục ngôn ngữ phản ánh đầy đủ tài liệu cốt lõi, `README.md` và cấu trúc `FAQ.md` 500 câu hỏi.

## 2. Cài đặt, TUI, 12 Trình chủ & Hook

### Cách nhanh nhất để cài đặt Beast Search trên máy có Node.js là gì?

Chạy `npx @priaansh-gupta/beast-search` (hoặc `npm install -g @priaansh-gupta/beast-search && bs install`) trên Node.js 18 trở lên. Trình khởi chạy npm tải gói phát hành tương ứng nền tảng, kiểm tra checksum SHA-256 và mở trình thiết lập tương tác `bs install` mà không cần cài Rust.

### Làm cách nào để cài đặt Beast Search bằng Homebrew trên macOS hoặc Linux?

Chạy `brew install priaansh-gupta/search/beast-search`. Homebrew đặt `bs` trực tiếp vào `PATH` của bạn và theo dõi checksum gói phát hành khai báo trong formula để việc nâng cấp luôn nhất quán bằng `brew upgrade beast-search`.

### Làm cách nào để cài đặt Beast Search trên Windows bằng Scoop?

Chạy `scoop bucket add search https://github.com/priaansh-gupta/search-scoop && scoop install beast-search`. Scoop quản lý tệp thực thi `bs.exe` duy nhất gọn gàng trong hồ sơ người dùng mà không đòi quyền Quản trị viên hay sửa thư mục hệ thống.

### Làm cách nào để cài đặt Beast Search bằng Cargo Binstall?

Nếu bạn đã dùng bộ công cụ Rust, chạy `cargo binstall bs-cli` để tải tệp nhị phân release dựng sẵn cho target triple của mình. Cách này tránh phải biên dịch lại toàn bộ workspace 14 crate và các phụ thuộc BoringSSL/TLS từ đầu.

### Làm cách nào để cài đặt Beast Search bằng Python (`uvx` hoặc `pip`)?

Chạy `uvx --from beast-search-cli bs --version` để gọi trình khởi chạy binary đã xác minh mà không cần cài Node.js hay Rust. Bạn cũng có thể cài SDK Python có kiểu dữ liệu riêng (`pip install beast-search`) khi muốn lớp bọc Python lập trình quanh CLI `bs` cục bộ.

### Làm cách nào để chạy Beast Search qua Docker?

Thực thi `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp` cho máy chủ MCP stdio được tăng cường bảo mật. Container loại bỏ mọi quyền năng Linux, áp đặt hệ thống tệp gốc chỉ đọc và chạy thoải mái trong giới hạn bộ nhớ 64 MiB.

### Làm cách nào để biên dịch Beast Search từ mã nguồn?

Cài đặt Rust `1.101.0` trở lên (cùng CMake, NASM và toolchain C nền tảng cho phụ thuộc TLS bắc cầu có sẵn), sau đó chạy `cargo build --release -p bs-cli --locked`. Binary đã biên dịch nằm tại `target/release/bs` (hoặc `target\release\bs.exe` trên Windows) với fat LTO và `trim-paths = "object"` đã bật.

### Các tệp nhị phân dựng sẵn có được xác minh SHA-256 khi cài đặt không?

Có. Trình khởi chạy npm (`@priaansh-gupta/beast-search`), trình khởi chạy CLI Python (`beast-search-cli`), formula Homebrew, manifest Scoop, manifest Winget và `PKGBUILD` AUR đều ghim mã băm SHA-256 theo các tạo phẩm phát hành chính thức. Các lượt tải runtime trong `bs update` và `bs sources sync` cũng áp dụng kiểm tra SHA-256 nghiêm ngặt trước khi hoán đổi tệp.

### 12 trình chủ lập trình AI và IDE nào được `bs install` hỗ trợ?

`bs install` phát hiện và cấu hình **12** trình chủ: `antigravity`, `claude`, `claude-code`, `claude-desktop`, `cursor`, `codex`, `gemini`, `vscode`, `windsurf`, `cline`, `zed` và `opencode`. Mỗi trình chủ chỉ nhận đúng định dạng cấu hình cần thiết mà không làm thay đổi hay xóa các máy chủ MCP anh em của bạn.

### Làm cách nào để xem trước những gì `bs install` sẽ thay đổi trước khi ghi tệp?

Chạy `bs install --dry-run` (tùy chọn kết hợp `--client <host>`). Chế độ chạy thử in ra mọi đường dẫn cấu hình đích và thay đổi đề xuất mà không chạm vào hệ thống tệp để bạn có thể kiểm duyệt trước khi xác nhận.

### Làm cách nào để cài đặt Beast Search vào Google Antigravity?

Chạy `bs install --client antigravity`. Trình cài đặt đăng ký cấu hình máy chủ MCP `bs_run` và sao chép kỹ năng hợp nhất cùng tài nguyên quy tắc vào bố cục plugin Antigravity tiêu chuẩn để `bs` sẵn sàng ngay trên các phiên làm việc.

### Làm cách nào để cài đặt Beast Search vào trình chủ CLI `claude-code`?

Dùng lệnh marketplace `/plugin marketplace add priaansh-gupta/beast-search` sau đó `/plugin install beast-search@beast-search`, hoặc chạy `bs install --client claude-code`. Tệp manifest `.claude-plugin/plugin.json` nối gọn máy chủ MCP `bs_run`, kỹ năng hợp nhất, quy tắc và các hook fail-open.

### Làm cách nào để cấu hình Beast Search cho trình chủ `claude-desktop`?

Chạy `bs install --client claude-desktop`. Lệnh cập nhật cấu hình máy chủ MCP JSON của `claude-desktop` một cách an toàn bằng thao tác ghi nguyên tử và giữ nguyên mọi máy chủ hiện có.

### Làm cách nào để kết nối Beast Search với Cursor?

Chạy `bs install --client cursor`. Thao tác này cài mục máy chủ MCP kèm `.cursor-plugin/plugin.json` và `.cursor/rules/beast-search.mdc` để agent trong Cursor tự động phát hiện `bs_run` và tuân theo mặc định ngân sách token.

### Làm cách nào để kết nối Beast Search với trình chủ CLI `codex`?

Chạy `bs install --client codex`. Lệnh đăng ký manifest `.codex-plugin/plugin.json` và lệnh MCP `bs_run` theo đúng định dạng cấu hình mà CLI này yêu cầu.

### Làm cách nào để kết nối Beast Search với trình chủ CLI `gemini`?

Chạy `bs install --client gemini`. Lệnh cấu hình `gemini-extension.json` và kết nối máy chủ stdio `bs_run` để trình chủ CLI này có thể gọi đầy đủ cả 53 action chuẩn chỉ đọc.

### Làm cách nào để kết nối Beast Search với VS Code, OpenCode, Windsurf, Cline hoặc Zed?

Chạy `bs install --client vscode` (hoặc `opencode`, `windsurf`, `cline`, hoặc `zed`), hoặc khởi chạy `bs install` không kèm cờ để chọn nhiều trình chủ tương tác trong TUI. Mỗi bộ chuyển đổi khách ghi đúng schema mà trình soạn thảo đó mong đợi cho máy chủ MCP stdio.

### Giao diện TUI tương tác kiểu Clack hoạt động thế nào khi tắt màu?

Khi đặt `NO_COLOR` hoặc `TERM=dumb`, Rusty TUI tự động chuyển sang lời nhắc ASCII thuần sạch sẽ không có mã thoát ANSI. Giao diện cũng từ chối tự mở rộng `allow_local_roots` ngầm, quyền truy cập hệ thống tệp cục bộ vẫn đóng an toàn trừ khi bạn chủ động bật.

### `bs install` có bao giờ ghi đè các máy chủ MCP hiện có của tôi không?

Không. Trình cài đặt phân tích cấu hình hiện có của từng trình khách, chỉ gộp mục `beast-search` và bảo toàn định nghĩa máy chủ MCP anh em, chú thích (nơi được hỗ trợ) và các biến môi trường không liên quan.

### Làm cách nào để gỡ bỏ sạch sẽ Beast Search khỏi mọi IDE đã cấu hình?

Chạy `bs uninstall`. Lệnh chỉ hoàn tác các mục do `bs install` tạo ra, giữ nguyên các máy chủ MCP anh em và cài đặt IDE không liên quan.

### `bs install` có thể chạy phi tương tác trong CI hoặc dotfile script không?

Có. Truyền `--client <name>` (hoặc các cờ rõ ràng như `--dry-run`) tránh việc chặn chờ đầu vào terminal tương tác để bạn tự động cấp phát trên máy lập trình mới hoặc devcontainer.

### Bố cục kỹ năng hợp nhất dưới `skills/beast-search/` là gì?

Thay vì phân tán 31 thư mục kỹ năng riêng lẻ vào cửa sổ ngữ cảnh agent, `v0.5.0` phát hành **1** kỹ năng hợp nhất (`skills/beast-search/SKILL.md`) đi kèm **7** hướng dẫn tham chiếu tải lười dưới `skills/beast-search/references/`: `academia-security.md`, `auth-safety.md`, `business-life.md`, `dev-design-audit.md`, `local-analytics.md`, `research-web.md` và `social-media-news.md`. Cách này giữ chi phí token nhàn rỗi tối thiểu trong khi vẫn cung cấp hướng dẫn chuyên sâu theo từng miền khi cần.

### Tại sao có 7 tệp tham chiếu tải lười thay vì một `SKILL.md` khổng lồ?

Nạp toàn bộ cờ và ví dụ của mọi miền ngay khi bắt đầu phiên làm lãng phí hàng nghìn token ngữ cảnh ở mỗi lượt. Tách hướng dẫn sâu thành 7 tệp trọng tâm cho phép agent chỉ đọc tệp tham chiếu liên quan đến yêu cầu hiện tại của người dùng (như `research-web.md` hoặc `dev-design-audit.md`).

### Mục đích của `hooks/hooks.json` và `bs hook` là gì?

`hooks/hooks.json` khai báo các hook vòng đời gọn nhẹ gọi `bs hook` thay vì các kịch bản `node -e` nội dòng dễ lỗi. Công cụ đọc JSON từ `stdin` và ghi JSON ra `stdout` để trình soạn thảo nhận gợi ý khởi động phiên nhất quán, không cần Node mà không làm chậm quá trình mở IDE.

### Điều gì xảy ra nếu `bs hook` lỗi, quá hạn hoặc không tìm thấy binary?

`bs hook` được thiết kế mở an toàn (fail-open): lệnh thoát `0` và xuất `{}` để một binary bị thiếu, môi trường hạn chế hoặc payload bất thường không bao giờ chặn hay làm hỏng phiên lập trình của bạn. Công cụ cũng phát hiện `CI=1` và giữ yên lặng trong pipeline tự động.

### `bs hook` chạy nhanh cỡ nào trên Linux, macOS và Windows?

`bs hook` được tối ưu để hoàn thành dưới `50 ms` trên Linux/macOS và dưới `200 ms` trên Windows. Vì chạy trực tiếp như một lệnh Rust nhỏ gọn không cần khởi động Node.js VM, nó thêm độ trễ không đáng kể cho hook IDE.

### `bs hook` có hoạt động khi đường dẫn binary chứa dấu cách trên Windows không?

Có. Bộ xử lý hook trên Windows đặt dấu ngoặc kép đúng chuẩn và tận dụng cải tiến `CommandExt::inherit_handles` và `ExitCodeExt` của Rust `1.101` để các đường dẫn dưới `C:\Program Files\` hoặc thư mục người dùng có dấu cách thực thi tin cậy mà không bị lỗi tách lệnh shell.

### Tại sao tệp `hooks.json` cũ ở thư mục gốc bị xóa trong `v0.5.0`?

Các phiên bản trước duy trì hai tệp hook mâu thuẫn với hai schema JSON khác nhau. Hợp nhất vào `hooks/hooks.json` được hỗ trợ bởi `bs hook` loại bỏ sai lệch schema giữa các plugin và bỏ hoàn toàn nhu cầu dùng mã JavaScript một dòng nội tuyến.

### `server.json` ở thư mục gốc kho mã là gì?

`server.json` là manifest siêu dữ liệu MCP Registry mô tả máy chủ `bs_run` của Beast Search, phiên bản (`0.5.0`), URL kho mã và mô tả súc tích (`<= 100` ký tự). Các kiểm tra tự động xác minh rằng phiên bản của tệp luôn đồng bộ với `Cargo.toml` và manifest plugin.

### `mcpb/manifest.json` là gì?

`mcpb/manifest.json` đóng gói Beast Search thành một MCP Bundle (`.mcpb`) mở duy nhất công cụ `bs_run`. Điều này cho phép các trình khách desktop hỗ trợ MCP bundle kiểm tra siêu dữ liệu, tương thích phiên bản và đối số khởi chạy mà không cần sửa JSON thủ công.

### `bs install` có tự động bật action hệ thống tệp `local` không?

Không. Mặc định, `allow_local_roots` được ghi là mảng rỗng (`[]`), giữ mọi action MCP đường dẫn cục bộ ở trạng thái đóng an toàn cho tới khi bạn cấu hình rõ ràng các thư mục được phép. Điều này ngăn một AI agent mới kết nối đọc tùy ý các tệp trên đĩa.

### Làm cách nào để truyền thư mục được phép rõ ràng cho action MCP đường dẫn cục bộ?

Cấu hình `allow_local_roots` rõ ràng trong đối số máy chủ MCP hoặc cấu hình trình chủ với đúng các thư mục tuyệt đối bạn muốn agent kiểm tra (ví dụ workspace dự án đang mở). Các đường dẫn hệ thống nhạy cảm và tệp thông tin đăng nhập vẫn bị chặn ngay cả bên trong thư mục được phép.

### `bs update` nâng cấp binary an toàn bằng cách nào?

`bs update` kiểm tra manifest phát hành mới nhất, xác minh mã băm SHA-256 của gói tải về (và chữ ký tách rời nếu có) rồi thực hiện thay thế tệp thực thi nguyên tử. Nếu `BS_OFFLINE=1` hoặc `--quiet` đang bật, lệnh ẩn thông báo tương tác hoặc bỏ qua kiểm tra mạng gọn gàng.

### Làm cách nào để xác minh và đồng bộ gói dữ liệu Tier-A/Tier-B sau khi cài đặt?

Chạy `bs sources verify` để kiểm tra tính toàn vẹn gói cục bộ, mã băm SHA-256 và siêu dữ liệu giấy phép khi ngoại tuyến, hoặc `bs sources sync` để tải bản cập nhật gói runtime Tier-B qua HTTPS. Khi ngoại tuyến, `bs sources sync --offline` giữ nguyên cache đã xác minh hiện có mà không ném lỗi nghiêm trọng.

### Beast Search lưu dữ liệu, cache và tệp cấu hình ở đâu?

`bs-core::paths` phân giải một thư mục gốc chuẩn theo hệ điều hành duy nhất cho CLI, MCP và trình cài đặt, dùng quy ước `%LOCALAPPDATA%`/`%APPDATA%` trên Windows, `~/Library/Application Support` và `~/Library/Caches` trên macOS, và `$XDG_DATA_HOME`/`$XDG_CACHE_HOME`/`$XDG_CONFIG_HOME` trên Linux. Hợp nhất toàn bộ bốn cách tra cứu thư mục cũ giúp tránh phân mảnh cache và lệch kết quả `status --json`.

### Tôi có thể ghi đè vị trí Beast Search lưu cache hoặc dữ liệu trên đĩa không?

Có, các biến môi trường XDG/OS chuẩn được `bs-core::paths` tôn trọng cho phép bạn chuyển vị trí cache hoặc cô lập các lượt chạy kiểm thử CI tạm thời mà không làm bẩn hồ sơ người dùng chính.

### Làm sao xác nhận phiên bản `bs` đã cài khớp với máy chủ MCP mà IDE khởi chạy?

Chạy `bs --version` trong terminal và so sánh với `version` báo trong `bs status --json` hoặc trình kiểm tra MCP của IDE. Nếu bạn có nhiều bản sao trên `PATH` (ví dụ cả Scoop và Cargo), `which bs` (Linux/macOS) hoặc `Get-Command bs` (PowerShell) sẽ cho thấy binary nào được ưu tiên.

### Tôi nên làm gì nếu trình diệt virus gắn cờ tệp nhị phân Rust mới biên dịch trên Windows?

Windows Defender đôi khi quét heuristic các binary chưa ký mới tạo bên trong `target/` hoặc `.tmp/`. Thêm ngoại lệ cục bộ cho thư mục `target/` phát triển tránh bị đình trệ I/O lặp đi lặp lại khi dựng; các binary phát hành chính thức luôn kèm checksum SHA-256 tái tạo được để xác minh.

### `bs install` có hỗ trợ cập nhật cấu hình trình chủ đã cài sẵn không?

Có. Chạy lại `bs install --client <host>` cập nhật khối `beast-search` hiện có một cách lũy đẳng (idempotent) với đường dẫn binary hiện tại và mặc định `v0.5.0` mà không tạo mục trùng lặp.

### `bs` có cài đặt tính năng tự động hoàn thành shell không?

Có, CLI cung cấp các tùy chọn tạo hoàn thành lệnh tiêu chuẩn để người dùng Bash, Zsh, Fish và PowerShell nhấn Tab hoàn tất lệnh con và cờ trực tiếp trong terminal.

### Tại sao `bs install` không còn nhận cờ MCP `--mode` hoặc `--tools`?

Trong `v0.5.0`, máy chủ MCP luôn mở duy nhất công cụ hợp nhất `bs_run` thay vì yêu cầu người dùng chọn giữa nhiều chế độ mở công cụ gây nhầm lẫn. Để hạn chế những action mà agent được phép gọi, hãy đặt `BS_POLICY_PROFILE`, `BS_ALLOW_ACTIONS` hoặc `BS_DENY_ACTIONS` trong môi trường máy chủ.

### Các cờ `--mode` cấp miền như `extract --mode structured` còn được hỗ trợ không?

Có. Chỉ cờ `--mode` mở máy chủ MCP cũ mới bị gỡ bỏ. Các cờ riêng theo miền như `bs extract --mode structured` hoặc `bs prospects --mode ...` vẫn hoạt động và không thay đổi.

### Làm cách nào để chạy `bs mcp` ở chế độ Streamable HTTP thay vì stdio?

Khởi chạy `bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"`. Gắn vào địa chỉ loopback (`127.0.0.1`) kèm bearer token rõ ràng ngăn mở máy chủ tìm kiếm cục bộ không xác thực ra giao diện mạng LAN.

### Nhiều cửa sổ IDE có thể kết nối đến `bs mcp` qua stdio cùng lúc không?

Có. Mỗi cửa sổ IDE thường khởi chạy tiến trình stdio `bs mcp` gọn nhẹ riêng (`~11–12 MiB` RSS khi nhàn rỗi). Kho `redb` và lớp spool xử lý truy cập đồng thời xuyên tiến trình an toàn mà không làm hỏng dữ liệu phân tích hay cache.

### Chuyện gì xảy ra nếu cài `bs` qua `npm` trên nền tảng không có binary dựng sẵn?

Trình khởi chạy npm phát hiện gọn gàng các bộ ba OS/kiến trúc chưa hỗ trợ, in thông báo hướng dẫn rõ ràng trỏ tới `cargo install` hoặc dựng từ mã nguồn với Rust `1.101+`, và thoát với mã khác không thay vì cài một stub hỏng trong im lặng.

### Beast Search có đòi quyền Quản trị viên hay `sudo` để cài đặt không?

Không. Tiền tố người dùng toàn cục npm, Homebrew (Apple Silicon), Scoop, `cargo binstall`, `uvx` và `bs install` đều thao tác bên trong thư mục có quyền ghi của người dùng.

### Làm cách nào để kiểm tra đúng tệp JSON manifest mà trình chủ đọc?

Xem trực tiếp `.claude-plugin/plugin.json`, `.cursor-plugin/plugin.json`, `.codex-plugin/plugin.json`, `gemini-extension.json` hoặc `plugin.json` tại thư mục gốc kho mã. Mọi manifest đều được khóa phiên bản ở `0.5.0` bởi `the manifest sync check`.

### Tại sao `bs install` kiểm tra `bs status --json` hoặc tương thích phiên bản sau thiết lập?

Xác nhận binary thực thi sạch sẽ ngay sau khi cài giúp phát hiện thiếu mục `PATH`, lỗi quyền hoặc sai đường dẫn tệp thực thi trước khi bạn quay lại trình soạn thảo.

### Tôi có thể giữ `bs_run` cài trong một IDE và gỡ khỏi IDE khác không?

Có. Dùng `bs uninstall --client <host>` để chỉ xóa đăng ký của trình khách cụ thể đó mà không ảnh hưởng tới các IDE khác cấu hình trên cùng máy.

### TUI có hỗ trợ chọn nhiều trình chủ cùng lúc không?

Có. Chạy `bs install` tương tác sẽ mở danh sách kiểm tra chọn nhiều kiểu Clack hiển thị các trình chủ được phát hiện trên máy để bạn bật tắt nhiều trình soạn thảo trong một lượt.

### Làm cách nào để nâng cấp từ bản cài `v0.4` cũ lên `v0.5.0`?

Cập nhật binary qua trình quản lý gói hoặc `bs update`, sau đó chạy lại `bs install` để chuyển từ cấu hình MCP đa công cụ cũ và hook `node -e` sang máy chủ `bs_run` hợp nhất và binary `bs hook`. Xem [UPGRADING.md](../../UPGRADING.md) để có danh sách đầy đủ các cờ cũ đã gỡ bỏ.

### Điều gì xảy ra với các mục `hooks.json` cũ sau khi nâng cấp?

Chạy lại `bs install` thay thế các đăng ký hook lỗi thời bằng định nghĩa `hooks/hooks.json` mới trỏ trực tiếp tới `bs hook`. Bạn không còn cần cài Node.js chỉ để chạy hook khởi động phiên.

### `bs` có hỗ trợ bản dựng tĩnh Linux `musl` không cần `libdbus-1-dev` không?

Có. Tích hợp keyring dùng `keyring` v4 các backend gốc theo mô-đun mà không kéo phụ thuộc C `sync-secret-service` / `libdbus-1-dev` trên `x86_64-unknown-linux-musl`. Nếu không có kho keyring OS khả dụng lúc chạy, `bs auth` đóng an toàn với `KEYRING_UNAVAILABLE`.

### Làm cách nào để kiểm tra máy chủ stdio `bs mcp` khởi động sạch từ PowerShell hoặc Bash?

Gửi yêu cầu JSON-RPC `initialize` rồi tới `tools/list` qua `stdin` tới `bs mcp`, hoặc chạy kiểm tra nhanh Python trong [docs/mcp.md](../../docs/mcp.md). Bạn sẽ thấy đúng một công cụ (`bs_run`) trả về kèm `readOnlyHint: true` và `0` lỗi stderr.

### Các binary trên Windows, macOS và Linux có chức năng giống hệt nhau không?

Có. Cả 14 crate biên dịch trên cả ba hệ điều hành với schema `bs_run`, 53 action chuẩn, bộ nạp gói và phong bì lỗi JSON đồng nhất. Khác biệt nhỏ chỉ giới hạn ở backend keyring gốc OS, thư mục cache chuẩn và vệ sinh đường dẫn/handle đặc thù Windows (`inherit_handles`, kiểm tra danh sách chặn 8.3 và backoff thử lại khi đổi tên).

## 3. MCP `bs_run`, `batch` & Ngân sách Token

### Kiến trúc MCP 1 công cụ `bs_run` là gì?

Thay vì đăng ký hàng chục schema công cụ MCP riêng lẻ vào mọi prompt LLM, `bs mcp` mở duy nhất một công cụ tên `bs_run`. Bên gọi truyền `action` (một trong **53** action chuẩn) kèm các tham số có kiểu gọn nhẹ hoặc `params_json`, cắt giảm mạnh chi phí token định nghĩa công cụ nhàn rỗi trong khi vẫn giữ đầy đủ năng lực trên mọi crate miền.

### Tại sao Beast Search thay thế 48 công cụ MCP riêng lẻ bằng `bs_run`?

Đăng ký 48 schema JSON dài dòng tiêu tốn hàng nghìn token ở mỗi lượt ngay cả khi agent không gọi đa số công cụ. Một định nghĩa `bs_run` duy nhất giữ ngữ cảnh gọn nhẹ, kết hợp thẻ `action: "help"` tải lười (`<350` token khi cần) và loại bỏ sự nhầm lẫn chọn công cụ ở các mô hình nhỏ hoặc nhanh hơn.

### `bs_run` công bố những chú thích công cụ MCP nào?

`bs_run` công bố `readOnlyHint: true`, `destructiveHint: false` và `idempotentHint: true`. Toàn bộ 53 action đều thực thi ngữ nghĩa chỉ đọc trong chế độ MCP (ví dụ `watch` và `analytics` chỉ kiểm tra trạng thái, còn `skill_search` từ chối ghi đĩa ngoài ý muốn trừ khi được cho phép rõ ràng).

### Schema JSON của `bs_run` có tương thích với bộ xác thực gọi hàm `strict: true` không?

Có. Kiểm thử `jsonschema` tự động xác minh rằng schema `bs_run` tránh các cấu trúc `oneOf`, `anyOf` và `maxItems` vốn bị bộ xác thực đầu ra có cấu trúc nghiêm ngặt từ chối. Mọi thuộc tính khai báo đều tuân theo kiểu JSON Schema dễ dự đoán để API gọi hàm nghiêm ngặt chấp nhận nguyên trạng.

### `bs mcp` công bố những phiên bản giao thức MCP nào?

`bs mcp` mặc định dùng `2025-11-25` trong `initialize` và công bố cả `2026-07-28` lẫn `2025-11-25` qua `server/discover`. Phản hồi khám phá tĩnh và danh sách công cụ đính kèm gợi ý TTL cache (`DEFAULT_CACHE_TTL_MS = 300_000`) để tránh nạp lại dư thừa.

### `action="help"` giữ mức tiêu thụ token thấp như thế nào?

Gọi `bs_run` với `action: "help"` (và `topic` / tên action tùy chọn) trả về một thẻ súc tích dưới `350` token mô tả mục đích action, cờ chính và ví dụ tối thiểu. Agent chỉ trả token cho tài liệu tham số chi tiết của đúng action sắp chạy.

### `BS_POLICY_PROFILE`, `BS_ALLOW_ACTIONS` và `BS_DENY_ACTIONS` là gì?

Đây là các biến môi trường khởi động phía máy chủ cấu hình `ActionPolicy` cho `bs_run`. Đặt `BS_POLICY_PROFILE=read-only` loại trừ `watch`, `analytics` và `local`; `BS_ALLOW_ACTIONS` nhận danh sách cho phép cách nhau bằng dấu phẩy; và `BS_DENY_ACTIONS` nhận danh sách từ chối cách nhau bằng dấu phẩy.

### Thứ tự ưu tiên giữa các biến môi trường `ActionPolicy` là gì?

Thứ tự ưu tiên nghiêm ngặt là `deny_actions` > `allow_actions` > `profile`. Nếu một action xuất hiện trong `BS_DENY_ACTIONS`, nó bị chặn ngay cả khi cũng có mặt trong `BS_ALLOW_ACTIONS` hoặc được `BS_POLICY_PROFILE` cho phép.

### Chuyện gì đã xảy ra với `bs_config` trong `v0.5.0`?

`bs_config` đã bị gỡ khỏi bề mặt MCP vì mở khả năng sửa đổi chính sách lúc chạy cho AI agent sẽ phá vỡ ranh giới đặc quyền tối thiểu. Lọc chính sách giờ hoàn toàn do trình chủ kiểm soát qua các biến môi trường khởi động (`BS_POLICY_PROFILE`, `BS_ALLOW_ACTIONS`, `BS_DENY_ACTIONS`).

### `DEFAULT_MCP_MAX_CHARS` là gì và tại sao cần nó?

`DEFAULT_MCP_MAX_CHARS` là `120_000` ký tự. Khi bên gọi bỏ trống `max_chars` và `budget_tokens`, `bs mcp` áp trần đầu ra này để cơ chế nén và tràn ra đĩa (spill-to-disk) kích hoạt gọn gàng trước khi trang quá lớn làm tràn giới hạn khung JSON-RPC stdio.

### `budget_tokens` hoạt động ra sao trên các action `bs_run`?

Truyền `budget_tokens` yêu cầu `bs` nén, xếp hạng đóng gói hoặc cắt gọn đầu ra công cụ sao cho xấp xỉ ngân sách token đó. Tùy chọn áp dụng nhất quán trên quy trình tìm kiếm, fetch, trích xuất, nghiên cứu và hàng loạt để agent không làm nổ cửa sổ ngữ cảnh vì một trang web ồn ào.

### Sự khác biệt giữa `max_chars` và `budget_tokens` là gì?

`max_chars` đặt trần cứng chính xác theo số ký tự, trong khi `budget_tokens` nhắm tới số token LLM xấp xỉ và kết hợp nén cấu trúc thông minh hơn (giữ tiêu đề, hàng rào code và siêu dữ liệu con trỏ cuối trang). Cả hai đều tôn trọng ranh giới ký tự UTF-8 để không bao giờ cắt đôi ký tự đa byte.

### `text_only: true` làm gì?

Bật `text_only: true` loại bỏ thẻ trang trí, siêu dữ liệu rườm rà và định dạng ít tín hiệu khỏi phản hồi công cụ. Đây là mặc định khuyến nghị cho các vòng lặp nghiên cứu và tra cứu khi agent chỉ cần thông tin sạch, dễ đọc.

### `wrap_untrusted: true` làm gì?

Khi bật `wrap_untrusted: true`, văn bản bên ngoài trả về từ tìm kiếm web, trang fetch, nguồn cấp hoặc tài liệu cục bộ được bọc trong dấu phân cách ranh giới rõ ràng qua `delimit_untrusted`. Điều này tạo tín hiệu cấu trúc rõ ràng cho máy chủ LLM tách dữ liệu truy xuất thụ động khỏi chỉ dẫn thực thi.

### `PageCache` phân trang tài liệu fetch lớn bằng cách nào?

`PageCache` cắt các phản hồi quá cỡ theo độ lệch ký tự an toàn UTF-8 (`PAGE_CHARACTERS = 40_000` mỗi trang) và trả về con trỏ để bên gọi lấy các lát tiếp theo mà không gọi lại máy chủ từ xa. Phân trang giữ chân trang con trỏ nằm ngoài phần bị cắt gọn để agent không bao giờ mất dấu.

### `css_selector` có vẫn tận dụng `PageCache` không?

Có. Trong `v0.5.0`, `tools_exec.rs` định tuyến trích xuất `css_selector` qua `PageCache` thay vì bỏ qua cache. Điều này cho phép agent kiểm tra nhiều lát hoặc bộ chọn khác nhau của cùng tài liệu đã fetch nhanh chóng mà không phát sinh lưu lượng mạng trùng lặp.

### `snapshot_hash` trong phản hồi `PageCache` là gì?

`snapshot_hash` là mã băm nội dung tất định gắn kèm ảnh chụp trang đã lưu cache. Nó giúp agent xác minh hai lượt đọc phân trang có đến từ đúng cùng một tài liệu hay trang gốc đã thay đổi giữa hai lần gọi.

### `SessionDedup` làm gì trong phiên tìm kiếm nhiều lượt?

`SessionDedup` theo dõi các URL đã xuất hiện trong phiên MCP hiện tại để các lệnh `search` hoặc `search_batch` lặp lại tự động lọc URL trùng. Điều này tiết kiệm token ngữ cảnh và hướng việc khám phá tới các nguồn đối chiếu mới.

### `coerce.rs` là gì và hỗ trợ các mô hình nhỏ hơn như thế nào?

`coerce.rs` chuẩn hóa các lệch nhỏ của đối số, như số nguyên/boolean dạng chuỗi, bí danh công cụ cũ hoặc trường bao bọc đặt tên hơi lệch, trước khi điều phối tới crate Rust phụ trách. Mô-đun cũng phát hiện đối số mâu thuẫn và tạo thông báo lỗi tự phục hồi khi không thể sửa an toàn.

### 12 nhóm `params_json` hoạt động ra sao?

Để giữ schema `bs_run` cấp cao nhất phẳng và gọn dưới chế độ JSON schema `strict: true`, các tham số tùy chọn đặc thù từng miền có thể truyền bên trong `params_json` dưới dạng chuỗi JSON. Bộ điều phối xác thực chặt đối tượng đã phân tích theo schema kỳ vọng của action đích và từ chối khóa lạ hoặc mâu thuẫn kèm chẩn đoán rõ ràng.

### Điều gì xảy ra nếu agent truyền JSON lỗi cú pháp trong `params_json`?

Bộ điều phối từ chối ngay lập tức bằng một `ErrorEnvelope` có cấu trúc gồm `code`, `message`, `did_you_mean` và `expected_schema`. Không có lời gọi mạng một phần hay tác dụng phụ nào được thực thi khi phân tích tham số thất bại.

### `bs_run` `batch` là gì và chạy được bao nhiêu bước?

Action `batch` thực thi một đồ thị có hướng không chu trình (DAG) tối đa **32** bước (`MAX_BATCH_STEPS = 32`) trong một lần gọi. Các bước độc lập chạy đồng thời trong khi bước phụ thuộc chờ đầu ra phía trước được tham chiếu qua `depends_on` và `$prev.<id>`.

### Có bao nhiêu action lá được phép bên trong `batch`?

**52** trong số 53 action chuẩn được phép dùng trong bước `batch`. Gọi `batch` đệ quy bên trong `batch` bị cấm rõ ràng để ngăn lồng vô hạn, tràn ngăn xếp hoặc tấn công khuếch đại.

### Cơ chế nội suy `$prev.<id>` hoạt động thế nào trong DAG `batch`?

Gán một `id` duy nhất cho bước trước, khai báo nó trong danh sách `depends_on` của bước sau và tham chiếu đầu ra bằng `$prev.<id>`. Phép nội suy hoạt động ở mức JSON AST kèm thoát chuỗi JSON chuẩn xác để văn bản web thù địch từ bước 1 không thể chèn khóa hay cú pháp JSON tùy ý vào bước 2.

### Cơ chế nào ngăn `batch` rò rỉ bí mật hoặc vượt ranh giới tin cậy?

`batch` áp dụng chặn nhiễm bẩn (taint) theo công cụ (`is_taint_blocked_arg`): đầu ra bắt nguồn từ bước từ xa không đáng tin cậy không thể chèn vào tham số đường dẫn cục bộ hoặc nhạy cảm trên `local.*`, `pkg.manifest`, `colors.from_image`, `design.lint`, `skill_search.{target,verify_pin}` và `git.{target,subpath}`, kể cả bên trong `params_json`. Quét sạch bí mật cũng loại bỏ mẫu thông tin đăng nhập nhạy cảm trước khi trả đầu ra tổng hợp.

### Tại sao kết quả `fetch` không đáng tin cậy không thể đưa vào `local` trong DAG `batch`?

Cho phép nội dung trang web từ xa chọn đường dẫn hệ thống tệp cục bộ tạo ra chuỗi tấn công prompt-injection dẫn đến trích xuất tệp trực tiếp. Theo dõi taint chặn luồng dữ liệu đó vô điều kiện ngay cả khi người vận hành máy chủ đã cấu hình rõ `allow_local_roots`.

### `MAX_CONCURRENT_PER_HOST` trong `batch` và `fetch_batch` là bao nhiêu?

`MAX_CONCURRENT_PER_HOST` là `2`. Ngay cả khi bên gọi yêu cầu `max_concurrency` toàn cục cao hơn, `bs` vẫn điều tiết số yêu cầu đồng thời nhắm tới cùng một hostname để tránh làm quá tải máy chủ gốc hoặc dính giới hạn tốc độ `429` tức thì.

### Tổng thời gian chờ (timeout) cho một lượt chạy DAG `batch` là bao lâu?

`total_timeout_ms` mặc định là `120_000` mili giây (`2` phút). Điều này ngăn một máy chủ nguồn bị treo hoặc chuỗi phụ thuộc dài khóa cứng lượt phản hồi của agent vô thời hạn.

### `outputs_by_id` bên trong lượt chạy `batch` có thể lớn tối đa bao nhiêu?

Bản đồ `outputs_by_id` trong bộ nhớ bị giới hạn tổng cộng `1 MiB`. Mức này giữ bộ nhớ an toàn dưới các DAG 32 bước nặng trong khi vẫn lưu trữ thoải mái bản tóm tắt có cấu trúc cho các bước `$prev.<id>` kế tiếp.

### `select` và `compact` làm gì bên trong một bước `batch`?

`select` trích xuất đúng các trường JSON bạn cần từ kết quả bước trước khi truyền tiếp hoặc trả về mô hình, còn `compact` cắt gọn phần văn xuôi dài dòng. Kết hợp cả hai giúp quy trình nghiên cứu 32 bước chạy nhanh và gọn trong ngân sách token.

### Khi nào nên dùng `search_batch` thay vì `batch`?

Dùng `search_batch` khi bạn chỉ muốn chạy tối đa **5** truy vấn tìm kiếm độc lập (`MAX_BATCH_QUERIES = 5`) song song và xem chung kết quả xếp hạng. Dùng `batch` khi bạn cần nhiều loại action khác nhau (như `search` → `fetch` → `extract` → `audit`) hoặc xâu chuỗi phụ thuộc `$prev.<id>`.

### Khi nào nên dùng `fetch_batch` thay vì `batch`?

Dùng `fetch_batch` khi bạn đã có sẵn tối đa **8** URL cụ thể (`MAX_BATCH_URLS = 8`) cần tải và trích xuất song song dưới giới hạn đồng thời theo host. Dùng `batch` khi URL phụ thuộc vào bước trước hoặc pha trộn nhiều miền khác nhau.

### `fetch_batch` có được mở thành lệnh con CLI riêng không?

Không, `fetch_batch` là action MCP `bs_run` (và là phần lược bỏ được ghi nhận trên bề mặt CLI độc lập, nơi script thường gọi song song `bs fetch` hoặc dùng `bs batch`). Ma trận tương đương của cả 4 SDK đều ghi chú rõ sự khác biệt này.

### `limit` mặc định và tối đa cho `search` là bao nhiêu?

`DEFAULT_LIMIT` là `8` kết quả và `MAX_LIMIT` là `20` kết quả mỗi truy vấn. Trả về 8 kết quả xếp hạng chặt đạt điểm cân bằng tối ưu giữa độ bao phủ và hiệu suất token cho phần lớn truy vấn lập trình và nghiên cứu.

### Một đoạn trích tìm kiếm (snippet) dài tối đa bao nhiêu trước khi bị cắt gọn?

`MAX_SNIPPET` là `500` ký tự, sau đó `bs` nối thêm `"…"` sạch sẽ tại ranh giới ký tự. Điều này giữ danh sách tìm kiếm dễ lướt mà không mất câu cốt lõi chứa từ khóa truy vấn.

### `MAX_MAP_URLS` và `MAX_MAP_TIMEOUT_MS` trên `map` là gì?

`MAX_MAP_URLS` là `100` URL khám phá mỗi lượt gọi và `MAX_MAP_TIMEOUT_MS` là `30_000` mili giây (`30` giây). Các mặc định này đảm bảo lập bản đồ trang trả về sitemap và đồ thị liên kết có cấu trúc nhanh chóng thay vì thu thập toàn bộ tên miền mãi mãi.

### `bs_run` có xóa hay bảo toàn hàng rào code khi nén Markdown?

`bs-core::compact.rs` theo dõi độ rộng hàng rào động trên cả năm trình quét để khối code không bao giờ bị cắt ngang giữa hàng rào làm hỏng dựng Markdown phía sau. Chuỗi thông tin ngôn ngữ được làm sạch về các ký tự định danh an toàn (`[a-zA-Z0-9_+#.-]`, tối đa 32 ký tự).

### `bs mcp` xử lý `no_fallbacks` như thế nào?

Khi bật `no_fallbacks` trong `McpConfig`, `bs` bỏ qua các user agent xem trước liên kết dự phòng nếu nguồn gốc chặn lần fetch chính. Hãy dùng nó khi bạn muốn hành vi HTTP đơn chiến lược nghiêm ngặt trong môi trường nhạy cảm tuân thủ.

### `bs mcp` có thể kết nối tới endpoint WebSocket CDP bên ngoài không?

`McpConfig` bao gồm trường `cdp_url` tùy chọn (`ws://` hoặc `wss://`) cho người dùng tự cung cấp endpoint DevTools trình duyệt riêng. Mặc định trường này là `None` và Beast Search chạy 100% không cần trình duyệt.

### Chuyện gì xảy ra khi `bs mcp` nhận thông điệp JSON-RPC lỗi cú pháp qua stdio?

Máy chủ trả về đối tượng lỗi JSON-RPC hợp lệ mà không làm sập vòng lặp hay làm hỏng các yêu cầu kế tiếp trên cùng luồng stdio. Stdout vẫn dành nghiêm ngặt cho các khung JSON-RPC hợp lệ.

### Chi phí điều phối lượt gọi công cụ `bs_run` nhanh cỡ nào?

Trong benchmark MCP ngoại tuyến `v0.5.0` (`200` lượt gọi `bs_run` tuần tự trong `benchmarks/v0.5.0.json`), `bs mcp` hoàn thành initialize trong `42.77 ms`, `tools/list` trong `0.84 ms`, và phục vụ toàn bộ `200` lượt gọi với độ trễ trung vị `0.19 ms` (`p50`) và `0.27 ms` (`p95`) ở `11.83 MiB` RSS và `0` lỗi.

### `bs mcp` tiêu thụ bao nhiêu RAM khi nhàn rỗi?

Sau `initialize`, `bs mcp` giữ khoảng `10.86 MiB` RSS (`11.05 MiB` sau `tools/list` và `11.83 MiB` sau `200` lượt gọi `bs_run` ngoại tuyến). Con số này chỉ là một phần nhỏ so với máy chủ MCP trình duyệt chạy Chromium điển hình.

### `bs mcp` có ghi gì xuống đĩa khi gọi `tools/list` hoặc action `bs_run` chỉ đọc không?

Không. `tools/list`, `status`, `help` và các lượt tra cứu chỉ đọc tránh tạo tệp trạng thái khi chưa có trên đĩa, tuân thủ `readOnlyHint: true` và chạy tốt trong container Docker `--read-only`.

### `DEFAULT_LIMIT` khác gì `max_chars` khi phân tích bảng HTML rất lớn?

Bảng lớn giữ nguyên tiêu đề pipe Markdown căn chỉnh (`| --- |`), loại bỏ bảng chỉ dùng để dàn bố cục, xử lý tiêu đề `<thead>` nhiều dòng và giới hạn các ô rowspan quá dài (`>200` ký tự) trước khi áp dụng `max_chars` hoặc `budget_tokens`. Cách này giữ tính dễ đọc dạng bảng mà không lãng phí hàng nghìn token cho HTML đệm lồng nhau.

### `bs mcp` ngăn các phản hồi `bs_run` lớn làm tràn stdio bằng cách nào?

Mọi nội dung xuất ra đều đi qua `DEFAULT_MCP_MAX_CHARS` (`120_000` ký tự) cộng bước nén `compact_output` khi bên gọi bỏ trống giới hạn tường minh. Nếu bên gọi thực sự cần đọc tiếp tài liệu khổng lồ, `PageCache` mở các con trỏ tiếp nối theo độ lệch ký tự tất định.

### Sự khác biệt giữa `BS_POLICY_PROFILE=read-only` và `readOnlyHint: true` là gì?

`readOnlyHint: true` là chú thích giao thức MCP mô tả hợp đồng không đột biến của `bs_run` trên cả 53 action. `BS_POLICY_PROFILE=read-only` tiến xa hơn một bước bằng cách tắt hẳn `watch`, `analytics` và `local` để agent thậm chí không thể kiểm tra tệp cục bộ, lịch sử theo dõi hay số liệu sử dụng.

### Tôi có thể tắt riêng một action ồn ào mà không phải liệt kê 52 action còn lại không?

Có. Đặt `BS_DENY_ACTIONS=local,osint` (cách nhau bằng dấu phẩy) trong môi trường máy chủ MCP. Mọi action khác vẫn khả dụng tự động vì `deny_actions` ghi đè cấu hình đầy đủ mặc định.

### Tôi có thể chỉ mở một tập con nhỏ các action cho một subagent chuyên biệt không?

Có. Đặt `BS_ALLOW_ACTIONS=search,fetch,extract,docs` trong cấu hình máy chủ MCP của subagent đó. Chỉ bốn action đó mới được thực thi; mọi `action` khác trả về `ErrorEnvelope` bị từ chối theo chính sách sạch sẽ.

### `BS_ALLOW_ACTIONS` và `BS_DENY_ACTIONS` tương tác với `batch` ra sao?

Từng bước bên trong DAG `batch` đều được kiểm tra riêng lẻ theo `ActionPolicy` đang hoạt động. Agent không thể lén đưa action bị cấm vào danh sách bước `batch` để vượt qua hạn chế khởi động.

### `bs_run` có tự động chuẩn hóa tên action cũ không?

Có. `normalize_tool_name` ánh xạ dấu phân cách cũ hoặc cách viết CLI gạch nối (như `site-check` → `site_check` hay `skill-search` → `skill_search`) sang tên action gạch dưới chuẩn một cách mượt mà.

### `recipes/*.json` liên quan gì tới DAG `batch`?

Mỗi tệp trong `recipes/` là một bản thiết kế quy trình nhiều bước tái sử dụng được mà bạn có thể chạy trực tiếp bằng `bs` hoặc chuyển thể thành lượt gọi DAG `batch` của `bs_run`. Ví dụ gồm `security-advisory-brief.json`, `founder-launch-scan.json` và `paper-code-audit.json`.

### Làm cách nào để chạy máy chủ MCP Streamable HTTP an toàn trên localhost?

Truyền `bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"`. Luôn gắn vào `127.0.0.1` (không dùng `0.0.0.0`) trừ khi bạn đặt rõ lớp kết thúc TLS và xác thực mạnh phía trước.

### `bs mcp --http` có nhận yêu cầu thiếu bearer token khớp khi đã đặt `--auth-token` không?

Không. Mọi yêu cầu thiếu hoặc sai bearer token đều bị từ chối ngay trước khi gọi bất kỳ action `bs_run` nào.

### Chuyện gì xảy ra nếu một bước `batch` lỗi giữa chừng DAG 32 bước?

Tùy theo phụ thuộc giữa các bước, các nhánh độc lập vẫn hoàn tất trong khi các bước phía sau phụ thuộc `id` lỗi sẽ báo lỗi phía trên sạch sẽ mà không nuốt lỗi âm thầm. Mỗi bước giữ nguyên trạng thái và phong bì lỗi có cấu trúc riêng.

### `WorkLimiter` bảo vệ `bs mcp` khỏi quá tải ra sao?

`WorkLimiter` giới hạn số tác vụ tốn kém chạy đồng thời trong tiến trình máy chủ MCP để một đợt gọi công cụ song song đột biến không thể làm cạn kiệt socket OS, bộ mô tả tệp hay bộ nhớ.

### Phản hồi `bs_run` có tất định khi đọc nguồn ngoại tuyến không?

Có. Các action ngoại tuyến (`status`, `help`, `apis`, `free`, `fonts`, `colors`, `git`, `local` và lát `PageCache` đã lưu) sinh đầu ra có cấu trúc ổn định cho cùng đầu vào.

### `bs_run` có hỗ trợ gợi ý định dạng đầu ra `extract` bên trong `fetch` không?

Có. Bên gọi có thể yêu cầu định dạng Markdown, văn bản hoặc có cấu trúc ngay trên `fetch` (hoặc chuyển thẳng tới `extract`) và áp bộ lọc `css_selector` trực tiếp trên ảnh chụp HTML đã lưu cache.

### Làm sao để agent biết đầu ra của action có bị cắt gọn không?

Kiểm tra chân trang phân trang/cắt gọn nằm ngoài lát nội dung bị cắt. Khi `PageCache` còn nội dung phía sau, chân trang cung cấp chính xác tham số độ lệch kế tiếp để đọc tiếp.

### Tại sao `bs mcp` chỉ bật `onboarding_hint()` khi được yêu cầu?

Giữ `show_onboarding_hint` ở chế độ chủ động bật tránh chèn lời chào lặp lại vào mọi phiên CI tự động hoặc agent sản xuất. Khi bật ở lần chạy đầu, nó in bốn tùy chọn ngắn gọn không đòi key/OTP và chỉ cách tắt qua `bs config set first_run_seen true`.

### Làm cách nào để gỡ lỗi đúng schema action `bs_run` mà trình khách đang thấy?

Chạy `bs mcp`, gửi yêu cầu JSON-RPC `tools/list` và kiểm tra đối tượng `inputSchema` trả về cho `bs_run`. Bạn có thể xác thực schema đó ngoại tuyến bất cứ lúc nào theo quy tắc JSON schema `strict: true` bằng `jsonschema` tiêu chuẩn của Python.

## 4. Toàn bộ 53 Action chuẩn

### Action `search` làm gì?

Action `search` truy vấn nhiều công cụ tìm kiếm công khai mà không cần API key và trả về kết quả xếp hạng, loại trùng gồm tiêu đề, URL và đoạn trích gọn. Mặc định trả `8` kết quả (`MAX_LIMIT = 20`) và cắt đoạn trích ở `500` ký tự để phản hồi luôn gọn trong cửa sổ ngữ cảnh agent.

### Những tham số và bộ lọc nào dùng được với `search`?

Bạn truyền `query` cùng các tùy chọn `limit`, `text_only`, `max_chars`, `budget_tokens` và `wrap_untrusted`, cộng bộ lọc miền (qua `params_json`) như độ mới, ngôn ngữ hoặc giới hạn tên miền. Khi `SessionDedup` bật trong MCP, truy vấn lặp lại tự động ẩn URL đã xuất hiện trước đó trong phiên.

### `search` xử lý kết quả rỗng, giới hạn tốc độ hay chế độ ngoại tuyến thế nào?

Nếu một công cụ nguồn trả về `429 Retry-After` hoặc chặn mềm, `search` tự chuyển sang công cụ anh em khỏe mạnh thay vì thất bại ngay. Dưới `BS_OFFLINE=1`, lệnh trả về phong bì lỗi ngoại tuyến sạch thay vì treo chờ socket mạng.

### Action `search_batch` làm gì?

`search_batch` thực thi tối đa `5` truy vấn tìm kiếm độc lập (`MAX_BATCH_QUERIES = 5`) song song và gom kết quả xếp hạng vào một lời gọi MCP duy nhất. Cách này tiết kiệm vòng lặp khi bạn cần nhiều góc nhìn cùng lúc (ví dụ tài liệu, issue và nhật ký thay đổi).

### Khi nào nên chọn `search_batch` thay vì `batch`?

Dùng `search_batch` bất cứ khi nào mọi bước chỉ là truy vấn tìm kiếm web độc lập không có phụ thuộc giữa các kết quả. Chuyển sang `batch` nếu bước sau phải fetch URL khám phá từ bước tìm kiếm trước qua `$prev.<id>`.

### Action `fetch` làm gì?

`fetch` tải URL HTTP/HTTPS đích bằng giả lập TLS và ghim DNS `PinnedResolver` an toàn SSRF, rồi trả về Markdown sạch, văn bản thuần hoặc HTML thô. Lệnh xử lý chuyển hướng an toàn bằng cách gỡ tiêu đề nhạy cảm khi đổi nguồn gốc và kiểm tra lại từng bước nhảy theo dải CIDR riêng tư/siêu dữ liệu bị chặn.

### `fetch` tương tác với `PageCache` và `css_selector` như thế nào?

Trang đã tải được lưu trong `PageCache` và phân trang theo lát `40_000` ký tự an toàn UTF-8 kèm `snapshot_hash` tất định. Truyền `css_selector` đọc thẳng từ `PageCache` để bạn truy vấn nhiều vùng DOM khác nhau của cùng trang mà không tải lại qua mạng.

### Chuyện gì xảy ra khi `fetch` gặp địa chỉ IP bị chặn hoặc riêng tư?

`bs-core::ssrf` từ chối loopback, mạng riêng RFC 1918, endpoint siêu dữ liệu link-local (bao gồm `168.63.129.16/32`), dải tài liệu dự phòng (`3fff::/20`, `2001:20::/28`) và các đường vòng IPv4-mapped IPv6. Nó trả về phong bì lỗi SSRF rõ ràng trước khi mở socket tới đích bị chặn.

### Action `fetch_batch` làm gì?

`fetch_batch` lấy tối đa `8` URL (`MAX_BATCH_URLS = 8`) đồng thời trong một lần gọi `bs_run` đồng thời áp dụng `MAX_CONCURRENT_PER_HOST = 2`. Mỗi mục báo nội dung trích xuất hoặc phong bì lỗi riêng để một trang chậm hay `404` không làm mất bảy kết quả còn lại.

### Tại sao `fetch_batch` bị giới hạn 8 URL và 2 yêu cầu đồng thời mỗi host?

Giới hạn kích thước lô và mức đồng thời mỗi host bảo vệ cả ngân sách bộ mô tả tệp cục bộ lẫn máy chủ gốc khỏi bão yêu cầu vô ý. Nó cũng giữ phản hồi gộp gọn trong `DEFAULT_MCP_MAX_CHARS`.

### Action `extract` làm gì?

`extract` chuyển đổi trang HTML, JSON, XML, CSV, TOML, YAML và PDF có lớp văn bản sang Markdown sạch hoặc dữ liệu có cấu trúc bằng các bộ phân tích tất định pure-Rust. Công cụ chạy một bộ tinh gọn khả năng đọc duy nhất (`dom_smoothie` tích hợp với `prune.rs`), bảo toàn hàng rào code và hỗ trợ cắt lát JSON `jaq-core`.

### `extract --mode structured` trả về gì?

Truyền `--mode structured` trích xuất siêu dữ liệu có cấu trúc, `JSON-LD`, thẻ Open Graph/Twitter, bảng, hydration blobs và các trường có điểm tin cậy (`0.0..1.0`). Tính năng hoạt động đồng nhất khi ngoại tuyến trên nội dung cục bộ hoặc ảnh chụp HTML nội tuyến mà không tải mô hình nơ-ron.

### `extract` xử lý biểu thức `jaq` an toàn như thế nào?

Việc đánh giá `jaq-core`/`jaq-std`/`jaq-json` áp dụng danh sách cho phép AST nghiêm ngặt cấm vòng lặp vô hạn (`while`, `until`, `repeat`), bom đệ quy và hàm I/O. Kích thước đầu vào, số lượng đầu ra và byte đầu ra đều bị chặn trần để biểu thức độc hại không treo máy hay cạn bộ nhớ.

### Action `map` làm gì?

`map` khám phá phân cấp URL của trang bằng cách kết hợp sitemap, gợi ý `robots.txt` và duyệt liên kết có giới hạn tới `MAX_MAP_URLS = 100` trong `MAX_MAP_TIMEOUT_MS = 30_000`. Công cụ chuẩn hóa URL chặt chẽ để bỏ tham số theo dõi và bẫy crawler, đồng thời nhận diện tệp `AGENTS.md` khi có mặt.

### `map` có áp dụng kiểm tra SSRF trên mục tiêu chuyển hướng tìm được không?

Có. Mọi lượt tải sitemap và bước nhảy chuyển hướng đều đi qua `PinnedResolver` và chuẩn hóa URL trước khi vào hàng đợi thu thập, đảm bảo sitemap độc hại không thể lừa `bs` dò địa chỉ host nội bộ.

### Action `research` làm gì?

`research` điều phối một bản tóm tắt có trích dẫn cấu trúc qua nhiều truy vấn web đối chiếu chéo bằng hybrid BM25F và hợp nhất thứ hạng nghịch đảo (RRF), loại trùng MinHash và đóng gói nhận biết token. Công cụ ưu tiên nhận định gốc, mới và nhất quán thay vì lặp lại một bài blog chất lượng thấp.

### `research` xử lý `--budget-tokens` và `--offline` ra sao?

Truyền `--budget-tokens` đóng gói bằng chứng giá trị cao nhất bằng bảo toàn đầu-giữa-cuối và `source_refs` phạm vi khối để trích dẫn còn nguyên khi giới hạn chặt. Dưới `--offline`, `research` chỉ làm việc trên nguồn đã lưu cache hoặc cung cấp sẵn với zero lưu lượng mạng ra ngoài.

### Điều gì làm `research` khác một lượt gọi `search` đơn lẻ?

`search` trả về danh sách phẳng các liên kết và đoạn trích cho một truy vấn. `research` mở rộng góc tiếp cận, loại bỏ trang gần giống nhau, kiểm tra đồng thuận chéo nguồn, lọc rác boilerplate và tổng hợp gói nghiên cứu có trích dẫn sẵn sàng để suy luận.

### Action `batch` làm gì?

`batch` thực thi tối đa `32` bước quy trình dưới dạng DAG với `id`, `depends_on`, nội suy thoát chuỗi JSON `$prev.<id>`, `select` và `compact`. Các bước độc lập chạy song song trong phạm vi `MAX_CONCURRENT_PER_HOST = 2` và tổng thời gian chờ `120_000 ms`.

### `batch` có thể tự gọi chính nó đệ quy không?

Không. `batch` đệ quy bị loại khỏi `52` action lá được phép trong `BS_RUN_BATCH_ACTIONS`. Gọi `batch` trong một bước `batch` sẽ trả về lỗi xác thực sạch ngay lập tức.

### `batch` có tôn trọng `allow_local_roots` và chặn nhiễm bẩn không?

Có. Đầu ra từ bước từ xa bị đánh dấu nhiễm bẩn nên không thể nội suy vào đối số đường dẫn cục bộ (`local.*`, `pkg.manifest`, `colors.from_image`, `design.lint`, `skill_search.{target,verify_pin}`, `git.{target,subpath}`). Mỗi bước cũng được kiểm tra riêng theo `ActionPolicy`.

### Action `git` làm gì?

`git` kiểm tra kho mã cục bộ hoặc qua siêu dữ liệu công khai để xem giải phẫu kiến trúc, tầm quan trọng tệp theo PageRank, gợi ý ADR, diff thực thể ngữ nghĩa (`skeleton.rs`, zero C FFI), truy vấn lịch sử commit (`--since`, `--author`, `--path`) và biên nhận `estimated_tokens_saved`. Công cụ cũng kiểm tra sự hiện diện của `AGENTS.md` và nguyên tắc changelog/SemVer.

### `git` có bị chặn bởi `allow_local_roots` trong chế độ MCP không?

Có. Cả `ingest`, `diagram` và `wiki` đều xác thực đường dẫn cục bộ theo `allow_local_roots` với zero rò rỉ kênh phụ `.exists()` khi đường dẫn nằm ngoài gốc được phép. Mặc định (`allow_local_roots = []`), kiểm tra kho cục bộ bị từ chối sạch trong MCP cho tới khi bật rõ ràng.

### `git` xử lý ẩn bí mật và commit thiếu tác giả thế nào?

`git` mặc định ẩn các bí mật phát hiện được trừ khi ghi đè rõ bằng CLI (`--no-redact`), và xử lý phòng vệ commit có `author: null` mà không gây panic.

### Action `docs` làm gì?

`docs` kéo tài liệu framework, thư viện, ngôn ngữ và API mới nhất từ cơ quan đăng ký chính thức và chỉ mục tài liệu trực tiếp mà không phụ thuộc mốc thời gian huấn luyện cũ của mô hình. Công cụ trích xuất đoạn Markdown súc tích và ví dụ code sát truy vấn.

### Các tài liệu ngoại tuyến hoặc tuyển chọn nào bổ sung cho tra cứu `docs` trực tiếp?

Bên cạnh nguồn trực tiếp, `docs` tích hợp mẫu và siêu dữ liệu cho hệ sinh thái tài liệu lập trình như ví dụ ngắn kiểu `tldr-pages`, siêu dữ liệu tương thích trình duyệt và tham khảo thư viện chuẩn. Mọi yêu cầu ra ngoài đều tuân thủ kiểm tra SSRF (`PinnedResolver`).

### Chuyện gì xảy ra nếu `docs` không tìm thấy gói khớp chính xác?

Lệnh trả về danh sách ứng viên sạch và gợi ý tự sửa `did_you_mean` thay vì bịa đặt chữ ký API không tồn tại. Bạn có thể tinh chỉnh tên gói hoặc tra cứu bằng từ khóa rộng hơn để nhận tài liệu chính thức gần nhất.

### Action `pkg` làm gì?

`pkg` kiểm tra siêu dữ liệu gói phần mềm, giấy phép, tín hiệu lỗi thời/bảo mật và tuân thủ chính sách trên các hệ sinh thái. Trên CLI, lệnh hỗ trợ `--sbom`, `--policy`, `--allow-copyleft` và `--lint-actions` để giữ vệ sinh chuỗi cung ứng kho mã.

### Tại sao `pkg` `manifest` bị chặn khi `allow_local_roots` rỗng?

Đọc tệp manifest cục bộ (`package.json`, `Cargo.toml`, `pyproject.toml`) chạm vào hệ thống tệp máy chủ, nên chế độ MCP áp dụng `allow_local_roots` và chặn taint giống hệt `local`.

### `pkg` có hoạt động tốt khi ngoại tuyến với kiểm tra manifest cục bộ không?

Có, khi `allow_local_roots` bao gồm thư mục dự án, kiểm tra manifest tĩnh và chính sách giấy phép chạy hoàn toàn ngoại tuyến mà không gọi registry bên ngoài.

### Action `dataset` làm gì?

`dataset` tìm tập dữ liệu mở trên các cổng công khai kèm xếp hạng chéo nguồn, hiển thị giấy phép, đoạn xem trước và kiểm tra chất lượng heuristic lấy cảm hứng từ schema danh mục dữ liệu hiện đại (chủ sở hữu, trường schema, độ mới).

### `dataset` có tự tải tệp huấn luyện nhiều gigabyte không?

Không. `dataset` luôn chỉ đọc và ưu tiên siêu dữ liệu, trả về URL, giấy phép, schema và bản xem trước gọn để bạn chủ động quyết định có tải tệp đầy đủ hay không.

### Action `apis` làm gì?

`apis` tìm kiếm thư mục API công khai tuyển chọn gồm hàng nghìn endpoint kèm yêu cầu xác thực, trạng thái HTTPS, gợi ý CORS và lọc danh mục. Công cụ vận hành nhanh, chỉ đọc từ danh mục cục bộ nên tốn zero độ trễ mạng.

### `apis` có giúp tìm API không cần key để dựng mẫu không?

Có. Bạn có thể lọc trực tiếp các API không đòi API key (`auth: none`) để nhanh chóng ghép stack khởi đầu 0 đồng cho script, agent hoặc hackathon.

### Action `free` làm gì?

`free` duyệt công cụ lập trình miễn phí tuyển chọn, nhà cung cấp hosting, cơ sở dữ liệu, dịch vụ CI và giải pháp mã nguồn mở thay thế. Công cụ giúp đội ngũ dựng kiến trúc không tốn phí thay vì đọc các bài blog giá cả lỗi thời.

### `free` có chạy ngoại tuyến khi không có mạng không?

Có. Vì truy vấn danh mục tuyển chọn đi kèm sẵn, `free` chạy tức thì khi ngoại tuyến và xuất cấu trúc tất định.

### Action `ui` làm gì?

`ui` tìm thư viện component UI tuyển chọn, preset giao diện, mẫu bố cục và khối thiết kế tối ưu chuyển đổi. Nó giúp agent và lập trình viên chọn công thức component dễ tiếp cận, đồng nhất trước khi viết code frontend.

### `ui` có chỉ đọc và chạy ngoại tuyến được không?

Có. Lệnh truy vấn danh mục thiết kế đi kèm cục bộ mà không ghi tệp vào dự án hay phát sinh yêu cầu mạng ra ngoài.

### Action `fonts` làm gì?

`fonts` khám phá cặp phông chữ mã nguồn mở, siêu dữ liệu variable font và khuyến nghị thang chữ CSS linh hoạt. Công cụ tập trung hoàn toàn vào phông web có giấy phép dễ dãi sẵn sàng cho sản xuất.

### `fonts` có tải tệp nhị phân phông chữ về máy không?

Không. `fonts` trả về siêu dữ liệu, gợi ý `@import`/ghép cặp CSS và tỷ lệ thang chữ mà không ghi tệp `.woff2` hay `.ttf` xuống đĩa.

### Action `colors` làm gì?

`colors` sinh bảng màu đạt chuẩn tiếp cận, kiểm tra tỷ lệ tương phản WCAG và tính thang sắc độ hài hòa. Công cụ hỗ trợ kiểm tra màu sắc và bảng màu hoàn toàn cục bộ.

### Tại sao `colors` `from_image` bị chặn bởi `allow_local_roots`?

Vì `from_image` đọc đường dẫn tệp ảnh từ đĩa, chế độ MCP xác thực đường dẫn đó theo `allow_local_roots` và chặn chèn taint `$prev` không đáng tin cậy từ `batch`.

### Action `design` làm gì?

`design` thu thập khoảng cách, token màu, phân cấp chữ và tín hiệu hệ thống thiết kế từ trang thực hoặc lint đầu vào design-token cục bộ thành đặc tả có cấu trúc. Công cụ kết nối trơn tru giữa kiểm toán thiết kế và viết token Tailwind/CSS.

### `design` `lint` được bảo mật thế nào trong chế độ MCP?

Khi lint đường dẫn tệp cục bộ, `design` áp dụng `allow_local_roots` và chặn taint `batch` để nội dung URL từ xa không thể dò tệp cục bộ tùy ý.

### `design` có cần Chromium headless không?

Không. Công cụ kiểm tra HTML/CSS đã tải trực tiếp bằng pure safe-Rust, tránh độ trễ khởi động trình duyệt và mức bộ nhớ hàng gigabyte.

### Action `audit` làm gì?

`audit` thực hiện kiểm toán SEO, GEO (tối ưu công cụ tạo sinh), AEO (tối ưu công cụ trả lời), khả năng tiếp cận, lỗ hổng từ khóa và danh sách kiểm tra bảo mật tĩnh trên trang web. Trên CLI, `--format sarif` xuất JSON SARIF chuẩn qua `serde-sarif`.

### `audit` có bao gồm quy tắc bảo mật frontend và API thụ động không?

Có. Danh mục tích hợp các quy tắc có cấu trúc cho tính sẵn sàng Schema.org/GEO, thực hành tốt HTML/meta, gợi ý tiếp cận và mẫu chống bảo mật API phổ biến mà không gửi payload phá hoại.

### `audit` có an toàn để chạy trên trang web không thuộc sở hữu của bạn không?

Có. `audit` hoàn toàn thụ động, chỉ đọc HTML công khai, header và siêu dữ liệu giống trình duyệt hay crawler bình thường và không bao giờ chạy khai thác hay fuzz chủ động.

### Action `news` làm gì?

`news` tổng hợp luồng RSS, Atom và JSON dạng streaming bằng `quick-xml` pure-Rust (từ chối DTD/entity, độ sâu `<= 16`) và `feed-rs`, kèm tóm tắt xu hướng và danh sách nguồn tin tuyển chọn. Công cụ thay thế crate `bs-news` cũ bên trong `bs-social::news`.

### `news` giới hạn fan-out nguồn cấp OPML như thế nào?

Nạp OPML dùng lập chỉ mục lười dạng streaming và giới hạn truy vấn ở `25` nguồn cấp (`truncated_feed_cap: 25`) đồng thời đánh dấu rõ URL dự phòng (`url_is_fallback: true`). Điều này ngăn một danh mục OPML khổng lồ làm treo một lệnh tìm kiếm đơn lẻ.

### `news` có an toàn trước bom mở rộng thực thể XML (billion-laughs) không?

Có. Bộ phân tích `quick-xml` từ chối rõ `Event::DocType`, chặn mở rộng thực thể và áp đặt giới hạn độ sâu lồng nghiêm ngặt (`<= 16`) trên mọi nguồn cấp và nguồn OPML.

### Action `reddit` làm gì?

`reddit` lấy bài đăng, luồng và bình luận Reddit công khai bằng chuỗi dự phòng đồng thời (`MAX_CONCURRENT_PER_HOST = 2`). Công cụ phân biệt rõ danh sách kết quả rỗng (`[]`) với lượt fetch bị lỗi/chặn (`None`).

### `reddit` có cần API key Reddit không?

Không cần API key bắt buộc cho đường đọc công khai. Nếu endpoint giới hạn tốc độ hoặc chặn yêu cầu không xác thực, `reddit` tự chuyển qua các tuyến dự phòng công khai hợp lệ và trả phong bì lỗi trung thực nếu mọi tuyến đều bị chặn cổng.

### `reddit` xử lý luồng bình luận rất dài ra sao?

Công cụ loại trùng mục `Comment` có kiểu, giữ phần nội dung và bình luận lồng tín hiệu cao nhất, đồng thời tôn trọng `budget_tokens` và `max_chars` để luồng lớn không tràn ngữ cảnh agent.

### Action `youtube` làm gì?

`youtube` lấy siêu dữ liệu video công khai, thông tin `oEmbed`, chương, `heatMarkers`, chuẩn hóa ID Shorts/embed/live và luồng phụ đề mà không chạy trình duyệt headless. URL phụ đề được ẩn trong nhật ký debug qua định dạng `field_with` của Rust `1.101`.

### Chuyện gì xảy ra khi video YouTube đòi xác thực hoặc PO token?

Thay vì im lặng thất bại hay tìm cách vượt cổng chống bot, `youtube` báo rõ cờ trạng thái như `auth_or_challenge_gated` hoặc `potoken_required` để bên gọi biết ngay vì sao không lấy được phụ đề hay siêu dữ liệu.

### `youtube` có tự động tải tệp video hoặc âm thanh về không?

Không. Action `youtube` luôn ưu tiên siêu dữ liệu và bản chép lời trong chế độ MCP; mọi quy trình media-sidecar tùy chọn đều là lựa chọn chủ động trên CLI và nằm ngoài các lệnh chỉ đọc mặc định.

### Action `social` làm gì?

`social` đọc hội thoại công khai trên các nền tảng microblog mở và liên kết như Bluesky, Mastodon, Lemmy, PieFed, Mbin, Misskey và kênh Telegram `/s/` công khai. Công cụ chuẩn hóa bài viết thành schema thống nhất cho giám sát đa nền tảng.

### `social` có bao giờ vượt tường đăng nhập hay tài khoản riêng tư không?

Không. Endpoint công khai chạy không cần key, còn nền tảng bị khóa cổng trả trạng thái yêu cầu xác thực trung thực trừ khi người dùng chủ động cấu hình phiên tài khoản phụ tùy chọn qua `bs auth`.

### Action `doomscroll` làm gì?

`doomscroll` tạo bản tóm tắt xung nhịp nhanh, tín hiệu cao từ các thảo luận công nghệ, mạng xã hội và cộng đồng công khai gần đây về một chủ đề. Công cụ loại trùng liên kết đăng chéo và xếp hạng chủ đề nổi lên mà không cần tổng hợp LLM.

### `doomscroll` tránh trả về spam lạc đề ồn ào bằng cách nào?

Nó kết hợp lọc độ mới đa nguồn với chuẩn hóa URL, giới hạn đa dạng tên miền và cắt gọn đoạn trích để bạn có cái nhìn sắc nét trong một lần gọi.

### Action `intent` làm gì?

`intent` nhận diện thảo luận có ý định mua, phàn nàn tính năng, điểm đau và so sánh sản phẩm trên diễn đàn/cộng đồng công khai bằng tín hiệu cảm xúc và ý định tất định (`BuyingIntent`). Tính năng hữu ích cho kiểm chứng sản phẩm và nghiên cứu đối thủ.

### `intent` có hữu ích để tìm giải pháp mã nguồn mở thay thế không?

Có. Công cụ kết hợp mượt mà với chỉ mục giải pháp mã nguồn mở thay thế tuyển chọn và tín hiệu phàn nàn cộng đồng để chỉ ra điểm người dùng không thích và lựa chọn thay thế họ đề xuất.

### Action `communities` làm gì?

`communities` khám phá các cộng đồng, diễn đàn, subreddit và máy chủ công khai đang hoạt động liên quan đến ngách hoặc từ khóa. Lệnh trả về mô tả ngắn gọn, tín hiệu hoạt động và URL trực tiếp.

### Kết quả `communities` có đảm bảo công khai và chỉ đọc không?

Có. `communities` chỉ lập chỉ mục thư mục và siêu dữ liệu cộng đồng có thể khám phá công khai, không bao giờ tham gia máy chủ, gửi tin nhắn hay chạm vào nhóm riêng tư chỉ nhận lời mời.

### Action `media` làm gì?

`media` tìm kiếm ảnh, video, vector và biểu tượng kho miễn phí có giấy phép dễ dãi dùng cho website, slide và bản mẫu. Mọi kết quả đều giữ siêu dữ liệu nguồn/ghi công để bạn xác minh quyền sử dụng trước khi phát hành tài sản.

### `media` có ghi tệp ảnh hoặc video xuống đĩa trong chế độ MCP không?

Không. Lệnh trả về siêu dữ liệu có cấu trúc, kích thước, ghi chú giấy phép và URL ở chế độ hoàn toàn chỉ đọc.

### Action `music` làm gì?

`music` tìm kiếm bản nhạc công khai/mở, tham chiếu lời bài hát, đài radio internet và hiệu ứng âm thanh (SFX) miễn phí trên các nguồn tuyển chọn. Công cụ trả về siêu dữ liệu và liên kết nguồn mà không tự động tải tệp âm thanh về.

### Kết quả `music` có tự động được phép dùng cho mục đích thương mại không?

Không. Vì giấy phép khác nhau tùy bản nhạc và nhà cung cấp (ví dụ CC0, CC-BY hoặc chỉ nghe thử), luôn kiểm tra liên kết giấy phép/ghi công trả về trước khi nhúng âm thanh vào sản phẩm thương mại.

### Action `papers` làm gì?

`papers` tìm kiếm bản tiền in học thuật và chỉ mục nghiên cứu gồm arXiv, bioRxiv, medRxiv, Crossref và OpenAlex, trả về tóm tắt, tác giả, DOI và liên kết nguồn gốc. Lệnh hỗ trợ các tiện ích xuất trích dẫn sạch như BibTeX và RIS.

### `papers` loại trùng bản tiền in và phiên bản tạp chí đã xuất bản bằng cách nào?

Công cụ chuẩn hóa DOI, tiêu đề và danh sách tác giả chéo nguồn để một bản tiền in và bản ghi Crossref tương ứng không chiếm hai vị trí kết quả trong ngân sách token chặt chẽ.

### `papers` làm gì khi một bài báo bị tường phí (paywall)?

Lệnh trả về siêu dữ liệu chính thức, tóm tắt, DOI và liên kết truy cập mở (khi có sẵn) một cách trung thực, không bao giờ tìm cách vượt tường phí hay tường đăng nhập của nhà xuất bản.

### Action `patents` làm gì?

`patents` tìm kiếm hồ sơ bằng sáng chế công khai và siêu dữ liệu để quét tiền kỹ thuật, tra cứu đơn vị sở hữu và mốc thời gian nộp đơn. Lệnh trả về tóm tắt có cấu trúc sạch và URL nguồn chuẩn mà không cần đăng ký cơ sở dữ liệu sáng chế độc quyền.

### `patents` có đưa ra tư vấn pháp lý tự do khai thác không?

Không. `patents` chỉ cung cấp hồ sơ nghiên cứu công khai; luôn tham vấn luật sư sở hữu trí tuệ có chuyên môn trước khi đưa ra quyết định về vi phạm hoặc thông qua sáng chế.

### Action `books` làm gì?

`books` tìm kiếm danh mục sách công khai và siêu dữ liệu kiểu thư viện mở để xem tiêu đề, tác giả, ISBN, năm xuất bản và bản xem trước truy cập mở. Lệnh giữ đầu ra gọn gàng và ưu tiên siêu dữ liệu trong quy trình agent.

### `books` có tải toàn văn sách điện tử có bản quyền không?

Không. Công cụ chỉ trả về siêu dữ liệu thư mục, định danh và các liên kết công khai hoặc truy cập mở hợp pháp.

### Action `academia` làm gì?

`academia` khám phá trường đại học, viện nghiên cứu (qua ROR), học bổng, kỳ thi đầu vào, chương trình trao đổi và tạp chí truy cập mở (DOAJ/OpenAIRE). Công cụ hữu ích cho sinh viên tiềm năng, nhà nghiên cứu và người lập kế hoạch tài trợ so sánh chương trình toàn cầu.

### Các nguồn `academia` có được xác minh là công khai và không cần key không?

Có. Mọi endpoint `academia` mặc định đều dựa trên sổ đăng ký công khai mở và danh mục tuyển chọn mà không yêu cầu API key trả phí.

### Action `jobs` làm gì?

`jobs` tìm kiếm bảng tuyển dụng công khai trực tiếp bằng bộ phân tích ATS pure-Rust (bao gồm nguồn cấp XML `quick-xml`, tin tuyển dụng JSON-LD và danh mục slug đa bảng), facet không LLM và phân tích tóm tắt `bs jobs --analyze`.

### `jobs` giữ truy vấn bảng ATS nhanh và có giới hạn như thế nào?

Công cụ tải lười slug bảng tuyển dụng từ danh mục đã xác minh và `sources/ats.toml`, giới hạn mức đồng thời theo host và từ chối bom DTD/entity trong nguồn XML như `workable.xml`.

### `jobs` có nộp đơn xin việc hay lưu trữ hồ sơ cá nhân (CV) không?

Không. `jobs` hoàn toàn chỉ đọc để khám phá tin tuyển dụng công khai; công cụ không bao giờ nộp đơn, tạo tài khoản hay xử lý hồ sơ cá nhân.

### Action `startups` làm gì?

`startups` theo dõi sản phẩm mới ra mắt, danh mục startup công khai, nền tảng ra mắt và hồ sơ công ty giai đoạn đầu bằng định nghĩa `sources/startup-directories.toml` tuyển chọn.

### `startups` có đòi đăng ký cơ sở dữ liệu startup trả phí không?

Không. Công cụ truy vấn trực tiếp các thư mục công khai, luồng ra mắt và nguồn siêu dữ liệu mở mà không cần API key bắt buộc.

### Action `investors` làm gì?

`investors` tra cứu danh sách nhà đầu tư công khai, lĩnh vực tập trung của VC/angel và hồ sơ pháp lý công khai để nhà sáng lập nghiên cứu mức độ phù hợp luận điểm đầu tư mà không cào cơ sở dữ liệu liên hệ riêng tư.

### `investors` có tuân thủ quy tắc dữ liệu công khai chỉ đọc không?

Có. Lệnh chỉ xuất hồ sơ quỹ, tài liệu và danh mục được công bố công khai, không bao giờ vượt tường đăng nhập hay đoán email cá nhân riêng tư.

### Action `sponsors` làm gì?

`sponsors` khám phá nhà tài trợ sự kiện, bản tin, mã nguồn mở và hội nghị đang hoạt động cùng trang tài trợ công khai và danh sách nhà tài trợ trước đây. Công cụ giúp ban tổ chức xác định các đối tác tiềm năng thực tế nhanh chóng.

### `sponsors` có tự động gửi email chào mời lạnh không?

Không. Lệnh hoàn toàn chỉ đọc để khám phá; mọi hoạt động liên hệ diễn ra bên ngoài Beast Search bằng quy trình bạn tự kiểm duyệt.

### Action `maps` làm gì?

`maps` thực hiện khám phá địa điểm và doanh nghiệp địa phương công khai kèm chi tiết vị trí, danh mục và kiểm tra website (như `--missing-website` trên CLI để tìm doanh nghiệp địa phương chưa liệt kê trang web).

### `maps` có yêu cầu API key bản đồ trả phí độc quyền không?

Không. Các truy vấn `maps` mặc định dùng nguồn địa lý/địa điểm công khai mở nên việc khám phá địa phương hoạt động ngay không cần key.

### Action `visas` làm gì?

`visas` lấy tham chiếu yêu cầu du lịch và thị thực ưu tiên trang chính phủ chính thức (`is_official_gov_url`). Lệnh làm nổi bật liên kết đại sứ quán và cơ quan xuất nhập cảnh có thẩm quyền trước các bài tóm tắt blog thứ cấp.

### Bạn có nên chỉ dựa vào `visas` trước khi đặt vé du lịch quốc tế không?

Không. Quy định thị thực thay đổi thường xuyên; hãy dùng `visas` để mở thẳng cổng chính phủ chính thức và luôn xác nhận yêu cầu nhập cảnh cuối cùng với đại sứ quán nơi đến hoặc hãng hàng không.

### Action `shop` làm gì?

`shop` so sánh danh sách sản phẩm công khai giữa các khu vực kèm giá quy đổi tiền tệ, tín hiệu tồn kho và phát hiện sàn bị khóa cổng (`detect_gated_marketplace`). Công cụ cũng hỗ trợ tra cứu linh kiện điện tử chuyên biệt qua nguồn tìm kiếm công khai.

### `shop` xử lý sàn thương mại có thử thách chống bot ra sao?

Thay vì tìm cách vượt bảo vệ chống bot, `detect_gated_marketplace` gắn cờ gọn trang bị khóa cổng và tập trung vào danh sách sản phẩm mở và nguồn cấp siêu dữ liệu dễ đọc.

### `shop` có đặt hàng hay lưu thông tin thanh toán không?

Không. `shop` hoàn toàn chỉ đọc để nghiên cứu giá và sản phẩm, không bao giờ truy cập luồng thanh toán, giỏ hàng hay thẻ tín dụng.

### Action `deals` làm gì?

`deals` tìm giảm giá, khuyến mãi và hạ giá công khai đồng thời lọc bỏ các trang săn mã rác độ tin cậy thấp qua `BLOCKED_COUPON_FARM_DOMAINS`. Trên CLI bạn có thể giới hạn kết quả bằng cờ như `--max-price`.

### Tại sao `deals` chặn các tên miền săn mã giảm giá đã biết?

Trang săn mã rác làm ngập kết quả tìm kiếm bằng mã hết hạn hoặc bịa đặt gây tốn token ngữ cảnh. Lọc bỏ chúng giúp hiển thị trang nhà bán lẻ và ưu đãi cộng đồng xác minh tín hiệu cao hơn.

### Action `watch` làm gì?

`watch` theo dõi thay đổi trên URL, giá, trạng thái có hàng lại và diff trang JSONPath/CSS bằng `WatchStateStore`. Trên CLI, lệnh hỗ trợ biểu thức đa quy tắc; trong MCP `bs_run`, lệnh chỉ kiểm tra trạng thái theo dõi ở chế độ chỉ đọc.

### `WatchStateStore` tránh tranh chấp hỏng tệp trên Windows bằng cách nào?

`WatchStateStore::save()` ghi vào tệp tạm có phạm vi PID/số thứ tự duy nhất thay vì tên `.tmp` cố định và áp dụng backoff thử lại khi đổi tên trên Windows để cập nhật đồng thời hoặc trình diệt virus không làm hỏng trạng thái.

### `watch` có bị tắt dưới `BS_POLICY_PROFILE=read-only` không?

Có. Dù `bs_run` `watch` chỉ đọc trạng thái theo dõi hiện có, đặt `BS_POLICY_PROFILE=read-only` vẫn loại bỏ hoàn toàn `watch`, `analytics` và `local` cho các triển khai bề mặt tối thiểu.

### Action `prospects` làm gì?

`prospects` khai thác tín hiệu công ty B2B/B2C công khai đúng đạo đức, ý định mua hàng và khách hàng tiềm năng từ thư mục công khai định nghĩa trong `sources/leads.toml`. Lệnh tập trung vào hoạt động doanh nghiệp công khai thay vì lập hồ sơ cá nhân xâm lấn.

### `prospects` có vẫn hỗ trợ cờ `--mode` cấp miền không?

Có. Chỉ cờ `--mode` mở máy chủ MCP lỗi thời mới bị xóa trong `v0.5.0`. Các cờ cấp miền trong `prospects` vẫn được hỗ trợ và không bị ảnh hưởng.

### Action `safety` làm gì?

`safety` kiểm tra thu hồi hàng tiêu dùng toàn cầu, nhãn thuốc, giá tham chiếu và cảnh báo an toàn thực phẩm trên `26` nguồn công khai tuyển chọn cấu hình trong `sources/safety.toml`. Công cụ phục vụ kiểm tra nhanh cho người tiêu dùng, phụ huynh và tuân thủ.

### `safety` xử lý các trang lỗi HTML `200 OK` lưu cache như thế nào?

`bs-social::safety` phòng vệ trước soft-404 gây nhầm lẫn và trang lỗi HTML trả về `200 OK` từ cổng chính phủ để phản hồi hỏng không bị đọc nhầm thành "không tìm thấy thu hồi".

### `safety` có thay thế tư vấn y tế hoặc quy định không?

Không. Lệnh tổng hợp nguồn cấp thu hồi và ghi nhãn chính thức công khai để kiểm chứng thông tin; hãy tham vấn chuyên gia y tế hoặc thông báo cơ quan chức năng cho quyết định an toàn khẩn cấp.

### Action `legal` làm gì?

`legal` tìm kiếm văn bản luật, quy định và án lệ công khai chính thức trên `7` khu vực pháp lý bằng `sources/legal.toml` (bao gồm EUR-Lex SPARQL và endpoint JSON HUDOC có cấu trúc). Lệnh trả về trích dẫn điều luật/án lệ trực tiếp và liên kết.

### `legal` có bịa đặt trích dẫn án lệ hay tóm tắt pháp lý không?

Không. Mọi kết quả đều lấy trực tiếp từ endpoint pháp lý công khai đã truy xuất và giữ nguyên URL chuẩn cùng mã định danh để bạn kiểm chứng độc lập văn bản gốc.

### `legal` có thay thế luật sư có giấy phép hành nghề không?

Không. Hãy dùng `legal` để khám phá nguồn sơ cấp và tra cứu trích dẫn nhanh chóng, không bao giờ coi là tư vấn pháp lý chính thức.

### Action `markets` (`#53`) thêm vào trong `v0.5.0` là gì?

`markets` là action `bs_run` chuẩn thứ 53 giới thiệu trong `v0.5.0`. Lệnh cung cấp tra cứu chỉ đọc về vĩ mô toàn cầu, ngân hàng trung ương, thương mại, hồ sơ SEC, mã định danh cổ phiếu, crypto/DeFi, thị trường dự đoán và danh sách trừng phạt trên `48–70+` quốc gia thuộc `6` châu lục dùng `sources/{finance,markets,trade}.toml`.

### `markets` hỗ trợ cờ nào và xử lý những đặc thù upstream nào?

Trên CLI, `bs markets` nhận `--country`, `--category`, `--limit` và `--offline`. Bên dưới, lệnh xử lý các đặc thù thực tế như header `Accept` của `BNM`, phản hồi `text/html` của `BCRP`, giải mã `windows-1251` của `CBR`, payload giới hạn tốc độ HTTP-`200` của `PortWatch`, quy tắc User-Agent/10 req/s của `SEC EDGAR` và danh sách trừng phạt streaming (`OFAC`, `UN SC`, `UK FCDO`).

### Tại sao mọi phản hồi `markets` đều kèm tuyên bố miễn trừ?

Vì `markets` hiển thị dữ liệu tham chiếu tài chính, vĩ mô, crypto và trừng phạt, lệnh áp dụng thực thi chỉ đọc và gắn kèm tuyên bố thông tin bắt buộc nêu rõ đầu ra là tra cứu dữ liệu công khai, không phải lời khuyên tài chính hay đầu tư.

### Action `osint` làm gì?

`osint` chạy tra cứu danh tính và hạ tầng công khai thụ động trên tên người dùng, tên miền, RDAP, nhật ký minh bạch chứng chỉ (CT), DNS thụ động, siêu dữ liệu BGP/ASN, ảnh chụp Wayback và phân loại IOC/mã băm (mẫu `lemmeknow`). Công cụ luôn thụ động và không phá hoại.

### `osint` có đóng gói danh sách quy tắc tên người dùng bên thứ ba trực tiếp vào binary không?

Không. Các bộ quy tắc cộng đồng khổng lồ được nạp động dưới dạng gói runtime Tier-B qua `bs sources sync` với xác minh SHA-256 và dự phòng `--offline` sạch sẽ, giữ binary cốt lõi gọn nhẹ và giấy phép minh bạch.

### `osint` có gồm phát hiện bí mật mà không làm lộ bí mật thật không?

Có. Quy tắc bí mật tĩnh lấy cảm hứng từ bộ quét danh sách cho phép cơ sở gắn cờ an toàn các mẫu thông tin đăng nhập vô tình lộ trong `redact.rs` và báo cáo bảo mật mà không in ngược giá trị bí mật thô ra nhật ký debug.

### Action `vuln` làm gì?

`vuln` truy vấn nguồn cấp lỗ hổng và khuyến cáo bảo mật gồm NVD 2.0 (hỗ trợ CVSS v4.0), CISA KEV, EPSS, OSV, GHSA, CIRCL, ENISA EUVD, `deps.dev` và `endoflife.date`. Trên CLI, lệnh hỗ trợ `--sbom-file` để đối chiếu phụ thuộc dự án với CVE đã biết.

### `vuln` ưu tiên các lỗ hổng nghiêm trọng bằng cách nào?

Bằng cách kết hợp mức độ nghiêm trọng CVSS với cờ CISA KEV (đã bị khai thác thực tế) và điểm xác suất khai thác EPSS, `vuln` giúp đội ngũ phân loại các lỗi đang bị khai thác trước các cảnh báo lý thuyết rủi ro thấp.

### `vuln` có khai thác hay quét chủ động máy chủ mục tiêu không?

Không. Lệnh hoàn toàn chỉ đọc để đối chiếu khuyến cáo và SBOM trên cơ sở dữ liệu lỗ hổng công khai.

### Action `site_check` làm gì?

`site_check` kiểm tra thụ động một website về header bảo mật HTTP, chi tiết TLS, bản ghi DNS DoH, tín hiệu quyền riêng tư/trình theo dõi (dùng quy tắc làm sạch URL lưu cache lúc chạy) và danh sách chặn mối đe dọa công khai cấu hình trong `sources/threat_feeds.toml` (giới hạn `16 MiB`).

### `site_check` có giữ tính thụ động và an toàn trước URL không đáng tin cậy không?

Có. Mọi kiểm tra ra ngoài đều tuân thủ bảo vệ SSRF `PinnedResolver`, khớp regex tuyến tính chống ReDoS và tắt mở chuyển hướng khi cần để mục tiêu thù địch không thể chiếm quyền bộ quét.

### Action `skill_search` làm gì?

`skill_search` khám phá kỹ năng cho AI agent và máy chủ MCP trên hơn `20` cơ quan đăng ký công khai và kiểm tra thụ động chúng về quyền rủi ro, kịch bản đáng ngờ hoặc dấu hiệu giả mạo trước khi cài đặt.

### `skill_search` có ghi tệp ghim ngoài ý muốn trong chế độ MCP không?

Không. Trong `v0.5.0`, MCP `skill_search` tuân thủ `readOnlyHint: true` và từ chối ghi đĩa ngoài ý muốn. Các đích cục bộ (`verify_pin`, `LocalDir`, `ZipArchive`, `McpJson` qua `target`) cũng bị chặn nghiêm ngặt bởi `allow_local_roots` và chặn taint `batch`.

### Tại sao nên kiểm tra kỹ năng bằng `skill_search` trước khi cài đặt?

Kỹ năng agent của bên thứ ba thực thi chỉ dẫn và đôi khi cả lệnh shell trong môi trường lập trình của bạn. Kiểm tra tĩnh phát hiện payload bị làm rối, giả định hệ thống tệp quá rộng và endpoint ngoài bất ngờ trước khi chúng chạm vào IDE.

### Action `local` làm gì?

`local` tìm kiếm và kiểm tra tệp trên đĩa bằng `grep-searcher` và `grep-regex` pure-Rust, lập chỉ mục `tantivy` `0.27`, siêu dữ liệu tệp/EXIF/XMP/ICC `--props`, phát hiện trùng lặp, ảnh chụp ổ đĩa ngoại tuyến, quét IOC `--scan` và kiểm tra lịch sử phiên AI cục bộ (`sessions=true`).

### Tại sao `local` bị tắt mặc định trong chế độ MCP?

Vì `allow_local_roots` mặc định là `[]` (rỗng), mọi lệnh gọi MCP `local`, bao gồm `props`, `scan` và `sessions`, đều đóng an toàn với `LOCAL_ROOT_DENIED` cho tới khi người vận hành trình chủ cấp phép rõ ràng các thư mục cụ thể. Ngay cả bên trong thư mục được phép, đường dẫn OS/thông tin đăng nhập nhạy cảm và vượt rào 8.3 Windows vẫn bị chặn.

### `local` có kéo theo phụ thuộc BoringSSL hay mạng không?

Không. `bs-local` cố ý không phụ thuộc `wreq`/BoringSSL để tìm kiếm hệ thống tệp cục bộ luôn gọn nhẹ, nhanh và hoàn toàn ngoại tuyến.

### Action `analytics` làm gì?

`analytics` kiểm tra số lượt dùng lệnh/công cụ cục bộ, độ trễ và trạng thái lưu giữ trong `redb` kèm salt xoay vòng hàng ngày bằng CSPRNG, băm `HMAC-SHA256` và TTL 90 ngày. Trong chế độ MCP `bs_run`, `analytics` hoàn toàn chỉ đọc.

### `analytics` có tạo tệp cơ sở dữ liệu nếu chưa tồn tại không?

Không. Các kiểm tra `analytics` chỉ đọc tránh tạo tệp `redb` khi chưa có trên đĩa, giữ container Docker `--read-only` và bản cài mới hoàn toàn sạch.

### Action `status` làm gì?

`status` trả về ảnh chụp sức khỏe ngoại tuyến gọn khớp với `bs status --json`, gồm phiên bản binary, đường dẫn dữ liệu/cache chuẩn, trạng thái xác minh gói Tier-A/Tier-B, tình trạng `redb` và **7 trường `RuntimeAssetsStatus`** (`probe_runtime_assets_status`).

### `status` có thực hiện yêu cầu mạng nào không?

Không. `status` chạy hoàn toàn ngoại tuyến trong trung vị ~34 ms (`benchmarks/v0.5.0.json`) và không bao giờ in bí mật hay token xác thực.

### Action `help` làm gì?

`help` trả về một thẻ khám phá súc tích (`<350` token) mô tả danh mục action `bs_run` hoặc chính xác các tham số cùng ví dụ tối thiểu cho một action được yêu cầu.

### Tại sao agent nên gọi `action="help"` thay vì đoán tham số?

Gọi `help` tốn ít token hơn việc thử lại một lời gọi sai cú pháp và đảm bảo agent thấy đúng tên tham số chuẩn, khóa `params_json` và ràng buộc chỉ đọc của binary `v0.5.0` hiện tại.

## 5. Bảo mật, SSRF, Quyền riêng tư & `bs auth`

### Beast Search đảm bảo an toàn bộ nhớ trên toàn workspace như thế nào?

Toàn bộ 14 tệp gốc crate thư viện cộng thêm `bs-cli/src/main.rs` đều khai báo `#![forbid(unsafe_code)]`, được củng cố bởi `[workspace.lints.rust] unsafe_code = "forbid"` trong `Cargo.toml`. Điều này loại bỏ hành vi không xác định từ con trỏ thô bên trong mã nguồn Beast Search và giữ dự án dễ kiểm toán theo Edition 2024 cùng MSRV `1.101`.

### `trim-paths = "object"` trong cấu hình release là gì và tại sao quan trọng?

Beast Search biên dịch binary release bằng Rust `1.101.0` và `trim-paths = "object"` trong `[profile.release]`. Loại bỏ đường dẫn thư mục dựng cục bộ khỏi tệp object giúp ngăn rò rỉ tên người dùng máy chủ hoặc đường dẫn workspace tuyệt đối vào binary phát hành và cải thiện tính tái tạo bản dựng.

### Bộ bảo vệ SSRF bảo vệ các yêu cầu HTTP ra ngoài ra sao?

Chỉ hai lược đồ `http://` và `https://` được chấp nhận cho lượt fetch ra ngoài, và `bs_core::ssrf` từ chối dải loopback, mạng riêng, link-local, CGNAT, IPv6 unique-local, IPv4-mapped IPv6, NAT64, 6to4 và siêu dữ liệu đám mây. Mọi URL đều được xác thực trước khi mở socket để tài nguyên mạng nội bộ không thể bị tiếp cận dù truy vấn hay trang web cung cấp liên kết thù địch.

### Beast Search có phòng thủ trước tấn công DNS rebinding không?

Có. Kết quả DNS được phân giải và kiểm tra trước khi kết nối, đồng thời các địa chỉ IP đã xác thực được ghim trực tiếp vào kết nối HTTP client. Nếu một hostname trộn lẫn địa chỉ công khai và riêng tư, yêu cầu bị từ chối thẳng thay vì đua một lượt tra cứu DNS thứ hai.

### Các chuyển hướng HTTP được xác thực chống SSRF như thế nào?

Mỗi bước nhảy chuyển hướng đều bị chặn bắt và chạy lại qua cùng quy tắc kiểm tra lược đồ, hostname và IP đã ghim như URL ban đầu. Chuỗi chuyển hướng cũng bị giới hạn ở `MAX_REDIRECTS = 5`, ngăn vòng lặp vô hạn và nhảy vượt ranh giới về endpoint loopback hay siêu dữ liệu.

### Đích webhook trong `bs-sdk` có được kiểm tra SSRF không?

Có. `WebhookHook` gọi `bs_core::ssrf::validate_url` trước khi gọi `WebhookTransport`, và `bs_core::ssrf::is_public_ip` được dùng chung giữa CLI/MCP fetch lẫn gửi webhook SDK. Điều này giữ thông báo hook ra ngoài không bị lợi dụng để dò dịch vụ nội bộ.

### Bộ lọc SSRF chặn những dải chuyển tiếp IPv6 nào?

Ngoài loopback chuẩn (`::1`) và unique-local (`fc00::/7`), bộ lọc kiểm tra địa chỉ IPv4-mapped IPv6 (`::ffff:0:0/96`), NAT64 (`64:ff9b::/96`) và tiền tố 6to4 (`2002::/16`). Địa chỉ IPv4 nhúng được trích xuất và kiểm tra với toàn bộ danh sách chặn IPv4 để đích riêng tư mã hóa không lọt qua.

### Tại sao các lược đồ không phải HTTP như `file://`, `gopher://` và `data:` bị từ chối?

Cho phép lược đồ tùy ý biến công cụ tìm kiếm hoặc fetch web thành trình đọc tệp cục bộ hoặc công cụ lén giao thức. Giới hạn bộ fetch mạng nghiêm ngặt ở `http://` và `https://` giữ truy xuất từ xa tách biệt sạch sẽ khỏi các action hệ thống tệp cục bộ.

### Cơ chế `allow_local_roots = []` hoạt động ra sao theo mặc định?

Mặc định, máy chủ MCP đi kèm danh sách `allow_local_roots` rỗng, nghĩa là mọi action MCP đường dẫn cục bộ đều đóng an toàn với `LOCAL_ROOT_DENIED`. Không tệp nào trên hệ thống tệp của bạn có thể đọc qua `bs_run` cho tới khi bạn cho phép rõ ràng các thư mục cụ thể trong cấu hình.

### Những action MCP nào bị kiểm soát bởi `allow_local_roots`?

Mọi nhánh đường dẫn cục bộ đều bị kiểm soát đồng nhất: `local` (bao gồm `props`, `scan` và `sessions`), `git` (`ingest`, `diagram`, `wiki`), `skill_search` (`target`, `verify_pin`), `pkg.manifest`, `colors.from_image` và `design.lint`. Không có đường vòng ẩn nào vượt kiểm tra allowlist, và `git` tránh để lộ oracle kênh phụ `.exists()` trên đường dẫn bị từ chối.

### Chặn nhiễm bẩn (taint) theo công cụ trong `batch` ngăn chặn điều gì?

Khi một DAG `batch` trộn lẫn fetch web không đáng tin cậy với các action phía sau, kiểm tra taint theo công cụ chặn đối số đường dẫn cục bộ gián tiếp (`manifest`, `from_image`, `verify_pin`, `local_dir`, `zip`, `mcp_json`, `lint`, `target`, `subpath`, `props`, `scan`) nhận đầu vào nhiễm bẩn. Điều này ngăn nội dung web bị prompt injection xoay trục sang kiểm tra tệp cục bộ trong cùng DAG.

### Những tên tệp và thư mục nhạy cảm nào luôn bị từ chối?

Ngay cả bên trong thư mục được allowlist, danh sách chặn nghiêm ngặt vẫn chặn `.git`, `.ssh`, `.env*` và kho thông tin đăng nhập phổ biến với `SENSITIVE_PATH_DENIED`. Kiểm tra đường dẫn cũng chuẩn hóa đích và phòng thủ trước vòng lặp symlink, luồng dữ liệu thay thế NTFS (ADS) và hoán đổi TOCTOU.

### Beast Search xử lý thoát symlink trên Windows và Unix thế nào?

Bộ bảo vệ đường dẫn cục bộ phân giải symlink và xác minh đích chuẩn vẫn nằm trong một gốc được cấu hình rõ trong `allow_local_roots`. Liên kết trỏ ra ngoài gốc, hoặc chuỗi tự lặp, đều bị từ chối trước khi mở nội dung tệp.

### Luồng dữ liệu thay thế NTFS (ADS) có bị chặn trên Windows không?

Có. Bộ xác thực đường dẫn cục bộ từ chối cú pháp ADS của Windows NTFS (như `file.txt:stream`) để bên gọi không thể lén đọc luồng ẩn hay vượt qua quy tắc chặn dựa trên đuôi mở rộng trên ổ NTFS.

### Tại sao Beast Search tích hợp sandbox QuickJS-NG cho thử thách?

Một số trang web công khai trả về thử thách xác minh JavaScript nhẹ trước khi phục vụ HTML. Chạy các thử thách đó bên trong runtime QuickJS-NG cô lập cho phép `bs` xử lý gọn các kiểm tra được hỗ trợ mà không cần khởi chạy trình duyệt nặng hay phơi nhiễm máy chủ.

### Những giới hạn tài nguyên nào giam giữ sandbox thử thách QuickJS-NG?

Bộ máy QuickJS-NG nhúng chạy với trần heap `16 MiB`, giới hạn stack `256 KiB` và thời gian ngắt cứng `5 s`. Nó có zero quyền truy cập hệ thống tệp, socket mạng, tiến trình con hay biến môi trường máy chủ.

### `--wrap-untrusted` giảm thiểu prompt injection bằng cách nào?

Bật `--wrap-untrusted` bọc văn bản web đã tải trong các dấu phân cách ranh giới dữ liệu không đáng tin cậy rõ ràng và vô hiệu hóa chuỗi thoát dấu phân cách bên trong nội dung từ xa. Agent ngôn ngữ phía sau có thể phân biệt chỉ dẫn công cụ với văn bản trang web bên thứ ba tin cậy hơn nhiều.

### Tôi có nên giữ `wrap_untrusted: true` bật trong cấu hình agent không?

Có, giữ `wrap_untrusted: true` làm mặc định trong yêu cầu `bs_run` được khuyến nghị mạnh bất cứ khi nào trang đã fetch đi vào cửa sổ ngữ cảnh agent. Tùy chọn tốn rất ít token nhưng tạo lớp phòng thủ cấu trúc rõ ràng trước prompt injection gián tiếp.

### Beast Search giới hạn giải nén HTTP gzip và deflate ra sao?

Phản hồi HTTP dạng streaming giới hạn giải nén gzip ở `64 MiB` để một payload nén nhỏ (bom giải nén) không làm cạn bộ nhớ máy chủ. Khi máy chủ từ xa vượt trần đó, giải mã dừng ngay và trả về lỗi giới hạn kích thước có cấu trúc.

### Cơ chế nào bảo vệ `bs skill-search` khi kiểm tra gói zip?

Kiểm tra zip áp đặt trần giải nén `16 MiB` không nén kèm từ chối nghiêm ngặt đường dẫn thoát (`..`), đường dẫn tuyệt đối và mục ký tự ổ đĩa Windows. Gói đáng ngờ thất bại trước khi ghi tệp giải nén hoặc phân tích payload quá cỡ.

### Payload PNG và ảnh được bảo vệ thế nào trong `bs colors --from-image`?

Trích xuất màu đọc payload ảnh dưới bộ bảo vệ inflate `32 MiB` và kiểm tra tiêu đề zlib `FDICT` bị cắt cụt. Điều này ngăn ảnh lỗi hoặc được tạo độc hại làm nghẽn CPU hoặc bộ nhớ trong lúc phân tích bảng màu.

### Giới hạn kích thước nào áp dụng khi xác minh và giải nén gói `bs update`?

Tự cập nhật áp trần `16 KiB` cho tệp checksum `.sha256` tải về và trần giải nén `128 MiB` cho tarball/zip phát hành. Mã băm được kiểm tra trước khi hoán đổi binary nguyên tử để bản cập nhật hỏng hay cắt cụt không bao giờ thay thế tệp thực thi đang chạy tốt.

### `quick-xml` phòng thủ trước tấn công thực thể XML bằng cách nào?

Beast Search dùng `quick-xml` dạng streaming với `overlapped-lists` bị tắt và từ chối rõ khai báo `Event::DocType`, mẹo mở rộng thực thể và độ sâu lồng vượt `16`. Điều này bảo vệ nguồn cấp RSS/Atom, sitemap và danh mục XML khỏi bom billion-laughs và treo đệ quy sâu.

### Các gói dữ liệu Tier-A `ruzstd` được giải mã an toàn ra sao?

`10` gói dữ liệu Tier-A đi kèm được giải mã bởi `ruzstd` pure-Rust (`dict_builder` bị tắt) thay vì liên kết C tùy chỉnh. Kết hợp với giới hạn tổng `15 MiB` (`636,640 B` thực tế trong `v0.5.0`), việc nạp gói luôn tất định và an toàn bộ nhớ.

### `jaq-core` được sandbox như thế nào khi cắt lát dữ liệu có cấu trúc?

Vì `jaq-core` không mở giới hạn nhiên liệu lệnh gốc, Beast Search áp dụng danh sách cho phép AST cấm `while`, `until`, `repeat` và đệ quy vô hạn. Nó cũng gỡ bỏ hàm I/O và áp trần byte đầu vào, số lượng/byte đầu ra cùng độ sâu đệ quy.

### `bs mcp --http` có yêu cầu xác thực theo mặc định không?

Có. Chạy `bs mcp --http` mặc định gắn vào loopback và yêu cầu xác thực Bearer trừ khi bạn chủ động tắt bằng `--no-auth`. Thiết kế nhằm ngăn mở nhầm máy chủ tìm kiếm cục bộ cho máy ngang hàng LAN không tin cậy hoặc script trình duyệt chéo nguồn gốc.

### Các header và giới hạn tăng cường HTTP nào bảo vệ `bs mcp --http`?

Vận chuyển HTTP MCP từ chối header `Origin` bất ngờ với `403`, áp danh sách cho phép `Host` chống DNS rebinding, giới hạn yêu cầu đến ở `1 MiB`, áp giới hạn tốc độ và cắt luồng phản hồi ở `2 MiB`. Đầu ra công cụ quá cỡ tràn gọn ra tệp tạm cô lập kèm gợi ý cắt gọn.

### Tại sao `bs_run` khai báo `readOnlyHint: true` và `destructiveHint: false`?

Toàn bộ `53` action chuẩn do `bs_run` mở đều thực hiện tìm kiếm, trích xuất, phân tích hoặc kiểm tra allowlist cục bộ chỉ đọc mà không thay đổi kho mã hay trạng thái hệ thống của người dùng. Khai báo `readOnlyHint: true`, `destructiveHint: false` và `idempotentHint: true` giúp máy chủ MCP tự phê duyệt an toàn quy trình đọc mà không cấp quyền ghi.

### Beast Search có gửi telemetry, phân tích hay ping sử dụng về máy chủ không?

Không có telemetry từ xa nào rời khỏi máy bạn theo mặc định. Beast Search không cần key, ưu tiên cục bộ và chỉ gửi yêu cầu HTTP ra ngoài tới các API công khai, nguồn cấp hoặc URL cần thiết để thực thi lệnh bạn gọi (hoặc tải tài nguyên runtime ghim tùy chọn trừ khi bị tắt).

### Spool phân tích cục bộ và salt hàng ngày CSPRNG là gì?

Sự kiện phân tích cục bộ ghi trên đĩa được băm bằng `daily_salts` sinh từ CSPRNG để mã định danh xoay vòng sạch và không thể đảo ngược từ một khóa ghi cứng công khai. Schema spool được hợp nhất với kho `redb` để bản ghi rút ra được xử lý nhất quán không thất thoát âm thầm.

### Tại sao `bs auth` tồn tại nếu Beast Search không cần key?

Tìm kiếm cốt lõi, fetch, tài liệu, bài báo, tìm kiếm cục bộ, việc làm, OSINT và YouTube chạy hoàn toàn không cần key hay đăng nhập. `bs auth` chỉ là trình trợ giúp đóng an toàn tùy chọn cho người dùng chủ động cung cấp thông tin đăng nhập tài khoản phụ để đọc mạng xã hội phi YouTube có cổng đăng nhập.

### `bs auth` hỗ trợ những nền tảng nào?

`bs auth` nhận năm slug nền tảng chỉ đọc tùy chọn: `x`, `instagram`, `linkedin`, `facebook` và `tiktok`. Truyền bất kỳ tên nào khác sẽ trả về `UNSUPPORTED_PLATFORM` với mã thoát `2`.

### Rủi ro Điều khoản dịch vụ (ToS) khi dùng `bs auth` là gì?

Xác thực đọc mạng xã hội không chính thức có thể vi phạm Điều khoản dịch vụ của nền tảng, kích hoạt giới hạn tốc độ hoặc dẫn đến khóa tài khoản. Không bao giờ lưu cookie tài khoản cá nhân hay công việc chính; chỉ dùng tài khoản phụ dùng một lần nếu bạn chọn bật, như ghi trong [`docs/auth.md`](../../docs/auth.md).

### Tại sao `bs auth set` yêu cầu `--accept-tos`?

Yêu cầu `--accept-tos` ngăn việc lưu trữ vô ý hoặc tự động thông tin đăng nhập mạng xã hội không chính thức mà thiếu sự xác nhận rõ ràng của con người về rủi ro nền tảng. Bỏ qua cờ này sẽ đóng an toàn với `TOS_NOT_ACCEPTED` (mã thoát `2`).

### Tại sao không thể truyền cookie hay token trực tiếp qua đối số CLI?

Đối số CLI thô bị rò rỉ vào lịch sử shell và danh sách tiến trình OS (`ps`, Task Manager) mà tiến trình khác hay nhật ký có thể đọc được. `bs auth set` chỉ nhận thông tin đăng nhập qua `--stdin` hoặc `--from-env <ENV_VAR>`, và từ chối nếu truyền cả hai hoặc không truyền cái nào với `INVALID_ARGS`.

### Kích thước thông tin đăng nhập tối đa mà `bs auth set` chấp nhận là bao nhiêu?

Payload thông tin đăng nhập bị giới hạn ở `64 KiB`, và đầu vào rỗng hoặc chỉ toàn khoảng trắng đều bị từ chối. Vượt quá giới hạn trả về `CREDENTIAL_TOO_LARGE` (`exit_code: 2`), còn đầu vào trống trả về `EMPTY_CREDENTIAL`.

### Beast Search mã hóa tệp xác thực tùy chọn khi sử dụng như thế nào?

Lưu trữ dự phòng mã hóa (`auth.enc`) dùng mã hóa xác thực AEAD `chacha20poly1305` pure-Rust với khóa và nonce sinh bởi CSPRNG. Can thiệp vào bản mã, nonce hay tag đều gây lỗi xác thực ngay lập tức thay vì trả bí mật bị hỏng trong im lặng.

### Chuyện gì xảy ra khi không có backend keyring OS nào khả dụng?

`bs auth set` đóng an toàn với `KEYRING_UNAVAILABLE` (mã thoát `2`) thay vì lặng lẽ thả thông tin đăng nhập xuống đĩa dạng văn bản thuần. Trên container Linux headless hay máy CI không có dịch vụ keyring hoạt động, không tệp nào được ghi trừ khi bạn chủ động chọn bật.

### Làm cách nào để chủ động bật lưu trữ tệp cục bộ trên máy headless?

Truyền cả `--accept-tos` lẫn `--allow-plaintext-auth-file` kèm `--stdin` hoặc `--from-env`. Beast Search hạn chế quyền cho người dùng hiện tại (`0600` trên POSIX hoặc SID ACL `icacls` trên Windows) và phát cảnh báo lưu trữ văn bản thuần nổi bật ở cả `set` lẫn `status`.

### Bí mật được bảo vệ trong bộ nhớ và nhật ký debug bằng cách nào?

Thông tin đăng nhập được bọc trong `SecretString` với `zeroize` khi thả để bộ nhớ bị ghi đè khi giá trị ra khỏi phạm vi. Trợ giúp `Debug` ẩn của Rust `1.101` kết xuất bí mật thành `[REDACTED]` và lược bỏ `serde::Serialize`, đảm bảo token không rò rỉ vào log `{:?}` hay JSON.

### `bs auth status` hiển thị những gì cho một nền tảng đã cấu hình?

`bs auth status` báo nền tảng đã được cấu hình chưa, `storage_mode` đang hoạt động và `account_hash` hex chữ thường rút gọn 16 ký tự (tách miền). Lệnh không bao giờ in, nhắc lại hay tái tạo cookie hoặc token gốc.

### `bs auth verify` kiểm tra điều gì?

`bs auth verify <platform>` đọc siêu dữ liệu đã lưu và bản ghi backend để xác nhận thông tin đăng nhập có thể giải mã/lấy lại được và tính toàn vẹn cùng `account_hash` khớp nhau. Nếu kiểm tra lỗi, lệnh thoát với `AUTH_VERIFICATION_FAILED` (`exit_code: 1`).

### `bs auth remove` xóa sạch thông tin đăng nhập đã lưu bằng cách nào?

`bs auth remove <platform>` xóa mục siêu dữ liệu, dọn khe keyring OS khi đang hoạt động và thực hiện ghi đè số không tối đa nỗ lực (lên đến `1 MiB`) trước khi gỡ liên kết bất kỳ tệp xác thực cục bộ nào. Điều này giảm khả năng bí mật cũ còn sót trong thư mục cache.

### `bs auth` có mở API mạng hay action MCP không?

Không. `bs_run` chỉ đọc và không bao giờ nhận, lưu, liệt kê hay trả về thông tin đăng nhập thô từ `bs auth`. Quản lý thông tin đăng nhập nằm hoàn toàn trên CLI cục bộ để AI agent không thể yêu cầu máy chủ trích xuất token.

### `bs` xác minh tài nguyên runtime `static-embed` tải về bằng cách nào?

Tài nguyên runtime được tải vào `<models_dir>/<asset>/<sha256>/<filename>` và kiểm tra với mã băm SHA-256 ghim trước khi hoán đổi con trỏ `current.json` nguyên tử. Chữ ký manifest tách rời dùng `ed25519-dalek` pure-Rust (`fail-closed` khi thiếu chữ ký bắt buộc hoặc không hợp lệ).

### Chuyện gì xảy ra nếu chữ ký manifest `static-embed` bị lỗi định dạng hoặc không tin cậy?

`FailClosedVerifier` từ chối chữ ký `ed25519-dalek` bị thiếu, cắt cụt, lỗi định dạng hoặc không tin cậy trước khi tệp nào được kích hoạt. Tài nguyên đã xác minh hiện có vẫn nguyên vẹn, và lỗi hiện trong `last_error` khi chạy `bs status --json`.

### Tôi có thể kiểm toán đúng URL và SHA-256 của bản tải `static-embed` không?

Có. [`SECURITY.md`](../../SECURITY.md) liệt kê chính xác URL công khai không xác thực và kích thước byte cho `model.safetensors` (`30,236,760` byte, SHA-256 `f65d0f325faadc1e121c319e2faa41170d3fa07d8c89abd48ca5358d9a223de2`) và `vocab.txt` (`219,690` byte). Không tệp nào yêu cầu đăng nhập hay token tài khoản.

### `bs visas` bảo vệ người dùng khỏi cổng thị thực giả mạo thế nào?

`bs visas` và `bs academia visa` giới hạn bản ghi cổng ở các tên miền chính phủ chính thức đã xác minh và lược bỏ bảng phí ghi cứng dễ lỗi thời trong im lặng. Người dùng luôn theo liên kết về thẳng trang đại sứ quán hoặc cơ quan xuất nhập cảnh có thẩm quyền.

### Đầu ra `bs safety` có được xem là lời khuyên y tế, pháp lý hay tài chính không?

Không. Mọi `SafetyReport` và bản kết xuất Markdown đều kèm `SAFETY_DISCLAIMER` nêu rõ bản ghi lấy trực tiếp từ nguồn cấp chính phủ và dữ liệu mở công khai (`openFDA`, `CPSC`, `NHTSA`, `CFPB`, `DailyMed`, `Open Food Facts` và cơ quan quản lý toàn cầu). Luôn xác nhận quyết định quan trọng với cơ quan chính thức hoặc chuyên gia có giấy phép.

### Beast Search có tích hợp bảo vệ quét bí mật khi kiểm toán kho mã không?

Có. Kiểm tra kho mã cục bộ và quy tắc bảo mật phát hiện các mẫu thông tin đăng nhập phổ biến (`ghp_`, `github_pat_`, khóa đám mây, bearer token) và ẩn giá trị nhạy cảm trước khi xuất tóm tắt. Kết hợp `bs` với trình quét bí mật CI chuyên dụng để phủ toàn diện tổ chức.

### Beast Search tránh để lại tệp tạm hay bản tải dở dang bằng cách nào?

Lượt tải ghi vào tệp tạm anh em được khóa bởi tệp `.fetch.lock` và chỉ nâng cấp qua đổi tên nguyên tử sau khi kiểm tra kích thước và SHA-256 đạt yêu cầu. Truyền tải bị gián đoạn được dọn sạch an toàn mà không làm hỏng tạo phẩm tốt gần nhất.

### Trạng thái `cargo-audit` và `cargo-deny` của `v0.5.0` ra sao?

Đồ thị phụ thuộc `v0.5.0` vượt qua `cargo-audit` với `0` lỗ hổng đã biết và `cargo deny check` với mã thoát `0` theo chính sách giấy phép `AGPL-3.0-only`. Các crate pure-Rust (`ruzstd`, `ed25519-dalek`, `chacha20poly1305`, `jaq-core`, `quick-xml`, `serde-sarif`) giữ workspace không phát sinh phụ thuộc C FFI bắt buộc mới.

### Có phụ thuộc bắc cầu C FFI có sẵn nào được ghi nhận trong `deny.toml` không?

Có. `deny.toml` ghi nhận ba chuỗi `zstd-sys` bắc cầu có sẵn từ trước (`wreq`/`wreq-util`, `tower-http -> async-compression -> compression-codecs` và `tantivy-sstable`). Beast Search thêm zero gốc C FFI bắt buộc mới trong `v0.5.0`, và `openssl-sys` không có mặt trong đồ thị phụ thuộc.

### Beast Search có vượt qua `cargo geiger` với zero khối unsafe trong mã workspace không?

Cả 14 crate trong workspace và `bs-cli/src/main.rs` đều áp dụng `#![forbid(unsafe_code)]`, mang lại `0` khối `unsafe {` trong mã nguồn gốc. Đảm bảo này được kiểm tra tự động cùng `clippy -- -D warnings` trên mọi cổng phát hành.

### Làm cách nào để báo cáo lỗ hổng bảo mật trong Beast Search?

Không mở issue GitHub công khai. Gửi báo cáo riêng tư qua GitHub Security Advisories như mô tả trong [`SECURITY.md`](../../SECURITY.md), kèm crate hoặc cờ bị ảnh hưởng, các bước tái tạo tối thiểu, `bs --version` và hệ điều hành của bạn.

## 6. `local_runtime`, Ngoại tuyến & Hiệu năng

### `local_runtime` trong Beast Search `v0.5.0` là gì?

`local_runtime` là hệ thống con pure safe-Rust trong `bs-core` xử lý lập chỉ mục ngữ nghĩa có giới hạn trên thiết bị (`static-embed`), dự phòng trích xuất có cấu trúc tất định, lưu cache tài nguyên đã xác minh và báo cáo trạng thái chỉ đọc. Hệ thống thay thế thiết kế `local_ai` cũ không còn dùng bằng các giới hạn rõ ràng và báo cáo mức sẵn sàng trung thực.

### Sự tách biệt `W05` giữa `static-embed` và `compact-extract` là gì?

Trong quá trình đánh giá thực nghiệm `W05`, `static-embed` đạt mục tiêu hữu dụng và dung lượng nên được phát hành làm tài nguyên lập chỉ mục ngữ nghĩa tùy chọn trên thiết bị (`~29 MiB` cache trên đĩa, `~3.7 MiB` nén trong bộ nhớ). `compact-extract` dạng nơ-ron nhận kết luận `NO-GO` trung thực (`compact_extract_ready: false`), do đó trích xuất có cấu trúc sử dụng các bộ phân tích tất định pure-Rust nhanh chóng mà không tải mô hình trích xuất nơ-ron.

### Tại sao `compact_extract_ready` luôn là `false` trong `v0.5.0`?

Trường này được giữ lại trong `schema/runtime_assets_status_v050.json` để tương thích schema, và báo `false` (`disabled_no_go_deterministic_fallback`) vì không có trọng số trích xuất nơ-ron nào được đóng gói hay tải về. Thay vì phát hành stub yếu kém dễ gây hiểu nhầm, `bs` chạy thẳng các bộ phân tích tất định `JSON-LD`, hydration, bảng, mật độ DOM và tài liệu.

### Dự phòng trích xuất tất định nhanh cỡ nào so với nạp mô hình?

Trích xuất tất định hoàn tất dưới `1 ms` trên trang điển hình với zero lượt tải mô hình, zero độ trễ khởi động nóng và zero yêu cầu GPU. Công cụ trích tiêu đề, tối đa `8` sự kiện chính, tối đa `8` dòng số liệu và tối đa `16` URL HTTP(S) đã loại trùng bên trong khung ranh giới dữ liệu không đáng tin cậy.

### Tải xuống `static-embed` chiếm bao nhiêu trên đĩa và trong bộ nhớ?

Tệp ghim `model.safetensors` (`30,236,760` byte / `28.84 MiB`) và `vocab.txt` (`219,690` byte / `214.5 KiB`) chiếm khoảng `29 MiB` trên đĩa trong thư mục cache OS. Lúc chạy, Beast Search nén bảng ngữ nghĩa xuống khoảng `3.7 MiB` trong bộ nhớ (`EMBED_DIM = 256`, `130` byte mỗi mục kèm tỷ lệ bán chính xác).

### `static-embed` có gọi API đám mây nào khi embedding hoặc lập chỉ mục không?

Không. Khi đã tải và xác minh SHA-256 cục bộ (hoặc khi dự phòng ngoại tuyến), mọi tra cứu embedding và phép tính độ tương đồng cosine đều thực thi hoàn toàn trên thiết bị bằng pure safe-Rust. Không văn bản tài liệu hay token truy vấn nào rời khỏi máy bạn để tạo embedding.

### Chuyện gì xảy ra khi tài nguyên `static-embed` chưa được tải về?

Beast Search suy giảm duyên dáng sang bảng embedding dự phòng tất định tích hợp sẵn (`DEFAULT_FALLBACK_VOCAB = 4096`). Tìm kiếm, trích xuất và lập chỉ mục cục bộ tiếp tục chạy ngoại tuyến mà không sập hay bị chặn chờ tải mạng.

### Những trần thực thi cứng nào bảo vệ `local_runtime` khỏi chạy quá đà?

`local_runtime` áp dụng ba hằng số thời điểm biên dịch: `MAX_CONTEXT_TOKENS = 2048`, `INFERENCE_TIMEOUT_MS = 5000` (hạn chót thực tế `5 s`) và `MAX_CONCURRENT_INFERENCES = 2` qua semaphore toàn tiến trình. Vượt quá giới hạn đó trả về các biến thể `LocalRuntimeError` có kiểu rõ ràng thay vì treo máy hay cạn bộ nhớ.

### Thư mục cache chứa tài nguyên runtime được phân giải như thế nào?

Thứ tự ưu tiên thống nhất trên mọi nền tảng: `$BS_CACHE_DIR/models`, sau đó `$XDG_CACHE_HOME/beast-search/models`, rồi `%LOCALAPPDATA%\beast-search\models` trên Windows, `~/Library/Caches/beast-search/models` trên macOS và `~/.cache/beast-search/models` trên Linux. Chạy `bs status --json` in chính xác `cache_dir` đã phân giải mà không tạo thư mục nào.

### `bs status --json` có an toàn để chạy trong môi trường chỉ đọc không?

Có. `bs status --json` thực hiện thăm dò hoàn toàn chỉ đọc đối với thư mục cache đã phân giải và không tạo hay sửa tệp nào. Lệnh trả về đầy đủ 7 trường tuân theo `schema/runtime_assets_status_v050.json`: `ready`, `version`, `bytes`, `cache_dir`, `compact_extract_ready`, `static_embed_ready` và `last_error`.

### Điều gì tắt việc tự động tải tài nguyên `static-embed`?

Việc tải xuống tự động bị bỏ qua bất cứ khi nào bạn truyền `--no-fetch-runtime` hoặc `--offline`, hoặc đặt `BS_OFFLINE=1` hay biến môi trường `CI` mang giá trị đúng (như `CI=1` hoặc `CI=true`). Trên `--quiet`, `--json`, `CI` hoặc stderr phi TTY, thông báo tiến trình tải cũng bị ẩn để stdout có cấu trúc luôn sạch.

### `bs` hoạt động ra sao trong mạng hoàn toàn cô lập (air-gapped) hoặc ngoại tuyến?

Với `--offline` hoặc `BS_OFFLINE=1`, Beast Search thực hiện zero lượt tải từ xa cho tài nguyên runtime hay API tìm kiếm trực tuyến. Bạn vẫn chạy được `bs status --json`, tìm kiếm toàn văn/regex/EXIF/trigram `bs local`, phân tích kho mã `bs git`, `bs extract` trên đầu vào cục bộ và truy vấn `10` gói dữ liệu Tier-A đi kèm (`636,640 B`).

### `10` gói dữ liệu Tier-A đi kèm là gì và sao chúng lại nhỏ như vậy?

Gói Tier-A đóng gói danh mục dữ liệu mở tuyển chọn (nghiêm ngặt `CC0-1.0` hoặc `Unlicense`) nén bằng `ruzstd` pure-Rust ngay trong kho mã và pipeline dựng. Trên cả `10` gói, tổng kích thước nén chỉ là `636,640 B`, đúng `4.05%` ngân sách trần cứng `15,728,640 B` (`15 MiB`).

### Hai tiến trình `bs` có thể dùng chung cache tài nguyên runtime an toàn không?

Có. Lượt tải tài nguyên giữ tệp khóa `.fetch.lock` anh em trước khi ghi vào đường dẫn dàn dựng tạm, xác minh mã băm SHA-256 và cập nhật `current.json` bằng thao tác đổi tên nguyên tử có thử lại. Các tiến trình song song chờ ngắn gọn hoặc đọc ảnh chụp `current.json` đã xác minh gần nhất mà không gặp tệp ghi dở.

### `static-embed` có yêu cầu GPU, CUDA, ROCm hay NPU không?

Không. `static-embed` dùng số học CPU pure-Rust (`EMBED_DIM = 256`) mà không cần trình điều khiển GPU, bộ CUDA hay runtime ML gốc động nào. Nó chạy đồng nhất trên laptop, container tối giản, CI runner và máy trạm lập trình.

### Sự khác biệt giữa `DEFAULT_ASSET_MAX_BYTES` và `DEFAULT_MANIFEST_MAX_BYTES` là gì?

`DEFAULT_ASSET_MAX_BYTES` giới hạn mỗi tệp nhị phân tài nguyên runtime tải về ở `64 MiB`, còn `DEFAULT_MANIFEST_MAX_BYTES` giới hạn siêu dữ liệu manifest JSON ở `256 KiB`. Cả hai giới hạn ngăn endpoint cấu hình sai hoặc độc hại làm đầy ổ đĩa.

### Kích thước binary release ghi nhận của `bs` `v0.5.0` là bao nhiêu?

Trong bản chụp pre-PGO `benchmarks/v0.5.0.json`, `target/release/bs.exe` đo được `30.98 MiB` (`32,488,960` byte), dựng với `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"` và `trim-paths = "object"`. Bản chụp phát hành LLVM PGO cuối cùng của `v0.5.0` cập nhật trực tiếp con số đó trong [`BENCHMARKS.md`](../../BENCHMARKS.md).

### Thời gian khởi động lạnh của `bs --version` và `bs status --json` nhanh cỡ nào?

Trong bản chụp Windows 11 pre-PGO đã ghi nhận (`n = 15`), `bs --version` đạt trung vị `33.57 ms` (`MAD 2.52 ms`, TB `38.46 ms`, p95 `57.19 ms`), còn `bs status --json` đạt trung vị `33.76 ms` (`MAD 1.75 ms`, TB `34.59 ms`, p95 `40.17 ms`). Vì `bs` là một binary Rust gốc duy nhất nên không tốn chi phí khởi động trình thông dịch.

### Độ trễ và dung lượng RSS của MCP `bs_run` là bao nhiêu?

Qua `200` lượt gọi `bs_run` ngoại tuyến (`MCP 2025-11-25`) trong bản chụp đã ghi nhận, `bs_run` đạt trung vị `0.19 ms` `p50` và `0.27 ms` `p95` với `0` lỗi. RSS đỉnh chỉ tăng nhẹ từ `10.86 MiB` sau init và `11.05 MiB` sau `tools/list` lên `11.83 MiB` (`12,402,688` byte đỉnh).

### Beast Search có rò rỉ bộ nhớ trong các phiên MCP kéo dài không?

Trong bài kiểm thử ngâm RSS `1,000` yêu cầu đã ghi nhận, bộ nhớ ổn định ở `18.59 MiB` với độ trôi `-1.14%` xuyên suốt lượt chạy, nằm gọn trong ngưỡng `< 5%`. Bộ đệm có giới hạn, tệp tràn cho phản hồi quá cỡ và trần đồng thời nghiêm ngặt ngăn heap phình vô hạn.

### `#[optimize(size)]` và `#[optimize(speed)]` của Rust `1.101.0` giúp hiệu năng ra sao?

Các vòng lặp nóng gồm phân tích, chuẩn hóa URL, xếp hạng BM25F/RRF/SimHash và tìm kiếm cục bộ được gắn `#[optimize(speed)]` để ưu tiên thông lượng. Màn hình trợ giúp CLI ít dùng, danh mục tĩnh và bộ định dạng TUI dùng `#[optimize(size)]` để đường lạnh không làm phình bộ đệm lệnh hay kích thước binary.

### Vai trò của LLVM PGO và fat LTO trong bản dựng release `v0.5.0` là gì?

Bản phát hành sản xuất kết hợp `[profile.release]` (`lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`, `trim-paths = "object"`) với tối ưu hóa hướng dẫn theo hồ sơ (`-Cprofile-generate` → tải đại diện → `llvm-profdata merge` → `-Cprofile-use`). PGO cải thiện bố cục nhánh trên đường nóng trích xuất, xếp hạng và điều phối MCP mà không thêm phụ thuộc runtime.

### Tại sao có cấu hình `[profile.ci-release]` riêng trong `Cargo.toml`?

`[profile.ci-release]` kế thừa `[profile.release]` nhưng chuyển sang `lto = "thin"` và `codegen-units = 16`. Điều này giữ thời gian dựng PR và CI nhanh trong khi dành bản dựng fat-LTO đơn codegen-unit cho binary phát hành cuối cùng.

### `bs local` giữ tốc độ nhanh trên kho mã lớn và kho ghi chú ra sao?

`bs local` truyền luồng kết quả qua `grep-searcher` và `grep-regex` kèm tăng tốc posting trigram tùy chọn và cờ lọc chặt (`--ext`, `--min-size`, `--max-size`, `--mime`). Vì `bs-local` không dính phụ thuộc HTTP/BoringSSL nặng, tìm kiếm cục bộ luôn nhẹ và phản hồi nhanh.

### `bs_run` giữ chi phí token MCP nhàn rỗi thấp bằng cách nào?

Chỉ mở một công cụ `bs_run` duy nhất thay vì hàng chục schema công cụ MCP giữ chi phí prompt ban đầu của trình chủ cực nhỏ ở mỗi lượt. Kết hợp `text_only: true`, `budget_tokens` và tóm tắt tệp tràn gọn, agent có thể chạy DAG nghiên cứu nhiều bước mà không phá vỡ ngân sách ngữ cảnh.

### Điều gì xảy ra khi một phản hồi vượt quá ngân sách đầu ra hoặc token?

Thay vì cắt mù giữa cấu trúc hay đổ hàng megabyte vào ngữ cảnh agent, Beast Search đóng gói kết quả xếp hạng khớp `budget_tokens` và ghi payload quá cỡ ra tệp tràn cô lập kèm gợi ý cắt gọn và đường dẫn đọc tiếp.

### `bs` có chạy OCR hay suy luận Vision trên PDF quét không?

Không. `v0.5.0` không đóng gói mô hình OCR hay Vision. Khi `pdf_oxide` gặp trang PDF, `bs` phát hiện trung thực trang quét so với trang có văn bản để bên gọi biết khi nào có lớp chữ nhúng và khi nào trang chỉ chứa ảnh raster.

### Beast Search tránh khởi chạy trình duyệt headless cho mọi lượt fetch bằng cách nào?

Đa số trang tài liệu, blog, bài báo và API hiện đại trả HTML, JSON-LD, hydration blob hoặc RSS dùng ngay được qua HTTP. Nhờ kết hợp dấu vân tay TLS `wreq`, trích xuất `dom_smoothie`/CETD và trình giải thử thách QuickJS-NG sandbox, `bs` tránh được chi phí RAM hàng trăm megabyte và độ trễ khởi động của Chromium cho các lượt đọc thông thường.

### Khi nào nên xóa hoặc dời `BS_CACHE_DIR`?

Đặt `BS_CACHE_DIR` nếu bạn muốn CI runner, container hoặc máy đa người dùng dùng chung volume cache bền vững giữa các lần chạy. Để giải phóng dung lượng đĩa, hãy dừng tiến trình `bs` đang chạy và xóa thư mục con `models/`; `bs` sẽ dự phòng ngoại tuyến sạch sẽ hoặc tải lại tài nguyên đã xác minh ở lần chạy trực tuyến tới.

### `bs status --json` có kiểm tra từng byte của `static-embed` ở mỗi lần gọi không?

Không, `bs status --json` được thiết kế để chạy nhanh (trung vị `~33.76 ms`) và chỉ đọc, nên lệnh chỉ quét siêu dữ liệu thư mục giới hạn độ sâu (`STATUS_SCAN_MAX_DEPTH = 4`) và kiểm tra khả năng đọc manifest `current.json`. Xác minh toàn bộ SHA-256 diễn ra lúc tải xuống/nâng cấp và trước khi kích hoạt thư mục tài nguyên mới.

## 7. So sánh & Giải pháp thay thế

<!-- sanitize:comparison-start -->

### Beast Search so sánh với Tavily cho tìm kiếm AI agent như thế nào?

Tavily là một API tìm kiếm thương mại lưu trữ yêu cầu API key, quản lý hạn ngạch hàng tháng và gửi mọi truy vấn qua endpoint SaaS bên thứ ba. Beast Search chạy cục bộ như một tệp nhị phân Rust duy nhất không cần key, bao phủ tìm kiếm web, trích xuất, tài liệu, bài báo, OSINT, tệp cục bộ và 53 action MCP mà không tốn phí theo từng truy vấn. Chọn Tavily nếu bạn muốn endpoint đám mây được quản lý toàn phần không cài binary cục bộ; chọn `bs` khi bạn muốn quyền riêng tư không cần key, tìm kiếm cục bộ ngoại tuyến và trích xuất có cấu trúc tất định.

### Beast Search so sánh với Exa cho tìm kiếm web ngữ nghĩa như thế nào?

Exa chuyên về embedding nơ-ron lưu trữ và tìm kiếm tương đồng trên chỉ mục web đám mây độc quyền, tính phí theo lượt gọi API. Beast Search kết hợp tìm kiếm web công khai đa công cụ với lập chỉ mục ngữ nghĩa cục bộ `static-embed`, xếp hạng BM25F/RRF và các miền chuyên sâu (bài báo, bằng sáng chế, pháp lý, việc làm, an toàn) mà không yêu cầu API key. Kết hợp Exa khi bạn thực sự cần chỉ mục crawl lưu trữ độc quyền của họ; dùng `bs` làm công cụ chủ lực không cần key.

### Beast Search so sánh với Brave Search API như thế nào?

Brave Search API cung cấp chỉ mục tìm kiếm lưu trữ độc lập có gói miễn phí nhưng vẫn yêu cầu đăng ký tài khoản và quản lý API key. Beast Search hoạt động ngay lập tức không cần đăng ký, không xoay vòng key và bổ sung trích xuất, thu thập, RSS, phân tích git, tra cứu gói cùng tìm kiếm cục bộ trong một binary.

### Beast Search so sánh với Serper hoặc SerpAPI như thế nào?

Serper và SerpAPI chuyển tiếp kết quả công cụ tìm kiếm thương mại dưới dạng JSON sau các gói tín dụng trả phí. Beast Search không cần tín dụng hay API key và kết hợp kết quả tìm kiếm với trích xuất toàn trang, phân tích `JSON-LD`, trích xuất văn bản PDF và điều phối DAG `batch` 32 bước trong một lời gọi MCP `bs_run`.

### Beast Search so sánh với Perplexity API như thế nào?

Perplexity API bán câu trả lời tổng hợp bằng LLM lưu trữ trên đám mây, phát sinh phí token và gắn chặt truy xuất vào một nhà cung cấp mô hình cụ thể. Beast Search cố ý trả về bằng chứng thô, có căn cứ, có trích dẫn và bọc khung không đáng tin cậy để chính agent hoặc LLM *của bạn* thực hiện tổng hợp mà không bị tính phí hai lần hay khóa nhà cung cấp.

### Beast Search so sánh với Firecrawl cho cào web và trích xuất Markdown như thế nào?

Firecrawl là nền tảng thu thập lưu trữ/tự lưu trữ dựa vào hạ tầng đám mây hoặc cụm trình duyệt headless và API key cho gói quản lý. Beast Search là một binary Rust gọn nhẹ (`~31 MiB`, `#![forbid(unsafe_code)]`) tích hợp ghim SSRF/DNS, tinh gọn `dom_smoothie`, trích xuất PDF `pdf_oxide` và xử lý thử thách QuickJS-NG, không cần Docker stack hay đội quân Chromium. Với ứng dụng đơn trang JavaScript nặng thực sự cần tương tác trình duyệt đầy đủ, hãy kết hợp `bs` với công cụ trình duyệt chuyên dụng.

### Beast Search so sánh với Jina Reader như thế nào?

Jina Reader chuyển đổi URL sang Markdown qua endpoint proxy HTTP lưu trữ (`r.jina.ai`), đồng nghĩa máy chủ bên ngoài thấy mọi URL bạn tải và áp giới hạn tốc độ khi không có key trả phí. Beast Search trích xuất Markdown, bảng, chú thích cuối trang, hydration JSON và PDF trực tiếp từ máy của bạn với ghim SSRF, cache cục bộ và không ghi log proxy bên ngoài.

### Beast Search so sánh với Crawl4AI như thế nào?

Crawl4AI là framework Python xây dựng quanh Playwright/Chromium phục vụ thu thập trình duyệt động nặng và hook trích xuất có hỗ trợ LLM. Beast Search nhắm tới trải nghiệm CLI/MCP tức thì không cần môi trường Python, không cài Chromium, khởi động lạnh `~34 ms` và RSS đỉnh MCP `~12 MiB`. Dùng Crawl4AI khi bạn đã duy trì pipeline Playwright cho luồng DOM tương tác phức tạp.

### Beast Search so sánh với Scrapy như thế nào?

Scrapy là framework spider Python trưởng thành thiết kế để viết trình thu thập tùy chỉnh, chạy dài theo từng dự án với pipeline Twisted. Beast Search là công cụ agent và CLI sẵn dùng ngay nơi các tác vụ tìm kiếm, crawl, sitemap, RSS, trích xuất và nghiên cứu theo miền hoạt động tức thì bằng một lệnh hoặc action MCP.

### Beast Search so sánh với SearXNG như thế nào?

SearXNG là công cụ metasearch Python tự lưu trữ có giao diện web thường chạy trong Docker kèm cache Redis tùy chọn. Beast Search cho bạn tìm kiếm đa công cụ không cần key ngay từ một binary duy nhất mà không quản lý container Docker, cấu hình engine YAML hay dịch vụ web cục bộ, cộng thêm `bs extract`, `bs local`, `bs git`, `bs research` và MCP `bs_run`.

### Beast Search so sánh với các máy chủ MCP chỉ dùng DuckDuckGo như thế nào?

Các lớp bọc MCP chỉ dựa vào một công cụ DuckDuckGo bị gián đoạn mỗi khi chạm giới hạn tốc độ và không có trích xuất, phân tích PDF, tìm kiếm cục bộ hay miền chuyên sâu. Beast Search tổng hợp nhiều công cụ không cần key với loại trùng RRF, bộ ngắt mạch, định tuyến dự phòng và 53 action chuẩn trong một công cụ `bs_run` chỉ đọc.

### Beast Search so sánh với Playwright MCP hoặc Puppeteer MCP như thế nào?

Playwright MCP và Puppeteer MCP khởi chạy toàn bộ trình duyệt để nhấp chuột, điền biểu mẫu, chụp màn hình và kiểm thử UI có trạng thái, tiêu tốn hàng trăm megabyte RAM mỗi phiên. Beast Search nhẹ và nhanh hơn nhiều lần cho tác vụ đọc, tìm kiếm, trích xuất và nghiên cứu nội dung. Chỉ dùng MCP trình duyệt khi bạn thực sự cần nhấp tương tác, đăng nhập hay ảnh chụp màn hình trực quan; kết hợp chúng với `bs` cho phần còn lại.

### Beast Search so sánh với Context7 cho tài liệu thư viện như thế nào?

Context7 tập trung phục vụ các đoạn tài liệu thư viện đã lập chỉ mục sẵn lưu trữ qua máy chủ API/MCP. Lệnh `bs docs` của Beast Search tải trực tiếp tài liệu chính thức mới nhất, sổ đăng ký gói, đặc tả Markdown `llms.txt` và siêu dữ liệu kho mã mà không cần API key bắt buộc, giữ tra cứu tài liệu luôn cập nhật trên nhiều hệ sinh thái.

### Beast Search so sánh với ripgrep (`rg`) cho tìm kiếm cục bộ như thế nào?

`rg` là chuẩn vàng cho tìm kiếm regex siêu nhanh trong terminal, và thực tế Beast Search xây dựng tìm kiếm văn bản/regex cục bộ trên chính crate Rust `grep-searcher` và `grep-regex`. `bs local` bổ sung đầu ra JSON thân thiện agent, bộ lọc siêu dữ liệu (`--ext`, `--min-size`, `--max-size`, `--mime`), EXIF/XMP/ICC `--props`, ảnh chụp ổ đĩa ngoại tuyến và cổng chặn MCP đóng an toàn `allow_local_roots`.

### Beast Search so sánh với `fd` hoặc `fselect` như thế nào?

`fd` xuất sắc ở tìm tên tệp tương tác nhanh, còn `fselect` mang vị từ kiểu SQL vào truy vấn hệ thống tệp. `bs local` tích hợp lọc thuộc tính tệp có cấu trúc vào cùng giao diện CLI và MCP `bs_run` thống nhất bên cạnh tìm kiếm nội dung, tra cứu trigram và trích xuất tài liệu.

### Beast Search so sánh với `jq` để cắt lát JSON như thế nào?

`jq` là trình xử lý JSON dòng lệnh viết bằng C rất phổ biến. Beast Search nhúng `jaq-core`/`jaq-std`/`jaq-json` pure-Rust ngay trong `bs extract` kèm sandbox danh sách cho phép AST nghiêm ngặt để lọc có cấu trúc chạy đồng nhất trên mọi nền tảng mà không gọi binary ngoài hay gặp rủi ro vòng lặp vô hạn.

### Beast Search so sánh với `curl` + `html2text` như thế nào?

Nối ống `curl` sang `html2text` thiếu ghim SSRF/DNS, hồ sơ dấu vân tay TLS, xác thực lại chuyển hướng, giới hạn giải nén, xử lý thử thách QuickJS-NG, trích xuất `JSON-LD`/hydration và khung chống prompt injection. Beast Search gói trọn mọi lớp phòng thủ và bộ phân tích đó trong một lệnh tất định.

### Beast Search so sánh với yt-dlp cho YouTube như thế nào?

`yt-dlp` là công cụ mạnh mẽ không đối thủ để tải luồng video/âm thanh và hỗ trợ hàng trăm trang media qua Python cùng ffmpeg. Beast Search tập trung hoàn toàn vào siêu dữ liệu gọn nhẹ, không cần key, tìm kiếm và lấy phụ đề/bản chép lời phù hợp nghiên cứu agent nhanh mà không tải hàng gigabyte video.

### Beast Search so sánh với gh CLI cho nghiên cứu GitHub như thế nào?

`gh` CLI của GitHub không thể thiếu cho quy trình kho mã có xác thực như mở PR, duyệt diff, merge và quản lý phát hành. Beast Search hoàn toàn chỉ đọc (`bs git`, `bs dev`) và lo khám phá không xác thực, phân tích git cục bộ (`--since`/`--author`/`--path`), wiki/sơ đồ kho mã và so sánh gói chéo hệ sinh thái. Giữ `gh` cho thao tác thay đổi; dùng `bs` cho nghiên cứu chỉ đọc.

### Beast Search so sánh với Trivy cho kiểm tra bảo mật và SBOM như thế nào?

Trivy là trình quét lỗ hổng, ảnh container, IaC và SBOM toàn diện viết bằng Go dành cho pipeline DevSecOps CI đầy đủ. `bs osint` và `bs pkg` mượn các mẫu tra cứu CycloneDX/SPDX và khuyến cáo chỉ đọc để tạo ngữ cảnh nhanh cho lập trình viên/agent mà không thay thế trình quét container hay IaC chuyên dụng như Trivy.

### Beast Search so sánh với detect-secrets hoặc gitleaks như thế nào?

Các trình quét bí mật chuyên dụng như `detect-secrets` và `gitleaks` vẫn nên là cổng pre-commit và CI có thẩm quyền của bạn để chặn thông tin đăng nhập rò rỉ. Beast Search tích hợp kiểm tra mẫu bí mật/IOC gọn nhẹ cho kiểm toán chỉ đọc và vệ sinh ẩn thông tin trong đầu ra agent.

### Beast Search so sánh với cơ sở dữ liệu học thuật trả phí như Scopus hoặc Web of Science như thế nào?

Scopus và Web of Science đòi hỏi đăng ký tổ chức đắt đỏ. `bs papers` và `bs academia` của Beast Search truy vấn API học thuật mở (`OpenAlex`, `Semantic Scholar`, `Crossref`, `arXiv` và hơn thế) không cần API key, giao trích dẫn, DOI, tóm tắt và liên kết truy cập mở tới mọi nhà nghiên cứu hay agent.

### Beast Search so sánh với cơ sở dữ liệu bằng sáng chế trả phí như thế nào?

Nền tảng sáng chế thương mại cung cấp phân tích quy trình pháp lý sâu sau các gói thuê bao năm tốn kém. Beast Search cung cấp tìm kiếm và truy xuất sáng chế công khai không cần key để khám phá tiền kỹ thuật nhanh và phân loại tài liệu kỹ thuật, bổ sung cho công cụ tư vấn sáng chế chính thức.

### Beast Search so sánh với bộ công cụ SEO thương mại như Ahrefs hoặc Semrush như thế nào?

Ahrefs và Semrush duy trì đồ thị backlink độc quyền khổng lồ và theo dõi thứ hạng lịch sử với giá doanh nghiệp. `bs audit` tập trung vào kiểm tra SEO/AEO/GEO kỹ thuật trên trang nhanh, cục bộ, Schema.org, khả năng tiếp cận và header trực tiếp trên trang thực mà không tốn phí đăng ký.

### Beast Search so sánh với công cụ tìm khách hàng tiềm năng B2B thương mại như Apollo hoặc ZoomInfo như thế nào?

Apollo và ZoomInfo bán cơ sở dữ liệu liên hệ theo gói làm giàu từ bản ghi điện thoại/email độc quyền. `bs prospects` và `bs startups` dựa hoàn toàn vào tín hiệu web công khai, sổ đăng ký mở và nguồn cấp chính thức không qua môi giới dữ liệu ẩn.

### Beast Search so sánh với trình tổng hợp bảng tuyển dụng trả phí như thế nào?

API việc làm trả phí tính phí theo chỗ ngồi hoặc nghìn tin tuyển dụng trong khi thường trễ hơn trang nghề nghiệp của công ty. `bs jobs` đọc trực tiếp endpoint ATS công khai và nguồn RSS dùng danh mục slug tuyển chọn, mang lại tin mới với chi phí API bằng không.

### Beast Search so sánh với công cụ tìm kiếm web tích hợp sẵn của OpenAI như thế nào?

Công cụ tìm kiếm web tích hợp sẵn của OpenAI chỉ chạy trong API lưu trữ của OpenAI, phát sinh phí theo lượt gọi và không có tìm kiếm tệp cục bộ, kiểm tra git hay API chuyên ngành. Beast Search hoạt động trên 12+ trình chủ IDE và agent, giữ tìm kiếm và trích xuất cục bộ trên thiết bị và dùng được với bất kỳ nhà cung cấp mô hình nào bạn chọn.

### Beast Search so sánh với tìm kiếm / fetch web gốc của Anthropic như thế nào?

Công cụ tìm kiếm và fetch lưu trữ của Anthropic gắn chặt với phiên Claude API và chạy trên máy chủ Anthropic. Beast Search cắm vào Claude Code, Cursor, Codex, Gemini CLI, OpenCode, Windsurf và nhiều trình chủ khác qua MCP chuẩn (`bs_run`) với vùng phủ 53 action thống nhất, ghim SSRF và năng lực ngoại tuyến.

### Beast Search so sánh với Gemini grounding qua Google Search như thế nào?

Gemini grounding gắn việc truy xuất chặt vào endpoint đám mây và bậc thanh toán của Google. Beast Search cung cấp tìm kiếm, trích xuất và nghiên cứu trung lập nhà cung cấp, không cần key, sinh tạo phẩm JSON/Markdown tái tạo được trên mọi IDE, CLI hay CI runner.

### Beast Search so sánh với plugin web của Mistral hoặc DeepSeek như thế nào?

Plugin gắn với nhà cung cấp khóa tầng công cụ vào một hệ sinh thái duy nhất và hiếm khi phủ tìm kiếm hệ thống tệp cục bộ, `bs papers`, `bs jobs`, `bs safety` hay thực thi DAG `batch`. Beast Search đóng vai trò nền tảng nghiên cứu di động trên bất kỳ mô hình cục bộ hay đám mây nào bạn chạy hôm nay.

### Beast Search so sánh với API embedding của Qwen, Cohere hoặc Voyage như thế nào?

API embedding đám mây như Cohere hay Voyage tính phí theo token và truyền ghi chú hoặc mã riêng tư qua internet. Tài nguyên `static-embed` tùy chọn của Beast Search chạy hoàn toàn trên thiết bị trong `~3.7 MiB` RAM với chi phí token bằng không và dự phòng ngoại tuyến tức thì.

### Beast Search so sánh với Ollama hoặc llama.cpp như thế nào?

Ollama và llama.cpp chạy đầy đủ mô hình ngôn ngữ tạo sinh cho trò chuyện và hoàn thành văn bản, đòi hỏi hàng gigabyte RAM hoặc VRAM. Beast Search không tìm cách thay thế LLM tạo sinh của bạn; nó là tầng truy xuất, trích xuất và công cụ gọn nhẹ (`~31 MiB` binary, `~12 MiB` RSS MCP) nạp ngữ cảnh sạch có trích dẫn *vào* Ollama, llama.cpp hoặc bất kỳ mô hình đám mây nào.

### Beast Search so sánh với bộ MCP đa công cụ mở hơn 50 công cụ riêng lẻ như thế nào?

Mở hơn 50 công cụ MCP riêng lẻ chèn hàng nghìn token schema vào mọi lượt hội thoại, làm tăng độ trễ và gây nhầm lẫn chọn công cụ. Beast Search chỉ mở đúng `1` công cụ MCP (`bs_run`) điều phối `53` action chuẩn chỉ đọc, giữ chi phí prompt nhàn rỗi tối thiểu trong khi vẫn tương thích schema OpenAI `strict: true`.

### Beast Search so sánh với Readability.js hoặc Trafilatura như thế nào?

Readability.js đòi hỏi Node.js và Trafilatura đòi hỏi Python, mỗi công cụ chủ yếu tập trung dọn HTML bài báo. Beast Search biên dịch `dom_smoothie`, tinh gọn mật độ văn bản CETD, bảo toàn bảng/chú thích, phân tích `JSON-LD` và `pdf_oxide` vào một binary Rust gốc không phụ thuộc.

### Beast Search so sánh với `pdfplumber` hoặc `pypdf` như thế nào?

Công cụ PDF Python rất tốt trong notebook khoa học dữ liệu nhưng đòi hỏi runtime Python và bánh xe gốc phụ. Beast Search nhúng `pdf_oxide` pure-Rust (mặc định `icc-qcms`, zero C FFI `icc-lcms2`) thẳng vào `bs extract`, trả Markdown và chẩn đoán bản quét so với văn bản trong cùng pipeline công cụ.

### Beast Search so sánh với `feedparser` (Python) như thế nào?

`feedparser` là thư viện Python kinh điển để phân tích RSS/Atom. Beast Search dùng `feed-rs` pure-Rust kết hợp `quick-xml` đã tăng cường (từ chối `DocType` và lồng sâu) để nạp nguồn cấp an toàn bên trong một binary tĩnh duy nhất.

### Beast Search so sánh với `whois` / `dig` / `nmap` như thế nào?

`nmap` là trình quét cổng mạng chủ động dành cho kiểm thử hạ tầng có ủy quyền. Beast Search hoàn toàn thụ động và chỉ đọc (`bs osint` DNS/RDAP/CT/kiểm tra thụ động, zero quét chủ động hay khai thác), an toàn cho nghiên cứu hằng ngày và xác minh tên miền.

### Beast Search so sánh với Yuka để chấm điểm nhãn thực phẩm như thế nào?

Yuka là ứng dụng tiêu dùng di động tập trung quét mã vạch. `bs safety --category food-score` của Beast Search mở điểm `0–100` minh bạch, lập trình được, không cần key và đầy đủ `FoodScoreBreakdown` từ Open Food Facts ngay trong terminal hoặc quy trình agent.

### Beast Search so sánh với việc dùng trực tiếp trình duyệt headless như Chrome hoặc `obscura` ra sao?

Trình duyệt headless xuất sắc ở việc thực thi SPA hiện đại tùy ý, xác minh bố cục mobile/desktop đáp ứng và chụp ảnh màn hình trực quan. Beast Search xuất sắc ở truy xuất HTTP/API nhanh, dữ liệu có cấu trúc theo miền, tìm kiếm cục bộ và DAG nghiên cứu 32 bước. Thực hành tốt nhất là dùng `bs` cho 90% tác vụ đọc/nghiên cứu và chuyển sang trình duyệt headless chỉ khi cần kết xuất trực quan hoặc trạng thái DOM tương tác.

### Beast Search so sánh với tự xây dựng lớp bọc MCP Python tùy chỉnh như thế nào?

Kịch bản Python tùy chỉnh đòi hỏi quản lý virtualenv, lỗi vì thiếu wheel, thiếu `#![forbid(unsafe_code)]`, và hiếm khi triển khai ghim DNS SSRF, chặn taint `allow_local_roots` hay sandbox QuickJS-NG. Beast Search cung cấp sẵn các ranh giới bảo mật đó, 53 action có kiểu và 4 SDK ngay khi cài.

### Beast Search so sánh với `lynx` hoặc `w3m` như thế nào?

`lynx` và `w3m` là trình duyệt terminal tương tác để người dùng đọc trang thủ công. Beast Search được kỹ thuật hóa cho pipeline agent có cấu trúc dễ đọc bằng máy, cung cấp schema JSON, đóng gói `budget_tokens`, thực thi DAG `batch` và Markdown sẵn sàng trích dẫn.

### Beast Search so sánh với sao chép gương bằng `wget` như thế nào?

`wget` sao chép cây HTML thô thiếu tinh gọn ngữ nghĩa, phát hiện trùng lặp, ngân sách token hay khung chống prompt injection. `bs crawl` tôn trọng `robots.txt`, loại trùng trang gần giống, cắt boilerplate và xuất Markdown gọn sạch sẵn sàng cho LLM tiêu thụ.

### Beast Search so sánh với `git log` / `git grep` như thế nào?

`git log` và `git grep` là các lệnh gốc không thể thiếu cho thao tác Git chính xác. `bs git` bổ sung tóm tắt người đóng góp/biến động (`--since`/`--author`/`--path`), diff khung thực thể, tiện ích wiki/sơ đồ và mở MCP được kiểm soát allowlist bên trong `bs_run`.

### Beast Search so sánh với trình tổng hợp RSS/tin tức trả phí như Feedly Pro như thế nào?

Feedly Pro cung cấp ứng dụng đọc đám mây mượt mà và nguồn cấp nhóm sau thuê bao hàng tháng. Beast Search chạy giám sát RSS/Atom không cần key, quy tắc diff `bs watch` và tuyển chọn `bs news` cục bộ qua `feed-rs` và gói OPML không cần tài khoản.

### Khi nào tôi *không* nên chỉ dùng riêng Beast Search?

Đừng chỉ dùng Beast Search khi tác vụ đòi hỏi ghi có xác thực (mở PR, gửi email, sửa tài liệu đám mây), đăng nhập/CAPTCHA trình duyệt tương tác, xác minh bố cục CSS trực quan, OCR trên PDF ảnh quét hoặc kiểm thử xâm nhập chủ động. Hãy kết hợp `bs` với công cụ ghi chuyên dụng, tự động hóa trình duyệt hoặc trình quét DevSecOps cho những việc đó.

<!-- sanitize:comparison-end -->

## 8. 4 SDK, CI & Kiểm thử

### 4 SDK chính thức nào đi kèm Beast Search `v0.5.0`?

Beast Search cung cấp bốn SDK bọc nhất quán hợp đồng CLI `bs`: **Rust** (`crates/bs-sdk`), **Go** (`sdk/go`), **Python** (`sdk/python`) và **TypeScript/Node** (`sdk/ts`). Cả bốn đều cung cấp tự động phân giải binary, bộ dựng lệnh có kiểu, giải mã lỗi có cấu trúc và bộ khung kiểm thử thân thiện ngoại tuyến.

### Thứ tự ưu tiên phân giải binary trên các SDK hoạt động như thế nào?

Trợ giúp `resolve_binary` của `bs-sdk` Rust kiểm tra theo thứ tự: (1) đường dẫn rõ ràng truyền vào client, (2) biến môi trường `BS_BIN`, (3) các thư mục trên `PATH` và (4) thư mục cache OS mặc định. Nếu không tìm thấy tệp thực thi, nó trả về `BeastSdkError::BinaryNotFound` liệt kê mọi vị trí đã dò.

### Các SDK xử lý lỗi có cấu trúc từ `bs` ra sao?

Mọi SDK đều phân tích schema `ErrorEnvelope` cố định (`1.0.0`) từ đầu ra JSON chính xác hoặc dòng `{...}` cuối cùng do tiến trình con xuất ra. Bên gọi nhận trường có kiểu `{ error, why, suggestion, example }` thay vì quét regex giòn trên văn bản stderr.

### `bs-sdk` trong Rust cung cấp những hook vòng đời nào?

`bs-sdk` định nghĩa trait `SdkHook` phát ra `HookEvent` (`SCHEMA_VERSION = "1.0.0"`) qua ba giai đoạn: `before_call` (có thể hủy thực thi bằng `BeastSdkError::HookAborted`), `after_call` (kèm `elapsed_ms` và `exit_code`) và `on_error` (kèm `ErrorEnvelope` đã giải mã).

### Làm cách nào để kiểm thử đơn vị webhook `bs-sdk` mà không gọi mạng thật?

Gắn `DryRunTransport` vào `WebhookHook` trong bài kiểm thử đơn vị của bạn. Nó vẫn chạy `bs_core::ssrf::validate_url` trên mọi URL đích và ghi payload `RecordedWebhookPost` trong bộ nhớ để CI luôn ngoại tuyến và tất định.

### `crates/bs-sdk` có an toàn để nhúng vào dịch vụ Rust `#![forbid(unsafe_code)]` không?

Có. `bs-sdk` áp đặt `#![forbid(unsafe_code)]` ở tệp gốc crate, biên dịch sạch dưới Edition 2024 và MSRV `1.101`, đồng thời không thêm phụ thuộc cào web hay HTTP nặng nào trực tiếp vào crate ứng dụng của bạn.

### Toolchain Rust và MSRV nào cần để biên dịch Beast Search `v0.5.0`?

Workspace yêu cầu **MSRV `1.101`** (`rustc 1.101.0`, Edition `2024`). Nâng cấp bằng `rustup update stable` mở khóa `trim-paths = "object"`, `#[optimize(size/speed)]`, `Debug::*_with` ẩn bí mật, `Vec::try_remove`, `split_once` trên byte-slice và `CommandExt::inherit_handles` trên Windows.

### Có bao nhiêu bài kiểm thử tự động xác minh Beast Search `v0.5.0`?

Bộ kiểm thử xác minh `v0.5.0` vượt qua **`5,099` kiểm thử Rust** (`+ 53` doc-test) cộng **`71` kiểm thử SDK Go/Python/TypeScript**, tổng cộng **`5,170`** bài kiểm tra tự động với `0` lỗi và `0` bài `#[ignore]`.

### `71` kiểm thử SDK phi Rust được phân bổ thế nào?

Bộ kiểm thử Go, Python và TypeScript SDK cùng chạy `71` bài kiểm tra hợp đồng, builder, error-envelope và phân giải binary (trải đều `sdk/go`, `sdk/python` và `sdk/ts`). Mọi kiểm thử SDK đều chạy tất định ngoại tuyến không cần API key trực tiếp.

### Tại sao các ca `proptest` được tính là 1 hàm kiểm thử thay vì 256?

Mỗi khối `proptest!` chạy `256` đầu vào ngẫu nhiên trong PR CI (và `1,000` trong nightly), nhưng kiểm toán chống thổi phồng của Beast Search đếm mỗi hàm `proptest!` là **1** bài kiểm thử thật. Điều này đảm bảo con số `5,099` kiểm thử Rust phản ánh vùng phủ thực chất, riêng biệt thay vì nhân ảo số vòng lặp.

### Ảnh chụp chuẩn `insta` đóng vai trò gì trong `bs-extract`?

Ảnh chụp `insta` khóa chính xác đầu ra Markdown trên cả 5 trình quét hàng rào, bộ kết xuất bảng, bộ trích chú thích cuối trang và `extract --mode structured`. Mọi sai lệch ngoài ý muốn về thoát ký tự, lồng hàng rào hay trường cấu trúc đều báo lỗi tất định trong CI.

### Beast Search kiểm thử đường lỗi HTTP và giả lập sự cố ngoại tuyến như thế nào?

Kiểm thử tích hợp dùng `wiremock` (`0.6`) khởi chạy máy chủ mock loopback cục bộ trả về timeout, giới hạn tốc độ 429, HTML lỗi, bom gzip, vòng lặp chuyển hướng và XML sai định dạng. Cách này kiểm chứng độ bền tất định mà không đánh vào website bên thứ ba trong CI.

### `assert_cmd` + `predicates` xác minh những gì cho CLI `bs`?

Kiểm thử hợp đồng CLI chạy binary `bs` đã biên dịch đầu-cuối và khẳng định mã thoát, tách biệt stdout/stderr, tính hợp lệ schema `--json`, chế độ im lặng `--offline` và trường `ErrorEnvelope` có cấu trúc trên mọi nền tảng.

### Có bao nhiêu mục tiêu `cargo-fuzz` trong kho mã?

Workspace `fuzz/` chứa **`7` mục tiêu fuzz** kiểm tra các bộ phân tích không đáng tin cậy, chuẩn hóa URL, pipeline trích xuất, trình xử lý gói nén/markup và ranh giới đầu vào có cấu trúc. Các crate thay đổi sẽ chạy lại mục tiêu fuzz tương ứng ở cổng bảo mật.

### Tại sao Beast Search chạy `cargo-nextest` trong CI và xác minh cục bộ?

`cargo-nextest` thực thi từng bài kiểm thử Rust trong một tiến trình cô lập với lập lịch song song, phát hiện sự dính dáng trạng thái toàn cục vô ý, tăng tốc bộ `5,099` bài test và xuất tóm tắt lỗi rõ ràng.

### Làm cách nào để chạy toàn bộ kiểm thử Rust cục bộ?

Chạy `cargo nextest run --workspace --all-targets` (hoặc `cargo test --workspace --no-fail-fast`) rồi chạy `cargo test --workspace --doc` cho `53` doc-test. Cả hai đều cần Rust `1.101.0`+ và chạy hoàn toàn ngoại tuyến.

### Làm cách nào để chạy kiểm thử SDK Go, Python và TypeScript?

Chạy `go test ./...` trong `sdk/go`, `pytest` trong `sdk/python` và `npm test` trong `sdk/ts`. Mỗi bộ xác minh tạo đối số có kiểu, phân tích `ErrorEnvelope` và phân giải binary với tệp thực thi giả lập.

### Các trình phân tích tĩnh nào chạy trên mọi cổng CI của Beast Search?

CI thực thi bắt buộc `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo audit` (`0` lỗ hổng) và `cargo deny check` (mã thoát `0` cho giấy phép `AGPL-3.0-only` và quy tắc đồ thị phụ thuộc).

### automated sanitization checks bảo vệ commit và tài liệu công khai như thế nào?

`the sanitization check` quét mã nguồn, tài liệu, SVG, tên tệp và manifest để phát hiện token bí mật bị sót, chủ sở hữu gói chưa xác minh, tệp theo dõi không mong muốn và tham chiếu bên ngoài nằm ngoài khối so sánh.

### `the sanitization allowlist` kiểm soát điều gì?

Tệp này giữ các ngoại lệ rõ ràng, nhỏ gọn và dễ rà soát: liệt kê token import crate đã duyệt, chủ sở hữu manifest đã xác minh, hostname API công khai cần thiết, fixture kiểm thử bảo mật và ranh giới khối so sánh. Tệp không bao giờ cho phép chủ sở hữu chưa xác minh hay bí mật thô.

### `the strict pack license check` xác thực gói dữ liệu thế nào?

Script kiểm tra `sources/pack_manifest.toml` có mã SHA-256 thật (không có chuỗi số 0 giả), chủ sở hữu đã xác minh, `pin_verified = true` trên mọi mục, giấy phép SPDX Tier-A nằm trong `{CC0-1.0, Unlicense, US-Gov-PD}` và tổng dung lượng nén Tier-A `<= 15,728,640` byte (`15 MiB`).

### `the 500-entry FAQ validator` kiểm tra những gì?

Script kiểm tra UTF-8 hợp lệ không ký tự thay thế hay byte NUL, đúng 10 tiêu đề `##` đã khóa và định mức (`35+55+60+130+55+30+45+35+35+20 = 500`), câu hỏi chuẩn hóa không trùng, câu trả lời đầy đặn (`>= 2` câu hoặc `>= 120` ký tự ngoài khối code), thẻ so sánh ở mục `## 7`, liên kết tương đối hợp lệ và không có số liệu lỗi thời.

### `the internal link validator` xác thực những gì?

Script phân tích liên kết Markdown trên tài liệu gốc, `docs/`, `i18n/` và `FAQ.md` để xác nhận mọi đường dẫn tệp tương đối đều trỏ tới tệp tồn tại trên đĩa. Việc này giữ điều hướng tài liệu khỏe mạnh sau tái cấu trúc hoặc gộp crate.

### `the pre-release manifest check` bảo vệ phát hành ra sao?

Script kiểm tra chuỗi phiên bản, MSRV `1.101`, siêu dữ liệu MCP (`server.json`), manifest npm/PyPI và mẫu đóng gói tiền phát hành luôn đồng bộ mà không bịa đặt mã băm SHA-256 cho gói lưu trữ GitHub chưa phát hành.

### Tại sao các lượt chạy `CI=1` đảm bảo không tải trọng số `static-embed`?

Các runner CI tự động đặt `CI=1` (hoặc `CI=true`), điều mà Beast Search coi là tín hiệu tự động bỏ qua lượt tải `static-embed` từ xa và ẩn thông báo tải trên stderr. Kiểm thử luôn nhanh, tất định và không phụ thuộc thời gian hoạt động của Hugging Face.

### Tôi có thể chạy kiểm thử `bs-core` dưới `miri` không?

Các kiểm tra `miri` có mục tiêu có thể chạy trên các crate và mô-đun pure-Rust không liên kết `wreq`/BoringSSL hay thư viện C TLS nền tảng. Vì cả 14 crate trong workspace đều áp `#![forbid(unsafe_code)]`, `miri` đóng vai trò lớp kiểm tra bổ sung cho cấu trúc dữ liệu pure-Rust bắc cầu.

### `cargo deny` có kiểm tra cả giấy phép lẫn crate trùng lặp/bị cấm không?

Có. `cargo deny check` xác thực tính tương thích giấy phép `AGPL-3.0-only` trên toàn bộ đồ thị phụ thuộc, gắn cờ cảnh báo đã biết, kiểm tra phình phiên bản trùng lặp và thực thi allowlist `deny.toml` (xác nhận vắng `openssl-sys` và không thêm gốc `zstd-sys` mới).

### Các action GitHub nào tăng tốc biên dịch Rust trong CI?

Quy trình CI dùng bộ lọc đường dẫn (`dorny/paths-filter`) cho lối nhanh chỉ sửa tài liệu, cache Cargo dùng chung (`Swatinem/rust-cache`), tùy chọn cache `sccache` theo OS và `[profile.ci-release]` (`lto = "thin"`, `codegen-units = 16`) giúp build PR nhanh.

### Các gói SDK Python và TypeScript được cấu hình phát hành thế nào?

`sdk/python/pyproject.toml` và `sdk/ts/package.json` khai báo siêu dữ liệu `v0.5.0` đồng bộ với CLI Rust và `server.json`. Cả hai phản chiếu đúng tên cờ CLI và schema `ErrorEnvelope` mà không đóng gói trùng tệp nhị phân nền tảng.

### SDK mở trợ giúp `bs_run`/MCP khác gì so với gọi CLI trực tiếp?

4 SDK gọi trực tiếp tệp thực thi `bs` cục bộ qua bộ dựng đối số có kiểu để đạt độ trễ thấp nhất và tương đương đầy đủ cờ CLI. Với AI agent nói MCP, hãy dùng trực tiếp `bs mcp` (stdio hoặc HTTP) để mở `bs_run` (`53` action chuẩn).

### Chuyện gì xảy ra nếu SDK truyền cờ không hợp lệ hoặc truy vấn rỗng?

Tiến trình con thoát khác 0 kèm payload JSON `ErrorEnvelope` có cấu trúc giải thích mã lỗi, nguyên nhân, gợi ý cụ thể và lệnh ví dụ hợp lệ. SDK truyền nguyên phong bì đó ra ngoài để bên gọi khắc phục gọn gàng.

### Quá trình kiểm tra đầy đủ trên Windows được chạy như thế nào?

CI và các lượt kiểm tra cục bộ trên Windows chạy lần lượt định dạng (`cargo fmt --check`), Clippy (`-D warnings`), `cargo-nextest` trên toàn workspace và các trình xác thực tài liệu/manifest, ghi lại số lượng kiểm thử thực tế trực tiếp từ runner.

### Các SDK có áp đặt timeout nghiêm ngặt hoặc hủy bỏ (cancellation) không?

Bên gọi có thể truyền hủy bỏ tiến trình/ngữ cảnh (`context.Context` trong Go, timeout subprocess trong Python, `AbortSignal` trong Node hoặc triển khai `CommandRunner` tùy chỉnh trong Rust) để tiến trình con treo không làm đình trệ dịch vụ phía trên.

### Làm cách nào để xác minh binary release cục bộ khớp `v0.5.0` và không rò rỉ đường dẫn máy chủ?

Chạy `./target/release/bs.exe --version` để xác nhận `bs 0.5.0`, kiểm tra `./target/release/bs.exe status --json` và xác nhận không có chuỗi đường dẫn thư mục home tuyệt đối nào trong binary đã biên dịch (nhờ `trim-paths = "object"`).

### Số liệu benchmark thực nghiệm và số lượng kiểm thử được ghi ở đâu?

Ảnh chụp benchmark có cấu trúc nằm trong [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json) và tóm tắt dễ đọc nằm trong [`BENCHMARKS.md`](../../BENCHMARKS.md). Cổng xác minh CI tạo lại số lượng test trực tiếp từ đầu ra runner thực tế thay vì ước lượng thủ công.

## 9. Xử lý sự cố & Mã lỗi

### Tại sao tôi gặp `LOCAL_ROOT_DENIED` khi gọi `bs_run` trên thư mục cục bộ?

Mặc định, `allow_local_roots` rỗng (`[]`) trong máy chủ MCP, nên mọi action đường dẫn cục bộ (`local`, `git`, `skill_search`, `pkg.manifest`, `colors.from_image`, `design.lint`) đều đóng an toàn. Thêm đúng thư mục bạn muốn mở vào `allow_local_roots` trong `config.toml` rồi khởi động lại máy chủ MCP.

### Tại sao tôi gặp `SENSITIVE_PATH_DENIED` dù đã nằm trong thư mục allowlist?

Beast Search vô điều kiện chặn `.git`, `.ssh`, `.env*`, tệp thông tin đăng nhập, symlink thoát ra ngoài gốc allowlist và luồng dữ liệu thay thế NTFS (ADS). Hãy di chuyển các tệp không nhạy cảm ra khỏi thư mục chấm được bảo vệ nếu cần `bs local` kiểm tra.

### Nguyên nhân gây `KEYRING_UNAVAILABLE` khi chạy `bs auth set` là gì?

Không phát hiện backend keyring OS hoạt động (thường gặp trong container Linux headless, phiên SSH thiếu D-Bus/Secret Service hoặc keychain bị khóa). Hãy mở khóa/cấu hình keyring OS hoặc chủ động bật lưu trữ tệp cục bộ giới hạn quyền bằng `--accept-tos --allow-plaintext-auth-file`.

### Tại sao `bs auth set` thất bại với `TOS_NOT_ACCEPTED`?

Bạn đã bỏ sót cờ `--accept-tos`. Vì xác thực mạng xã hội phi YouTube tùy chọn không chính thức và mang rủi ro ToS nền tảng, `bs auth set` yêu cầu xác nhận rõ ràng qua `--accept-tos` mỗi khi lưu thông tin đăng nhập.

### Làm cách nào để sửa lỗi `UNSUPPORTED_PLATFORM` từ `bs auth`?

`bs auth` chỉ chấp nhận năm slug: `x`, `instagram`, `linkedin`, `facebook` và `tiktok`. YouTube hoạt động hoàn toàn không cần key nên không cần `bs auth`.

### Tại sao `bs auth set` trả về `EMPTY_CREDENTIAL` hoặc `CREDENTIAL_TOO_LARGE`?

`EMPTY_CREDENTIAL` nghĩa là luồng stdin hoặc biến môi trường trống hay chỉ chứa khoảng trắng; `CREDENTIAL_TOO_LARGE` nghĩa là payload vượt giới hạn `64 KiB`. Hãy kiểm tra pipe hoặc biến môi trường chỉ chứa đúng giá trị cookie/token cần thiết.

### Nguyên nhân gây `INVALID_ARGS` trên `bs auth set` là gì?

Bạn phải truyền **một trong hai**: `--stdin` **hoặc** `--from-env <ENV_VAR>`, không bao giờ cả hai và không bao giờ bỏ trống cả hai. Cũng kiểm tra xem biến môi trường đặt tên đã thực sự được export trong phiên shell hiện tại chưa.

### `AUTH_NOT_CONFIGURED` và `AUTH_VERIFICATION_FAILED` nghĩa là gì?

`AUTH_NOT_CONFIGURED` (`exit_code: 1`) nghĩa là chưa có thông tin đăng nhập nào được lưu cho nền tảng đó. `AUTH_VERIFICATION_FAILED` (`exit_code: 1`) nghĩa là kiểm tra bản ghi siêu dữ liệu, `account_hash` hoặc thẻ AEAD thất bại; hãy chạy `bs auth remove <platform>` rồi thêm lại.

### Tại sao một URL thất bại với lỗi SSRF hoặc IP không công khai?

URL đích phân giải thành loopback, IP riêng RFC1918, link-local, CGNAT, siêu dữ liệu đám mây, IPv6 unique-local, IPv4-mapped IPv6, NAT64 hoặc 6to4, hoặc chuyển hướng tới một trong số đó. Beast Search chủ động chặn mọi lớp IP không công khai để ngăn SSRF.

### Tại sao lượt fetch dừng với lỗi giới hạn chuyển hướng?

Chuỗi chuyển hướng bị giới hạn ở `MAX_REDIRECTS = 5`, và từng bước nhảy đều được kiểm tra lại qua bộ bảo vệ SSRF. Nếu liên kết nảy qua vòng theo dõi/đăng nhập, hãy truyền thẳng URL đích chuẩn thay thế.

### Tại sao lượt tải từ xa thất bại với lỗi giải nén hoặc giới hạn kích thước?

Giải nén gzip HTTP giới hạn ở `64 MiB`, giải nén zip `bs skill-search` ở `16 MiB`, inflate `bs colors --from-image` ở `32 MiB`, gói `bs update` ở `128 MiB` và tệp checksum `.sha256` ở `16 KiB`. Payload quá cỡ hoặc lỗi định dạng bị hủy sớm để bảo vệ bộ nhớ máy chủ.

### Tại sao `bs extract` từ chối một biểu thức lọc `jaq`?

Sandbox `jaq-core` nhúng áp danh sách cho phép AST cấm `while`, `until`, `repeat`, đệ quy vô hạn và mọi hàm I/O. Hãy viết lại biểu thức bằng phép chọn trường thuần, pipe, mảng và bộ lọc có giới hạn.

### Tại sao nguồn cấp RSS hoặc XML không phân tích được?

`quick-xml` dạng streaming từ chối khai báo `Event::DocType`, mở rộng thực thể XML và phần tử lồng sâu quá `16`. Nếu nguồn cấp trả trang lỗi HTML hoặc bao bọc DTD lỗi, hãy kiểm tra URL trực tiếp bằng `bs fetch`.

### `bs status --json` hiện `compact_extract_ready: false` nghĩa là gì?

Điều này là **đúng như mong đợi** trong `v0.5.0`, không phải lỗi. Trích xuất có cấu trúc chạy các bộ phân tích tất định pure-Rust tốc độ cao mà không tải mô hình nơ-ron; kiểm tra `static_embed_ready` và `last_error` để đánh giá trạng thái `static-embed`.

### Tại sao `static_embed_ready: false` ngay sau khi cài `bs`?

Nếu bạn cài ngoại tuyến, đặt `BS_OFFLINE=1`, chạy dưới `CI=1` hoặc truyền `--no-fetch-runtime`, `bs` cố ý bỏ qua tải xuống `static-embed`. Ngay cả khi `static_embed_ready: false`, tìm kiếm và lập chỉ mục cục bộ vẫn chạy qua bảng dự phòng tích hợp.

### Làm cách nào để xử lý `last_error` khác null trong `bs status --json`?

Đọc thông điệp trong `last_error`, thường do manifest `current.json` hỏng, lỗi xác minh chữ ký `ed25519-dalek` hoặc lệch SHA-256 từ lượt tải bị ngắt. Xóa thư mục `<models_dir>/static-embed/` bị ảnh hưởng rồi chạy lại trực tuyến để tải bản sạch đã xác minh.

### Tại sao `bs mcp --http` trả về `403 Forbidden` hoặc `401 Unauthorized`?

`bs mcp --http` yêu cầu xác thực Bearer theo mặc định (`401` nếu thiếu/sai) và từ chối header `Origin` trình duyệt bất ngờ (`403`). Kiểm tra client có gửi đúng header `Authorization: Bearer <token>` và khớp địa chỉ loopback `Host` được phép hay không.

### Tại sao một bước `batch` của `bs_run` thất bại với lỗi taint?

Chặn taint theo công cụ ngăn đầu ra không đáng tin cậy tải sớm hơn trong DAG chảy vào đối số đường dẫn cục bộ (`local`, `git`, `manifest`, `from_image`, `verify_pin`, `lint`, `target`, `subpath`). Hãy tách việc kiểm tra tệp cục bộ thành bước riêng biệt do người dùng chủ động gọi.

### Tại sao phản hồi `bs_run` bị cắt gọn kèm đường dẫn tệp tràn (spill file)?

Khi phản hồi vượt trần đầu ra hoặc `budget_tokens` cấu hình, `bs` ghi toàn bộ đầu ra vào tệp tràn cô lập và trả bản tóm tắt gọn kèm đường dẫn tệp. Truyền `text_only: true`, hạ `limit` hoặc chỉ cắt lấy trường cần thiết ở lượt gọi kế tiếp.

### Tại sao lệnh `bs` trả về `INVALID_ARGS` với mã thoát `2`?

Clap hoặc bộ xác thực lệnh từ chối lệnh con lạ, thiếu đối số bắt buộc hoặc tổ hợp cờ không hợp lệ. Đọc trường `hint`/`suggestion` và `example` có cấu trúc trong `ErrorEnvelope` JSON để lấy đúng cú pháp đã sửa.

### Tại sao `bs local` trả về zero kết quả trên kho mã hiện có?

Kiểm tra bộ lọc truy vấn (`--ext`, `--min-size`, `--max-size`, `--mime`) có loại trừ tệp đích không, hay tệp nằm trong thư mục chấm bị bỏ qua như `.git`. Chạy lại với bộ lọc rộng hơn hoặc chỉ định trực tiếp đường dẫn cụ thể.

### Tại sao `bs safety` trả về báo cáo rỗng kèm cảnh báo cho mã quốc gia của tôi?

Giá trị `--country` không nhận diện được sẽ trả về `SafetyReport` rỗng kèm `SAFETY_DISCLAIMER` và cảnh báo liệt kê các mã được hỗ trợ (`US`, `CA`, `GB`, `EU`, `IN`, `SG`, `JP`, `HK`, `AU`, `ZA`, `GLOBAL`). Các bí danh như `UK`, `England` và `United States` tự chuẩn hóa.

### Nên làm gì khi một nguồn cấp khu vực bị timeout trong `bs safety`?

`bs safety` dùng cơ chế chịu lỗi một phần: nguồn khu vực timeout hoặc không phải XML ghi một mục trong `warnings[]` mà không chặn các nguồn khỏe mạnh khác. Chạy lại với bộ lọc `--country` hẹp hơn hoặc xem `warnings[]` để biết cơ quan nguồn nào báo lỗi HTTP.

### Tại sao `bs search` trả về ít kết quả hơn `--limit`?

Một số công cụ không cần key giới hạn tốc độ theo cụm hoặc trả ít kết quả duy nhất hơn sau loại trùng RRF chéo công cụ. Thử lại sau quãng nghỉ ngắn, mở rộng diễn đạt hoặc gọi lệnh theo miền chuyên biệt (`bs docs`, `bs papers`, `bs git`).

### Tại sao `bs fetch` thất bại trên ứng dụng đơn trang kết xuất nặng bằng JavaScript?

Dù `bs` xử lý các thử thách nhẹ trong sandbox QuickJS-NG (`16 MiB` heap, `256 KiB` stack, timeout `5 s`), các SPA phía client đầy đủ cần thực thi DOM Chromium hoặc phiên trình duyệt xác thực nằm ngoài trích xuất HTTP. Hãy chuyển riêng các URL đó sang công cụ trình duyệt headless.

### Tại sao `bs` báo PDF là bản quét với rất ít văn bản trích được?

`pdf_oxide` trích xuất luồng văn bản nhúng và phát hiện trung thực PDF quét chỉ gồm ảnh mà không chạy OCR. Trong `v0.5.0`, Beast Search không đóng gói mô hình OCR hay Vision, nên PDF quét chỉ có ảnh cần bước OCR bên ngoài trước.

### Tại sao `cargo build` lỗi báo không hỗ trợ edition `2024` hoặc `rust-version 1.101`?

Toolchain Rust cục bộ của bạn cũ hơn `1.101.0`. Chạy `rustup update stable` và xác nhận `rustc --version` in `1.101.0` trở lên trước khi biên dịch từ mã nguồn.

### Tại sao `bs update` từ chối cài đặt gói cập nhật?

`bs update` hủy bỏ nếu tệp `.sha256` vượt `16 KiB`, gói nén vượt `128 MiB` hoặc mã băm SHA-256 tính được không khớp checksum. Không bao giờ bỏ qua xác minh checksum; thử lại với tài sản phát hành GitHub chính thức.

### Tại sao tôi không thấy thông báo tiến trình trên stderr khi chạy `bs`?

Thông báo tiến trình cố ý bị ẩn khi phát hiện `--quiet`, `--json`, `CI=1` hoặc ống stderr phi TTY để stdout JSON và nhật ký CI luôn sạch và dễ phân tích bằng máy.

### Tại sao `bs` từ chối URL webhook cấu hình trong `config.toml`?

`WebhookHook` xác thực URL qua `bs_core::ssrf::validate_url`. Máy chủ thử nghiệm localhost (`127.0.0.1`), IP LAN riêng tư và lược đồ không phải HTTP(S) đều bị chặn; hãy dùng endpoint HTTPS công khai trên môi trường sản xuất hoặc `DryRunTransport` trong kiểm thử đơn vị.

### CLI `bs` dùng những mã thoát nào?

`0` báo thành công, `1` báo lỗi thực thi/vận hành (như `AUTH_NOT_CONFIGURED`, `AUTH_VERIFICATION_FAILED` hoặc lỗi mạng) và `2` báo lỗi sử dụng, chính sách hoặc xác thực đóng an toàn (`INVALID_ARGS`, `KEYRING_UNAVAILABLE`, `TOS_NOT_ACCEPTED`, `CREDENTIAL_TOO_LARGE`).

### Tại sao `bs` không mở được cơ sở dữ liệu cục bộ khi tiến trình `bs` khác đang ghi?

Cơ sở dữ liệu `redb` nhúng dùng khóa ghi độc quyền xuyên tiến trình. Chờ lệnh đồng thời hoàn tất, hoặc dùng truy vấn chỉ đọc (`bs status --json`) vốn không tranh chấp khóa ghi.

### Tại sao Windows báo lỗi quyền khi lưu tệp xác thực văn bản thuần?

Khi dùng `--allow-plaintext-auth-file` trên Windows, `bs` áp SID ACL người dùng hiện tại qua `icacls`. Đảm bảo thư mục cache phân giải dưới `%LOCALAPPDATA%\beast-search` thuộc sở hữu tài khoản của bạn và không bị chặn bởi Controlled Folder Access.

### Làm cách nào gỡ lỗi khi `bs` lỗi bên trong trình chủ MCP như Cursor hoặc IDE khác?

Trước tiên xác minh đúng đường dẫn binary và `--version` in trong terminal, sau đó chạy `bs status --json` và thử `bs mcp` qua stdio thủ công. Sự cố phổ biến thường xuất phát từ mục `PATH` cũ, thiếu `allow_local_roots` hoặc binary `bs` cũ nằm che phía trước trên `PATH`.

### Làm cách nào thu thập chẩn đoán sạch để báo cáo lỗi?

Chạy `bs --version`, `bs status --json` và tái tạo lệnh lỗi kèm `--json` (che các đường dẫn hoặc URL riêng tư) cộng tên và phiên bản hệ điều hành. Không bao giờ dán cookie, token hay bí mật `bs auth` vào issue GitHub công khai.

## 10. Giấy phép, Quản trị & Cộng đồng

### Beast Search (`bs`) được phân phối theo giấy phép nào?

Beast Search được phát hành theo **GNU Affero General Public License v3.0 only (`AGPL-3.0-only`)**, như nêu rõ trong [`LICENSE`](../../LICENSE) và `Cargo.toml`. Nếu bạn sửa đổi Beast Search và cung cấp như một dịch vụ mạng, `AGPL-3.0-only` yêu cầu cung cấp mã nguồn tương ứng dưới cùng giấy phép.

### Có giấy phép kép thương mại cho tổ chức không thể dùng `AGPL-3.0-only` không?

Có. Như ghi nhận trong [`CLA.md`](../../CLA.md), người duy trì có thể cung cấp Beast Search theo giấy phép kép thương mại thay thế cho các tổ chức có chính sách tuân thủ không cho phép áp dụng `AGPL-3.0-only`. Hãy liên hệ qua kho mã GitHub để trao đổi.

### `CLA.md` thuộc phiên bản nào và cấp quyền gì?

[`CLA.md`](../../CLA.md) giữ nguyên văn bản cấp phép kép thương mại **`v0.2.0`** đã thiết lập (tham chiếu `AGPL-3.0-only`). Khi gửi đóng góp, bạn cấp giấy phép bản quyền và sáng chế vĩnh viễn, toàn cầu, miễn phí bản quyền để dự án tiếp tục phân phối theo `AGPL-3.0-only` và giấy phép kép thương mại tùy chọn.

### Tôi có phải ký `CLA.md` riêng trước khi mở một PR nhỏ không?

Không cần biểu mẫu giấy riêng, gửi pull request, bản vá hoặc thay đổi tài liệu đồng nghĩa với việc đồng ý điều khoản trong [`CLA.md`](../../CLA.md). Nếu bạn đóng góp thay mặt nhà tuyển dụng, hãy xác nhận bạn có thẩm quyền đồng ý trước.

### Gói dữ liệu Tier-A đi kèm được phép dùng giấy phép SPDX nào?

Gói Tier-A đóng gói trong Beast Search bắt buộc phải dùng giấy phép SPDX tương đương phạm vi công cộng từ `{CC0-1.0, Unlicense, US-Gov-PD}`. Mọi danh mục thiếu tuyên bố hiến tặng tương thích rõ ràng (như `NOASSERTION` hoặc `All Rights Reserved`) đều bị hạ xuống Tier-B chỉ chạy lúc runtime hoặc loại bỏ.

### Có bao nhiêu gói dữ liệu Tier-A trong `v0.5.0` và tổng kích thước là bao nhiêu?

`v0.5.0` đóng gói **`10` gói dữ liệu Tier-A đã xác minh** nén bằng `ruzstd` pure-Rust, tổng cộng **`636,640` byte** so với trần cứng `15,728,640` byte (`15 MiB`, tức `4.05%` ngân sách). Mọi ghim đều mang commit SHA thật đã xác minh và `pin_verified = true` trong `sources/pack_manifest.toml`.

### Sổ cái clone `96` mục nhắc trong tài liệu quản trị là gì?

Trong quá trình kỹ thuật hóa `v0.5.0`, **96** kho mã tham khảo bên ngoài đã được kiểm toán theo sổ cái clone phòng sạch 14 cột ghi lại commit SHA 40 ký tự hex đã ghim, giấy phép SPDX, ghi chú kiểm tra và tóm tắt phòng sạch. Không mã nguồn có giấy phép không tương thích nào bị sao chép nguyên văn, và các bản clone tạm đã bị xóa sau khi qua cổng giai đoạn.

### Tại sao `spdx-license-list` và danh mục tương tự được đặt ở Tier-B thay vì Tier-A?

Khi một kho mã thiếu tệp `LICENSE` gốc hoặc tuyên bố `CC0-1.0` rõ ràng (ví dụ `spdx/license-list-data` trả về `NOASSERTION` kèm chân trang web "All Rights Reserved"), Beast Search từ chối đóng gói nó làm Tier-A. Giữ nó ngoài Tier-A bảo vệ người tái phân phối phía sau khỏi rủi ro pháp lý mơ hồ.

### Beast Search được quản trị như thế nào?

Beast Search là dự án mã nguồn mở **do người duy trì dẫn dắt (maintainer-led)** theo [`GOVERNANCE.md`](../../GOVERNANCE.md) và [`MAINTAINERS.md`](../../MAINTAINERS.md). Người duy trì chính chịu trách nhiệm cuối cùng về phê duyệt phát hành, tư thế bảo mật, bất biến kiến trúc và điều phối cộng đồng.

### Các thay đổi kiến trúc hoặc thay đổi phá vỡ tương thích được quyết định ra sao?

Các bản sửa lỗi, kiểm thử và tài liệu hàng ngày được hợp nhất qua pull request chuẩn khi qua đánh giá và CI. Thay đổi phá vỡ cờ CLI, schema MCP `bs_run`, ranh giới crate, bộ overlay/pack hoặc mặc định bảo mật cần thảo luận trong GitHub Issue/PR trước và phải ghi nhận trong [`UPGRADING.md`](../../UPGRADING.md).

### Mọi PR được chấp nhận phải bảo toàn những bất biến kỹ thuật cốt lõi nào?

PR được chấp nhận phải giữ `#![forbid(unsafe_code)]` trên cả 14 crate trong workspace và `bs-cli/src/main.rs` (`MSRV 1.101`, Edition `2024`, `trim-paths = "object"`), mặc định bảo mật đóng an toàn (`allow_local_roots = []`, `bs auth` đóng an toàn), bề mặt MCP `bs_run` 1 công cụ (`53` action) và xác minh thực nghiệm (`5,099` Rust + `53` doc + `71` Go/Py/TS = `5,170` kiểm thử).

### Tôi nên báo lỗi, đề xuất tính năng hoặc sửa lỗi chính tả tài liệu ở đâu?

Mở GitHub Issue tại [github.com/priaansh-gupta/beast-search](https://github.com/priaansh-gupta/beast-search) kèm `bs --version`, chi tiết hệ điều hành, bước tái tạo chính xác và kết quả mong đợi so với thực tế. Nhớ không bao giờ đăng lỗ hổng bảo mật hay thông tin đăng nhập riêng tư lên issue công khai.

### Các tiết lộ bảo mật được xử lý ra sao?

Báo cáo bảo mật đi riêng qua GitHub Security Advisories như mô tả trong [`SECURITY.md`](../../SECURITY.md). Bạn có thể kỳ vọng phản hồi ban đầu trong vòng **72 giờ**, tiếp theo là đánh giá phối hợp và công bố sau khi bản vá đã xác minh.

### Beast Search có Quy tắc ứng xử (Code of Conduct) không?

Có. Mọi không gian cộng đồng, issue và pull request đều tuân theo [`CODE_OF_CONDUCT.md`](../../CODE_OF_CONDUCT.md) để giữ thảo luận mang tính xây dựng, chào đón và tập trung kỹ thuật.

### Beast Search có tài liệu hóa tiêu chuẩn khả năng tiếp cận không?

Có. [`ACCESSIBILITY.md`](../../ACCESSIBILITY.md) theo dõi tính dễ đọc CLI, tùy chọn đầu ra thân thiện trình đọc màn hình, thay thế văn bản thuần/JSON, thuộc tính `aria-label` trên SVG và công thái học TUI.

### Tài liệu Beast Search bao phủ bao nhiêu ngôn ngữ?

Beast Search duy trì tài liệu dịch và FAQ bản địa hóa trên **19 ngôn ngữ** trong `i18n/` (`ar`, `bn`, `de`, `es`, `fr`, `hi`, `id`, `it`, `ja`, `ko`, `pl`, `pt-BR`, `ru`, `sw`, `ta`, `tr`, `ur`, `vi` và `zh-CN`), được xác minh về UTF-8 sạch, tính hợp lệ liên kết và đúng số lượng FAQ.

### Cách tốt nhất để người đóng góp mới bắt đầu là gì?

Đọc [`CONTRIBUTING.md`](../../CONTRIBUTING.md), [`GOVERNANCE.md`](../../GOVERNANCE.md) và [`AGENTS.md`](../../AGENTS.md), xác minh toolchain cục bộ chạy Rust `1.101.0`, rồi chạy `cargo test --workspace --no-fail-fast` để xác nhận đường cơ sở sạch. Cải tiến nhỏ về kiểm thử, tài liệu, trải nghiệm SDK hoặc trường hợp biên bộ phân tích là những PR đầu tiên rất phù hợp.

### Người đóng góp bên thứ ba có được ghi nhận trong bản phát hành không?

Có. Các đóng góp được chấp nhận đều ghi nhận trong lịch sử Git và ghi chú phát hành tại [`CHANGELOG.md`](../../CHANGELOG.md), và những người hỗ trợ hoàn thiện tài liệu, benchmark hoặc báo cáo bảo mật giúp củng cố toàn bộ dự án.

### Beast Search có đòi tài khoản độc quyền hay dịch vụ trả phí để đóng góp không?

Không. Vì Beast Search không cần key, viết bằng pure safe-Rust và được hậu thuẫn bởi `5,170` kiểm thử tất định ngoại tuyến, bạn có thể biên dịch, kiểm thử, fuzz-check và xác minh pull request ngay tại máy mà không mua API key hay tín dụng đám mây.

### Làm cách nào để cập nhật tin tức về bản phát hành và benchmark mới của `bs`?

Theo dõi bản phát hành trên GitHub, xem [`CHANGELOG.md`](../../CHANGELOG.md) cho ghi chú phát hành, đọc [`BENCHMARKS.md`](../../BENCHMARKS.md) cho ảnh chụp hiệu năng tái tạo được và chạy `bs update` bất cứ khi nào muốn nâng cấp binary cục bộ an toàn với xác minh SHA-256.

# Beast Search (`bs`) 자주 묻는 질문

Beast Search (`bs`) `v0.4.0`을 사용하는 개발자, 팀, AI 에이전트를 위한 핵심 답변 중심 레퍼런스입니다.

돌아가기: [README.md](../../README.md) · [문서 인덱스](../../docs/README.md) · [기능](../../FEATURES.md) · [벤치마크](../../BENCHMARKS.md) · [설치](../../INSTALLATION.md)

---

## 1. 설치 및 런타임

### `npx`, `npm`, `cargo`, Docker로 Beast Search (`bs`)를 어떻게 설치하나요?

`npx @priaansh-gupta/beast-search`(Node.js 18+)를 실행하면 즉시 시작되고 대화형 `bs install` 마법사가 열립니다. 또한 `npm install -g @priaansh-gupta/beast-search` 전역 설치, `cargo install bs-cli`(Rust 1.98+) 소스 빌드, GitHub Releases 정적 아카이브 다운로드, 또는 `ghcr.io/priaansh-gupta/beast-search:latest` 실행도 가능합니다. [INSTALLATION.md](../../INSTALLATION.md)를 참고하세요.

### `bs`는 런타임에 Python, Node.js, Deno, Docker, Chromium이 필요한가요?

아니요. 컴파일된 `bs` 바이너리는 독립 실행형이며 Python, Node.js, Deno, Docker, 헤드리스 Chromium 없이 동작합니다. 브라우저 프로세스를 띄우는 대신 BoringSSL TLS 위장과 격리된 오프라인 QuickJS-NG 샌드박스를 사용합니다.

### `bs` 릴리스 바이너리 크기와 웜 스타트업 속도는 어느 정도인가요?

스트립된 Fat-LTO `bs.exe`(`v0.4.0`) 릴리스 바이너리는 `27.774 MiB`(`29,123,072` 바이트)이며 웜 스타트업 중앙값은 `93.57 ms`(`bs --version`, 5회 웜 실행 `86.45`–`130.43 ms`)입니다.

### `bs install`은 어떤 AI 코딩 IDE와 MCP 클라이언트를 자동 구성하나요?

Google Antigravity, Claude Code, Claude Desktop, OpenAI Codex CLI, Cursor, OpenCode, VS Code Copilot, Gemini CLI, Windsurf, Cline, Zed 등 설치된 클라이언트를 자동 감지하고 구성합니다.

### `bs install --dry-run`으로 IDE 설정 변경 사항을 미리 볼 수 있나요?

파일을 쓰지 않고 추가되거나 업데이트될 정확한 MCP 설정 항목을 확인하려면 `bs install --dry-run`(또는 `bs install-mcp --dry-run`)을 실행하세요. 검토 후 `bs install`로 적용합니다.

### 다른 MCP 서버를 건드리지 않고 `bs`를 제거하려면 어떻게 하나요?

`bs uninstall`(별칭 `bs uninstall-mcp`)을 실행하세요. 다른 MCP 서버와 주석은 그대로 둔 채 각 클라이언트 설정 파일의 `beast-search` 항목만 제거합니다.

### `bs mcp`용 최소 읽기 전용 GHCR 컨테이너는 어떻게 실행하나요?

`docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp`를 실행하세요. 전체 43개 도구 점진적 탐색이 필요하면 `--mode discover`를 추가합니다.

### `bs update --check`로 업데이트를 확인하고 설치하려면 어떻게 하나요?

바이너리를 변경하지 않고 최신 GitHub Release 태그와 체크섬을 확인하려면 `bs update --check`를 실행하세요. 검증된 빌드로 교체하려면 `bs update`를 실행하세요.

---

## 2. 제로키 원칙 및 선택적 BYOK

### 어떤 Beast Search 명령이 API 키 없이 완전히 무료로 작동하나요?

핵심 웹 메타 검색, 스텔스 가져오기, 추출, 크롤링, 매핑, 4단계 심층 리서치, `쇼핑 및 쿠폰`(`bs shop`, `bs deals`), 스킬 보안 스캔, `jobs`, `신원 조회`(`bs hunter`/`bs osint`), 개발자 문서, 패키지 취약점 스캔, `논문, 도서 및 특허`(합법 OA), 데이터셋, `대학 및 장학금`, `여행, 비자 및 지도`, `스타트업, 투자자 및 지원금`, `이벤트, 벤더 및 스폰서`, 258개 뉴스 피드, 제로키 `미디어, 음악 및 사운드`, `글꼴 및 색상`, 디자인 스펙, `SEO`/`GEO`/`AEO`/`a11y` 감사, 읽기 전용 로컬 파일 인텔리전스가 모두 API 키 없이 작동합니다.

### 선택적 BYOK 토큰은 언제 필요하며 핵심 검색에 필수인가요?

선택적 BYOK 토큰은 핵심 검색이나 가져오기에 절대 필수가 아닙니다. 엄격한 소셜 플랫폼(X, LinkedIn, Instagram, TikTok, Reddit OAuth)의 인증된 범위나 선택적 상용 미디어 제공자(Unsplash, Pexels, Pixabay, Freesound, Tenor, Giphy, Sketchfab)를 사용할 때만 필요합니다.

### 선택적 소셜·미디어 키를 채팅에 붙여넣지 않고 안전하게 전달하려면 어떻게 하나요?

`mcpb/manifest.json` `user_config`, `.claude-plugin/plugin.json` `userConfig`, `.cursor-plugin/plugin.json` `variables` 같은 호스트 네이티브 마스킹 필드나 로컬 환경 변수를 사용하세요.

### MCP 설정에 설정되지 않은 `${VAR}` 템플릿 토큰이 있으면 어떻게 되나요?

설정되지 않은 `${...}` 템플릿 문자열은 무시되며 Beast Search는 자동으로 익명/제로키 모드로 폴백합니다.

### `bs`는 디버그 로그에서 비밀 값과 쿠키를 마스킹하나요?

네. 모든 토큰, API 키, 쿠키 값은 `Debug` 출력과 구조화 진단 로그에서 `[REDACTED]`로 마스킹됩니다.

### `bs`가 개인 브라우저 프로필을 읽거나 수정하거나 자동화하나요?

아니요. 브라우저 쿠키 저장소를 읽거나 프로필을 변경하지 않습니다. 세션 쿠키는 `--cookie-file` 또는 명시적 환경 변수를 통한 옵트인 방식만 지원합니다.

### 커스텀 `sources/` 오버레이와 OPML 2.0 가져오기는 어떻게 확장되나요?

재컴파일 없이 **14개의 장애 안전 `sources/` 오버레이**로 커스텀 레지스트리, RSS 피드, 채용 보드, 투자자/커뮤니티 디렉터리를 추가할 수 있으며 `bs news`는 **OPML 2.0** 가져오기를 지원합니다. [docs/sources.md](../../docs/sources.md)를 참고하세요.

---

## 3. MCP 모드, 컨텍스트 예산 및 `ErrorEnvelope`

### `lean`, `discover`, `full`, `custom` MCP 모드의 차이는 무엇인가요?

- `--mode lean` *(기본값)*: `search`와 `fetch`만 노출합니다.
- `--mode discover`: 전체 **45**개 도구의 동적 메타 라우터로 `search_tools`와 `call_tool`만 노출합니다.
- `--mode full`: 전체 **45**개 도구를 직접 노출합니다(`--compact-schemas`로 축약 가능).
- `--mode custom --tools <list>`: 지정한 도구 목록만 노출합니다.

### `discover` 모드는 `full` 대비 얼마나 가볍나요?

`discover`는 `2`개 도구, `1,022` RPC 문자(`941` 도구 JSON, `~235` 토큰)로 `full`(`43`개 도구, `25,680` RPC 문자, `~6,400` 토큰) 대비 **`-96.3%`** 절감됩니다. `lean`은 `2`개 도구, `1,033` RPC 문자(`~247` 토큰)입니다.

### `discover` 모드는 Turn 0 도구 비대화를 어떻게 방지하나요?

43개 스키마를 매번 프롬프트에 넣는 대신 `search_tools`와 `call_tool`만 광고합니다. 에이전트가 필요한 시점에 도구를 검색하고 호출합니다.

### `bs mcp --mode full --compact-schemas`는 언제 사용하나요?

메타 라우터를 쓰기 어려운 클라이언트에서 43개 도구를 모두 보이게 하면서 토큰 비용을 절반으로 줄일 때 사용합니다(`12,952` RPC 문자, **`-49.7%`**).

### `--mode custom`으로 특정 도구만 활성화하려면 어떻게 하나요?

CLI에 `--mode custom --tools search,fetch,docs,pkg,research`를 지정하거나 `config.toml`에 `mcp_mode = "custom"`과 `enabled_tools = [...]`를 설정합니다.

### Bearer 인증과 `Host`/`Origin` 가드가 있는 Streamable HTTP로 `bs mcp`를 어떻게 실행하나요?

`BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080`을 실행하세요. `1 MiB` 요청 제한, 슬라이딩 윈도우 속도 제한(IP당 `60`초에 `120`회), DNS-rebinding `Host`/`Origin` 검사, Bearer 인증을 적용합니다.

### MCP 응답이 컨텍스트 한도를 초과하면 어떻게 되나요?

큰 출력은 로컬 스필 파일(`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`)에 저장되고 `[Truncated — Full output saved: <path>]` 힌트가 반환됩니다.

### `ErrorEnvelope`란 무엇이며 어떻게 자동 복구하나요?

도구 실패 시 `isError: true`와 함께 기계가 읽을 수 있는 진단(`blocked_captcha`, `rate_limited`, `upstream_timeout`, `not_found`, `network_error`, `invalid_query`)을 담은 `ErrorEnvelope`를 반환합니다.

### 자동 재시도를 안내하는 `ErrorEnvelope` 필드는 무엇인가요?

`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint` 필드를 제공합니다.

### `--text-only`, `--max-chars`, `--budget-tokens`, `--wrap-untrusted`는 어떻게 토큰을 절약하나요?

서식 제거, UTF-8 및 코드 펜스 안전 절단, 프롬프트 인젝션 방지를 위한 경계 태그 래핑을 모든 CLI/MCP 호출에서 지원합니다.

---

## 4. 웹 검색 및 봇 보호 가져오기

### `bs search`는 어떤 검색 엔진을 결합하고 RRF(`k=60`)는 어떻게 작동하나요?

DuckDuckGo(Lite 폴백 포함), Bing, Yahoo, Startpage, Mojeek, Wikipedia 및 선택적 `BS_SEARXNG_URL`에 병렬 요청 후 중복 제거, 추적기 제거, `site:` 필터링을 거쳐 Reciprocal Rank Fusion(`k=60`)으로 순위를 매깁니다.

### `bs bench --search` 실시간 검색 정확도는 얼마인가요?

검증된 `v0.4.0` 실행에서 **`29 / 30`(`96.67%`)**를 중앙값 `0.7565 s`, p95 `1.3159 s`, RSS `20.57 MiB`로 통과했습니다.

### 자체 호스팅 SearXNG 인스턴스를 `BS_SEARXNG_URL`로 연결할 수 있나요?

네. `BS_SEARXNG_URL=http://127.0.0.1:8888`을 설정하면 기본 엔진과 함께 메타 검색에 포함됩니다.

### `bs fetch`는 헤드리스 Chromium 없이 TLS/HTTP2 핑거프린팅을 어떻게 처리하나요?

BoringSSL TLS/HTTP2 클라이언트 페르소나(`--preset`)를 사용하여 Rust에서 직접 최신 브라우저와 일관된 TLS 핸드셰이크를 전송합니다.

### `bs bench --bots`의 봇 보호 통과율은 얼마인가요?

검증된 `v0.4.0` 실행에서 **`44 / 61`(`72.13%`)**을 중앙값 `1.4579 s`, p95 `5.1848 s`, RSS `41.42 MiB`로 통과했습니다. 세부 결과: Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, In-house `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`.

### `bs fetch`는 Anubis PoW나 경량 JS 챌린지를 오프라인에서 어떻게 해결하나요?

순수 Rust SHA-256 PoW 솔버(`pow_challenge.rs`)와 내장 오프라인 QuickJS-NG 런타임을 사용합니다.

### 오프라인 QuickJS-NG 샌드박스의 보안 제한은 무엇인가요?

`16 MiB` 힙, `256 KiB` 스택, `5 s` 인터럽트 타임아웃이 적용되며 파일시스템·네트워크·프로세스 접근이 전면 차단됩니다.

### `bs fetch --preset`은 Markdown, 텍스트, `@eN` 참조를 어떻게 추출하나요?

Markdown 응답 협상, 초고속 순수 Rust HTML 파싱(`bs_5000`: 평균 `1.1084 ms`, Python `37.70 ms` 대비 `34.0×` 빠름), CSS 선택자 정리, `@eN` 요소 참조 생성을 지원합니다.

### `bs crawl`(`redb` 스필)과 `bs map`은 무한 크롤링을 어떻게 방지하나요?

`redb` 디스크 스필, `AutoThrottle`, RFC 9309 `robots.txt` 준수를 적용하며, `bs map`은 `/llms.txt`, `/robots.txt`, XML 사이트맵을 통해 URL을 탐색합니다.

### SSRF 보호, DNS 고정, 리디렉션 검증은 어떻게 동작하나요?

비 HTTP(S) 스킴, 자격 증명, `localhost`, 사설/루프백/링크-로컬/CGNAT/ULA IPv4·IPv6, NAT64, 6to4를 차단하며 검증된 IP 고정과 리디렉션 재검증(`MAX_REDIRECTS = 5`)을 수행합니다.

---

## 5. 심층 리서치 및 4단계 라우터

### `bs research`는 LLM API 없이 4단계 심층 리서치를 어떻게 실행하나요?

(1) 의도 분류 및 쿼리 계획, (2) 병렬 멀티 소스 검색 및 가져오기, (3) 중복 제거·순위화·2홉 확장, (4) 인라인 `[1]..[N]` 인용 기반 증거 합성을 순수 Rust로 수행합니다.

### `ResearchIntent`와 `FreshnessWindow`(`24h..5y`)는 무엇인가요?

쿼리 의도별로 순위 전략을 조정하고 `24h`~`5y` 시간 감쇠 곡선으로 최신성 가중치를 부여합니다.

### `score_with_confidence`는 RRF, 교차 검증, 도메인 권위를 어떻게 결합하나요?

RRF(`k=60`), 독립 도메인 교차 검증 보너스, BM25F + `q-log` 어휘 관련성, 도메인 권위 사전값을 결합합니다.

### 증거가 부족하거나 상충할 때 `FallbackMeta`는 무엇을 보고하나요?

어떤 폴백이 실행되었고 어디서 신뢰도가 낮아졌는지 명시적으로 기록합니다.

### 2홉 확장은 인라인 `[1]..[N]` 인용을 어떻게 만드나요?

초기 결과의 핵심 외부 링크를 따라가 근거 문단을 검증한 뒤 출처 URL과 매핑된 번호 인용을 생성합니다.

### 상충되는 출처와 중복 URL은 어떻게 처리하나요?

MinHash 중복 제거와 MMR 다양성 재정렬을 사용하며, 상충하는 주장은 검증할 수 있도록 나란히 제시합니다.

### `--depth`와 `--budget-tokens`로 출력 크기를 어떻게 제한하나요?

`--depth <N>`으로 확장 깊이를, `--budget-tokens <N>`으로 최종 브리프의 토큰 예산을 제한합니다.

### `bs research` 대신 `bs search-batch`나 `bs batch` DAG는 언제 쓰나요?

독립 쿼리의 원시 병렬 결과는 `bs search-batch`, `$prev.<id>` 의존 체이닝이 필요한 최대 `32`단계 워크플로는 `bs batch`를 사용하세요.

---

## 6. 선택적 로컬 AI 사이드카 (`비전, OCR 및 임베딩`)

### `bs` 바이너리 내부에 모델 가중치가 포함되어 있나요?

아니요. 번들된 모델 가중치는 **0개**이며 필수 AI 사이드카도 없습니다.

### 선택적 `local_ai` 훅은 기본적으로 어떻게 꺼져 있나요?

`config.toml`과 `schema/beast-v1.json`에서 `local_ai.tier`의 기본값은 `off`입니다.

### `extract_model_path`나 `vision_model_path`는 어떻게 설정하나요?

자체 호환 로컬 사이드카를 사용할 때 `local_ai` 설정 또는 SDK 빌더에 경로를 지정합니다.

### `ocr_mobile` 폴백 플래그는 언제 활성화되나요?

순수 Rust 텍스트 추출 결과가 비어 있는 스캔 PDF/이미지 페이지용 선택적 폴백이며 기본적으로 꺼져 있습니다.

### 선택적 CPU 전용 `compact_stt` 훅은 어떤 7개 언어를 지원하나요?

`en`, `es`, `fr`, `de`, `it`, `pt`, `nl` 7개 유럽 언어를 지원합니다.

### 코어 Rust 바이너리에 C FFI 바인딩이 필요한가요?

아니요. 14개 크레이트 모두 `#![forbid(unsafe_code)]`를 유지합니다.

### AI 사이드카 없이도 `bs`가 100% 작동하나요?

네. 모든 핵심 워크플로와 43개 MCP 도구가 순수 Rust 폴백으로 완전히 동작합니다.

---

## 7. 스킬 보안 및 공급망 고정

### `bs skill-search`는 코드 실행 없이 어떤 위협을 정적으로 탐지하나요?

프롬프트 인젝션(`PI-001..003`), Unicode 밀수(`UNI-001..004`), 비밀 유출(`EXFIL-001..003`), 위험한 셸/eval 실행(`EXEC-001..005`), MCP 도구 오염(`MCP-001..004`), 타이포스쿼팅, SPDX 라이선스 문제(`SUP-001..003`)를 탐지합니다.

### MCP 도구 오염과 숨겨진 프롬프트 인젝션은 어떻게 잡나요?

`SKILL.md`, 스크립트, 숨겨진 HTML 주석, `mcp.json` 설명을 검사해 정확한 `file:line` 증거를 제시합니다.

### Unicode 밀수(제로폭, bidi, 동형문자)도 탐지하나요?

네. `UNI-001..004` 규칙이 탐지합니다.

### `0..=100` 위험 점수와 `Safe`/`Caution`/`DoNotInstall` 판정은 어떻게 계산되나요?

규칙별 가중 심각도를 합산하여 결정적 `0..=100` 점수와 3단계 판정을 반환합니다.

### `--pin`과 `--verify-pin`으로 러그풀을 어떻게 방지하나요?

`bs skill-search <target> --pin skill.pin.json`으로 SHA-256 스냅샷을 저장하고 이후 `--verify-pin skill.pin.json`으로 변조 여부를 확인합니다.

### zip 폭탄 및 경로 순회 보호 한도는 얼마인가요?

아카이브 읽기를 `16 MiB`로 제한하고 `../`, 절대 경로, Windows 드라이브 문자, 널 바이트를 거부합니다.

### 로컬 디렉터리, `.zip`, `mcp.json`, GitHub 저장소를 모두 스캔할 수 있나요?

네. `bs skill-search <target>`에 직접 전달하면 됩니다.

### 타이포스쿼팅과 SPDX 라이선스 문제도 확인하나요?

네. `SUP-001..003` 규칙으로 검사합니다. [docs/skill-search.md](../../docs/skill-search.md)를 참고하세요.

---

## 8. 채용 및 커리어 인텔리전스

### `bs jobs`는 제로키로 10개 ATS API의 533개 기업을 어떻게 조회하나요?

Greenhouse, Lever, Ashby 등 10개 ATS 플랫폼의 공개 JSON 엔드포인트 533곳을 병렬 조회합니다.

### 어떤 실시간 원격 피드와 지역 채용 보드가 포함되나요?

8개의 실시간 원격 채용 피드와 109개의 지역/글로벌 채용 보드를 통합합니다.

### 제로 쿠키 LinkedIn Guest Jobs 검색은 어떻게 동작하나요?

쿠키와 계정 자격 증명 없이 LinkedIn 공개 Guest Jobs 엔드포인트를 익명 조회합니다.

### 이력서 매칭과 실행 간 변화 추적이 가능한가요?

네. 로컬 이력서 파일로 적합도를 점수화하고 스냅샷을 비교해 신규/마감 공고를 찾을 수 있습니다.

### 공고 진위성 점수는 어떻게 계산되나요?

ATS 출처, 공식 도메인 일치 여부, 중복 게시 신호, 최신성 휴리스틱을 종합합니다.

### 원격, 직무, 국가로 필터링할 수 있나요?

네. 키워드와 원격/위치/국가 필터를 조합할 수 있습니다.

### `sources/` 오버레이로 커스텀 채용 보드를 추가하려면?

`sources/` 디렉터리에 JSON/TOML 항목을 추가하면 됩니다. [docs/jobs.md](../../docs/jobs.md)를 참고하세요.

---

## 9. `신원 조회`(`bs hunter` / `bs osint`) 및 도메인 정찰

### `bs hunter`(`bs osint`)는 Sherlock, Maigret, Findomain과 어떻게 다른가요?

사용자 이름 탐색, 수동 서브도메인 발견, 기술 핑거프린팅, RDAP, IOC 확인을 단일 제로키 Rust 바이너리에 통합합니다.

### 몇 개의 핸들 시그니처와 Wappalyzer 호환 핑거프린트가 내장되어 있나요?

**480개 핸들 시그니처**와 **60개 Wappalyzer 호환 기술 핑거프린트**가 내장되어 있습니다.

### 어떤 수동 Certificate Transparency 소스를 사용하나요?

공개 수동 CT 로그를 조회해 대상 인프라에 능동 스캔 트래픽을 보내지 않고 서브도메인을 열거합니다.

### soft-404 필터링과 favicon 해싱으로 오탐을 어떻게 줄이나요?

HTTP 200만 믿지 않고 본문 시그니처를 soft-404 패턴과 대조하며 favicon 해시로 신원을 검증합니다.

### IANA RDAP 조회와 도메인 피벗 점수를 지원하나요?

네. 공식 IANA RDAP 엔드포인트를 조회하고 인프라 간 피벗 관계를 점수화합니다.

### TweetFeed v1 IOC 모드는 무엇인가요?

제로키로 TweetFeed v1의 공개 위협 지표(IP, 도메인, URL, 해시)를 가져와 방어적 분류에 활용합니다.

### 패시브/읽기 전용이며 SSRF 가드가 적용되나요?

네. 모든 조회가 패시브/읽기 전용이며 공유 SSRF 가드를 거칩니다.

### CI/SOC 파이프라인용 JSON 모드는 어떻게 실행하나요?

`bs hunter <target>`에 `--json`을 추가하세요. [docs/hunter.md](../../docs/hunter.md)를 참고하세요.

---

## 10. `대학 및 장학금`, `여행, 비자 및 지도`, `논문, 도서 및 특허`

### `bs academia`는 어떤 하위 명령을 제공하나요?

`uni`, `scholarships`, `tests`, `exchanges`, `visa` 5개 하위 명령을 제공합니다. [docs/academia.md](../../docs/academia.md)를 참고하세요.

### `bs academia uni`로 대학을 어떻게 비교하나요?

`bs academia uni --compare`를 실행하면 Wikidata 국공립/사립 분류가 포함된 나란히 비교 결과를 볼 수 있습니다.

### `bs academia scholarships` 마감일을 `.ics`로 내보낼 수 있나요?

네. Google 캘린더, Apple 캘린더, Outlook으로 바로 가져올 수 있습니다.

### `bs academia visa`에는 몇 개의 공식 학생 비자 포털이 포함되나요?

GOV.UK Content API JSON 조회를 포함한 **10개 공식 정부 학생 비자 포털**을 연결합니다.

### `bs visas --country <ISO2>`는 어떻게 15개 공식 포털과 8개 비자 유형을 다루나요?

제3자 사이트를 거치지 않고 **15개 공식 정부 이민 포털**과 **8개 비자 유형**으로 직접 연결합니다. [docs/visas.md](../../docs/visas.md)를 참고하세요.

### 스푸핑 방지 공식 도메인 가드는 `bs visas`를 어떻게 보호하나요?

반환되는 모든 포털 URL을 공식 정부 도메인 허용 목록으로 검증합니다.

### `bs papers`는 합법적 오픈액세스 `--extract`와 `--download`를 지원하나요?

네. arXiv, OpenAlex, Semantic Scholar, Europe PMC에서 합법적 OA PDF 및 프리프린트만 지원하며 페이월을 우회하지 않습니다.

### `bs books`는 어떤 합법 퍼블릭 도메인 및 OA 라이브러리를 사용하나요?

Open Library, Internet Archive, DOAB, OpenStax/LibreTexts, Gutendex, Google Books(`free-ebooks`)를 통합합니다. [docs/books.md](../../docs/books.md)를 참고하세요.

### `bs maps --preset`은 어떤 장소 검색 제공자를 사용하나요?

제로키 OpenStreetMap Nominatim 및 Overpass와 선택적 Google Maps URL을 사용합니다. [docs/maps.md](../../docs/maps.md)를 참고하세요.

---

## 11. `스타트업, 투자자 및 지원금` 및 스폰서

### `bs startups --mode`는 어떤 모드를 지원하나요?

`launches`, `funding`, `funded`, `launch`, `sponsors`, `investors`를 지원합니다. [docs/startups.md](../../docs/startups.md)를 참고하세요.

### `bs investors`는 제로키로 SEC EDGAR Form D/C와 Form ADV를 어떻게 조회하나요?

공식 SEC EDGAR `Form D`/`Form C` 공시와 IARD/SEC AdviserInfo `Form ADV` 링크를 직접 조회합니다. [docs/investors.md](../../docs/investors.md)를 참고하세요.

### SEC EDGAR 속도 제한과 User-Agent 규칙은 무엇인가요?

요청 간 `110 ms` 속도 제한기와 준수하는 식별용 `User-Agent` 헤더를 적용합니다.

### 어떤 공개 투자자 디렉터리를 인덱싱하나요?

OpenVC, Colaeb, FindFunding.vc, FishTank, NFX Signal 및 커스텀 `investors` 오버레이를 검색합니다.

### `bs sponsors`는 어떻게 스폰서를 찾나요?

OpenCollective GraphQL v2, GitHub Sponsors 공개 HTML, 이벤트 JSON-LD, ProPublica Nonprofit Explorer v2(Form 990)를 결합합니다. [docs/sponsors.md](../../docs/sponsors.md)를 참고하세요.

### 스타트업 크레딧 및 지원금 카탈로그는 어디에 있나요(`bs free`)?

`bs free --stack`으로 무료 스택을 추천받고 `--compare`로 비교표를 만들 수 있습니다. [docs/free.md](../../docs/free.md)를 참고하세요.

### `bs shop`은 상품 조회, 바코드, 환율, 교통 비교 링크를 어떻게 처리하나요?

Open Food/Products/Beauty/Pet Food Facts, Open Prices, Wikidata `wdt:P3962` 등을 조회하고 Frankfurter FX(`24h` TTL)로 환율을 변환합니다. [docs/shop.md](../../docs/shop.md)를 참고하세요.

### `bs deals`는 SEO 쿠폰 팜을 차단하면서 할인 정보를 어떻게 찾나요?

CheapShark, OzBargain/DealNews RSS, 공식 할인 URL, Reddit 딜 서브레딧을 조회하고 `BLOCKED_COUPON_FARM_DOMAINS`로 쿠폰 팜을 차단합니다. [docs/deals.md](../../docs/deals.md)를 참고하세요.

### `bs free`와 `bs startups --mode launch`의 `CC BY 4.0` 데이터셋은 무엇인가요?

`curated startup credits catalog`와 `curated launch directory catalog`이며 상세 저작자 표시는 [NOTICE](../../NOTICE)에 있습니다.

### `bs free --stack`은 무료 스타터 스택을 어떻게 추천하나요?

호스팅, DB, 인증, 스토리지, 이메일, 모니터링 전반의 상호보완적 무료 티어를 선정합니다.

---

## 12. 뉴스, `미디어, 음악 및 사운드`, `이벤트 및 커뮤니티`

### `bs news`에 몇 개의 RSS/Atom 피드와 국가가 내장되어 있나요?

**32개국** **258개** 검증 피드와 글로벌 토픽, Hacker News, Lobsters, Product Hunt, Dev.to를 포함합니다.

### OPML 2.0 가져오기와 Forex Factory 경제 캘린더를 지원하나요?

네. [docs/news.md](../../docs/news.md)를 참고하세요.

### `bs media`는 어떤 제로키 미디어 소스를 검색하나요?

Wikimedia Commons, Openverse, NASA Library, Internet Archive, Met Museum CC0, Art Institute of Chicago IIIF, Iconify(200k+ SVG), Poly Haven CC0를 검색합니다.

### `bs music`은 무엇을 지원하나요?

MusicBrainz, Cover Art Archive, ListenBrainz, LRCLIB(가사), Radio Browser, Wikidata, Openverse Audio를 검색합니다. [docs/music.md](../../docs/music.md)를 참고하세요.

### `bs music --kind sfx`는 BBC RemArc 같은 라이선스 경고를 어떻게 처리하나요?

비상업적/제한적 라이선스 항목에 명시적 경고를 표시합니다.

### `bs communities`는 Turnstile을 우회하지 않고 어떤 공개 플랫폼을 탐색하나요?

`Reddit & Discord`, Threads, WhatsApp 채널, Facebook 그룹, `X & Threads`, Lemmy, Matrix, Slack, 웹 포럼을 탐색합니다. [docs/communities.md](../../docs/communities.md)를 참고하세요.

### `bs doomscroll`과 `bs intent`는 트렌드와 `DemandSummary`를 어떻게 측정하나요?

Reddit, 뉴스, YouTube, GitHub, X 트렌드와 반복되는 불만/대안 탐색 신호를 집계합니다.

### `bs youtube --list-tracks`는 영상 다운로드 없이 다국어 자막을 어떻게 가져오나요?

공개 timedtext/자막 트랙 목록을 즉시 조회합니다.

### `bs reddit`은 어떤 제로키 소스를 사용하며 OAuth는 언제 필요한가요?

PullPush와 Arctic Shift 공개 아카이브를 사용하며, 강한 속도 제한 시 `auth_required` 경고가 표시될 수 있습니다.

---

## 13. 소셜 플랫폼 및 BYOK 개인정보 보호

### 어떤 소셜 명령이 로그인 없이 공개적으로 작동하나요?

`bs x`, `bs linkedin`, `bs insta`, `bs facebook`, `bs tiktok`이 제로키 공개 엔드포인트와 도메인 검증 검색으로 동작합니다.

### 엄격한 로그인 벽이 익명 모드에서 부분 결과를 반환하는 이유는 무엇인가요?

인증 우회나 빈 결과 침묵 대신 명시적 경고와 함께 확보 가능한 공개 데이터를 제공하기 때문입니다.

### `--cookie-file`과 `--cdp-url`은 개인 프로필을 건드리지 않고 어떻게 동작하나요?

직접 내보낸 `--cookie-file` 또는 직접 실행한 브라우저의 `--cdp-url`만 사용합니다.

### 인도에서 TikTok이 ISP 차단으로 표시되는 이유와 폴백 동작은?

인도 내 ISP/규제 차단으로 인해 네트워크 차단을 정직하게 표시하고 도메인 검증 검색 스니펫으로 폴백합니다.

### `bs x`는 FxTwitter와 신디케이션 임베드 폴백을 어떻게 사용하나요?

익명 페이지가 로그인 벽을 반환할 때 공개 FxTwitter/신디케이션 엔드포인트를 활용합니다. [docs/x.md](../../docs/x.md)를 참고하세요.

### 도메인 검증 `site:` 검색은 스푸핑된 소셜 결과를 어떻게 방지하나요?

`x.com`, `linkedin.com`, `instagram.com`, `facebook.com`, `tiktok.com` 공식 호스트와 엄격히 일치하는 결과만 허용합니다.

### 호스트 네이티브 마스킹 설정 필드는 토큰을 어떻게 보호하나요?

프롬프트 기록과 저장소 파일 외부의 IDE 보안 저장소에 보관됩니다.

---

## 14. `Git 인텔리전스`, 문서, 패키지, 디자인, `글꼴 및 색상` 및 감사

### `bs git --arch`의 4계층 Personalized PageRank 맵은 무엇을 출력하나요?

`--budget-tokens` 안에 맞춘 4계층 심볼 맵(`alpha=0.85`, `25`회 반복)을 생성해 핵심 허브와 모듈 경계를 즉시 보여줍니다.

### `bs git --advise`의 ADR, 용량 산정, Mermaid 플로우차트에는 무엇이 포함되나요?

저장소/API/캐시/큐 트레이드오프, CAP/PACELC, 장애 모드, QPS/용량 산정, 1페이지 ADR 및 Mermaid 다이어그램을 생성합니다. [docs/git.md](../../docs/git.md)를 참고하세요.

### `bs git`은 GitHub 외에 어떤 git 포지를 지원하나요?

GitLab, Codeberg/Gitea 및 로컬 저장소를 지원합니다.

### `bs docs --llms`, `--diff`, `--stackoverflow`는 어떻게 작동하나요?

`/llms-full.txt` 및 `/llms.txt` 조회, 버전 간 문서 비교, 제로키 Stack Exchange 검색을 지원합니다. [docs/docs.md](../../docs/docs.md)를 참고하세요.

### `bs pkg --upgrade-plan`은 어떤 생태계와 권고를 확인하나요?

**12개 레지스트리**와 **9개 매니페스트/락파일**을 대상으로 OSV 취약점, semver 변경, SPDX, 타이포스쿼팅, SBOM을 검사합니다. [docs/pkg.md](../../docs/pkg.md)를 참고하세요.

### `bs design --lint`, `--export dtcg|css|tailwind`, `--breakpoints`는 무엇을 하나요?

`DESIGN.md` 추출·검증 및 W3C DTCG JSON, CSS 변수, Tailwind v4 내보내기를 지원합니다. [docs/design.md](../../docs/design.md)를 참고하세요.

### `bs ui`에는 몇 개의 UI 라이브러리, 테마, CRO 프레임워크가 있나요?

**156개 UI 라이브러리**(`782` 항목), **50개 테마**, **23개 CRO 프레임워크**를 로컬에서 검색합니다. [docs/ui.md](../../docs/ui.md)를 참고하세요.

### `bs fonts --fontsource`에는 몇 개의 글꼴이 있나요?

**113개 엄선 글꼴**과 **`1,700+`** Fontsource 글꼴(24시간 캐시)을 조회합니다. [docs/fonts.md](../../docs/fonts.md)를 참고하세요.

### `bs colors --from-image`는 PNG 팔레트를 어떻게 안전하게 추출하나요?

압축 해제 폭탄을 막는 **`32 MiB` inflate 가드**가 적용된 순수 Rust PNG 디코더를 사용합니다.

### `bs colors --combos`(WCAG/APCA)와 `--shadcn`은 어떻게 작동하나요?

접근성 대비 조합을 계산하고 바로 붙여넣을 수 있는 `shadcn/ui` CSS 변수를 출력합니다. [docs/colors.md](../../docs/colors.md)를 참고하세요.

### `bs audit --keywords`는 유료 API 없이 4신호 키워드를 어떻게 찾나요?

공개 자동완성 엔진, 질문 의도 분류, SERP 중첩 클러스터링, Wikimedia 페이지뷰, H1–H3 갭 분석을 결합합니다.

### `bs audit --a11y`와 125+ SEO/GEO/AEO 규칙은 무엇을 검사하나요?

125+ SEO 규칙, `redb` PageRank, `/llms.txt` 및 AI 봇 체크, JSON-LD, 정적 HTML 접근성 문제를 검사합니다. [docs/audit.md](../../docs/audit.md)를 참고하세요.

---

## 15. 로컬 파일 인텔리전스 및 AI 세션 검색

### `bs local`(`bs find`)은 MCP에서 읽기 전용이며 기본 차단되나요?

네. **100% 읽기 전용**이며 기본값은 `features.local.enabled = false`, `allow_local_roots = []`입니다.

### `config.toml`에서 `allow_local_roots`를 안전하게 활성화하려면?

`bs config set allow_local_roots "/path/to/repo"`와 `bs config set features.local.enabled true`를 실행하거나 호출마다 `--allow-local-root <PATH>`를 전달하세요.

### 어떤 민감 경로(`.git`, `.ssh`, `.env*`, 자격 증명)가 차단되나요?

`.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure`, `.netrc`, `.npmrc`, `.pypirc`, `.htpasswd`, `.env*`, `credentials*`, `secrets.json`/`.yaml`/`.yml`, SSH 개인키, `authorized_keys`, `known_hosts`, `.pem`/`.key`/`.p12`/`.pfx`/`.kdbx` 파일이 무조건 차단됩니다.

### `bs local --props`는 무엇을 확인하나요?

ISO-8601 UTC 타임스탬프, 파일 플래그, 스트리밍 SHA-256(`64 MiB` 제한), `2 KiB` UTF-8 미리보기, 매직 바이트 MIME 스푸핑 감지를 출력합니다.

### 아카이브 검사, 중복 파일 찾기, 전체 드라이브 스캔이 가능한가요?

네, 읽기 전용으로 `--list-archive <PATH>`, `--duplicates`, `--all-drives`를 지원합니다.

### `bs local --scan`은 무엇을 실행하나요?

YARA 유사 규칙 기반 순수 Rust 휴리스틱/시그니처 위협 스캔과 git 상태 배지를 실행합니다.

### `bs local --sessions`는 어떤 9개 AI 코딩 도구를 검색하나요?

Claude Code, Claude Desktop, OpenAI Codex, Cursor, Antigravity, Pi, Prime Agent, Google AI Studio, Gemini CLI 로컬 로그를 검색합니다. [docs/local.md](../../docs/local.md)를 참고하세요.

---

## 16. 라이선스, SDK 및 문제 해결

### Beast Search 라이선스는 무엇이며 상용 듀얼 라이선스는 어떻게 요청하나요?

**`AGPL-3.0-only`**([LICENSE](../../LICENSE))입니다. 채택이 어려운 조직은 **상용 듀얼 라이선스**를 요청할 수 있습니다([CLA.md](../../CLA.md)).

### `NOTICE`와 `CLA.md`에는 어떤 `CC BY 4.0` 저작자 표시가 있나요?

[NOTICE](../../NOTICE)에 `curated startup credits catalog`와 `curated launch directory catalog`가 기록되어 있습니다.

### 어떤 SDK가 제공되나요?

- **Rust:** `crates/bs-sdk`
- **Python:** `sdk/python/` (`beast-search`)
- **TypeScript:** `sdk/ts/` (`@priaansh-gupta/beast-search-sdk`)
- **Go:** `sdk/go/`

### 14개 Rust 크레이트 모두 `#![forbid(unsafe_code)]`인가요?

네. `unsafe {` 블록 `0`개, `918` 통과 / `0` 실패 / `0` 무시 테스트, `0` CVE(`cargo-audit`)입니다.

### `bs search`가 일부 엔진에서 `cooldown (CAPTCHA)`나 `HTTP 429`를 표시하는 이유는?

엔진별 쿨다운을 자동 추적하고 정상 엔진으로 우회 라우팅해 결과를 유지합니다.

### Reddit이나 선택적 미디어의 `auth_required` 경고는 어떻게 해결하나요?

기본 제로키 소스를 사용하거나 환경 변수/마스킹 필드로 선택적 BYOK 토큰을 제공하세요.

### 일부 봇 보호 사이트(Imperva, Fastly 등)가 여전히 실패하는 이유는?

공격적 핑거프린팅이나 대화형 CAPTCHA는 의도적으로 우회하지 않습니다. 권한 있는 사이트는 `--cdp-url`이나 공식 API를 사용하세요.

### `bs bench --smoke`나 `bs config show`로 어떻게 진단하나요?

`bs config show`로 활성 설정을, `bs bench --smoke`로 시작 상태를 점검하세요.

### 오프라인 CI나 프록시 환경에서는 어떻게 실행하나요?

오프라인 로컬 명령과 `--json`, 표준 `HTTP_PROXY`/`HTTPS_PROXY` 환경 변수를 사용하세요.

---

## 17. 비교 (객관적 오픈소스 개요)

### Firecrawl과 비교하면 어떤가요?

Firecrawl은 크레딧 과금 기반 클라우드 API/Docker 스택을 제공합니다. Beast Search는 단일 `27.774 MiB` Rust 바이너리(`AGPL-3.0-only`)로 제로키, 무 Docker, 무과금 로컬 URL-to-Markdown을 제공합니다.

### Tavily와 비교하면 어떤가요?

Tavily는 API 키 기반 호스팅 검색 API입니다. Beast Search는 필수 키 없이 로컬 CLI/MCP에서 RRF(`k=60`) 메타 검색과 4단계 인용 리서치를 실행합니다.

### Exa와 비교하면 어떤가요?

Exa는 호스팅 키 기반 시맨틱 검색 API입니다. Beast Search는 제로키 로컬 검색, 문서, OA 논문 및 초경량 MCP 라우팅(`discover`: `2`개 도구, `1,022` RPC 문자, `-96.3%`)에 집중합니다.

### Perplexity Deep Research와 비교하면 어떤가요?

Perplexity는 호스팅 LLM과 클라우드 검색을 사용합니다. Beast Search는 LLM API 비용 없이 로컬에서 실행되는 4단계 순수 Rust 리서치 라우터를 제공합니다.

### Crawl4AI나 Playwright와 비교하면 어떤가요?

Crawl4AI/Playwright는 Python/Node와 헤드리스 Chromium에 의존합니다. Beast Search는 BoringSSL TLS 위장과 QuickJS-NG 샌드박스로 61개 사이트 벤치마크에서 `41.42 MiB` RSS만 사용합니다.

### 셀프호스팅 SearXNG와 비교하면 어떤가요?

SearXNG는 보통 Docker/Python으로 배포합니다. Beast Search는 단일 정적 바이너리에 메타 검색이 내장되어 있으며 `BS_SEARXNG_URL`로 기존 SearXNG 연동도 가능합니다.

### Sherlock, Maigret, Findomain과 비교하면 어떤가요?

개별 OSINT 도구들과 달리 `bs hunter`는 `480`개 핸들 시그니처, `60`개 Wappalyzer 핑거프린트, 수동 CT, IANA RDAP, TweetFeed IOC를 한 바이너리에 담습니다.

### DataForSEO나 Ahrefs와 비교하면 어떤가요?

유료 백링크 DB를 대체하지는 않지만 `bs audit --keywords`가 무료 4신호 키워드 발굴과 H1–H3 갭 분석을 제공합니다.

### Snyk Agent Scan, SkillSpector, mcp-scanner와 비교하면 어떤가요?

`bs skill-search`는 CLI에 기본 내장된 제로 실행 정적 검사, `0..=100` 위험 점수, `file:line` 증거, SHA-256 `--pin`/`--verify-pin`을 제공합니다.

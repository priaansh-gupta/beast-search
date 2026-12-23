<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs) — 제로키 Rust 웹 검색, 스텔스 가져오기, 심층 리서치, 쇼핑 및 쿠폰, 신원 조회 및 MCP 서버" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.3.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/binary-26.92%20MiB-1D1B1A.svg" alt="Binary 26.92 MiB" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 unsafe blocks" />
  <img src="https://img.shields.io/badge/MCP-43%20tools-c7964d.svg" alt="MCP 43 tools" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-62%20guides-839794.svg" alt="62개 가이드" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="라이선스: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**웹을 검색하기 위해 크레딧당 API 비용을 지불하거나 수 기가바이트의 헤드리스 Chrome을 띄우는 일을 이제 그만두세요.**
**26.92 MiB Rust 단일 바이너리 하나로 32개 이상의 제로키 검색, 리서치, 쇼핑 및 인텔리전스 워크플로를 제공합니다 — AI 에이전트 플러그인, 독립형 CLI, 다국어 SDK로 바로 사용할 수 있습니다.**

Python, Node.js, Deno, Docker, Chromium이 필요하지 않습니다.

```bash
npx @priaansh-gupta/beast-search   # 즉시 실행 및 대화형 `bs install` 시작
```

**[빠른 설치](#빠른-설치-및-ai-에이전트-연결)** · **[기능](../../FEATURES.md)** · **[문서 (62개 가이드)](../../docs/README.md)** · **[벤치마크](../../BENCHMARKS.md)** · **[FAQ](../../FAQ.md)** · **[SDK](#sdk-및-패키지)** · **[보안 및 라이선스](#보안-개인정보-보호-및-라이선스)**

---

## 기능 매트릭스

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Beast Search 32카드 기능 매트릭스 (왼쪽 16, 오른쪽 16)" width="100%" />
</p>

| 핵심 웹, AI, 개발 및 디자인 | 생태계, 탐색 및 일상생활 |
| :--- | :--- |
| **웹 검색** — API 키 없이 여러 검색 엔진에서 깔끔하고 순위가 매겨진 결과 제공 | **스타트업, 투자자 및 지원금** — 신규 출시, 진행 중인 펀딩, 투자자 공시 및 비희석 지원금 추적 |
| **스텔스 가져오기** — 무거운 브라우저 메모리 없이 최신 보호 웹페이지를 깔끔하게 읽기 | **이벤트, 벤더 및 스폰서** — 행사장, 지역 벤더, 공개 커뮤니티 및 과거 이벤트 스폰서 검색 |
| **스마트 추출** — 복잡한 페이지, PDF, 문서, 시트를 선명하고 읽기 쉬운 Markdown으로 변환 | **쇼핑 및 쿠폰** — 전 세계 상품 비교, 환율 적용 가격 확인 및 실제 할인 정보 검색 |
| **사이트 크롤링 및 맵** — 몇 초 만에 전체 사이트 구조, 사이트맵 및 주요 페이지 파악 | **API 및 무료 티어** — 엄선된 공개 API 탐색 및 모든 프로젝트용 무료 스타터 스택 구성 |
| **심층 리서치** — 교차 검증된 출처와 최신 결과를 바탕으로 구조화된 인용 브리프 생성 | **커스터마이징** — 기본 설정을 건드리지 않고 나만의 피드, 디렉터리 및 환경설정 추가 |
| **배치 워크플로** — 여러 단계를 하나로 연결해 복합 리서치를 한 번에 실행 | **채용 정보** — 스마트 직무 매칭으로 검증된 기업, 실시간 피드 및 지역 채용 보드 검색 |
| **비전, OCR 및 임베딩**\* — 이미지를 읽고 AI 토큰을 절약하는 선택적 로컬 애드온 | **신원 조회** — 공개 사용자 이름, 도메인, 기술 스택 및 온라인 흔적을 한 번에 확인 |
| **스킬 검색** — 에이전트 스킬을 탐색하고 설치 전 보안 위험을 미리 스캔 | **대학 및 장학금** — 전 세계 대학, 장학금, 입학시험 및 교환 프로그램 비교 |
| **실시간 문서** — 오래된 추측 대신 최신 프레임워크, 라이브러리 및 언어 문서 조회 | **논문, 도서 및 특허** — 합법적 오픈액세스 논문, 퍼블릭 도메인 도서 및 글로벌 특허 검색 |
| **오픈 데이터셋** — 연구, 분석 및 머신러닝용 깔끔한 공개 데이터셋 검색 | **뉴스 및 트렌드** — 글로벌/로컬 뉴스, 경제 캘린더 및 떠오르는 커뮤니티 토픽 추적 |
| **패키지 및 보안** — 의존성 감사, 알려진 취약점 탐지 및 안전한 업그레이드 계획 수립 | **미디어, 음악 및 사운드** — 무료 이미지, 영상, 아이콘, 음원, 가사, 라디오 및 효과음 검색 |
| **Git 인텔리전스** — 아키텍처 맵과 변경 인사이트로 낯선 저장소를 빠르게 파악 | **Reddit 및 Discord** — 실제 토론, 불만 사항 및 활성 공개 서버 발굴 |
| **SEO, GEO 및 AEO** — 순위 격차, AI 준비도 문제, 키워드 및 접근성 개선점 도출 | **X 및 Threads** — 마이크로블로그의 공개 대화, 업데이트 및 토론 추적 |
| **디자인 시스템** — 실제 사이트의 색상, 간격 및 토큰을 즉시 활용 가능한 스펙으로 캡처 | **YouTube, IG 및 Facebook** — 영상, 자막, 스크립트 및 공개 크리에이터 프로필 검색 |
| **UI 및 테마** — 엄선된 컴포넌트 라이브러리, 테마 프리셋 및 전환 패턴 선택 | **여행, 비자 및 지도** — 공식 정부 비자 가이드 및 풍부한 지역 장소 탐색 |
| **글꼴 및 색상** — 오픈 글꼴 탐색, 유동적 타입 스케일 생성 및 접근성 팔레트 확인 | **파일 검색** — 중복 파일, 메타데이터, 위협 요소 및 과거 AI 대화를 안전하게 로컬 점검 |

*\*선택 사항인 **비전, OCR 및 임베딩** 훅은 기본적으로 꺼져 있으며, 번들된 모델 가중치가 없고 구성되지 않은 경우 깔끔하게 대체 동작합니다.*

---

## 벤치마크

아래의 모든 수치는 검증된 **`v0.3.0`** 릴리스 빌드 기준입니다. 61개 사이트 전체 내역 및 재현 가능한 명령어: [`BENCHMARKS.md`](../../BENCHMARKS.md).

| 지표 | 검증된 `v0.3.0` 결과 | 상세 |
| :--- | :--- | :--- |
| **바이너리 크기** | **`26.916 MiB`** (`28,223,488` B) | 스트립된 단일 실행 파일 (`bs 0.2.0`) |
| **웜 스타트업** | **`61.28 ms`** 중앙값 | 3회 웜 실행 (`59.64`–`90.36 ms`) |
| **실시간 검색 (30개 쿼리)** | **`29 / 30` (`96.67%`)** | 중앙값 `0.7565 s`, p95 `1.3159 s`, RSS `20.57 MiB` |
| **봇 보호 가져오기 (61개 사이트)** | **`44 / 61` (`72.13%`)** | 중앙값 `1.4579 s`, p95 `5.1848 s`, RSS `41.42 MiB` |
| **HTML 파싱 (`bs_5000`)** | **`1.0099 ms`** 평균 | Python 기준치 `37.70 ms` 대비 **`37.3×`** 빠름 |
| **MCP `discover` (2개 도구)** | **`1,022` RPC 문자** | `~235` 토큰 (전체 카탈로그 대비 **`-96.5%`**) |
| **MCP `lean` (2개 도구)** | **`1,033` RPC 문자** | `~247` 토큰 (기본 경량 모드) |
| **MCP `full --compact-schemas` (43개)** | **`13,598` 도구 JSON 문자** | `~3,400` 토큰 (전체 카탈로그 대비 `-49.6%`) |
| **MCP `full` (43개 도구)** | **`26,993` 도구 JSON 문자** | `~6,748` 토큰 (기준치) |
| **테스트 및 안전성** | **`710` 통과 / `0` 실패 / `0` 무시** | `unsafe` 블록 `0`개, 알려진 CVE `0`개 |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Beast Search v0.3.0 벤치마크 비교" width="100%" />
  </picture>
</p>

### 비교

일반적인 오픈소스 및 호스팅 워크플로와의 객관적 비교:

| 접근 방식 | Beast Search (`bs`) | 대안 워크플로 |
| :--- | :--- | :--- |
| **URL-to-Markdown 및 크롤링** | 단일 로컬 Rust 바이너리, 크레딧 과금 없음, Docker 불필요 | 호스팅 API(예: Firecrawl)는 로컬 실행 대신 관리형 클라우드 큐를 제공 |
| **에이전트 검색 및 인용 리서치** | 제로키 멀티 엔진 검색 및 4단계 인용 리서치 브리프 | API 우선 검색 도구(예: Tavily, Exa, Perplexity)는 관리형 인덱스와 LLM 합성을 제공 |
| **보호된 페이지 가져오기** | 경량 TLS 위장 및 샌드박스 JS (`41.42 MiB` 피크 RSS) | 헤드리스 브라우저(예: Crawl4AI, Playwright)는 무거운 클라이언트 앱을 위해 전체 Chromium 실행 |
| **셀프호스팅 메타 검색** | 단일 바이너리 내장 엔진 및 선택적 커스텀 SearXNG 지원 | 호스팅 SearXNG는 Docker 기반 다중 사용자 웹 UI와 플러그형 Python 서버 제공 |
| **신원 조회** | 명령 한 번으로 핸들, 도메인, 기술 스택, RDAP, CT 및 IOC 확인 | 전용 도구(예: Sherlock, Maigret, Findomain)는 단일 정찰 작업에 깊이 집중 |
| **SEO, GEO 및 AEO 감사** | 공개 신호 기반 키워드 발굴, 페이지 감사 및 접근성 점검 | 상용 제품군(예: DataForSEO, Ahrefs)은 독자적 클릭스트림과 백링크 그래프 제공 |
| **에이전트 스킬 보안** | 설치 전 정적 스캔 및 변조 감지 고정(pinning) | 엔터프라이즈 스캐너(예: Snyk Agent Scan, SkillSpector)는 정책 대시보드와 연동 |

---

## 빠른 설치 및 AI 에이전트 연결

### 1. CLI 설치

```bash
# npx로 즉시 실행(Node.js >= 18)하거나 전역 설치
npm install -g @priaansh-gupta/beast-search
bs install

# 또는 crates.io에서 설치 (Rust 1.98+)
cargo install bs-cli
bs install

# 또는 최소 읽기 전용 컨테이너 실행
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. AI 코딩 IDE 연결

`bs install`(또는 `bs install --dry-run`)을 실행하면 다른 MCP 서버를 건드리지 않고 설치된 클라이언트를 자동 구성합니다. 언제든 `bs uninstall`로 제거할 수 있습니다.

| IDE / 에이전트 | 설정 |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` 후 `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (대화형 다중 선택 TUI) |

### 3. MCP 모드 선택

```bash
bs mcp --mode lean                         # 기본값: search + fetch (2개 도구)
bs mcp --mode discover                     # 전체 43개 도구용 메타 라우터 (2개 도구, -96.5% 문자)
bs mcp --mode full --compact-schemas       # 전체 43개 도구 압축 (-49.6% 문자)
bs mcp --mode full                         # 전체 43개 도구 카탈로그
bs mcp --mode custom --tools search,fetch,research,git
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

모든 오류는 사람과 AI 에이전트 모두가 다음 시도에서 깔끔하게 복구할 수 있도록 구조화된 자가 치유 엔벨로프(`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`)를 반환합니다.

---

## 아키텍처

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Beast Search 14-crate Rust 워크스페이스 아키텍처" width="100%" />
</p>

---

## 기능 카탈로그 및 문서

모든 기능은 **[`docs/README.md`](../../docs/README.md)** (`62`개 가이드) 안에 **마케팅 개요**, **기술 레퍼런스**, **Mermaid 아키텍처 다이어그램**, 그리고 바로 복사해 쓸 수 있는 CLI/MCP 예제를 포함합니다:

| 카테고리 | 가이드 수 | 주요 워크플로 |
| :--- | :---: | :--- |
| **핵심 웹, 리서치 및 설정** | `12` | 웹 검색, 스텔스 가져오기, Markdown 추출, 사이트 크롤링 및 맵, 배치 DAG, 워크플로 레시피(`recipes/*.json`), 심층 리서치, 커스텀 오버레이, SDK |
| **개발자, 보안 및 디자인** | `11` | 실시간 문서, git 아키텍처, 패키지 감사, 스킬 보안, 신원 조회, SEO/GEO/AEO 감사, 디자인 시스템, UI, 글꼴, 색상, API 및 무료 티어 |
| **데이터, 커머스 및 탐색** | `30` | 쇼핑 및 쿠폰, 공개 프로스펙트(`prospects`), 법률 검색(`legal`), 리콜 및 식품 안전(`safety`), 행사 계산기(`events-calc`), 채용, 스타트업, 투자자, 지원금, 스폰서, 대학 및 장학금, 여행 및 비자, 논문, 도서, 특허, 데이터셋, 뉴스, 커뮤니티, 음악 및 SFX, 미디어, 지도, 소셜 플랫폼 |
| **로컬 파일, MCP 및 운영** | `9` | 읽기 전용 파일 인텔리전스, 가격·페이지 변경 감시(`watch`), AI 세션 기록, MCP 서버 모드, 에이전트 스킬, 설치 프로그램, 벤치마크, 자동 업데이트, 대화형 셸 |

---

## SDK 및 패키지

동일한 바이너리, 타입이 지정된 클라이언트, 벤더 종속성 없이 앱·에이전트·CI 파이프라인에 Beast Search를 직접 임베딩하세요:

| 생태계 | 패키지 | 적합한 용도 |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.3.0"` ([가이드](../../docs/sdk.md)) | 네이티브 타입 빌더, 훅, SSRF 안전 웹훅 또는 직접 크레이트 임베딩 |
| **Python** | [`sdk/python/`](../../sdk/python/) (`beast-search`) | AI 파이프라인, 데이터 워크플로 및 선택적 로컬 사이드카 구성 |
| **TypeScript** | [`sdk/ts/`](../../sdk/ts/) (`@priaansh-gupta/beast-search-sdk`) | Node.js 서비스, 웹 앱 및 에이전트 툴체인 (ESM 및 CJS) |
| **Go** | [`sdk/go/`](../../sdk/go/) | 로컬 `bs` CLI를 래핑하는 경량 백엔드 서비스 |
| **npm CLI** | `@priaansh-gupta/beast-search` | 자동 SHA-256 바이너리 검증을 통한 즉시 설치 (Rust 툴체인 불필요) |

---

## 보안, 개인정보 보호 및 라이선스

- **메모리 및 의존성 안전성:** 14개 워크스페이스 크레이트 전체와 `bs-cli/src/main.rs`에 `#![forbid(unsafe_code)]` 적용(`unsafe {` 블록 `0`개); `cargo-audit` 기준 **CVE `0`개** (전이적 미유지 경고 노트는 [`SECURITY.md`](../../SECURITY.md) 참조).
- **SSRF 및 DNS 고정:** 비 HTTP(S) 스킴, 자격 증명, `localhost`, 사설/루프백/링크-로컬/CGNAT/ULA IPv4 및 IPv6, NAT64, 6to4를 거부하며, 검증된 IP를 고정하고 모든 리디렉션을 재검사합니다(`MAX_REDIRECTS = 5`).
- **오프라인 QuickJS-NG 샌드박스:** `16 MiB` 힙, `256 KiB` 스택, `5s` 인터럽트; 파일시스템·네트워크·프로세스·환경 변수 접근 전면 차단.
- **스푸핑 방지 공식 비자 가드:** `bs visas`는 포털을 검증된 공식 정부 도메인으로 제한하고 오래된 하드코딩 수수료를 피합니다.
- **읽기 전용 `bs local`:** `allow_local_roots`가 명시적으로 설정되지 않으면 MCP에서 기본 차단되며, `.git`, `.ssh`, `.env*` 및 자격 증명 파일을 차단합니다.
- **선택적 소셜 전용 BYOK:** 비밀 값은 `Debug` 로그에서 마스킹되고, 설정되지 않은 `${...}` 템플릿은 익명 모드로 폴백되며, 개인 브라우저 프로필은 절대 읽거나 자동화하지 않습니다.
- **라이선스:** **[`AGPL-3.0-only`](../../LICENSE)**로 배포됩니다. `AGPL-3.0-only`를 채택할 수 없는 조직을 위해 **상용 듀얼 라이선스**가 제공됩니다([`CLA.md`](../../CLA.md) 참조). 서드파티 `CC BY 4.0` 데이터 저작자 표시는 [`NOTICE`](../../NOTICE)에 있습니다.

---

[기여 안내](../../CONTRIBUTING.md) · [행동 강령](../../CODE_OF_CONDUCT.md) · [보안 정책](../../SECURITY.md) · [접근성](../../ACCESSIBILITY.md) · [FAQ](../../FAQ.md) · [변경 로그](../../CHANGELOG.md) · [CLA](../../CLA.md) · [LLM 인덱스](../../llms.txt) · [전체 LLM 레퍼런스](../../llms-full.txt)

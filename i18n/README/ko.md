<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs): API 키 없는 Rust 웹 검색, 스텔스 페치, 딥 리서치, 쇼핑 및 쿠폰, Identity Lookup, 단일 도구 MCP 서버" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="릴리스 v0.5.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.101%2B-c74d33.svg" alt="Rust 1.101+" />
  <img src="https://img.shields.io/badge/crates-14%20pure%20safe%20Rust-1D1B1A.svg" alt="14개 순수 safe-Rust 크레이트" />
  <img src="https://img.shields.io/badge/memory-~12%20MiB%20RSS-c7964d.svg" alt="~12 MiB RSS" />
  <img src="https://img.shields.io/badge/MCP-1%20tool%20%2F%2053%20actions-c7964d.svg" alt="MCP 단일 도구 bs_run (53개 액션)" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-68%20guides-839794.svg" alt="68개 가이드" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="라이선스: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**웹 검색 하나 때문에 크레딧당 API 비용을 내거나 수 기가바이트의 헤드리스 Chrome을 띄울 필요가 없습니다.**
**단일 순수 safe-Rust 바이너리(`v0.5.0`, MSRV `1.101`)가 40개의 API 키 없는 검색·리서치·시장·인텔리전스 워크플로를 CLI, 단일 도구 MCP 서버(`bs_run`, `readOnlyHint: true`, `53`개 정식 액션), 4개 언어 SDK로 제공합니다.**

Python, Node.js, Deno, Docker, Chromium이 필요하지 않으며 필수 API 키도 없습니다. 설치 시 `bs`는 **전용 압축 로컬 런타임**(`static-embed` 온디바이스 시맨틱 인덱싱, 디스크 캐시 약 `29 MiB` / 압축 약 `3.7 MiB`, SHA-256 무결성 검증)을 구성하므로 클라우드 호출 없이 **CPU에서 100% 로컬**로 동작하고 오프라인에서도 안전하게 폴백합니다. 구조화 추출(`compact-extract`)은 신경망 추출 모델 다운로드 없이 빠른 순수 Rust 결정론적 파서(`JSON-LD`, 하이드레이션 블롭, HTML 테이블, DOM 밀도, PDF/마크업 추출기)를 실행합니다.

```bash
npx @priaansh-gupta/beast-search
```

*즉시 실행되며 대화형 `bs install` 설정을 시작합니다. Homebrew, Scoop, Cargo, Python(`uvx`), Docker 옵션은 [빠른 설치](#빠른-설치-및-ai-에이전트-연결)를 참고하세요.*

**[빠른 설치](#빠른-설치-및-ai-에이전트-연결)** · **[기능](../../FEATURES.md)** · **[문서 (68개 가이드)](../../docs/README.md)** · **[벤치마크](../../BENCHMARKS.md)** · **[FAQ](../FAQ/ko.md)** · **[SDK](#sdk-및-패키지)** · **[보안 및 라이선스](#보안-개인정보-및-라이선스)**

---

## 기능 매트릭스

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Beast Search 40카드 기능 매트릭스 (왼쪽 20개, 오른쪽 20개)" width="100%" />
</p>

| 핵심 웹, AI, 개발 및 디자인 | 생태계, 탐색 및 일상 |
| :--- | :--- |
| **Web Search**: API 키 없이 여러 검색 엔진에서 깔끔한 순위 결과 제공 | **Startups, Investors & Grants**: 신규 출시, 투자 라운드, 공시, 비희석성 보조금 추적 |
| **Stealth Fetch**: 과도한 브라우저 메모리 없이 보호된 최신 웹 페이지를 깔끔하게 읽기 | **Lead Finder**: 공개 기업 및 커뮤니티의 윤리적인 B2B/B2C 구매 신호 발굴 |
| **Smart Extract**: 복잡한 웹 페이지, PDF, 문서, 스프레드시트를 Markdown으로 변환 | **Events, Vendors & Sponsors**: 행사장, 지역 벤더, 공개 커뮤니티, 과거 스폰서 탐색 |
| **Document Index**: 임베딩 없는 섹션 트리, 상투구 점수, 깔끔한 테이블 추출 | **Shopping & Coupons**: 글로벌 상품 비교, 환율 적용 가격 및 정직한 할인 검색 |
| **Site Crawl & Map**: 사이트 전체 구조, 사이트맵, 핵심 페이지를 수초 내에 파악 | **Legal & Finance**: 7개 관할권의 공식 법령, 규정, 판례, 공개 공시 검색 |
| **Deep Research**: 교차 검증된 최신 출처 기반의 인용형 구조화 브리프 생성 | **Consumer Safety**: 26개 소스에서 글로벌 리콜, 의약품 라벨, 가격, 식품 점수 확인 |
| **Multi-Step Workflows**: 10개 `recipes/*.json` 프리셋으로 최대 32단계 DAG 실행 | **APIs, Free Tiers & Alternatives**: 선별된 공개 API와 무료 티어 조합으로 제로 코스트 스택 구성 |
| **Price & Page Watch**: 최저가, 재입고, JSONPath/CSS 변경 사항을 로컬에서 추적 | **Global Markets, Trade & Crypto**: 읽기 전용 거시/무역/시장 지표(`markets` #53, 면책 문구 필수) |
| **On-Device Intelligence**: `static-embed` CPU 시맨틱 인덱싱(약 `29 MiB` 캐시) + 결정론적 구조화 추출 | **Jobs & Hiring**: 순수 Rust ATS 파서, 멀티 보드 사양, JSON-LD, LLM 없는 패싯 & `bs jobs --analyze` |
| **Skill Search**: 에이전트 스킬을 검색하고 설치 전 위험 요소를 정적 스캔 | **Web & Identity Check**: 패시브 `bs hunter --site`(헤더, TLS, DoH DNS, 차단 목록) + 풋프린트 |
| **Live Docs**: 오래된 추측 없이 최신 프레임워크, 라이브러리, 언어 문서 조회 | **Universities & Scholarships**: 글로벌 대학, 장학금, 입학 시험, 교환 프로그램 비교 |
| **Open Datasets**: 교차 소스 재순위, HF 라이선스/미리보기, 휴리스틱 품질 검사 | **Papers, Books & Patents**: arXiv, bioRxiv, medRxiv, Crossref, BibTeX/RIS 및 출처 원장 |
| **Package Safety & Bugs**: `bs vuln`/`cve`/`sec`(NVD 2.0, KEV, EPSS, OSV, GHSA, MITRE) + SARIF 내보내기 | **News & Trends**: `quick-xml`/`feed-rs` 기반 스트리밍 RSS/Atom(`bs-social::news`), 캘린더 & 트렌드 |
| **Security Scanner**: 패시브 정적 시크릿 규칙, OWASP 링크, PR diff 게이팅 & 트리아지 스키마 | **Media, Music & Sound**: 무료 이미지, 비디오, 아이콘, 트랙, 가사, 라디오, 효과음 탐색 |
| **Git Intelligence**: `bs git --anatomy`, PageRank 맵, ADR 조언 & `estimated_tokens_saved` 영수증 | **Reddit & Discord**: 실제 토론, 사용자 불편 사항, 활성 공개 서버 발굴 |
| **SEO, GEO & AEO**: 순위 격차, AI 준비도, 키워드, 접근성 개선점 분석 | **X & Threads**: 마이크로블로그의 공개 대화, 업데이트, 토론 추적 |
| **Design Systems**: 라이브 사이트에서 색상, 간격, 토큰을 즉시 사용 가능한 사양으로 추출 | **YouTube, TikTok & IG**: Shorts/임베드/라이브 ID, `oEmbed`, 자막 & 선택적 `--media-sidecar` |
| **UI & Themes**: 엄선된 컴포넌트 라이브러리, 테마 프리셋, 전환 패턴 제공 | **Travel, Visas & Maps**: 정부 공식 비자 안내와 지역 장소 탐색 |
| **Fonts & Colors**: 오픈 폰트 탐색, 유동 타이포 스케일, 접근성 팔레트 검사 | **File Search**: `grep-searcher` 기반 안전한 로컬 파일, 중복, 메타데이터, 위협, AI 채팅 검색 |
| **Intent & Pain Points**: 감성 점수 기반 구매 의도, 불만, 비교 토론 발굴 | **Analytics & Monitoring**: `bs status --json`, `bs analytics`(`redb`), `bs hook`, 주간 카나리아 |

---

## 벤치마크 및 검증된 `v0.5.0` 사실

최종 LLVM PGO `bs 0.5.0` 벤치마크 수치는 [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json) 및 [`BENCHMARKS.md`](../../BENCHMARKS.md)에 기록되어 있습니다.

| 지표 | 검증된 `v0.5.0` 결과 | 상세 |
| :--- | :--- | :--- |
| **워크스페이스 및 툴체인** | **`14`개 순수 safe-Rust 크레이트** | MSRV **`1.101`** (Rust `1.101.0`, Edition `2024`, `trim-paths = "object"`) |
| **자동화 테스트** | **`5,099` Rust (+ `53` doc) + `71` Go/Py/TS = `5,170`** | `0` 실패, `0` 무시 |
| **보안 및 라이선스** | **`0` CVE · `cargo deny` exit `0`** | `#![forbid(unsafe_code)]`, 검증된 clone-ledger 항목 `96`개 |
| **데이터 팩 (`ruzstd`)** | **`10`개 Tier-A 팩 (`636,640 B`)** | `15 MiB` 상한 대비 **`4.05%`** |
| **MCP `bs_run` (200회 호출)** | **`0.18 ms` `p50` / `0.31 ms` `p95`** | `1`개 도구 (`53`개 액션), `11.71 MiB` RSS, `0` 오류 |
| **콜드 스타트 & 바이너리 (PGO `v0.5.0`)** | **`53.74 ms` 중앙값 (`--version`)** | `55.86 ms` `status --json`, `44.74 MiB` (`46,909,440` B), `0.10%` 1k-req 드리프트 |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Beast Search v0.5.0 벤치마크 비교" width="100%" />
  </picture>
</p>

<!-- sanitize:comparison-start -->
### 조합 시점 / 비교

주요 오픈소스 및 호스팅 워크플로와의 사실 기반 포지셔닝:

| 접근 방식 | Beast Search (`bs`) | 대안 워크플로 |
| :--- | :--- | :--- |
| **URL-to-Markdown 및 크롤링** | 단일 로컬 Rust 바이너리, 크레딧당 비용 0, Docker 불필요 | 호스팅 API(예: Firecrawl)는 로컬 실행 대신 관리형 클라우드 큐 제공 |
| **에이전트 검색 및 인용 리서치** | API 키 없는 다중 엔진 검색 및 4단계 인용 브리프 | API 우선 검색 도구(예: Tavily, Exa, Perplexity)는 관리형 인덱스와 LLM 요약 제공 |
| **보호된 페이지 페칭** | 경량 TLS 이미테이션 및 샌드박스 JS | 헤드리스 브라우저(예: Crawl4AI, Playwright)는 무거운 클라이언트 앱용 전체 Chromium 실행 |
| **셀프 호스팅 메타 검색** | 단일 바이너리 내장 엔진 + 선택적 사용자 지정 SearXNG 지원 | 셀프 호스팅 SearXNG는 Docker를 통해 다중 사용자 웹 UI와 Python 서버 제공 |
| **Identity Lookup** | 핸들, 도메인, 기술 스택, RDAP, CT, IOC 검사를 단일 명령으로 수행 | 전용 도구(예: Sherlock, Maigret, Findomain)는 단일 정찰 작업에 집중 |
| **SEO, GEO 및 AEO 감사** | 공개 신호 기반 키워드 발굴, 페이지 감사, 접근성 검사 | 상용 스위트(예: DataForSEO, Ahrefs)는 독점 클릭스트림과 백링크 그래프 제공 |
| **에이전트 스킬 보안** | 설치 전 정적 스캔 및 변조 탐지 피닝 | 엔터프라이즈 스캐너(예: Snyk Agent Scan, SkillSpector)는 정책 대시보드와 연동 |
<!-- sanitize:comparison-end -->

---

## 빠른 설치 및 AI 에이전트 연결

### 1. CLI 설치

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

**Rust 사전 빌드 바이너리 (Cargo Binstall):**

```bash
cargo binstall bs-cli
```

**Python 런처 (Rust/Node 불필요):**

```bash
uvx --from beast-search-cli bs --version
```

**Docker (읽기 전용 컨테이너):**

```bash
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. AI 코딩 IDE 연결

`bs install` (또는 `bs install --dry-run`)을 실행하면 다른 MCP 서버를 건드리지 않고 설치된 클라이언트를 구성합니다. 언제든 `bs uninstall`로 제거할 수 있습니다.

<!-- sanitize:comparison-start -->
| IDE / 에이전트 | 설정 |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` 후 `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (대화형 다중 선택 TUI) |
<!-- sanitize:comparison-end -->

### 3. 단일 도구 MCP 서버 실행 (`bs_run`)

```bash
bs mcp                                                                            # stdio: 1개 도구 (bs_run, 53개 액션)
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"  # Streamable HTTP /mcp
```

모든 오류는 구조화된 자가 복구 봉투(`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`)를 반환하여 사람과 AI 에이전트 모두 다음 시도에서 깔끔하게 복구할 수 있습니다.

---

## 아키텍처

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Beast Search 14-크레이트 순수 safe-Rust 워크스페이스 아키텍처" width="100%" />
</p>

---

## 기능 카탈로그 및 문서

모든 기능은 **[`docs/README.md`](../../docs/README.md)**(`68`개 Markdown 가이드)에 정리되어 있습니다:

| 카테고리 | 가이드 수 | 주요 워크플로 |
| :--- | :---: | :--- |
| **핵심 웹, 리서치 및 설정** | `12` | 웹 검색, 스텔스 페치, Markdown 추출, 사이트 크롤 및 맵, 배치 DAG, 워크플로 레시피(`recipes/*.json`), 딥 리서치, 커스텀 오버레이, SDK |
| **개발, 보안 및 디자인** | `11` | 실시간 문서, git 아키텍처, 패키지 감사, 스킬 보안, Identity Lookup, SEO/GEO/AEO 감사, 디자인 시스템, UI, 폰트, 색상, API 및 무료 티어 |
| **데이터, 시장, 커머스 및 탐색** | `31` | 쇼핑 및 쿠폰, Lead Finder(`prospects`), 법률 검색(`legal`), 소비자 안전(`safety`), 글로벌 시장(`markets` #53), 채용, 스타트업, 투자자, 보조금, 스폰서, 대학 및 장학금, 여행 및 비자, 논문, 도서, 특허, 데이터셋, 뉴스, 커뮤니티, 음악 및 SFX, 미디어, 지도, 소셜 플랫폼 |
| **로컬 파일, MCP, 운영 및 플랫폼** | `14` | 읽기 전용 파일 인텔, 감시, AI 세션, 단일 도구 `bs_run` MCP, 통합 스킬(`1` + `7` 참조), 설치기, 벤치마크, 자체 업데이트, 셸, [`auth`](../../docs/auth.md), [`analytics`](../../docs/analytics.md), [`hooks`](../../docs/hooks.md), [`runtime`](../../docs/runtime.md), [`monitoring`](../../docs/monitoring.md) |

---

## SDK 및 패키지

| 생태계 | 패키지 | 최적 용도 |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.5.0"` ([가이드](../../docs/sdk.md)) | 네이티브 타입 빌더, 훅, SSRF 안전 웹훅 또는 크레이트 직접 임베딩 |
| **Python** | [`beast-search`](../../sdk/python/) (`pip install beast-search`) | 타입 지원 AI 파이프라인 및 데이터 워크플로 |
| **Python CLI** | [`beast-search-cli`](../../packaging/pypi-cli/) (`uvx --from beast-search-cli bs`) | SHA-256 검증 바이너리 런처 (Rust/Node 불필요) |
| **TypeScript** | [`@priaansh-gupta/beast-search-sdk`](../../sdk/ts/) (`npm install @priaansh-gupta/beast-search-sdk`) | Node.js, 웹 앱, 에이전트 툴체인용 무의존성 ESM SDK |
| **Go** | [`github.com/priaansh-gupta/beast-search/sdk/go`](https://pkg.go.dev/github.com/priaansh-gupta/beast-search/sdk/go@v0.5.0) | 로컬 `bs` CLI를 감싸는 경량 백엔드 서비스 |
| **npm CLI** | `@priaansh-gupta/beast-search` | 자동 SHA-256 바이너리 검증이 포함된 즉시 설치 (Rust 툴체인 불필요) |

---

## 보안, 개인정보 및 라이선스

- **메모리 및 의존성 안전성:** `14`개 워크스페이스 크레이트 전체와 `bs-cli/src/main.rs`에 `#![forbid(unsafe_code)]` 적용(`unsafe {` 블록 `0`개); `cargo audit` **`0` 취약점**, `cargo deny` exit `0` ([`SECURITY.md`](../../SECURITY.md) 참조).
- **Fail-Closed 기본값:** 모든 로컬 경로 MCP 액션에서 `allow_local_roots = []` 및 도구별 `batch` taint 차단 적용; `bs auth` OS 키링도 fail-closed(명시적 `--accept-tos --allow-plaintext-auth-file` 지정 시에만 예외).
- **SSRF 및 DNS 피닝:** 비 HTTP(S) 스킴, 자격 증명, `localhost`, 사설/루프백/링크로컬/CGNAT/ULA IPv4·IPv6, NAT64, 6to4 차단; 검증된 IP 고정 및 모든 리다이렉트 재검사(`MAX_REDIRECTS = 5`).
- **오프라인 QuickJS-NG 샌드박스:** 힙 `16 MiB`, 스택 `256 KiB`, 인터럽트 `5s`; 파일 시스템, 네트워크, 프로세스, 환경 변수 접근 불가.
- **공식 비자 위조 방지 가드:** `bs visas`는 검증된 정부 공식 도메인만 허용하며 오래된 하드코딩 수수료를 피합니다.
- **라이선스:** **[`AGPL-3.0-only`](../../LICENSE)**로 배포됩니다. `AGPL-3.0-only`를 채택할 수 없는 조직을 위해 **상업용 이중 라이선스**도 제공합니다([`CLA.md`](../../CLA.md) 참조).

---

[기여](../../CONTRIBUTING.md) · [행동 강령](../../CODE_OF_CONDUCT.md) · [거버넌스](../../GOVERNANCE.md) · [메인테이너](../../MAINTAINERS.md) · [보안 정책](../../SECURITY.md) · [접근성](../../ACCESSIBILITY.md) · [업그레이드](../../UPGRADING.md) · [FAQ](../FAQ/ko.md) · [변경 로그](../../CHANGELOG.md) · [CLA](../../CLA.md) · [LLM 인덱스](../../llms.txt) · [전체 LLM 참조](../../llms-full.txt)

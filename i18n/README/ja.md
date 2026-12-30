<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs)：APIキー不要のRust製Web検索・ステルス取得・ディープリサーチ・ショッピング＆クーポン・Identity Lookup・単一ツールMCPサーバー" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="リリース v0.5.1" /></a>
  <img src="https://img.shields.io/badge/rust-1.101%2B-c74d33.svg" alt="Rust 1.101+" />
  <img src="https://img.shields.io/badge/crates-14%20pure%20safe%20Rust-1D1B1A.svg" alt="14 純粋 safe-Rust クレート" />
  <img src="https://img.shields.io/badge/memory-~12%20MiB%20RSS-c7964d.svg" alt="~12 MiB RSS" />
  <img src="https://img.shields.io/badge/MCP-1%20tool%20%2F%2053%20actions-c7964d.svg" alt="MCP 単一ツール bs_run (53 アクション)" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-68%20guides-839794.svg" alt="68 ガイド" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="ライセンス: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Web検索のためだけにAPIの従量課金を払い続けたり、数GBのヘッドレスChromeを起動したりするのはもう終わりにしましょう。**
**単一の純粋 safe-Rust バイナリ（`v0.5.1`、MSRV `1.101`）が、40のAPIキー不要な検索・リサーチ・マーケット・インテリジェンス・ワークフローを CLI・単一ツールMCPサーバー（`bs_run`、`readOnlyHint: true`、`53` 正規アクション）・4言語SDKとして提供します。**

Python・Node.js・Deno・Docker・Chromium は不要、必須のAPIキーはゼロです。インストール時に **カスタムパックされたローカルランタイム**（`static-embed` オンデバイス意味検索インデックス、ディスクキャッシュ約 `29 MiB` / パック約 `3.7 MiB`、SHA-256 整合性検証済み）をセットアップし、クラウド通信ゼロかつオフライン時にも滑らかにフォールバックしながら **CPU上で100%ローカル実行** します。構造化抽出（`compact-extract`）は、ニューラル抽出モデルのダウンロードなしで高速な純粋Rust決定論的パーサー（`JSON-LD`、ハイドレーションJSON、HTMLテーブル、DOM密度、PDF/マークアップ抽出）を実行します。

```bash
npx @priaansh-gupta/beast-search
```

*すぐに実行でき、対話型の `bs install` セットアップを起動します。Homebrew、Scoop、Cargo、Python（`uvx`）、Docker の手順は[クイックインストール](#クイックインストールaiエージェント接続)をご覧ください。*

**[クイックインストール](#クイックインストールaiエージェント接続)** · **[機能](../../FEATURES.md)** · **[ドキュメント（68ガイド）](../../docs/README.md)** · **[ベンチマーク](../../BENCHMARKS.md)** · **[FAQ](../FAQ/ja.md)** · **[SDK](#sdkパッケージ)** · **[セキュリティ＆ライセンス](#セキュリティプライバシーライセンス)**

---

## 機能マトリクス

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Beast Search 40カード機能マトリクス（左20、右20）" width="100%" />
</p>

| コアWeb・AI・開発・デザイン | エコシステム・探索・暮らし |
| :--- | :--- |
| **Web Search**：APIキー不要で複数検索エンジンからクリーンな順位付き結果を取得 | **Startups, Investors & Grants**：新規ローンチ・資金調達・投資家開示・補助金情報を追跡 |
| **Stealth Fetch**：モダンな保護付きWebページを低メモリでクリーンに取得 | **Lead Finder**：公開企業・コミュニティのB2B/B2C購買シグナルを倫理的に抽出 |
| **Smart Extract**：複雑なWebページ、PDF、文書、表計算をMarkdownに変換 | **Events, Vendors & Sponsors**：会場、地域ベンダー、公開コミュニティ、過去スポンサーを検索 |
| **Document Index**：埋め込み不要のセクション木、定型文スコア、クリーンな表抽出 | **Shopping & Coupons**：世界中の商品を比較し、通貨換算価格と誠実な割引を探索 |
| **Site Crawl & Map**：サイト全体の構造、サイトマップ、主要ページを数秒で把握 | **Legal & Finance**：7法域の法令、規制、判例、公開ファイリングを検索 |
| **Deep Research**：裏付けのある最新ソースから引用付きの構造化ブリーフを生成 | **Consumer Safety**：26ソースからリコール、医薬品ラベル、価格、食品スコアを確認 |
| **Multi-Step Workflows**：10種の `recipes/*.json` プリセットで最大32ステップのDAGを実行 | **APIs, Free Tiers & Alternatives**：公開APIと無料枠を組み合わせてゼロコスト構成を作成 |
| **Price & Page Watch**：最安値、再入荷、JSONPath/CSS差分をローカルで監視 | **Global Markets, Trade & Crypto**：読み取り専用の市場・貿易・マクロ指標（`markets` #53、免責表示必須） |
| **On-Device Intelligence**：`static-embed` CPU意味検索インデックス（約`29 MiB`キャッシュ）+ 決定論的構造化抽出 | **Jobs & Hiring**：純粋Rust ATSパーサー、複数ボード対応、JSON-LD、LLM不要ファセット & `bs jobs --analyze` |
| **Skill Search**：エージェント用スキルを検索し、導入前にリスクを静的検査 | **Web & Identity Check**：パッシブな `bs hunter --site`（ヘッダー/TLS/DoH DNS/ブロックリスト）+ 足跡調査 |
| **Live Docs**：フレームワークやライブラリの最新ドキュメントを直接取得 | **Universities & Scholarships**：世界の大学、奨学金、入試、交換留学を比較 |
| **Open Datasets**：クロスソース再ランキング、HFライセンス/プレビュー、品質ヒューリスティック | **Papers, Books & Patents**：arXiv、bioRxiv、medRxiv、Crossref、BibTeX/RIS & 来歴台帳 |
| **Package Safety & Bugs**：`bs vuln`/`cve`/`sec`（NVD 2.0、KEV、EPSS、OSV、GHSA、MITRE）+ SARIF出力 | **News & Trends**：`quick-xml`/`feed-rs` によるRSS/Atom配信（`bs-social::news`）、カレンダー＆トレンド |
| **Security Scanner**：パッシブ静的シークレット検査、OWASPリンク、PR差分ゲート & トリアージ | **Media, Music & Sound**：無料の画像、動画、アイコン、楽曲、歌詞、ラジオ、効果音を探索 |
| **Git Intelligence**：`bs git --anatomy`、PageRankマップ、ADR助言、`estimated_tokens_saved` 記録 | **Reddit & Discord**：実ユーザーの議論、課題、活発な公開サーバーを発見 |
| **SEO, GEO & AEO**：順位ギャップ、AI対応度、キーワード、アクセシビリティ改善点を検出 | **X & Threads**：マイクロブログ上の公開会話・更新・議論を追跡 |
| **Design Systems**：公開サイトから配色・余白・トークンを抽出して仕様化 | **YouTube, TikTok & IG**：Shorts/埋め込み/ライブID、`oEmbed`、字幕 & 任意 `--media-sidecar` |
| **UI & Themes**：厳選コンポーネント、テーマプリセット、コンバージョンパターンを提供 | **Travel, Visas & Maps**：政府公式ビザ案内と地域のスポット検索 |
| **Fonts & Colors**：オープンフォント、可変タイポスケール、アクセシブルな配色を確認 | **File Search**：`grep-searcher` による安全なローカル検索、重複、メタデータ、脅威、AIログ |
| **Intent & Pain Points**：購買意図、不満、比較議論を感情スコア付きで抽出 | **Analytics & Monitoring**：`bs status --json`、`bs analytics`（`redb`）、`bs hook`、週次カナリア監視 |

---

## ベンチマークと検証済み `v0.5.0` データ

LLVM PGO 最終版 `bs 0.5.0` のベンチマーク結果は [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json) と [`BENCHMARKS.md`](../../BENCHMARKS.md) に記録されています。

| 指標 | 検証済み `v0.5.0` 結果 | 詳細 |
| :--- | :--- | :--- |
| **ワークスペース & ツールチェーン** | **`14` 純粋 safe-Rust クレート** | MSRV **`1.101`**（Rust `1.101.0`、Edition `2024`、`trim-paths = "object"`） |
| **自動テスト** | **`6,414` Rust (+ `53` doc) + `75` Go/Py/TS = `6,489`** | `0` 失敗、`0` スキップ |
| **セキュリティ & ライセンス** | **`0` CVE · `cargo deny` exit `0`** | `#![forbid(unsafe_code)]`、`96` 件の検証済み clone-ledger |
| **データパック (`ruzstd`)** | **`10` Tier-A パック（`636,640 B`）** | `15 MiB` 上限比 **`4.05%`** |
| **MCP `bs_run`（200回呼出）** | **`0.18 ms` `p50` / `0.31 ms` `p95`** | `1` ツール（`53` アクション）、`11.71 MiB` RSS、`0` エラー |
| **コールドスタート & バイナリ（PGO `v0.5.0`）** | **`53.74 ms` 中央値（`--version`）** | `55.86 ms` `status --json`、`44.74 MiB`（`46,909,440` B）、1k req ドリフト `0.10%` |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Beast Search v0.5.0 ベンチマーク比較" width="100%" />
  </picture>
</p>

<!-- sanitize:comparison-start -->
### 使い分け・比較

代表的なオープンソースおよびホスト型ワークフローとの事実ベース比較：

| アプローチ | Beast Search (`bs`) | 代替ワークフロー |
| :--- | :--- | :--- |
| **URL→Markdown & クロール** | 単一ローカルRustバイナリ、従量課金ゼロ、Docker不要 | ホスト型API（例: Firecrawl）はローカル実行の代わりに管理型クラウドキューを提供 |
| **エージェント検索 & 引用リサーチ** | APIキー不要の複数エンジン検索と4段階引用ブリーフ | API型検索（例: Tavily、Exa、Perplexity）は管理インデックスとLLM要約を提供 |
| **保護ページ取得** | 軽量TLS偽装とサンドボックス化JS | ヘッドレスブラウザ（例: Crawl4AI、Playwright）は重いクライアントアプリ向けにChromiumを実行 |
| **セルフホスト型メタ検索** | 単一バイナリ内蔵エンジン＋任意SearXNG連携 | セルフホストSearXNGはDocker経由でマルチユーザーWeb UIとPythonサーバーを提供 |
| **Identity Lookup** | ハンドル、ドメイン、技術スタック、RDAP、CT、IOCを単一コマンドで検査 | 専用ツール（例: Sherlock、Maigret、Findomain）は単一の偵察タスクに特化 |
| **SEO / GEO / AEO 監査** | 公開シグナルのキーワード発見、ページ監査、アクセシビリティ検査 | 商用スイート（例: DataForSEO、Ahrefs）は独自クリックストリームと被リンクグラフを提供 |
| **エージェントスキル検査** | 導入前の静的スキャンと改ざん検知ピン留め | エンタープライズ検査（例: Snyk Agent Scan、SkillSpector）はポリシーダッシュボードと連携 |
<!-- sanitize:comparison-end -->

---

## クイックインストール＆AIエージェント接続

### 1. CLIをインストール

**npm（Node.js ≥ 18）:**

```bash
npm install -g @priaansh-gupta/beast-search && bs install
```

**macOS / Linux（Homebrew）:**

```bash
brew install priaansh-gupta/search/beast-search
```

**Windows（Scoop）:**

```bash
scoop bucket add search https://github.com/priaansh-gupta/search-scoop && scoop install beast-search
```

**Rust ビルド済みバイナリ（Cargo Binstall）:**

```bash
cargo binstall bs-cli
```

**Python ランチャー（Rust/Node不要）:**

```bash
uvx --from beast-search-cli bs --version
```

**Docker（読み取り専用コンテナ）:**

```bash
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. AIコーディングIDEを接続

`bs install`（または `bs install --dry-run`）を実行すると、他のMCPサーバーに影響を与えずに既存クライアントを設定します。削除はいつでも `bs uninstall` で行えます。

<!-- sanitize:comparison-start -->
| IDE / エージェント | セットアップ |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` の後に `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install`（対話型マルチ選択TUI） |
<!-- sanitize:comparison-end -->

### 3. 単一ツールMCPサーバー（`bs_run`）を起動

```bash
bs mcp                                                                            # stdio: 1ツール (bs_run, 53アクション)
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"  # Streamable HTTP /mcp
```

すべてのエラーは自己修復エンベロープ（`code`、`message`、`retryable`、`did_you_mean`、`retry_example`、`hint`）を返すため、人間もAIエージェントも次の試行で確実に復旧できます。

---

## アーキテクチャ

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Beast Search 14クレート純粋 safe-Rust ワークスペースアーキテクチャ" width="100%" />
</p>

---

## 機能カタログ＆ドキュメント

すべての機能に **[`docs/README.md`](../../docs/README.md)**（`68` 件のMarkdownガイド）が用意されています：

| カテゴリ | ガイド数 | 主なワークフロー |
| :--- | :---: | :--- |
| **コアWeb・リサーチ・設定** | `12` | Web検索、ステルス取得、Markdown抽出、サイトクロール＆マップ、バッチDAG、レシピ（`recipes/*.json`）、ディープリサーチ、カスタムオーバーレイ、SDK |
| **開発・セキュリティ・デザイン** | `11` | ライブドキュメント、Git構造解析、パッケージ監査、スキル検査、Identity Lookup、SEO/GEO/AEO監査、デザインシステム、UI、フォント、カラー、API＆無料枠 |
| **データ・市場・コマース・探索** | `31` | ショッピング＆クーポン、Lead Finder（`prospects`）、法務検索（`legal`）、消費者安全（`safety`）、グローバル市場（`markets` #53）、求人、スタートアップ、投資家、補助金、スポンサー、大学＆奨学金、旅行＆ビザ、論文、書籍、特許、データセット、ニュース、コミュニティ、音楽＆SFX、メディア、地図、SNS |
| **ローカル・MCP・運用・基盤** | `14` | 読み取り専用ファイル解析、監視、AIセッション、単一ツール `bs_run` MCP、統合スキル（`1` + `7` 参照）、インストーラー、ベンチマーク、自己更新、シェル、[`auth`](../../docs/auth.md)、[`analytics`](../../docs/analytics.md)、[`hooks`](../../docs/hooks.md)、[`runtime`](../../docs/runtime.md)、[`monitoring`](../../docs/monitoring.md) |

---

## SDK＆パッケージ

| エコシステム | パッケージ | 最適な用途 |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.5.1"`（[ガイド](../../docs/sdk.md)） | ネイティブ型付きビルダー、フック、SSRF安全Webhook、クレート直接組込み |
| **Python** | [`beast-search`](../../sdk/python/)（`pip install beast-search`） | 型付きAIパイプラインとデータワークフロー |
| **Python CLI** | [`beast-search-cli`](../../packaging/pypi-cli/)（`uvx --from beast-search-cli bs`） | SHA-256検証済みバイナリランチャー（Rust/Node不要） |
| **TypeScript** | [`@priaansh-gupta/beast-search-sdk`](../../sdk/ts/)（`npm install @priaansh-gupta/beast-search-sdk`） | Node.js・Webアプリ・エージェント向けの依存ゼロESM SDK |
| **Go** | [`github.com/priaansh-gupta/beast-search/sdk/go`](https://pkg.go.dev/github.com/priaansh-gupta/beast-search/sdk/go@v0.5.1) | ローカル `bs` CLI をラップする軽量バックエンドサービス |
| **npm CLI** | `@priaansh-gupta/beast-search` | SHA-256自動検証付きの即時インストール（Rust環境不要） |

---

## セキュリティ・プライバシー・ライセンス

- **メモリ＆依存関係安全性：** 全 `14` ワークスペースクレートおよび `bs-cli/src/main.rs` で `#![forbid(unsafe_code)]`（`unsafe {` ブロック `0`）、`cargo audit` **`0` 脆弱性**、`cargo deny` exit `0`（[`SECURITY.md`](../../SECURITY.md) 参照）。
- **フェイルクローズ既定値：** すべてのローカルパスMCPアクションで `allow_local_roots = []` とツール単位の `batch` taint ブロックを適用。`bs auth` のOSキーリングもフェイルクローズ（明示的な `--accept-tos --allow-plaintext-auth-file` 指定がない限り `KEYRING_UNAVAILABLE`）。
- **SSRF & DNSピニング：** 非HTTP(S)スキーム、認証情報、`localhost`、プライベート/ループバック/リンクローカル/CGNAT/ULA IPv4・IPv6、NAT64、6to4 を拒否し、検証済みIPをピン留めして全リダイレクトを再検証（`MAX_REDIRECTS = 5`）。
- **オフライン QuickJS-NG サンドボックス：** ヒープ `16 MiB`、スタック `256 KiB`、割込み `5s`。ファイルシステム・ネットワーク・プロセス・環境変数へのアクセスはゼロ。
- **公式ビザ偽装防止ガード：** `bs visas` は検証済みの政府公式ドメインのみを対象とし、古い固定料金を排除。
- **ライセンス：** **[`AGPL-3.0-only`](../../LICENSE)** で公開されています。`AGPL-3.0-only` を採用できない組織向けに **商用デュアルライセンス** も用意しています（[`CLA.md`](../../CLA.md) 参照）。

---

[コントリビュート](../../CONTRIBUTING.md) · [行動規範](../../CODE_OF_CONDUCT.md) · [ガバナンス](../../GOVERNANCE.md) · [メンテナー](../../MAINTAINERS.md) · [セキュリティポリシー](../../SECURITY.md) · [アクセシビリティ](../../ACCESSIBILITY.md) · [アップグレード](../../UPGRADING.md) · [FAQ](../FAQ/ja.md) · [変更履歴](../../CHANGELOG.md) · [CLA](../../CLA.md) · [LLMインデックス](../../llms.txt) · [LLM完全リファレンス](../../llms-full.txt)

<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs) — APIキー不要のRust製Web検索・ステルス取得・ディープリサーチ・ショッピング＆クーポン・Identity Lookup・MCPサーバー" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="リリース v0.3.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/binary-26.92%20MiB-1D1B1A.svg" alt="バイナリ 26.92 MiB" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="unsafe ブロック 0" />
  <img src="https://img.shields.io/badge/MCP-43%20tools-c7964d.svg" alt="MCP 43 ツール" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-62%20guides-839794.svg" alt="62 ガイド" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="ライセンス: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Web検索のためだけにAPIの従量課金を払い続けたり、数GBのヘッドレスChromeを起動したりするのはもう終わりにしましょう。**
**わずか26.92 MiBのRust単一バイナリで、32種類以上のAPIキー不要ワークフロー（検索・リサーチ・ショッピング・インテリジェンス）を提供。AIエージェントプラグイン、スタンドアロンCLI、多言語SDKとしてすぐに使えます。**

Python・Node.js・Deno・Docker・Chromiumは不要です。

```bash
npx @priaansh-gupta/beast-search   # すぐに実行し、対話型の `bs install` を起動
```

**[クイックインストール](#クイックインストールとaiエージェント連携)** · **[機能一覧](../../FEATURES.md)** · **[ドキュメント（62ガイド）](../../docs/README.md)** · **[ベンチマーク](../../BENCHMARKS.md)** · **[FAQ](../faq/ja.md)** · **[SDK](#sdkパッケージ)** · **[セキュリティとライセンス](#セキュリティプライバシーライセンス)**

---

## 機能マトリクス

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Beast Search 32カード機能マトリクス（左16、右16）" width="100%" />
</p>

| コアWeb・AI・開発・デザイン | エコシステム・発見・日常 |
| :--- | :--- |
| **Web検索** — APIキー不要で複数検索エンジンからクリーンで順位付けされた結果を取得 | **スタートアップ・投資家・助成金** — 新規ローンチ、資金調達、投資家届出、非希薄化型助成金を追跡 |
| **ステルス取得** — ブラウザのメモリ消費なしに最新の保護されたWebページをクリーンに閲覧 | **イベント・ベンダー・スポンサー** — 会場、ローカルベンダー、公開コミュニティ、過去スポンサーを発見 |
| **スマート抽出** — 煩雑なページやPDF、文書、表計算を簡潔で読みやすいMarkdownへ変換 | **ショッピング＆クーポン** — 世界中の商品を比較し、通貨換算価格や信頼できるお得情報を確認 |
| **クロール＆サイトマップ** — サイト全体の構造、sitemap、主要ページを数秒で把握 | **API＆無料枠** — 厳選された公開APIを探し、無料で始められるスターター構成を構築 |
| **ディープリサーチ** — 複数ソースの裏付けと最新結果に基づく構造化・引用付きブリーフを生成 | **カスタマイズ** — 組み込みのデフォルトを壊さず独自のフィードやディレクトリを追加 |
| **バッチワークフロー** — 数十ステップを連結し、複数パートの調査を一度に実行 | **求人検索** — 認証済み企業、ライブフィード、地域求人ボードから適合度の高い職種を検索 |
| **Vision・OCR・Embedding**\* — 画像を読み取りAIトークンを節約する任意のローカル拡張 | **Identity Lookup** — 公開ユーザー名、ドメイン、技術スタック、オンライン上の足跡を一括調査 |
| **スキル検索** — エージェントスキルを発見し、導入前にリスクを静的スキャン | **大学＆奨学金** — 世界の大学、奨学金、入試、交換留学プログラムを比較 |
| **ライブドキュメント** — 古い推測に頼らず、最新のフレームワーク・ライブラリ・言語公式ドキュメントを取得 | **論文・書籍・特許** — 合法なオープンアクセス論文、パブリックドメイン書籍、国際特許を検索 |
| **オープンデータセット** — 研究・分析・機械学習向けのクリーンな公開データセットを発見 | **ニュース＆トレンド** — 国内外ニュース、経済指標カレンダー、注目トピックを追跡 |
| **パッケージ＆セキュリティ** — 依存関係を監査し、既知の脆弱性を特定して安全な更新計画を立案 | **メディア・音楽・効果音** — 無料の画像・動画・アイコン・楽曲・歌詞・ラジオ・効果音を検索 |
| **Gitインテリジェンス** — アーキテクチャマップと変更分析で未知のリポジトリを即座に理解 | **Reddit＆Discord** — 実際の議論、課題、アクティブな公開サーバーを発見 |
| **SEO・GEO・AEO** — 検索順位の課題、AI対応状況、キーワード、アクセシビリティ改善点を検出 | **X＆Threads** — マイクロブログ上の公開会話・最新情報・議論を追跡 |
| **デザインシステム** — 実サイトから色・余白・トークンを抽出し、すぐ使える仕様書へ変換 | **YouTube・IG・Facebook** — 動画・字幕・文字起こし・公開クリエイタープロフィールを検索 |
| **UI＆テーマ** — 厳選されたUIライブラリ、テーマプリセット、コンバージョンパターンを選択 | **旅行・ビザ・地図** — 政府公式ビザガイドと充実したローカルスポット検索 |
| **フォント＆カラー** — オープンフォント探索、流体タイポグラフィスケール生成、アクセシビリティ検証 | **ファイル検索** — 重複・メタデータ・脅威・過去AIチャットをローカルで安全に読み取り専用検査 |

*\*任意の **Vision・OCR・Embedding** フックはデフォルトで無効化されており、モデル重みは同梱されません。未設定時も安全にフォールバックします。*

---

## ベンチマーク

以下の数値はすべて検証済みの **`v0.3.0`** リリースビルドによるものです。全61サイトの内訳と再現コマンドは [`BENCHMARKS.md`](../../BENCHMARKS.md) をご覧ください。

| 指標 | 検証済み `v0.3.0` 結果 | 詳細 |
| :--- | :--- | :--- |
| **バイナリサイズ** | **`26.916 MiB`** (`28,223,488` B) | stripped単一実行ファイル (`bs 0.2.0`) |
| **ウォームスタート** | **`61.28 ms`** 中央値 | 3回計測 (`59.64`–`90.36 ms`) |
| **ライブ検索（30クエリ）** | **`29 / 30` (`96.67%`)** | 中央値 `0.7565 s`、p95 `1.3159 s`、`20.57 MiB` RSS |
| **Bot保護サイト取得（61サイト）** | **`44 / 61` (`72.13%`)** | 中央値 `1.4579 s`、p95 `5.1848 s`、`41.42 MiB` RSS |
| **HTMLパース（`bs_5000`）** | **`1.0099 ms`** 平均 | Pythonベースライン (`37.70 ms`) 比 **`37.3×`** 高速 |
| **MCP `discover`（2ツール）** | **`1,022` RPC文字** | `~235` トークン（フル比 **`-96.5%`**） |
| **MCP `lean`（2ツール）** | **`1,033` RPC文字** | `~247` トークン（軽量デフォルト） |
| **MCP `full --compact-schemas`（43）** | **`13,598` JSON文字** | `~3,400` トークン（フル比 `-49.6%`） |
| **MCP `full`（43ツール）** | **`26,993` JSON文字** | `~6,748` トークン（ベースライン） |
| **テストと安全性** | **`710` 成功 / `0` 失敗 / `0` 無視** | `unsafe` ブロック `0`、既知CVE `0` |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Beast Search v0.3.0 ベンチマーク比較" width="100%" />
  </picture>
</p>

### 他のアプローチとの比較

代表的なオープンソース／マネージドサービスとの客観的な比較です：

| アプローチ | Beast Search (`bs`) | 代替ワークフロー |
| :--- | :--- | :--- |
| **URLからMarkdown変換・クロール** | ローカル単一Rustバイナリ、従量課金ゼロ、Docker不要 | ホスト型API（例: Firecrawl）はクラウド管理キューと引き換えに課金制 |
| **エージェント検索・引用付きリサーチ** | APIキー不要のマルチエンジン検索と4段階の引用付き要約 | API型検索（例: Tavily, Exa, Perplexity）は管理インデックスとLLM合成を提供 |
| **保護ページ取得** | 軽量TLS偽装とサンドボックスJS（`41.42 MiB` Peak RSS） | ヘッドレスブラウザ（例: Crawl4AI, Playwright）は重いSPA向けにChromium全体を起動 |
| **セルフホスト型メタ検索** | 単一バイナリに内蔵エンジン搭載＋任意のSearXNG連携 | セルフホストSearXNGはDocker経由のマルチユーザーWeb UIとPythonサーバーを提供 |
| **Identity Lookup** | ハンドル・ドメイン・技術スタック・RDAP・CT・IOCを1コマンドで実行 | 専用ツール（例: Sherlock, Maigret, Findomain）は単一の偵察タスクに特化 |
| **SEO・GEO・AEO監査** | 公開シグナルに基づくキーワード発見・ページ監査・アクセシビリティ検査 | 商用スイート（例: DataForSEO, Ahrefs）は独自のクリックストリームや被リンクDBを提供 |
| **エージェントスキル安全性** | 導入前の静的スキャンと改ざん検知ピン留め | エンタープライズ向けスキャナ（例: Snyk Agent Scan, SkillSpector）はポリシー画面と連携 |

---

## クイックインストールとAIエージェント連携

### 1. CLIをインストール

```bash
# npx で今すぐ実行 (Node.js >= 18) またはグローバルインストール
npm install -g @priaansh-gupta/beast-search
bs install

# crates.io からインストール (Rust 1.98+)
cargo install bs-cli
bs install

# 最小構成の読み取り専用コンテナで実行
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. AIコーディングIDEに接続

`bs install`（または `bs install --dry-run`）を実行すると、既存の他MCPサーバーに触れずに検出済みクライアントを設定します。削除はいつでも `bs uninstall` で行えます。

| IDE / エージェント | セットアップ |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` の後に `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install`（対話型マルチセレクトTUI） |

### 3. MCPモードを選択

```bash
bs mcp --mode lean                         # デフォルト: search + fetch (2ツール)
bs mcp --mode discover                     # 全43ツールのメタルーター (2ツール、文字数 -96.5%)
bs mcp --mode full --compact-schemas       # 全43ツールの圧縮スキーマ (文字数 -49.6%)
bs mcp --mode full                         # 全43ツールカタログ
bs mcp --mode custom --tools search,fetch,research,git
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

すべてのエラーは構造化された自己修復エンベロープ（`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`）を返すため、人間もAIエージェントも次の試行でスムーズに復旧できます。

---

## アーキテクチャ

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Beast Search 14クレート構成のRustワークスペースアーキテクチャ" width="100%" />
</p>

---

## 機能カタログ＆ドキュメント

すべての機能に**概要**、**技術リファレンス**、**Mermaidアーキテクチャ図**、コピペ可能なCLI/MCP例が **[`docs/README.md`](../../docs/README.md)**（`62` ガイド）に揃っています：

| カテゴリ | ガイド数 | 主なワークフロー |
| :--- | :---: | :--- |
| **コアWeb・リサーチ・設定** | `12` | Web検索、ステルス取得、Markdown抽出、クロール＆マップ、バッチDAG、ワークフローレシピ（`recipes/*.json`）、ディープリサーチ、カスタムオーバーレイ、SDK |
| **開発・セキュリティ・デザイン** | `11` | ライブドキュメント、Gitアーキテクチャ、パッケージ監査、スキル安全性、Identity Lookup、SEO/GEO/AEO監査、デザインシステム、UI、フォント、カラー、API＆無料枠 |
| **データ・コマース・発見** | `30` | ショッピング＆クーポン、公開プロスペクト（`prospects`）、法律検索（`legal`）、リコール＆食品安全（`safety`）、イベント計算（`events-calc`）、求人、スタートアップ、投資家、助成金、スポンサー、大学＆奨学金、旅行＆ビザ、論文・書籍・特許、データセット、ニュース、コミュニティ、音楽＆SFX、メディア、地図、SNS |
| **ローカルファイル・MCP・運用** | `9` | 読み取り専用ファイル検査、価格・ページ差分監視（`watch`）、AIセッション履歴、MCPサーバーモード、エージェントスキル、インストーラー、ベンチマーク、セルフアップデート、対話シェル |

---

## SDK・パッケージ

アプリ・エージェント・CIパイプラインへ直接組み込み可能。同じバイナリ、型付きクライアント、ベンダーロックインなし：

| エコシステム | パッケージ | 向いている用途 |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.3.0"` ([ガイド](../../docs/sdk.md)) | ネイティブ型付きビルダー、フック、SSRF安全Webhook、クレート直接埋め込み |
| **Python** | [`sdk/python/`](../../sdk/python/) (`beast-search`) | AIパイプライン、データ処理、任意のローカルサイドカー設定 |
| **TypeScript** | [`sdk/ts/`](../../sdk/ts/) (`@priaansh-gupta/beast-search-sdk`) | Node.jsサービス、Webアプリ、エージェントツールチェーン（ESM & CJS） |
| **Go** | [`sdk/go/`](../../sdk/go/) | ローカル `bs` CLI をラップする軽量バックエンドサービス |
| **npm CLI** | `@priaansh-gupta/beast-search` | SHA-256自動検証付き即時インストール（Rustツールチェーン不要） |

---

## セキュリティ・プライバシー・ライセンス

- **メモリ＆依存関係の安全性:** 全14ワークスペースクレートと `bs-cli/src/main.rs` で `#![forbid(unsafe_code)]` を強制（`unsafe {` ブロック `0`）。`cargo-audit` によるCVE報告は **`0`** 件です（推移的警告の補足は [`SECURITY.md`](../../SECURITY.md) を参照）。
- **SSRF対策＆DNSピンニング:** 非HTTP(S)スキーム、埋め込み認証情報、`localhost`、プライベート/ループバック/リンクローカル/CGNAT/ULA IPv4・IPv6、NAT64、6to4を拒否。検証済みIPをピン留めし、全リダイレクトを再検証します（`MAX_REDIRECTS = 5`）。
- **オフラインQuickJS-NGサンドボックス:** ヒープ `16 MiB`、スタック `256 KiB`、`5s` 割り込み上限。ファイルシステム・ネットワーク・プロセス・環境変数へのアクセスは一切ありません。
- **なりすまし防止の公式ビザガード:** `bs visas` は検証済みの政府公式ドメインのみに限定し、古い固定手数料データの表示を避けます。
- **読み取り専用 `bs local`:** `allow_local_roots` を明示設定しない限りMCPではフェイルクローズ。`.git`、`.ssh`、`.env*`、認証情報ファイルをブロックします。
- **任意のSNS向けBYOK:** シークレットは `Debug` ログでマスクされ、未設定の `${...}` テンプレートは匿名モードへフォールバック。個人ブラウザプロファイルは一切読み取り・操作しません。
- **ライセンス:** **[`AGPL-3.0-only`](../../LICENSE)** で公開されています。`AGPL-3.0-only` を採用できない組織向けに**商用デュアルライセンス**も用意されています（[`CLA.md`](../../CLA.md) 参照）。サードパーティの `CC BY 4.0` データ帰属は [`NOTICE`](../../NOTICE) に記載しています。

---

[コントリビュート](../../CONTRIBUTING.md) · [行動規範](../../CODE_OF_CONDUCT.md) · [セキュリティポリシー](../../SECURITY.md) · [アクセシビリティ](../../ACCESSIBILITY.md) · [FAQ](../faq/ja.md) · [変更履歴](../../CHANGELOG.md) · [CLA](../../CLA.md) · [LLMインデックス](../../llms.txt) · [LLM完全リファレンス](../../llms-full.txt)

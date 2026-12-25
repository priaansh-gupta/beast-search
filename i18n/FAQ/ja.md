# Beast Search (`bs`) よくある質問（FAQ）

Beast Search (`bs`) `v0.4.0` を利用する開発者・チーム・AIエージェント向けの簡潔なリファレンスです。

[README.md](../README/ja.md) に戻る · [ドキュメント一覧](../../docs/README.md) · [機能一覧](../../FEATURES.md) · [ベンチマーク](../../BENCHMARKS.md) · [インストール](../../INSTALLATION.md)

---

## 1. インストールと実行環境

### `npx`・`npm`・`cargo`・Docker で Beast Search (`bs`) をインストールするには？

`npx @priaansh-gupta/beast-search`（Node.js 18+）を実行するとすぐに起動し、対話型の `bs install` ウィザードが開きます。`npm install -g @priaansh-gupta/beast-search` でのグローバルインストール、`cargo install bs-cli`（Rust 1.98+）でのビルド、GitHub Releases からの静的アーカイブ取得、または `ghcr.io/priaansh-gupta/beast-search:latest` での実行も可能です。詳細は [INSTALLATION.md](../../INSTALLATION.md) をご覧ください。

### 実行時に Python・Node.js・Deno・Docker・Chromium は必要ですか？

いいえ。コンパイル済み `bs` バイナリは単体で動作し、Python・Node.js・Deno・Docker・ヘッドレスChromiumは一切不要です。BoringSSL TLS偽装と隔離されたオフライン QuickJS-NG サンドボックスを使用します。

### リリースバイナリのサイズとウォームスタート速度は？

stripped Fat-LTO 版の `bs.exe`（`v0.4.0`）は `27.774 MiB`（`29,123,072` バイト）、ウォームスタート中央値は `93.57 ms`（`bs --version`、5回計測 `86.45`〜`130.43 ms`）です。

### `bs install` が自動設定できるAI IDE・MCPクライアントは？

Google Antigravity、Claude Code、Claude Desktop、OpenAI Codex CLI、Cursor、OpenCode、VS Code Copilot、Gemini CLI、Windsurf、Cline、Zed など、マシン上で検出されたクライアントを自動設定します。

### 設定変更の事前確認や安全なアンインストール方法は？

`bs install --dry-run` でファイルを書き換えずにMCP設定差分を確認でき、`bs install` で適用できます。`bs uninstall` を実行すると他のMCPサーバーを壊さず `beast-search` エントリのみを削除します。

### 最小読み取り専用 GHCR コンテナの実行や更新確認は？

`docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp`（43ツールを段階的に使うには `--mode discover` を追加）を実行します。更新確認は `bs update --check`、適用は `bs update` です。

---

## 2. APIキー不要の原則と任意のBYOK

### APIキーなしで完全無料で使えるコマンドは？

メタ検索、ステルス取得、抽出、クロール、サイトマップ、4段階ディープリサーチ、`Shopping & Coupons`（`bs shop`, `bs deals`）、スキル安全性スキャン、`jobs`、`Identity Lookup`（`bs hunter`/`bs osint`）、開発者ドキュメント、パッケージ監査、`Papers, Books & Patents`（合法OA）、データセット、`Universities & Scholarships`、`Travel, Visas & Maps`、`Startups, Investors & Grants`、`Events, Vendors & Sponsors`、258件のニュースフィード、キー不要の `Media, Music & Sound`、`Fonts & Colors`、デザイン仕様、`SEO`/`GEO`/`AEO`/`a11y` 監査、読み取り専用ローカルファイル検査がすべてAPIキー不要で動作します。

### 任意のBYOKトークンが必要な場面と安全な渡し方は？

コアの検索・取得では不要です。制限の厳しいSNS（X, LinkedIn, Instagram, TikTok, Reddit OAuth）の深掘り取得や商用メディアプロバイダを使う場合のみ任意で指定します。ホストネイティブのマスク入力（`user_config`, `userConfig`, `variables`）またはローカル環境変数で設定し、チャットには決して貼り付けないでください。未設定の `${...}` テンプレートは匿名モードへフォールバックし、`Debug` ログでは `[REDACTED]` としてマスクされ、個人ブラウザプロファイルは読み取りません。

### `sources/` オーバーレイと OPML 2.0 インポートの使い方は？

再コンパイルなしで独自のレジストリ・RSS・求人ボード・投資家/コミュニティディレクトリを追加できる **14種類の `sources/` オーバーレイ** と、`bs news` の **OPML 2.0** インポートに対応しています。詳細は [docs/sources.md](../../docs/sources.md) をご覧ください。

---

## 3. MCPモード・コンテキスト予算・`ErrorEnvelope`

### `lean`・`discover`・`full`・`custom` モードの違いは？

- `--mode lean` *（デフォルト）*：`search` と `fetch` のみ公開（`1,033` RPC文字）。
- `--mode discover`：`search_tools` と `call_tool` で全 **45** ツールを動的ルーティング（`1,022` RPC文字、`full` 比 **`-96.3%`**）。
- `--mode full`：全 **45** ツールを直接公開（`--compact-schemas` で `12,952` RPC文字、**`-49.7%`**）。
- `--mode custom --tools <list>`：指定したツールのみ公開。

### Bearer認証付き Streamable HTTP で `bs mcp` を起動するには？

`BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080` を実行します。`/mcp` は `1 MiB` ボディ上限、レート制限（IPあたり `60秒` に `120` リクエスト）、`Host`/`Origin` チェック、非ループバック時のBearer認証を強制します。

### `ErrorEnvelope` と出力サイズ制限の仕組みは？

エラー時は `isError: true` とともに `code`・`message`・`retryable`・`did_you_mean`・`retry_example`・`hint` を含む自己修復用 `ErrorEnvelope` を返します。過大な出力はローカルのスピルファイル（1ファイル `8 MiB`、最大 `32` ファイル、合計 `32 MiB`）へ退避されます。`--text-only`・`--max-chars`・`--budget-tokens`・`--wrap-untrusted` でトークン削減とプロンプトインジェクション対策が行えます。

---

## 4. Web検索とBot保護サイト取得

`bs search` は DuckDuckGo（Liteフォールバック含む）・Bing・Yahoo・Startpage・Mojeek・Wikipedia（および任意の `BS_SEARXNG_URL`）を Reciprocal Rank Fusion（`k=60`）で統合します。`v0.4.0` 検証では **`29 / 30`（`96.67%`）** を達成（中央値 `0.7565 s`、`20.57 MiB` RSS）。Bot保護サイト取得は **`44 / 61`（`72.13%`）** を通過（中央値 `1.4579 s`、`41.42 MiB` RSS）：Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, In-house `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`。`bs-challenge` はネイティブ SHA-256 PoW ソルバーとオフライン QuickJS-NG サンドボックス（`16 MiB` ヒープ、`256 KiB` スタック、`5 s` 上限）を搭載し、SSRF対策とDNSピンニング（`MAX_REDIRECTS = 5`）を徹底しています。

---

## 5. 4段階ディープリサーチ

`bs research` はLLM APIを使わずRustのみで4段階処理を行います：(1) 意図分類（`ResearchIntent`）、(2) 並列検索・取得（`FreshnessWindow` `24h..5y`）、(3) MinHash重複排除・MMR多様性順位付け・2ホップ拡張、(4) インライン引用 `[1]..[N]` と `FallbackMeta` 付き要約生成。`--depth` と `--budget-tokens` でサイズを制御できます。

---

## 6. 任意のローカルAIサイドカー

バイナリにモデル重みは一切含まれず、`local_ai.tier` のデフォルトは `off` です。任意の `compact_stt` は7言語（`en`, `es`, `fr`, `de`, `it`, `pt`, `nl`）に対応。全14クレートが `#![forbid(unsafe_code)]` で、サイドカーなしでも全43ツールが完全に動作します。

---

## 7. スキル安全性とサプライチェーン固定

`bs skill-search`（別名 `bs skill`）はコードを実行せずに静的検査し、プロンプトインジェクション（`PI-001..003`）、Unicode密輸（`UNI-001..004`）、機密流出（`EXFIL-001..003`）、危険な実行（`EXEC-001..005`）、MCPポイズニング（`MCP-001..004`）、タイポスクワッティング、SPDX（`SUP-001..003`）を検出します。`0..=100` のリスクスコアと `Safe`/`Caution`/`DoNotInstall` 判定、`file:line` 証跡を出力し、`--pin` / `--verify-pin` で改ざんを検知します。詳細は [docs/skill-search.md](../../docs/skill-search.md) をご覧ください。

---

## 8. 求人検索（`bs jobs`）

**10のATS APIにわたる533企業**、8つのライブリモート求人フィード、109の地域ボード、Cookie不要の LinkedIn Guest Jobs 公開検索を横断します。履歴書マッチングや投稿の信頼性スコアにも対応しています。詳細は [docs/jobs.md](../../docs/jobs.md) をご覧ください。

---

## 9. `Identity Lookup`（`bs hunter` / `bs osint`）

**480件のハンドルシグネチャ**、**60件のWappalyzer互換技術フィンガープリント**、パッシブ Certificate Transparency、soft-404除外、faviconハッシュ、IANA RDAP、TweetFeed v1 IOCをSSRF保護済みの読み取り専用単一Rustバイナリに統合しています。詳細は [docs/hunter.md](../../docs/hunter.md) をご覧ください。

---

## 10. 大学・ビザ・論文・書籍・地図

- `bs academia`：`uni --compare`、`scholarships`（`.ics`出力）、`tests`、`exchanges`、`visa`（公式学生ビザ10ポータル）。
- `bs visas --country <ISO2>`：政府公式15ポータル・8ビザ種別（なりすまし防止ドメイン検証付き）。
- `bs papers` / `bs books`：ペイウォール回避なしの合法オープンアクセス限定。
- `bs maps`：APIキー不要の OpenStreetMap Nominatim / Overpass。

---

## 11. スタートアップ・投資家・ショッピング・お得情報

- `bs startups --mode`：`launches`, `funding`, `funded`, `launch`, `sponsors`, `investors`。
- `bs investors`：SEC EDGAR `Form D`/`Form C`・`Form ADV`（`110 ms` レート制御）＋ OpenVC, Colaeb, FindFunding.vc, FishTank, NFX Signal。
- `bs sponsors`：OpenCollective GraphQL v2、GitHub Sponsors、JSON-LD、ProPublica 990。
- `bs free`：無料枠・クレジット（`--stack`, `--compare`）。`CC BY 4.0` 帰属は [NOTICE](../../NOTICE) 参照。
- `bs shop`：商品・バーコード・Frankfurter為替（`24h` TTL）・航空/鉄道比較リンク。
- `bs deals`：CheapShark・OzBargain・DealNews・Reddit（`BLOCKED_COUPON_FARM_DOMAINS` でSEOクーポンサイトを除外）。

---

## 12. ニュース・メディア・音楽・コミュニティ

- `bs news`：**32か国258件**のRSS/Atomフィード、OPML 2.0、Forex Factory経済カレンダー。
- `bs media`：Wikimedia、Openverse、NASA、Internet Archive、Met CC0、Art Institute of Chicago IIIF、Iconify、Poly Haven CC0。
- `bs music`：MusicBrainz、Cover Art Archive、ListenBrainz、LRCLIB、Radio Browser、Wikidata、Openverse Audio（`--kind sfx` でライセンス注意を表示）。
- `bs communities`, `bs doomscroll`, `bs intent`, `bs youtube --list-tracks`, `bs reddit`。

---

## 13. SNSとBYOKプライバシー

`bs x`, `bs linkedin`, `bs insta`, `bs facebook`, `bs tiktok` はログインなしで公開エンドポイントとドメイン検証済み `site:` クエリを使用します。厳しいログイン壁やISPブロック（インドでのTikTok等）がある場合は明示的な警告を表示します。`--cookie-file` や `--cdp-url` は明示指定時のみ利用します。

---

## 14. Gitインテリジェンス・ドキュメント・パッケージ・デザイン・監査

- `bs git --arch`（Personalized PageRank `alpha=0.85`, 25反復）と `bs git --advise`（ADR・Mermaid図）。
- `bs docs --llms`, `--diff`, `--stackoverflow`。
- `bs pkg`：**12レジストリ**、**9マニフェスト形式**、OSV脆弱性検査、`--upgrade-plan`、SPDX、SBOM。
- `bs design --lint`, `--export dtcg|css|tailwind`, `--breakpoints`。
- `bs ui`：**156 UIライブラリ**・**50テーマ**・**23 CROフレームワーク**。
- `bs fonts`：**113厳選フォント**＋`--fontsource` で **`1,700+`**、`--scale`, `--hygiene`。
- `bs colors`：`--from-image`（`32 MiB` ガード）、`--combos`（WCAG/APCA）、`--shadcn`。
- `bs audit`：125以上のSEO/GEO/AEOルール、`--a11y`、無料の4シグナル `--keywords`。

---

## 15. ローカルファイル検査とAIセッション検索

`bs local`（`bs find`/`bs files`）は**100%読み取り専用**で、`allow_local_roots` と `features.local.enabled` を設定しない限りMCPではフェイルクローズします。`.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure`, `.env*`, SSH鍵、認証情報ファイルを無条件にブロックします。`--props`, `--list-archive`, `--duplicates`, `--all-drives`, `--scan`, `--sessions`（9つのAIコーディングツールのログを検索）に対応。詳細は [docs/local.md](../../docs/local.md) をご覧ください。

---

## 16. ライセンス・SDK・トラブルシューティング

Beast Search `v0.4.0` は **`AGPL-3.0-only`**（[LICENSE](../../LICENSE)）で公開されており、**商用デュアルライセンス**（[CLA.md](../../CLA.md)）も利用可能です。**Rust**（`bs-sdk`）・**Python**（`sdk/python/`）・**TypeScript**（`sdk/ts/`）・**Go**（`sdk/go/`）の各SDKを同梱。全14クレートが `#![forbid(unsafe_code)]`（`unsafe {` `0`、CVE `0`）。診断には `bs config show` と `bs bench --smoke` を使用してください。

---

## 17. 他のツールとの客観的な比較

- **Firecrawl**：課金制クラウドAPI／Docker vs APIキー不要の単一ローカルRustバイナリ（`27.774 MiB`, `AGPL-3.0-only`）。
- **Tavily / Exa / Perplexity Deep Research**：ホスト型API vs 並列メタ検索（`k=60`）＋ローカル4段階リサーチ。
- **Crawl4AI / Playwright**：Python/Node＋重いChromium vs BoringSSL TLS＋QuickJS-NGサンドボックス（`41.42 MiB` RSS）。
- **SearXNG**：Docker/Pythonメタ検索 vs 単一バイナリ（`BS_SEARXNG_URL` で連携可能）。
- **Sherlock / Maigret / Findomain**：個別OSINTツール vs 内蔵 `bs hunter`（`480` ハンドル、`60` フィンガープリント）。
- **DataForSEO / Ahrefs**：有料被リンクDB vs 無料4シグナル `bs audit --keywords`。
- **Snyk Agent Scan / SkillSpector**：商用スキャナ vs `--pin` / `--verify-pin` 対応の内蔵 `bs skill-search`。

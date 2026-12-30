# Beast Search `research`: LLM 不要の多角ディープリサーチ

> <!-- v0.5.0-sync -->**`v0.5.0` 同期メモ:** MSRV `1.101`・`14` 純粋 safe-Rust クレート・`bs_run` 単一ツール MCP（`53` 正規アクション、`markets` #53）・`1` 統合スキル + `7` リファレンス・`5,099` Rust / `5,170` 合計テストに対応。最新の英語正本は [docs/README.md](../../../docs/README.md) を参照してください。

`bs research` は Web 検索と学術論文 API を横断して再帰的な多角調査を行い、ドメイン多様性を考慮した Reciprocal Rank Fusion (RRF) でランク付けし、BM25 でコンテキストを圧縮して、LLM API を一切呼び出さずに `[1]..[N]` のインライン引用付き結果を出力します。

## パート 1 — 製品概要

ディープリサーチ系サービスは通常、月額サブスクリプションに縛られたり、出典を集めて重複を削るだけで大量の LLM トークンを消費したりします。実際には、手元に優秀なアシスタントや自身の判断基準があり、本当に欲しいのは「多様なドメインから集めた、引用付きのエビデンスパック」であることが多いはずです。

`bs research` は、API キー不要・引用付きのオープンソースディープリサーチツールです。質問を複数の検索角度に展開し、必要に応じて無料の学術インデックスも確認し、特定ドメインへの偏りを抑えて、読書量やアシスタントの予算に収まるよう抜粋を圧縮します。すべての抜粋にクリーンなインライン引用が付きます。

**主な利用者:**
- **エンジニア・テックリード**: 設計判断の前に複数ソースの検証可能なブリーフを集めたい方。
- **アナリスト・学生**: Web と学術論文をバランスよく集め、そのまま貼り付けられる引用を用意したい方。
- **AI エージェント・ワークフロー**: 独自のサブスクに縛られず、ローカルの高速な資料収集と最終要約を分離したい方。

---

## パート 2 — 技術リファレンス

### アーキテクチャ図

```mermaid
flowchart LR
    Q["リサーチクエリ (深度 1..=3)"] --> ROUTER["LLM 不要クエリ拡張 & 意図/期間フィルタ"]
    ROUTER --> WEB["メタ検索 (bs-search)"]
    ROUTER --> ACAD["学術検索ファンアウト (arXiv, Europe PMC, OpenAlex)"]
    WEB --> RRF["ドメイン多様性 RRF (--per-domain)"]
    ACAD --> RRF
    RRF --> BM25["BM25 パッセージ圧縮 (--budget-tokens)"]
    BM25 --> OUT["[1]..[N] 引用付きエビデンスパック"]
```

### CLI 構文とフラグ

```bash
bs research <QUERY> [--depth <1..=3>] [--per-domain <N>] \
  [--no-academic] [--json] [--budget-tokens <N>]
```

| フラグ | デフォルト | 説明 |
| --- | --- | --- |
| `<QUERY>` | 必須 | 調査したい質問やトピック。 |
| `--depth <N>` | `1` | 再帰拡張の深さ (`1..=3`)。 |
| `--per-domain <N>` | `2` | 同一ドメインから保持する引用ソースの上限。 |
| `--no-academic` | `false` | 学術論文 API への問い合わせ (arXiv, Europe PMC, OpenAlex) を無効化。 |
| `--budget-tokens <N>` | `8000` | 圧縮後のトークン予算を指定するグローバル圧縮フラグ。 |
| `--json` | `false` | 整形済み Markdown の代わりに構造化 JSON を出力。 |

### MCP ツールと JSON 例

`research` は MCP の `full`、`discover`、`custom` モードで利用可能です。

```json
{
  "name": "research",
  "arguments": {
    "query": "WebAssembly component model WASI 0.2 adoption",
    "depth": 2,
    "budget_tokens": 6000,
    "per_domain": 2,
    "academic": true,
    "window": "1y"
  }
}
```

MCP で利用可能な追加の日付・ソースフィルタ: `window` (`24h`、`7d`、`30d`、`1y`)、`from` (`YYYY-MM-DD`)、`to` (`YYYY-MM-DD`)、`ago` (`7d`、`2w`、`3m`)、`span` (`2024..2025`)、`sources`。

出力例（抜粋）:

```markdown
## Evidence Pack: WebAssembly component model WASI 0.2 adoption

WASI 0.2 stabilized the component model interfaces for CLI and HTTP workloads [1].
Tooling across Rust and Go now targets preview2 components directly [2].

### Sources
[1] WASI 0.2 Release Notes — https://wasi.dev/
[2] Component Model Book — https://component-model.bytecodealliance.org/
```

### `config.toml` 設定項目

```toml
[features.research]
enabled = true  # Enable bs research
papers = true   # Enable bs papers
dataset = true  # Enable bs dataset
books = true    # Enable bs books
```

### キャッシュ、レート制限、自己修復エラー

- 暴走的な展開を防ぐため、再帰深度は `1..=3` に厳密に制限されています。
- `--per-domain`（既定 `2`）により、単一の SEO サイトや Wiki が参考文献を独占するのを防ぎます。
- `--budget-tokens`（既定 `8000`）で、LLM のコンテキストウィンドウへ渡す前の出力サイズを制御します。

自己修復エラーエンベロープ例 (`--json`):

```json
{
  "error": "empty query",
  "why": "research requires a non-empty question or topic.",
  "suggestion": "Provide a research topic after `bs research`.",
  "example": "bs research \"QUIC congestion control\" --depth 2 --per-domain 2"
}
```

### キーレス運用の現実的な境界

`bs research` は LLM も有料検索 API も使用しません。生成モデルが書いた散文エッセイではなく、ランク付けされた引用付き抜粋を生成します。最終的な結論の統合には手元のアシスタントや AI モデルを使用し、重要な事実はリンク先の一次 URL `[1]..[N]` で直接確認してください。

### よくある質問 (FAQ)

<!-- sanitize:comparison-start -->
**`bs research` に OpenAI や Anthropic の API キーは必要ですか？**
<!-- sanitize:comparison-end -->
いいえ。LLM 不要のクエリ拡張・RRF ランク付け・BM25 圧縮はすべてローカルで完結します。

**デフォルトでどの学術ソースを検索しますか？**
arXiv、Europe PMC、OpenAlex です。無効化するには `--no-academic`（MCP では `"academic": false`）を指定してください。

**同じサイトからの結果数を制限するにはどうすればよいですか？**
`--per-domain 2`（最大限に分散させる場合は `1`）を使用してください。

[ドキュメント一覧に戻る](../../../docs/README.md)。

# セール & クーポン (`bs deals`)

> <!-- v0.5.0-sync -->**`v0.5.0` 同期メモ:** MSRV `1.101`・`14` 純粋 safe-Rust クレート・`bs_run` 単一ツール MCP（`53` 正規アクション、`markets` #53）・`1` 統合スキル + `7` リファレンス・`5,099` Rust / `5,170` 合計テストに対応。最新の英語正本は [docs/README.md](../../../docs/README.md) を参照してください。

**セール & クーポン** (`bs deals`) は、CheapShark、OzBargain RSS、DealNews RSS、公式の `/deals`・`/offers`・`/student-discount`・`/sales` ページ、および厳選された Reddit セールコミュニティから検証済みソースのセール情報を収集します。厳格な **SEO クーポンファームのブロックリスト** と、全項目への明示的な **`VerifiedStatus` 来歴表示** を備えています。

[ドキュメント一覧](../../../docs/README.md) · [ショッピング & 商品検索](shop.md) · [無料枠 & クレジット](../../../docs/free.md) · [コミュニティ](../../../docs/communities.md) · [Reddit](../../../docs/reddit.md)

## パート 1 — 製品概要

ネットでクーポンコードを探すと、無効だったり架空だったりする割引コードを並べたスパムページばかりに当たります。時間を無駄にするだけでなく、古いスニペットを根拠に AI アシスタントが「決済時に割引される」と約束してしまうと信頼も損なわれます。

Beast Search は結果を表示する前にクーポンファームを除外します。透明性の高い公開セールフィードを集め、公式のセール・学割ページへ直接リンクし、すべての情報に出典ラベルを付けるため、どこから来たセールか常に把握できます。決済時の有効性は実際に確認するまで保証しない方針を徹底しています。

主な利用者:

- **PC ゲーマー・ガジェット購入者**: 透明な出典リンク付きでコミュニティ報告のセールを追いたい方。
- **学生・節約派**: クーポンスパムを避けて公式セールや学割ページを見つけたい方。
- **AI アシスタント**: 未検証の割引コードを過剰に約束せず、出典ラベル付きでセール情報を返したい方。

---

## パート 2 — 技術リファレンス

### アーキテクチャ (`v0.2.0`)

```mermaid
flowchart LR
    In["クエリ・カテゴリ・地域"] --> R["セールルーター<br/>(bs deals / MCP: deals)"]
    R --> CS["CheapShark API<br/>(redirect?dealID=... を保持)"]
    R --> RSS["OzBargain & DealNews RSS<br/>(コミュニティ報告のセール)"]
    R --> OFF["公式オファー URL<br/>(/deals /offers /student-discount /sales)"]
    R --> SUB["Reddit セールコミュニティ<br/>(deals_subreddits)"]
    CS --> BL["クーポンファームブロックリスト<br/>(is_blocked_coupon_farm)"]
    RSS --> BL
    OFF --> BL
    BL --> PROV["VerifiedStatus 来歴 +<br/>DEAL_DISCLAIMER"]
    SUB --> PROV
    PROV --> Out["プレーンテキストまたは --json"]
```

### CLI 構文とフラグ

```text
bs deals [query] [OPTIONS]
```

| フラグ | デフォルト | 用途 |
| :--- | :--- | :--- |
| `[query]` | 任意 | キーワード、ゲーム名、ストア名、ブランドフィルタ。 |
| `--category <cat>` | `general` | カテゴリ: `general`、`tech`、`games`、`groceries`、`travel`、`student`、`tickets`。 |
| `--region <code>` | なし | 任意の地域ヒント（例: `us`、`au`、`uk`、`eu`、`in`）。 |
| `--limit <n>` | `15` | 返すセール件数の上限。 |
| `--json` | `false` | 構造化 JSON (`DealsReport`) を出力。 |

### 来歴・アトリビューション・ブロックリスト保証

- **`VerifiedStatus` 列挙型:**
  - `MerchantOfficial` — 販売者公式のセール／学割／オファー URL。
  - `CommunityReported` — OzBargain RSS、DealNews RSS、CheapShark などのコミュニティフィード。
  - `ExpiredReported` — 取得元メタデータで終了済みと示されたセール。
  - `Unverified` — 決済時の有効性を確認できないその他のソース。
- **クーポンファームブロックリスト (`BLOCKED_COUPON_FARM_DOMAINS` / `is_blocked_coupon_farm`):** 低信頼な SEO クーポンファームを除外し、透明性の高いコミュニティ集約サイト (`ozbargain.com.au`、`dealnews.com`) は明示的に許可します。
- **CheapShark アトリビューション:** 必須のリダイレクト URL `https://www.cheapshark.com/redirect?dealID=...` (`CHEAPSHARK_REDIRECT_BASE`) を常に保持します。
- **必須免責事項 (`DEAL_DISCLAIMER`):** すべての `DealsReport` には、`bs deals` が **決済時の有効性を決して保証しない** 旨の免責事項が含まれます。

### 使用例

```bash
# CheapShark で PC ゲームセールを検索
bs deals "elden ring" --category games --limit 10 --json

# 地域ヒント付きでテック系セールを閲覧
bs deals "nvme ssd" --category tech --region au --limit 10

# ブランド公式の学割・オファーページを検索
bs deals "github" --category student --json
```

### MCP ツール

ツール名: `deals`（`full` 41 ツール、`custom`、`discover` 2 ツールの各モードで利用可能）。

**リクエスト:**

```json
{
  "name": "deals",
  "arguments": {
    "query": "nvme ssd",
    "category": "tech",
    "region": "us",
    "limit": 5
  }
}
```

**レスポンス例（抜粋）:**

```json
{
  "category": "tech",
  "disclaimer": "Deals and promo links are informational only; checkout validity is never guaranteed.",
  "items": [
    {
      "title": "Example NVMe SSD Deal",
      "source": "dealnews",
      "verified_status": "CommunityReported"
    }
  ],
  "subreddits": ["r/buildapcsales", "r/deals"]
}
```

### `config.toml` 設定項目

```toml
[features.deals]
enabled = true
```

```bash
bs config set features.deals.enabled false
```

### レート制限、安全性、自己修復 `ErrorEnvelope`

- **節度ある公開フィード利用:** API キー不要の公開 RSS と CheapShark JSON エンドポイントのみを使用します。
- **SSRF 保護:** すべての外向きリクエストに SSRF 検証およびリダイレクト再検証を適用します。
- **自己修復 `ErrorEnvelope`:** 未対応カテゴリ指定時は `hint` と `retry_example` を返します:

```json
{
  "error": "config",
  "message": "Unsupported deals category 'cars'",
  "hint": "Use one of: general, tech, games, groceries, travel, student, tickets.",
  "retry_example": "bs deals \"laptop\" --category tech --limit 10 --json"
}
```

- **BYOK と認証:** API キー、アカウント、Cookie は一切不要です。

### キーレス運用の現実的な境界

- **決済時の有効性を保証しない:** 全レポートに `DEAL_DISCLAIMER` と明示的な `VerifiedStatus` が付きます。
- **SEO クーポンファームを排除:** `BLOCKED_COUPON_FARM_DOMAINS` のドメインは除外されます。
- **CheapShark リダイレクトを保持:** `cheapshark.com/redirect?dealID=...` のリンクは削除・書き換えされません。

### よくある質問 (FAQ)

**`bs deals` はクーポンコードが決済で使えることを保証しますか？**
いいえ。セールは短期間で終了し、地域・カート条件・アカウント状態に依存します。`bs deals` は来歴 (`VerifiedStatus`) を示すのみで、決済時の有効性は保証しません。

**なぜ OzBargain や DealNews は許可され、クーポンファームはブロックされるのですか？**
`ozbargain.com.au` と `dealnews.com` は終了シグナルを備えた透明なコミュニティフィードであるのに対し、SEO クーポンファームは架空や期限切れのコードを頻繁に掲載するためです。

**CheapShark のリンクはどう扱われますか？**
必須の `https://www.cheapshark.com/redirect?dealID=...` リダイレクト URL をそのまま保持します。

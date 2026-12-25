# データ・履歴・系譜

## 正本と派生物

```mermaid
flowchart LR
    subgraph GEN["共有パイプライン演奏（Server / Android / Apple）"]
        PAINT["共有コア演奏\ninku-pipeline + inku-ddl + inku-render"]
    end

    subgraph CANON["正本 DB（Server v10 / Android Room v18 / Apple GRDB v13）"]
        ROW[("履歴行\nHistoryRow")]
        LINK[("履歴リンク\npipeline_history_links")]
        NODE[("系譜ノード\nLineageNodeRow")]
        EDGE[("系譜辺\nLineageEdgeRow")]
    end

    subgraph DERIV["派生物（再生成可能・ポータブル）"]
        SVG["保存済み display SVG\n（そのまま返す）"]
        EXPORT["editable / compat / live 再描画\n+ PNG / Skia 表示"]
        FILES["自動作品ファイル・サムネイル\n（ベストエフォート）"]
        PACK["作品パック\n(.inkupack 正規 JSONL)"]
    end

    PAINT -->|"記述・可視DDL・raw Score・SVG・メタデータ"| ROW
    PAINT -->|"variation・revision・source digest・診断"| LINK
    LINK -->|"1履歴 = 最大1 link"| ROW
    ROW -->|"1履歴 = 1ノード"| NODE
    NODE -->|"明示 parent + derivation_kind"| EDGE

    ROW -->|"display プロファイル"| SVG
    ROW -->|"保存 Score + 現行エンジン"| EXPORT
    ROW -.->|"非同期キュー"| FILES
    ROW -.->|"共有コア書き出し"| PACK
```

DB の履歴行には、入力、作品名（サーバーの `title`）、可視 DDL、Score、生成 SVG、モデル・版・シード・色・時間・描画条件（`draw_route`・`sketch_requested`・`composition_requested`、サーバーでは工程の語 `kotei_requested` も）、描いた端末とアプリの build（`render_platform`・`render_build_number`。build 番号は端末ごとに別に数えるので対で読む。サーバーで保存した作品は `server`、取り込んだ作品はパックの値のまま）、マーク、表示状態が入る。共有パイプラインで描いた作品では、`ddl` は保存・ACK された可視 DDL、`score` は共有 lowerer が作った raw compact Score であり、`render_limits` は作品の operational budget から導いた既存 4 上限の写しである。写生は `sketch_text` / `sketch_state`（`supplemented` / `not_needed` / `fallback` / `off`）に残る。

画像から書いた作品は、来歴を `image_provenance`、コアの記録（画像の参照と元の画素数、宣言した比、近い紙、答えごとの段、見比べる前の DDL、描いた画の参照、除いた行）を `image_ddl` に持ち、`input` は空である。画像のバイト列と見比べの PNG はどの列にも入らない（レジストリ v5 以降）。

指示書本文は `ddl` に統合し、旧 expanded 本文を移した場合だけ `ddl_source_origin=legacy_expanded` を残す。旧 Stage 1 / 2 のフォールバック列（`interpret_fallback` / `compose_fallback`）と `score_pre_coerce`、`coerce_trace` は旧作品のために残り、新作は書かない（NULL）。Web の読みでは新作の `compose_fallback` は「記録なし」となり、フォールバックの印は出ない。フォールバックのバックフィルはしない。自動作品ファイルを無効化したりキューが溢れたりしても、DB 履歴は残る。

保存済み作品と系譜・注釈・奥書・推敲記録をホスト間で運ぶ派生物として、作品パック（`.inkupack`、UTF-8 / LF 区切りの JSON Lines）がある。各行の検証・取り込み計画・正規 JSON 書き出しは共有コア（`workpack_read_line` / `workpack_plan` / `workpack_encode_line`）が担い、保存済み SVG・JSON 文字列・ハッシュを書き換えない（[`persistence/workpack.ja.md`](../../persistence/workpack.ja.md)）。

## 共有パイプラインの状態

```mermaid
erDiagram
    VARIATION_AUTHORITY ||--o{ VARIATION_AUTHORITY_ACTIONS : acknowledges
    VARIATION_AUTHORITY ||--o{ PIPELINE_CANDIDATE_EXECUTIONS : latest_snapshot
    VARIATION_AUTHORITY ||--o{ PIPELINE_HISTORY_LINKS : performed_as
    PIPELINE_HISTORY_LINKS ||--|| HISTORY : links
    PIPELINE_CANDIDATE_EXECUTIONS ||--o{ PROVIDER_OBSERVATIONS : developer_capture

    VARIATION_AUTHORITY {
      string owner_id PK
      string variation_id PK
      string revision
      string origin
      string authority
      text source
      string ddl_digest
      string authority_digest
      string derivation_kind
      string parent_variation_id
      string parent_legacy_history_id
    }
    VARIATION_AUTHORITY_ACTIONS {
      string owner_id PK
      string action_id PK
      string variation_id
      string request_digest
      string revision
      string authority_digest
    }
    PIPELINE_CANDIDATE_EXECUTIONS {
      string owner_id PK
      string execution_id PK
      string variation_id
      string sequence
      blob state_bytes
      string state_digest
    }
    PIPELINE_HISTORY_LINKS {
      string owner_id PK
      string history_id PK
      string variation_id
      string revision
      string ddl_digest
      blob fork_context_bytes
      string fork_context_digest
    }
    PROVIDER_OBSERVATIONS {
      string owner_id PK
      string execution_id PK
      string action_id PK
      string stage
      text request_body
      text response_body
    }
```

共有パイプラインの状態は履歴行と別の表に置き、`persistence/variation_authority.py:VariationAuthorityStore` が所有する。

- **variation authority（`variation_authority`）** — variation ごとの現在の source、origin（`stage1_generated` / `user_authored_ddl`）、authority（`description_authoritative` / `ddl_authoritative` / `legacy_unknown`）、十進文字列の revision。変更はコアが提案した次状態を期待 revision の compare-and-set で保存したときだけ進み、authority は単調にしか進まない。作品を完全に削除すると、ほかの作品も実行も使わず、保存の後に書き進めてもいない行は消える。そこから作った variation が残る間は、親を指す先として行だけを残し、記述と指示書の文は空にする。
- **action ACK（`variation_authority_actions`）** — 1 つの論理コミット操作の結果を記録する。同じ操作の再送は 2 回目の revision 変更を起こさず、同じ結果を返す。
- **実行スナップショット（`pipeline_candidate_executions`）** — コアのスナップショットとホストコンテキストを不透明なバイト列として sequence の compare-and-set で保存する。これは variation の最新状態であり、過去の revision を復元する材料ではない。
- **history link（`pipeline_history_links`）** — 保存した 1 演奏を variation・revision・source digest へ結び、その時点の設定、ホストコンテキスト、Macro 定義、4 種の診断、レンダラー診断、`resource_execution`、置きの控え（`placement_record`、旧記録では `completion_ranges`）、法則の記録（`laws_layers`・`laws_basis`）をフォーク用 sidecar（v2、`fork_context_digest` 付き）として不変に保存する。ホストコンテキストは、実行が作った時だけ、送信が使ったトークン数を stage ごとに持ち（`provider_usage`、2026-10-26 から）、2026-12-10 からは各 stage の中に、送った action ごとの同じ数（`actions`）も持つ。それより前の作品は `actions` を持たず、合計は stage だけを読む（SPEC §12.5）。過去の作品を選ぶと、この sidecar を正として派生し、同じ variation の最新スナップショットで置き換えない。v1 sidecar は診断を持たない。sidecar が壊れていてもその作品だけに警告を出し、保存 DDL・Score・SVG の表示を続ける。
- **プロバイダー観測（`provider_observations`）** — 開発者モードで要求した実行だけ、プロバイダー送受信の原文を所有者・execution・action 単位で保存する。通常の履歴・応答・ログへは入らない。

旧作品（link を持たない履歴）は `legacy_unknown` として扱い、origin・authority を本文から推測しない。旧作品からの派生は元行を変えず、`parent_legacy_history_id` を持つ新しい variation になる。

## 移植可能な永続化境界

サーバーは SQLAlchemy / SQLite（スキーマ v10）、Android は Room / SQLite（スキーマ v18）、Apple アプリ（macOS の `apple/Sources/InkuMac` および iPad / iPhone の `apple/Sources/InkuIOS`）は GRDB / SQLite（スキーマ v13）を物理オーナーとして持つ。共通意味とホストマッピングの正本は [`persistence/README.ja.md`](../../persistence/README.ja.md) と [`persistence/contract.json`](../../persistence/contract.json) であり、同じ DB ファイル、テーブル名、列配置を要求しない。サーバー専用の認証・管理テーブルと端末専用のプロバイダー・モデル・キャッシュテーブルはホスト拡張であってパリティの欠落ではない。保存済み SVG、Score、ハッシュ、NULL の意味はこのマッピングによって変えない。

- **Android（Room v18）** — 共有パイプラインの状態（authority、action ACK、不透明な実行スナップショット、履歴 revision の不変コンテキスト）を Room テーブルに持ち、保存と ACK を原子的に確定する。v10→v11 で共有パイプラインの状態、v11→v12 で要求時の `catalog_mode`、v12→v13 で DDL の NULL 許可、v13→v14 で DDL 本文の一本化を加え、v14→v15 で本文分離（`history_payloads`）、v15→v16 で描画条件（`draw_route`・`sketch_requested`・`composition_requested`）、v16→v17 で同一性列の NULL 許可、v17→v18 で作品注釈（`work_annotations`）へ進んだ（サーバーの `title` 列や `history_search` 索引とは独立した構成）。
- **Apple（GRDB v13）** — `Packages/InkuPersistence` が論理契約 v2 へ独立した物理スキーマ v13（11 テーブル）をマッピングし、共有パイプラインの状態・履歴・系譜・注釈・未読語・プロバイダー流量状態を所有する。バックアップには SQLite Backup API を使い、作品パック（`WorkPackDatabase`・`WorkPackReader`）と歳時記 v3/v4・プラグイン名移行を備える。
- **ホスト間移送** — ホスト間の受け渡しには作品パック（`.inkupack`、[`persistence/workpack.ja.md`](../../persistence/workpack.ja.md)）を使う。

## サーバー SQLite のライフサイクル

```mermaid
flowchart TD
    START["起動準備\nconfig.py（URL 検証）→ engine.py（接続 PRAGMA）→ migrations.py（状態判定）"]

    START -->|"新規 DB"| FRESH["1トランザクションで現行スキーマ作成\nレジストリ v10 を記録"]
    START -->|"現行 DB（v10）"| CURR["版・チェックサム・旧列/旧FTS 不存在を検証\n（全件スキャンなし）"]
    START -->|"v4〜v9 の DB"| SNAP["WAL 安全スナップショット作成（backup.py）\nmigration-backups/{stem}-pre-v{n}-{ns}.db"]
    START -->|"v3 以前 / 未知 / 未来版 / 破損"| REFUSE["通常起動を拒否\nv3 以前は手動移行（ddl_migration.py）\nまたは凍結復元（legacy_restore.py）"]

    SNAP --> STEP["順次移行 v5 → v6 → v7 → v8 → v9 → v10\n失敗時はロールバックしてスナップショットを保持"]
    STEP --> INV["不変条件検証（invariants.py）"]

    FRESH --> READY["通常稼働\ndb.py ファサード → persistence/* ドメインオーナー → 正本 SQLite"]
    CURR --> READY
    INV --> READY
```

`db.py` は既存の import と呼び出し形状を保つファサードで、直接 SQL やマイグレーションのオーナーではない。`persistence/` の各オーナーモジュールが、設定・エンジン・スキーマ・マイグレーション・バックアップ・不変条件と、access、account、group、session、settings、history、search（`search`・`history_search_index`）、lineage（`lineage`・`ancestry`）、奥書、feedback、batch_runs、composition_rules、variation authority、作品名（`work_title`）、作品パックの履歴欄（`workpack_history_fields`）、記述固定（`description_lock`）、単一の DDL 本文への手動移行（`ddl_migration`・`ddl_source`）、凍結 v3 の復元（`legacy_restore`・`legacy_v3_*`）、歳時記・プラグイン・保存作品の移行（`saijiki_migration`・`saijiki_v4_*`・`plugin_name_migration`・`saved_work_migration`）の変更理由ごとに分かれる。取り合わせの設定（`juxtaposition`）と、AI 自動推敲の実行状態を置いた正本の外の別 SQLite（`<name>-autonomous-runs.db`）は 2026-11-13 に外した。

起動時の経路は次のとおりである。新規 DB はスキーマとレジストリ v13 `render_platform_history` を 1 トランザクションで作る。v4 以降の DB は通常起動で確認済みスナップショット（`migration-backups/<stem>-pre-v<n>-<ns>.db`）を作ってから順に段を上げる（v5 `image_input_provenance` で画像由来列、v6 `all_works_in_history` で履歴可視性の統一、v7 `draw_options_history` で描画条件列 `draw_route`・`sketch_requested`・`composition_requested`、v8 `work_title_history` で作品名 `title` 列、v9 `history_search_text` で版付き検索テキスト索引 `history_search`、v10 `remove_legacy_history_fts` で旧 FTS テーブルの撤去、v11 `saved_context_bodies` で中身で持つ保存文脈の本文、v12 `kotei_history` で null 可の工程の語の列 `kotei_requested`（行を書き換えない）、v13 `render_platform_history` で描いた端末の null 可の列 `render_platform`（この段の中で 1 回だけ、`render_build_number` が空でない作品を `server` にし、後の起動では繰り返さない））。失敗すればロールバックし、スナップショットを残す。現行 DB（v13）は版・チェックサム、由来列と旧列の不存在、描画条件・作品名・工程の語・端末の列、v9/v10 の検索テキスト方式（旧 FTS の不存在）を検査して通常起動し、全件照合を繰り返さない。

旧二本文 DB（v3 以前）は手動移行必須として通常起動を拒否する。手動移行は既知の v3 フィンガープリントとレジストリを確認し、検証済みスナップショットが writer lock 下の移行前像と一致した場合だけ一つのトランザクションで本文を選択・旧列を削除する。全永続テーブルの保護値、history rowid、主キー、本文バイト、保存 link ダイジェスト、quick / foreign-key check を照合し、レジストリ v3 の記録を保持して v4 を加える。未知・部分状態・未来版・チェックサム不一致は拒否する。受入済みの古いバックアップは原本を保持した新しいコピーで凍結 v3 アダプターを通してから統合する。詳しくは [共通保存契約](../../persistence/README.ja.md) を参照。

なお、Android Room の v1–9 限定リセットは旧 DB と派生サムネイルを捨てるがモデルファイルを残し、未来版や読めない DB は変更しない。このライフサイクル差は移植可能な契約の欠落ではなく、ホスト・アダプターの明示的な所有範囲である。

## 識別子の種類

| ID | 何を識別するか | 同じでも別になりうるもの | 実装 |
|---|---|---|---|
| history ID | 1 件の DB 履歴行 | 同じ記述・同じエディションの別保存 | `HistoryRow.id` |
| `dh1` | NFC・改行・外側空白を正規化した記述 | 履歴、演奏、系譜ノード | 共有コア `inku-pipeline/src/identity.rs`（サーバーは `identity.py:description_hash` から呼ぶ） |
| `rh3` | Score + render seed + wild + エンジン ID/版 + 色カタログ ID | 記述、SVG 文字列、ビルド、composition seed | 共有コア `identity.rs`（サーバーは `db.py:render_hash_for_item` から呼ぶ） |
| legacy `rh2` | 旧ペイロード規則のエディション ID | `rh3` とは再計算規則が異なる | `db.py:_legacy_render_hash_for_item` |
| lineage node ID | 系譜グラフの 1 ノード | history ID、`dh1`、`rh3` | `LineageNodeRow.id` |
| variation ID / revision | 共有パイプラインの編集可能な作品単位と、その source の版 | 同じ variation の複数の演奏（履歴） | `VariationAuthorityRow` |

`rh2` 行は保持し、欠損ハッシュだけを `rh3` でバックフィルする。`render_hash_short` は表示用の末尾 4 文字であり、独立した同一性ではない。variation は演奏の同一性ではなく、同じ source と authority を共有する編集の単位である。1 つの variation・revision から複数の演奏（異なる render seed 等）が別の履歴として保存されうる。

## 系譜

```mermaid
flowchart LR
    subgraph ALLOWED["許可: 1トランザクションでの明示的作成"]
        ROOT_H["History A"] --> ROOT_N["Node A（root）"]
        CHILD_H["History B"] --> CHILD_N["Node B"]
        ROOT_N -->|"明示 parent + derivation_kind"| EDGE["Edge A → B"]
        EDGE --> CHILD_N
    end

    subgraph FORBIDDEN["禁止: 自動推論による辺の作成"]
        SAME_DH["同じ dh1"]
        SAME_RH["同じ rh3"]
        TIME["近い時刻・類似 Score"]
        SAME_VAR["同じ variation"]
    end

    SAME_DH -.->|"辺を作らない"| EDGE
    SAME_RH -.->|"辺を作らない"| EDGE
    TIME -.->|"辺を作らない"| EDGE
    SAME_VAR -.->|"辺を作らない"| EDGE
```

`db.add_item` は親があるのに kind が無い場合、または kind だけの場合を拒否する。親があれば同じユーザーの非 tombstone ノードを確認し、履歴・ノード・辺を 1 トランザクションで書く。類似度、時刻、ハッシュ一致、同じ variation であることから辺は作らない。共有パイプラインの派生（記述フォーク、DDL フォーク、旧作品からのフォーク）は、元作品の系譜ノードを明示的な親として渡したときだけ辺になり、kind を明示しなければ `description_edit` または `ddl_edit` になる。保存作品の差し替え・はめ込み・見比べる前の指示書からの子も、明示した親と kind でだけ辺になる。2026-11-13 に廃止した AI 自動推敲（法則の手・取り合わせの手・まとまりの手）の子は、辺の種類（`laws_change`・`chunk_move` など）と手の記録（`ai_move`）をそのまま残す。まとまりの手で確かめを通らなかった子は、`ai_move` の無い辺で系譜に残っている。

## 保存済みSVGと再描画

| 操作 | 入力元 | エンジン |
|---|---|---|
| 履歴の表示用 SVG | DB に保存した `HistoryRow.svg` | 演奏時に保存済み。再描画しない |
| editable / compat / live 書き出し | 保存 Score と作品自身の保存色マップ | 現行エンジン |
| replay / render-score（compact Score） | 保存 Score、保存資源ポリシー、明示シード等 | 現行エンジン（`render_saved`） |
| replay / render-score（0.10 未満） | 保存 Score に構造互換を当てたもの、明示シード等 | 現行エンジン（従来の checked performance） |
| PNG | SVG のラスタ化派生 | Render Engine の版ではなくラスタライザー |

`GET /api/history/{item_id}/svg?profile=display` が保存 SVG を返し、他プロファイルだけ `_render_score_svg` を呼ぶ。過去エンジンを選択するレジストリや API は確認できない。

Android と Apple（macOS / iPad / iPhone）も同じ原則に従う。Room や GRDB に保存した正本 SVG を再描画せず、画面表示は `inku-display`（Skia、照合表の外は resvg）、サムネイルと PNG 書き出しは `inku-svg-raster` からピクセル派生を作る。表示・ラスタ API は作品同一性と Render Engine 版を所有しない。

## 実在スキーマ

```mermaid
erDiagram
    USER_ACCOUNTS ||--o{ HISTORY : owns
    USER_ACCOUNTS ||--o{ LINEAGE_NODES : owns
    USER_ACCOUNTS ||--o{ LINEAGE_EDGES : owns
    HISTORY ||--o| LINEAGE_NODES : represented_by
    HISTORY ||--o{ HISTORY_ACL : shared_with
    HISTORY ||--o| HISTORY_SEARCH : indexed_by
    LINEAGE_NODES ||--o{ LINEAGE_EDGES : parent
    LINEAGE_NODES ||--o| LINEAGE_EDGES : child
    LINEAGE_NODES ||--o{ OKUGAKI : target

    HISTORY {
      string id PK
      string user_id FK
      text title
      text input
      text ddl
      text ddl_source_origin
      text score
      text svg
      string draw_route
      string sketch_requested
      string composition_requested
      string kotei_requested
      string render_platform
      string render_build_number
      string description_hash
      string render_hash
      string lineage_node_id
      text image_provenance
      text image_ddl
    }
    LINEAGE_NODES {
      string id PK
      string user_id FK
      string history_id
      string state
      string root_node_id
    }
    LINEAGE_EDGES {
      string id PK
      string parent_node_id FK
      string child_node_id FK
      string derivation_kind
      text metadata_json
    }
    OKUGAKI {
      string id PK
      string user_id FK
      string target_node_id FK
      string model
      string language
      text body
      string idempotency_key
    }
    HISTORY_ACL {
      string id PK
      string history_id FK
      string subject_type
      string subject_id
      string permission
    }
    HISTORY_SEARCH {
      string history_id PK
      string rule_version
      text search_text
    }
```

図は `HistoryRow`（`sketch_requested`・`composition_requested`・`kotei_requested` は文字列列）、`LineageNodeRow`、`LineageEdgeRow`、`OkugakiRow`（奥書テーブル。物理テーブル名 `okugaki`・ORM クラス名は凍結で残る）、`HistoryAclRow`、および版付き検索索引テーブル `history_search` の主要属性を示した。共有パイプラインの表は上の「共有パイプラインの状態」の図にある。

## 根拠対応

`SYS-DB`, `SYS-FILES`, `DATA-AUTHORITY`, `DATA-MIGRATION`, `DATA-DH1`, `DATA-RH3`, `DATA-RH2`, `DATA-LINEAGE`, `DATA-FALLBACK`, `DATA-IMAGE`。実装根拠は `db.py`, `identity.py`, `persistence/schema.py`, `persistence/variation_authority.py`, `persistence/migrations.py`, `persistence/work_title.py`, `persistence/workpack_history_fields.py`, `persistence/history_search_index.py`, `pipeline_product.py:save_result`, `routers/history.py`, `android/.../InkuDatabase.kt`, `apple/Packages/InkuPersistence/`, `test_lineage_acceptance.py`, `test_render_hash.py`, `test_persistence_variation_authority.py`。

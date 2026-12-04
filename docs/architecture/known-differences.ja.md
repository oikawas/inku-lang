# 既知の差異と未確認事項

## 仕様・実装の不一致

### 現行の未解消差異（2026-12-02 確認）

| ID | 対象 | 内容 | 判定 |
|---|---|---|---|
| F-15 | `render.py` と API ベースライン | `server/src/inku_server/api_core/routers/render.py` に `POST /api/ddl-export/import` がありルーター定義合計は 161 だが、`test_route_authorization.py` の `EXPECTED_ROUTE_COUNT` と `tests/data/api-surface-baseline.json` は 160（`render`: 16）のままである。 | **未解消**（コード・テスト側の同期待ち） |
| F-16 | 移植可能な永続化契約と Android / Server スキーマ | Android 実装（`InkuDatabase.kt`）は Room スキーマ v18 だが、`persistence/contract.json` は `17.json` を参照し、`persistence/README.ja.md` は Android `16.json` とサーバー `v7` の記述が残っている（サーバー実装は v10）。 | **未解消**（`persistence/` 契約の追従待ち） |
| F-17 | `technology-stack` の自動検査登録 | `docs/architecture/technology-stack.{ja.,}md` は `server/scripts/check_docs.py` の `PAIRS` に未登録である。 | **未解消**（検査スクリプトへの追加待ち） |
| F-18 | パッケージ版とアプリ版の差 | `server/pyproject.toml` の版（`2.15.387`）と `web/APP_VERSION`（`v2.15.453`）は別の更新タイミングで採番されている。 | **仕様上の別管理**（注意喚起として記録） |

### 解消済みの過去差異（F-01〜F-14）

| ID | 対象 | 概要 | 解消日・判定 |
|---|---|---|---|
| F-01 | Render Engine 版 | 初期調査時の `PROJECT_CONTEXT`（28）と実装（29）の差 | 解消済み（`8b4d43cc`） |
| F-02 | Android 仕様メモの版記述 | Render Engine / DDL 版の直書きを正本定数参照へ改訂 | 解消済み（2026-09-25、`ddb1e19a`） |
| F-03 | Android 外部プロバイダー実行 | 「未実装」節から削除し、Gemini / OpenAI 互換 / Anthropic を反映 | 解消済み（2026-09-25〜10-06） |
| F-04 | 旧 Stage 1.5 の長い説明 | `SPEC.ja.md` §12.11 を型付き中間フィルタとして全面改訂 | 解消済み |
| F-05 | Project Context の古い記述 | 版表・Android 節・検査面・語彙正本を現行へ更新 | 解消済み（2026-09-25） |
| F-06 | route 数の検査定数 | cutover 時の 95→105 同期とベースライン再生成 | 解消済み（2026-09-25） |
| F-07 | 札だけの記述の門 | `description_labels.py` 復元と 400 拒否（Android は 2026-10-06 に JNI 統一） | 解消済み（2026-09-25 / 10-06） |
| F-08 | stream の進行 event | `sketch` / `stage1` / `score` / `done`・`error` の逐次送出へ復元 | 解消済み（2026-09-25） |
| F-09 | 実装内の古い説明文 | `core/crates/inku-pipeline/README.md`・`variation_authority.py`・`inku-ddl` コメントを現行へ更新 | 解消済み（2026-09-25） |
| F-10 | Stage executor の残り | 未使用の `INKU_STAGE_*` executor を撤去し共有プール統計へ接続 | 解消済み（2026-09-25） |
| F-11 | Android 端末受入の参照 corpus | 同一コミットのホストコア生成期待値との比較へ改訂 | 解消済み（2026-09-25、`ddb1e19a`） |
| F-12 | hole 補完 API テストの偽プロバイダー | 現行プロンプト契約と承認待ち中の残部 Score 保持へ整合 | 解消済み（2026-09-25） |
| F-13 | Project Context の版表と古い記述 | 正本定数を名指す形式へ改訂し、`render-engine-history` の現在列を更新 | 解消済み（2026-10-24） |
| F-14 | Project Context の Score 版と歳時記 | `ScoreVersion`・SPEC §18・共有アセット正本への参照へ改訂 | 解消済み（2026-10-24） |

## 文書間で注意が必要な語

- SPEC の「Renderer は非決定的」「同じ Score から違う SVG」は、render seed を変えた演奏の説明である。Project Context と実装の契約は「同じ Score + 同じシード + 同じ描画条件は同じ作品」。本群は後者を再現性の表現に使う。
- `SPEC.ja.md` は 2026-12-02 の改訂でアプリ版正本（`web/APP_VERSION` = `v2.15.453`）に基準を揃えた。過去スナップショットに見られる独立文書版（旧 `v1.92.0` など）は履歴上の表記である。
- 2026-11-04 に工程名が改称された。旧「Stage 1」は型で描くの「型を埋める」、旧「Stage 1.5」は「中間フィルタ」、旧「Stage 2」は「補完」と呼ぶ。あわせて、言葉で描く（`read_and_draw`、`description_ddl`、SPEC §12.6.7）の工程として「書く」と「見比べ」が加わっている。旧実装の「Stage 2」は DDL から Score を作る LLM 段を指したが、現行の「補完」は known hole への可視パッチ候補だけを作る LLM 段を指す。Score の構造化は共有 Rust の lowerer が行う。
- 「coerce」は旧 Score の一度きりの移行と保存済み観測記録（`coerce/observability.py`）に残る。通常の再描画では Score を core に直接渡す。
- Server の旧 Score 移行は登録済み schema の更新後、API の受け付け前に実行する。済みの印を原子操作で保存し、失敗時は rollback して Server の起動を止める。
- 0.10 未満や版なしの Score を新たに送る場合、Server は旧い Python の個数・資源上限の丸めをしない。例えば arrangement の count 600 は、そのまま core に渡る。旧応答の `render_limits`・出どころは残るが、この plain render の Score を丸めたことを意味しない。移行済み保存 Score は移行時に記録済み上限、無ければその時の Server 設定を使って一度だけ整える。
- 「写生」（英語は必ず `Sketch from life`、単独の `Sketch` は使わない）は、旧 Stage 0.5（記述の代わりに写生文を後段へ渡す層）と、現行の任意 effect（記述の横に場所と光を補う）で意味が異なる。旧作品の `fine` / `coarse` は前者の記録である。

## 集中が疑われる箇所

### C-01 `web/src/routes/+page.svelte`

セッション、現在作品の送信・再実行・停止、バッチ・デモの非同期ライフサイクル、推敲オーケストレーションと対象同一性、設定管理スライス（5 スライス）、最大のキャンバス・設定画面、共有パイプラインの実行画面にはルート単位または責務特化のオーナーができた。ページはルートライフサイクル、モーダル／表示状態、コンポーネント配線、履歴・系譜の横断操作、DDL 編集からパイプラインへの受け渡し、短い表示用投影を保持する。合成の継ぎ目ではあるが、高変更ワークフローの正本ライターではなくなった。

残る行数だけではオーナー違反を示さない。次の分割は、同じ変更理由が複数オーナーを横断する、可変状態が二重化する、または非同期の失敗境界がページへ戻る場合にだけ検討する。

### C-02 `server/src/inku_server/db.py`

現在の `db.py` は公開互換・合成ファサードである。スキーマ宣言、版付き起動、旧列調整、ベースラインコールバック、バックアップ、認証、設定、履歴、検索、系譜、variation authority の実装オーナーは `persistence/` 配下へ分かれ、ファサードは稼働時依存の組み立てと既存 import 名の委譲を担う。

残る行数や互換再エクスポートだけではオーナー違反を示さない。今後の縮小は読み手がゼロと証明されたラッパーだけを対象にし、公開 import や呼び出し時合成を行数目的で消さない。

### C-03 共有コアの大きいモジュール

旧 `api_core/routers/render.py` の集中は cutover で解け、ルーターは互換投影と即時コア呼出し・旧 Score 再演の入口だけになった。変更の交差点は共有コアへ移っている。`inku-ddl/src/score_lowering.rs`、`semantic_association.rs`、`compiler_lock.rs`、`inku-pipeline/src/laws.rs`、`colors.rs`、`machine.rs`（`machine/{written,description,image}.rs` へ一部を分割）が大きく、サーバー側では `pipeline_product.py:ProductPipelineEffects` が準備・プロバイダー・描画オプション・保存・再演の 5 つのホスト責任を 1 クラスに持つ。

行数だけではオーナー違反を示さない。分割は、独立した変更理由が同じモジュールで衝突する場合にだけ検討する。

## 実装から確認できなかったこと

- 実配備中のプロセス、DB バックエンド、キュー利用率、バックアップ・ログ・出力の実設定値。秘密・実環境を読まない境界のため未確認。
- 外部 LLM プロバイダーの現在の到達性、モデル利用可否、レイテンシ。静的プロバイダールーティングだけを確認した。
- Redis レートリミッターが実配備で有効か。`INKU_REDIS_URL` の値を読んでいない。
- Compose イメージの現在の稼働状態とボリューム永続性。設定は確認したが起動していない。
- Mermaid 図のブラウザ実表示。本書群の全 48 図（日英各 24 図）は構文整合を検証したが、GitHub／Gitea 上の描画見え方は未確認である。

## 仕様だけに基づく部分

本群の主要 node / edge はすべて公開 source の実装根拠を持つ。実配備状態を表す node は置いていない。

## 今後確認すべき質問

F-01〜F-14 は解消済みであり、2026-12-02 時点の未解消差異（F-15〜F-18）を上の表に記録した。新しい差異は見つけた時点で本書へ加える。

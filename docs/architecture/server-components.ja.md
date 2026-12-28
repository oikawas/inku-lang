# サーバー構成要素（Server components）

## API 面

`api.py` はプロセス全体の組立て（FastAPI アプリ、lifespan、ミドルウェア）を持ち、エンドポイント本体は用途別ルーターと共有パイプラインルーターへ分かれる。ルーター単位の既定 dependency と個別 dependency の両方が認可を作る。`test_route_module_split.py` は稼働ルートの `endpoint.__module__` を検査し、エンドポイントが `api.py` へ戻る退行を防ぐ。本人用 ChatGPT ルーターは OAuth・プロフィール・カタログの公開境界を持ち、専用の認証・保存・移送・ランタイム・プロバイダーモジュールへ接続する。

```mermaid
flowchart LR
    API_PY["api.py\napp / lifespan / middleware"]

    subgraph R_PUB["公開・認証ルーター"]
        PUB["public（12）"]
        AUTH["auth（4）"]
    end

    subgraph R_WORK["描画・作品・系譜ルーター"]
        RENDER["render（17）"]
        PIPELINE["pipeline_api.py（22）\n/api/pipeline"]
        HISTORY["history（24）"]
        LINEAGE["lineage（9）"]
        DESC["description（2）"]
        FEEDBACK["feedback（3）"]
    end

    subgraph R_USER["個人設定・拡張ルーター"]
        ME["me（15）"]
        CHATGPT["chatgpt（12）"]
        PLUGINS["plugins（9）"]
    end

    subgraph R_ADMIN["管理ルーター"]
        SETTINGS["settings（24）"]
        USERS["users（8）"]
    end

    subgraph INFRA["認可・共有基盤"]
        DEPS["api_core/deps.py\nセッション・権限ガード"]
        SHARED["api_core 共有モジュール\nstate / models / common / rendering"]
        COMPAT["pipeline_compat.py\n互換投影"]
        SERVICE["pipeline_runtime.py\nPipelineService シングルトン"]
        DB["db.py\n互換・合成ファサード"]
    end

    API_PY --> R_PUB
    API_PY --> R_WORK
    API_PY --> R_USER
    API_PY --> R_ADMIN

    AUTH --> DEPS
    R_WORK --> DEPS
    R_USER --> DEPS
    R_ADMIN --> DEPS

    PUB --> SHARED
    HISTORY --> SHARED
    LINEAGE --> SHARED
    RENDER --> SHARED
    RENDER --> COMPAT --> SERVICE
    PIPELINE --> SERVICE
    SHARED --> DB
```

依存方向は `api.py → routers → api_core 共有モジュール / ドメインモジュール` である。`server/src/inku_server/api_core/routers/` から `inku_server.api` への import 検索は0件だった。共有パイプラインのサービスは `pipeline_runtime.py` が遅延生成するプロセス内のシングルトンで、render ルーターの互換経路と `/api/pipeline` ルーターの両方が同じサービスを使う。

## 処理面

```mermaid
flowchart LR
    subgraph ENTRY["API 入口（3系統）"]
        RENDER_ROUTER["render ルーター（互換描画）\n/api/paint(/stream)・interpret・compose"]
        PIPE_ROUTER["/api/pipeline ルーター\nvariations・commands・images・export"]
        VARIANT_ROUTE["render ルーター（即時コア呼出し）\n差し替え・はめ込み・構図範囲・DDL取込"]
        SCORE_ROUTE["render ルーター（旧 Score 再演）\n/api/render-score・render-svg"]
    end

    subgraph HOST["パイプラインホスト（Python）"]
        COMPAT["pipeline_compat.py\nオプション変換・結果投影・冪等再送"]
        SERVICE["PipelineService\nスレッドプール・保持実行"]
        EXEC["CandidateExecution\n1実行の直列化"]
        EFFECTS["ProductPipelineEffects\nprepare / provider_for / render_options / save_result / replay"]
        HELPERS["ホスト補助\npipeline_settings / pipeline_defaults\nmacro_catalog / pipeline_provider"]
        IMAGES["pipeline_images.py\n画像受取・見比べの画"]
        OBS["provider_observation.py\ndeveloper mode 送受信記録"]
    end

    subgraph NATIVE["ネイティブ結合と共有コア"]
        BINDING["PipelineBinding\ninku_render wheel（_native）"]
        SAVED["default/adapter.py（0.10未満）"]
        CORE["共有 Rust コア\ninku-app-logic + inku-pipeline\n+ inku-ddl + inku-render + inku-svg-raster"]
    end

    subgraph PERSIST["永続化・成果物"]
        STORE["VariationAuthorityStore\nCAS 保存・スナップショット・履歴リンク"]
        DB["db.py\nadd_item / render_hash_for_item"]
        FILES["api_core/rendering.py\n作品ファイル・サムネイルキュー"]
    end

    RENDER_ROUTER --> COMPAT --> SERVICE
    PIPE_ROUTER --> SERVICE
    PIPE_ROUTER -->|"POST /images"| IMAGES
    SERVICE --> EXEC --> BINDING --> CORE
    SERVICE --> EFFECTS
    EFFECTS --> HELPERS
    EFFECTS -->|"画像参照・見比べ"| IMAGES
    HELPERS -.->|"指定時のみ"| OBS
    VARIANT_ROUTE -->|"saved_variants / ddl_export"| BINDING
    SCORE_ROUTE -->|"0.10〜0.24"| EFFECTS
    SCORE_ROUTE -->|"0.10未満"| SAVED --> BINDING

    EXEC --> STORE
    EFFECTS --> DB
    EFFECTS --> STORE
    EFFECTS --> FILES
```

正規経路は、ルーター → `pipeline_compat.py`（または HTTP の `/api/pipeline`）→ `PipelineService` → `CandidateExecution` → ネイティブ wheel の `step` である。`CandidateExecution` は1実行の呼出しを直列化し、コアが返した effect を `ProductPipelineEffects` へ渡して1回ずつ実行し、結果をコアへ返す。effect ごとの次スナップショットは `VariationAuthorityStore` へ compare-and-set で保存され、ワーカー交代後も保存済みスナップショットから再開できる。クライアントはスナップショット、authority サイドカー、effect 結果、資源ポリシーを送れず、`render` コマンドも直接は受けない（ホストが信頼済みオプションを付けた `perform` だけ）。

`ProductPipelineEffects` は意味を決めない5つのホスト責任を持つ。`prepare` はオプション検証、指示文言語、Macro catalog、キャンバス、シード、色カタログと解決済みの色、段ごとのモデルの解決を行う（画像の実行では Vision のモデルと `image` の設定を足す）。`pipeline_defaults.py` は既定値そのものを複製せず、`inku-app-logic` の `shipping_defaults.rs` へ委譲する。`provider_for` はコアが要求したアクションを `SingleAttemptProvider` で1回だけ送り、経過時間とプロバイダー失敗を実行コンテキストへ記録する。要求本文と答えの読みは共有コアの `provider_wire` が作り、画像の実行では実行中メモリにある画像を参照どおりに添える。

`render_options` は保存済みスナップショットから信頼済み render オプションを組む。`save_result` は演奏を履歴行と履歴リンクへ保存する（画像起点の作品は来歴と `image_ddl` も）。`replay` は compact Score を保存ポリシーで演奏し直す。`pipeline_images.py` は画像を受け取って実行中メモリに預け、コアの `draw_image_review` effect に、実描画と同じ設定で描いた見比べの画（`pipeline_image_review_svg` → resvg の PNG）を返す。

保存作品のてざわり・支持体・配色の差し替えとはめ込み（`/api/render-tool-variant`、`/api/render-ground-variant`、`/api/render-color-arrangement` と各 `plan`、`/api/render-canvas-fit`）、構図の範囲（`/api/composition/ranges`）、DDL の取込・移行（`/api/ddl-export/import`、`/api/ddl-export/migrate-v2`）は、実行を作らずにネイティブ wheel 経由で共有コアの規則（`saved_variants`、`inku-app-logic` の `saved_work` 等）を呼ぶ。取り合わせと AI 自動推敲は 2026-11-13 に外した。前の AI 自動推敲の子の辺の手の記録（`ai_move`）と、派生の種類 `laws_change`・`chunk_move` は残り、記述固定もそのまま効く。

0.10未満の旧 Score は一度きりの移行で整え、再演ではそのまま `api_core/rendering.py` → `render_engines` レジストリ → `default/adapter.py` → ネイティブ wheel の `render` を1回呼ぶ。`renderer.py` は SVG だけを必要とする既存呼出し元の互換ファサードで、同じレジストリへ委譲する。旧 `interpreter.py`、`composer.py`、`ddl_expander.py`、`coerce/compose.py`、`coerce/normalize.py` は削除済みで、`coerce/` に残るのは保存済み観測記録の互換（`observability.py`）だけである。

## 永続化面

```mermaid
flowchart LR
    CALLERS["ルーター / サービス / テスト"]
    FACADE["db.py\n互換・合成ファサード"]

    subgraph MODULES["persistence/ ドメインモジュール"]
        STARTUP["起動・保全\nconfig / engine / schema\nmigrations / legacy_schema\ninvariants / backup / legacy_restore"]
        SECURITY["認証・認可\naccess / accounts / groups\nsessions"]
        PRODUCT["作品・検索・系譜\nsettings / history / search\nhistory_search_index / lineage / ancestry\nokugaki / feedback / work_title\nbatch_runs / composition_rules\nworkpack_history_fields"]
        MIGRATE["語彙・保存移行\nsaijiki_migration / saijiki_v4_*\nddl_migration / plugin_name_migration\nsaved_work_migration"]
    end

    subgraph DIRECT["パイプライン直接所有"]
        AUTHORITY["variation_authority.py\nauthority・アクション ACK・実行スナップショット・履歴リンク"]
        OBSERVATION["provider_observation.py\ndeveloper mode 送受信記録"]
    end

    SQLITE[("正本 SQLite\n（スキーマ v10）")]

    CALLERS --> FACADE
    FACADE --> STARTUP
    FACADE --> SECURITY
    FACADE --> PRODUCT
    FACADE --> MIGRATE
    CALLERS -->|"パイプラインホスト"| AUTHORITY
    CALLERS -->|"パイプラインホスト"| OBSERVATION
    STARTUP --> SQLITE
    SECURITY --> SQLITE
    PRODUCT --> SQLITE
    MIGRATE --> SQLITE
    AUTHORITY --> SQLITE
    OBSERVATION --> SQLITE
```

`db.py` は既存呼出し元を一度に書き換えないための公開互換ファサードであり、同時に呼出し時依存を組み立てる合成の継ぎ目である。`persistence/schema.py` が ORM スキーマ、`config.py` と `engine.py` が SQLite 専用設定と接続 PRAGMA、`migrations.py` が版管理付きレジストリ（現行 v10）と起動判定、`backup.py` と `invariants.py` がスナップショットとデータ損失ガードを所有する。ドメイン CRUD とクエリは変更理由ごとのモジュール（`history_search_index.py`、`work_title.py`、`workpack_history_fields.py`、`batch_runs.py`、`composition_rules.py` 等を含む）が所有する。共有パイプラインの状態（variation authority、アクション ACK、実行スナップショット、履歴リンク）は `persistence/variation_authority.py` が、developer mode のプロバイダー送受信記録は `provider_observation.py` が、ファサードを通らずに所有する。

現在の `db.py` に直接 SQL、トランザクション、マイグレーションセッション、メタデータ作成、commit、flush の実装所有者は残らない。互換の再公開と薄い委譲は意図した境界であり、参照元がゼロと証明されたものだけを削除する。新しい永続化処理をファサードへ戻さないことは、単なる行数削減より優先する。

## Rust コア内部

```mermaid
flowchart LR
    subgraph BINDINGS["ホスト結合・別プロセス（4 crate）"]
        PYBIND["inku-render-python\nCPython: render + pipeline_* + resvg"]
        JNI["inku-render-android\nJNI: render + raster + pipeline"]
        UNIFFI["inku-pipeline-uniffi\nUniFFI バイトファサード"]
        DISPLAY_GPU["inku-display-gpu\nmacOS 拡大窓（Graphite 別プロセス）"]
    end

    subgraph APPLAYER["共有アプリ規則（1 crate）"]
        APPLOGIC["inku-app-logic\n既定値・作品パック・プラグイン\n保存作品規則・音数（非 Android で sudachi）"]
    end

    subgraph DOMAIN["生成・コンパイル・描画・表示（5 crate）"]
        PIPE["inku-pipeline\n状態機械・プロンプト・provider_wire\n構図/法則/配色/画像/作品名/3D・推敲規則"]
        DDL["inku-ddl\n型付きコンパイラ・中間フィルタ\nPlan・資源選択・materialize・歳時記 v4"]
        RENDER["inku-render\nRender Engine 104\nchecked / typed performance・SVG"]
        DISPLAY["inku-display\nSkia 画面表示（skia / graphite feature）"]
        RASTER["inku-svg-raster\nSVG → premultiplied RGBA8"]
    end

    subgraph BASE["最下層データ型（1 crate）"]
        SCORE["inku-score\nScore 型・正準ダイジェスト・互換性\ncanvas レジストリ・資源 authority"]
    end

    PYBIND --> APPLOGIC
    PYBIND --> RENDER
    PYBIND --> SCORE
    PYBIND --> RASTER

    JNI --> APPLOGIC
    JNI --> RENDER
    JNI --> RASTER
    JNI -.->|"display feature"| DISPLAY

    UNIFFI --> APPLOGIC
    UNIFFI --> RASTER
    UNIFFI -.->|"display feature"| DISPLAY

    DISPLAY_GPU -->|"graphite feature"| DISPLAY

    APPLOGIC --> PIPE
    APPLOGIC --> DDL
    APPLOGIC --> RENDER
    APPLOGIC --> SCORE
    APPLOGIC --> RASTER

    PIPE --> DDL
    PIPE --> RENDER
    PIPE --> SCORE
    DISPLAY --> RASTER
    DDL --> SCORE
    RENDER --> SCORE
```

11 crate のうち7つのホスト非依存 crate（`inku-score`、`inku-ddl`、`inku-pipeline`、`inku-app-logic`、`inku-render`、`inku-svg-raster`、`inku-display`）は `#![forbid(unsafe_code)]` で、残る4つ（`inku-pipeline-uniffi`、`inku-render-python`、`inku-render-android`、`inku-display-gpu`）は薄いアダプターかホスト用のプログラムである。3つのホスト結合（Python・Android JNI・Apple UniFFI）はいずれも `inku-app-logic` を通じて共有パイプラインと共有アプリ規則へ入り、Python と JNI は `inku-pipeline-uniffi` へ依存しない。`inku-display` の Skia は任意の feature で、Apple は UniFFI、Android は JNI の `display` feature から取り込む。`inku-display-gpu` は macOS が別プロセスとして起動し、標準入出力で窓の要求とピクセルを受け渡す。

依存は一方向である。`inku-score` が最下層で Score 型と資源 authority を持ち、`inku-ddl` と `inku-render` は互いに依存しない。`inku-pipeline` が両者を結び、`inku-app-logic` が生成機械の外の共有アプリ規則と既定値を束ねる。Python・JNI・UniFFI はこれらを呼ぶファサードであり、意味分岐を複製しない。パニックはプラットフォーム例外ではなく安定した `internal_invariant` エラーエンベロープへ閉じる。

```mermaid
flowchart LR
    subgraph FRONT["解析・意味化・ロック"]
        SRC["document / parser / clause\nnumeric_range / chunk_title\n原文保持の字句・節"]
        EVID["noun_phrase / attachment\nrelation_reference\n意味中立の根拠"]
        MACRO["macro_resolution / parameter_binding\nmacro_expansion / macro_seed\nmacro_definition / plugin_names"]
        SEM["semantic_association / instruction / document\ncomposition / geometry\nshape_constraint / fluctuation"]
        LOCK["compiler_lock\n正準な意味・4状態のロック"]
    end

    subgraph LOWER["射影・計画・楽譜化"]
        PROJ["execution_projection\n非正準時の sealed projection"]
        S15["stage15_transform\n意味の確定（中間フィルタ）"]
        PLAN["composition_plan / group_quantity\nplan_reference_extent"]
        RES["plan_resources\nhard policy + operational budget"]
        MAT["score_materialization / score_lowering\nscore_angle → compact Score"]
    end

    subgraph AUXBOX["オーサリング補助とアセット"]
        AUX["work_plan / visible_patch / completion_record\ncanvas_ratio / saijiki（v4）\nsaijiki_migration / nature-leaves-v2"]
    end

    SRC --> EVID --> MACRO --> SEM --> LOCK
    LOCK -->|"canonical_ready"| S15
    LOCK -->|"それ以外"| PROJ --> S15
    S15 --> PLAN --> RES --> MAT
    AUX -.->|"下絵印字・hole patch・語彙・プラグイン定義"| SRC
```

`inku-ddl` の入口は `compile_ddl_to_score_with_resources`（`compiler_execution.rs`）で、元の `NormalizedDdlDocument` を一度だけコンパイルしてから、中間フィルタ（`stage15_transform`）、Plan、資源選択、materialize を順に行う。原文・来歴・Macro 定義（`plugin_names`・`nature-leaves-v2` を含む）の照合はロック構築時に済ませ、中間フィルタへ渡すのはロック検証済みの意味だけである。

`inku-render` では `render.rs` が唯一の全体統率で、`render_with_resources` は `checked_performance` で Score の版を見分け、compact Score を `typed_performance`（recipe からの個体化と `arrangement_performance`）へ、旧 Score を従来の `anchor_execution`（`anchor_schedule` による依存順）へ振り分ける。

内部モジュールは役割ごとに分かれる。geometry 群（`geometry`、`affine`、`affine_geometry`、`arc`、`cloudform`、`fill_geometry`、`surface_geometry`、`free_line`、`joint_relation`）は副作用のない点列計算、material 群（`marks`、`mark_paths`、`stroke`、`flat_brush`、`fills`、`accepted_fills`、`surfaces`、`support`、`materials`、`ink_spread`）は痕・筆致・面と支持体の相互作用、canvas 群（`ground`、`ground_patterns`、`layers`、`palette`）は地・存在感・色割当を担う。`compat_clip` と `render_fill_scopes` は塗りの境界クリップと描画順、`svg.rs` は小さい文書木と最終シリアライズを所有する。`geometry_export` は通常の SVG 経路から呼ばれない読み取り専用の geometry 境界である。`determinism.rs` は横断的に使われるがホストのエントロピーは作らない。

## ルーター分類

| ルーター | エンドポイント数 | 主責任 | 既定ガード |
|---|---:|---|---|
| `public` | 12 | health、info、カタログ、モデル、歳時記、プラグインプレビュー、参照資料、クライアント設定、デモ、第三者通知 | なし。health・info・第三者通知以外は個別ガード |
| `auth` | 4 | 認証設定、ログイン・ログアウト | なし。login 以外は個別ガード |
| `me` | 15 | プロフィール、ユーザー設定、各ユーザーストレージ | `_current_user` |
| `plugins` | 9 | プラグイン閲覧・検証・CRUD・有効化、Web から入れるパッケージ（JSON か zip）の検査・追加・書き出し・歳時記の絵の差し替え | `_current_user`、変更は管理者 |
| `settings` | 24 | サーバー全体設定、バックアップ、画像アップロードの警告 | `_admin_user` |
| `users` | 8 | ユーザー・グループ管理 | `_user_manager` |
| `history` | 24 | 履歴、SVG、サムネイル、印、ごみ箱、共有、成果物再作成、アニメーション・カード・作品パック書き出し、作品の物の四角、作品名 | `_current_user` |
| `lineage` | 9 | 系譜グラフ・グループ、記述ごとの組、昇格、奥書 | `_current_user` |
| `render` | 17 | compose、interpret、render-score/svg、paint、paint stream、構図の範囲、宣言比の読取、DDL 書き出しの取込・v2 移行、てざわり・支持体・配色の候補と差し替え、はめ込み | `_current_user` |
| `feedback` | 3 | 未読語 | `_current_user` |
| `description` | 2 | 記述の音数・音節 | `_current_user` |
| `chatgpt` | 12 | 本人の接続状態・認可・プロフィール・モデル公開設定 | `_current_user`、操作は本人所有者判定 |
| `pipeline` | 22 | キャンバス形式、画像の受取、variation の開始・取得・記述からのフォーク、variation が送ったシステムプロンプト、実行コマンド、作者 DDL、補完の範囲の状態、履歴リンク・フォーク、作品の DDL 書き出し（名指すプラグイン定義つき）、旧作品の読取・フォーク、プロバイダー観測 | 各ルートで `_current_user`。プロバイダー観測はさらに developer mode だけ |

ルーター定義上の合計は161（`render` の `POST /api/ddl-export/import` を含む）。推敲の変奏シード採番と Vision の助言の入口は廃止した。公開 allowlist は `/health`、`/api/info`、`/api/auth/login`、`/api/notices`、`/api/notices/{notice_id}` の5パスである（`test_route_authorization.py`）。通知の2つは固定した配布ライセンスの読取りだけを提供し、任意ファイルや本人情報を返さない。それ以外はログインに必要な入口だけを公開する。

なお、自動テストの正本である `test_route_authorization.py` の `EXPECTED_ROUTE_COUNT` と稼働アプリの OpenAPI から作った `tests/data/api-surface-baseline.json` は 160 オペレーション（229 スキーマ）を記録しており、追加された `POST /api/ddl-export/import` 分の1件差は `known-differences.ja.md` に記録している。OpenAPI（`/docs`）はルーターごとに1つのタグ（13）を付け、すべてのルートに要約と説明を、引数と要求・応答の欄に英語の説明を持つ（v2.15.243 から）。

## 主要フロー

- `/api/paint`、`/api/paint/stream`、`/api/interpret`、`/api/compose` は `pipeline_compat.py` を通って同じ `PipelineService` を使う。ストリームは実行を読み直して `sketch`・`stage1`・`score`・`done` を順に知らせ、最初のイベントの後の失敗を本文の `error` イベントで返す。補完案の承認が要る場合、ストリーム以外の3つは 409 と現在のビューを返し、ストリームは最初のイベントより前なら 409、後なら `error` イベントを返す。記述起点の開始は札を切った記述だけをコアへ渡し、札だけの記述を 400 で断る。
- `/api/pipeline/variations` は記述、direct DDL、画像（`kind: image`、`/api/pipeline/images` が預けた一時 ID）から variation を始め、`/executions/{id}/commands` が作者の操作（承認・辞退・補完要求・再生成・演奏・取消し）を、`/executions/{id}/author-ddl` が DDL 編集を受ける。設定が変わる DDL 編集は元を変えず親付きの variation を新設する。`/variations/{id}/fork-description` は記述を変えた子を返す。`/placement-states` は置きの句の状態を、`/placement-rewrite` は `drag` で動かした原文、結び直しの控え、または `refit` で直した原文と控えを返す。どちらも保存せず、実行を始めない。Web は所有者に結び付けて署名した `placement_draft` を次の要求に添える。Server は下書きを保持しない。置き直しは `interactive` で実行を返し、既存の進捗照会・停止・描画を使う。子の筆致制限は要求の `wild` で決め、省略か null なら制限ありとする。Web は作品の記録の値を送る。
- 保存作品の差し替え（`/api/render-tool-variant` 等）とはめ込み（`/api/render-canvas-fit`）は共有コアの `saved_variants` で、実行を作らずに子を描く。
- `/api/pipeline/history/{id}` は共有パイプラインで保存した作品の variation・リビジョンを返し、`/history/{id}/fork` はその時点の設定・ホストコンテキスト・Macro 定義から派生する。`/history/{id}/ddl-export` は作品の可視 DDL を、それが名指すプラグイン定義とともに書き出す。`/legacy/{id}` と `/legacy/{id}/fork` はリンクを持たない旧作品を読み、元行を変えずに派生する。
- `/api/render-score` と `/api/render-svg` は Score の版で分かれ、compact Score は `ProductPipelineEffects.replay`、0.10未満は core の plain render に直接渡す。
- プロバイダー／モデルはリクエスト指定、ユーザーの段ごとの設定、マニフェストの既定を `resolved_stage_model` で解決する。

## 根拠対応

| 図要素 | Evidence ID | 根拠 |
|---|---|---|
| app/ルーター/deps | `SYS-API`, `API-ROUTERS`, `API-AUTH` | `api.py`, `api_core/routers`, `pipeline_api.py:pipeline_router`, `deps.py` |
| パイプラインホスト | `PIPE-HOST`, `PIPE-LIMITS`, `API-LIMIT`, `PIPE-IMAGE` | `pipeline_runtime.py`, `pipeline_api.py`, `pipeline_candidate.py`, `pipeline_product.py`, `pipeline_settings.py`, `pipeline_defaults.py`, `pipeline_images.py` |
| 差し替え | `PIPE-REFINE` | `routers/render.py` |
| 共有 Rust コア | `SYS-CORE`, `PIPE-MACHINE`, `PIPE-TYPED-DDL`, `PIPE-LOWER`, `PIPE-RENDER`, `PIPE-WIRE`, `PIPE-DISPLAY` | `core/Cargo.toml`, 各 crate の `Cargo.toml` と `lib.rs` |
| 旧 Score 互換 | `PIPE-COMPAT` | `persistence/legacy_score_backfill.py`, `render_engines/default/adapter.py` |
| 永続化 | `PIPE-HISTORY`, `SYS-DB`, `DATA-MIGRATION`, `DATA-AUTHORITY` | `pipeline_product.py:save_result`, `db.py`, `persistence/*`, `provider_observation.py` |
| 共有ラスタライザ | `SYS-FILES` | `shared/src/inku_analysis/rasterizer.py`, `api_core/thumbnails.py` |

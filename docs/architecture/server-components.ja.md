# サーバー構成要素（Server components）

## API 面

`api.py` はプロセス全体の組立てを持ち、エンドポイント本体は用途別ルーターと共有パイプラインルーターへ分かれる。ルーター単位の既定 dependency と個別 dependency の両方が認可を作る。`test_route_module_split.py` は稼働ルートの `endpoint.__module__` を検査し、エンドポイントが `api.py` へ戻る退行を防ぐ。本人用 ChatGPT ルーターは OAuth・プロフィール・カタログの公開境界を持ち、専用の認証・保存・移送・ランタイム・プロバイダーモジュールへ接続する。

```mermaid
flowchart TD
    API_PY["api.py\napp / lifespan / middleware"]
    PUB["public ルーター"]
    AUTH["auth ルーター"]
    ME["me ルーター"]
    PLUGINS["plugins ルーター"]
    SETTINGS["settings ルーター"]
    USERS["users ルーター"]
    HISTORY["history ルーター"]
    LINEAGE["lineage ルーター"]
    RENDER["render ルーター"]
    FEEDBACK["feedback ルーター"]
    DESC["description ルーター"]
    CHATGPT["chatgpt ルーター"]
    PIPELINE["pipeline_api.py\n/api/pipeline ルーター"]
    DEPS["api_core/deps.py\nセッション・権限グループガード"]
    SHARED["api_core state/models/common/rendering"]
    COMPAT["pipeline_compat.py\n互換投影"]
    SERVICE["pipeline_runtime.py\nPipelineService シングルトン"]
    DB["db.py\n互換・合成ファサード"]

    API_PY -->|"include_router"| PUB
    API_PY -->|"include_router"| AUTH
    API_PY -->|"include_router"| ME
    API_PY -->|"include_router"| PLUGINS
    API_PY -->|"include_router"| SETTINGS
    API_PY -->|"include_router"| USERS
    API_PY -->|"include_router"| HISTORY
    API_PY -->|"include_router"| LINEAGE
    API_PY -->|"include_router"| RENDER
    API_PY -->|"include_router"| FEEDBACK
    API_PY -->|"include_router"| DESC
    API_PY -->|"include_router"| CHATGPT
    API_PY -->|"include_router(pipeline_router(...))"| PIPELINE
    AUTH --> DEPS
    ME --> DEPS
    PLUGINS --> DEPS
    SETTINGS --> DEPS
    USERS --> DEPS
    HISTORY --> DEPS
    LINEAGE --> DEPS
    RENDER --> DEPS
    FEEDBACK --> DEPS
    DESC --> DEPS
    CHATGPT --> DEPS
    PIPELINE -->|"_current_user"| DEPS
    PUB --> SHARED
    RENDER --> SHARED
    RENDER --> COMPAT
    COMPAT --> SERVICE
    PIPELINE --> SERVICE
    HISTORY --> SHARED
    SHARED --> DB
```

依存方向は `api.py → routers → api_core 共有モジュール / ドメインモジュール` である。`server/src/inku_server/api_core/routers/` から `inku_server.api` への import 検索は0件だった。共有パイプラインのサービスは `pipeline_runtime.py` が遅延生成するプロセス内のシングルトンで、render ルーターの互換経路と `/api/pipeline` ルーターの両方が同じサービスを使う。

## 処理面

```mermaid
flowchart LR
    RENDER_ROUTER["render ルーター\n/api/paint(/stream)・interpret・compose"]
    PIPE_ROUTER["/api/pipeline ルーター"]
    COMPAT["pipeline_compat.py\nリクエスト → オプション・結果の投影・冪等再送"]
    SERVICE["PipelineService\nスレッドプール・保持実行・effect 段数"]
    EXEC["CandidateExecution\n1実行の直列化"]
    BINDING["PipelineBinding\ninku_render wheel\nstep / render_saved / 解決済みの色 / canvas / Macro catalog\nsaved_variants / chunk_moves / image"]
    IMAGES["pipeline_images.py\n画像の受取・見比べの画"]
    VARIANT_ROUTE["render ルーター\n差し替え・はめ込み・構図の範囲"]
    CORE["共有 Rust コア\ninku-pipeline + inku-ddl + inku-render"]
    EFFECTS["ProductPipelineEffects\nprepare / provider_for / render_options / save_result / replay"]
    SETTINGS_ADAPTER["pipeline_settings.py\ncanvas・資源上限・管理者設定"]
    DEFAULTS["pipeline_defaults.py\n既定マニフェスト"]
    MACRO["macro_catalog.py\n新作用 Macro catalog"]
    PROVIDER["pipeline_provider.py\nSingleAttemptProvider"]
    OBS["provider_observation.py\ndeveloper mode の記録"]
    STORE["persistence/variation_authority.py\nVariationAuthorityStore"]
    DB["db.py\nadd_item / render_hash_for_item"]
    FILES["api_core/rendering.py\nファイルキュー・サムネイル"]
    SCORE_ROUTE["render ルーター\n/api/render-score・render-svg"]
    SAVED["saved_score_compat.py\n0.10未満の構造互換"]
    ADAPTER["render_engines/default/adapter.py\n旧 Score の1回呼出しアダプター"]

    RENDER_ROUTER --> COMPAT --> SERVICE
    PIPE_ROUTER --> SERVICE
    SERVICE --> EXEC --> BINDING --> CORE
    SERVICE --> EFFECTS
    EFFECTS --> SETTINGS_ADAPTER
    EFFECTS --> DEFAULTS
    EFFECTS --> MACRO
    EFFECTS --> PROVIDER
    PROVIDER -.->|"指定時だけ"| OBS
    EXEC -->|"CAS 保存・実行スナップショット"| STORE
    EFFECTS -->|"履歴行"| DB
    EFFECTS -->|"履歴リンク + サイドカー"| STORE
    EFFECTS --> FILES
    PIPE_ROUTER -->|"POST /images"| IMAGES
    EFFECTS -->|"画像の参照・見比べの画"| IMAGES
    VARIANT_ROUTE --> BINDING
    SCORE_ROUTE -->|"0.10〜0.24"| EFFECTS
    SCORE_ROUTE -->|"0.10未満"| SAVED --> ADAPTER --> BINDING
```

正規経路は、ルーター → `pipeline_compat.py`（または HTTP の `/api/pipeline`）→ `PipelineService` → `CandidateExecution` → ネイティブ wheel の `step` である。`CandidateExecution` は1実行の呼出しを直列化し、コアが返した effect を `ProductPipelineEffects` へ渡して1回ずつ実行し、結果をコアへ返す。effect ごとの次スナップショットは `VariationAuthorityStore` へ compare-and-set で保存され、ワーカー交代後も保存済みスナップショットから再開できる。クライアントはスナップショット、authority サイドカー、effect 結果、資源ポリシーを送れず、`render` コマンドも直接は受けない（ホストが信頼済みオプションを付けた `perform` だけ）。

`ProductPipelineEffects` は意味を決めない5つのホスト責任を持つ。`prepare` はオプション検証、指示文言語、Macro catalog、キャンバス、シード、色カタログと解決済みの色、段ごとのモデルの解決を行う（画像の実行では Vision のモデルと `image` の設定を足す）。`provider_for` はコアが要求したアクションを `SingleAttemptProvider` で1回だけ送り、経過時間とプロバイダー失敗を実行コンテキストへ記録する。要求本文と答えの読みは共有コアの `provider_wire` が作り、画像の実行では実行中メモリにある画像を参照どおりに添える。

`render_options` は保存済みスナップショットから信頼済み render オプションを組む。`save_result` は演奏を履歴行と履歴リンクへ保存する（画像起点の作品は来歴と `image_ddl` も）。`replay` は compact Score を保存ポリシーで演奏し直す。`pipeline_images.py` は画像を受け取って実行中メモリに預け、コアの `draw_image_review` effect に、実描画と同じ設定で描いた見比べの画（`pipeline_image_review_svg` → resvg の PNG）を返す。

保存作品のてざわり・支持体・配色の差し替えとはめ込み（`/api/render-tool-variant`、`/api/render-ground-variant`、`/api/render-color-arrangement` と各 `plan`、`/api/render-canvas-fit`）は、実行を作らずにネイティブ wheel の共有コアの規則（`saved_variants`）を呼ぶ。取り合わせと AI 自動推敲は 2026-11-13 に外した。前の AI 自動推敲の子の辺の手の記録（`ai_move`）と、派生の種類 `laws_change`・`chunk_move` は残り、記述固定もそのまま効く。

0.10未満の旧 Score の再演だけは `saved_score_compat.py` の構造互換を通り、`api_core/rendering.py` → `render_engines` レジストリ → `default/adapter.py` → ネイティブ wheel の `render` を1回呼ぶ。`renderer.py` は SVG だけを必要とする既存呼出し元の互換ファサードで、同じレジストリへ委譲する。旧 `interpreter.py`、`composer.py`、`ddl_expander.py`、`coerce/compose.py`、`coerce/normalize.py` は削除済みで、`coerce/` に残るのは保存済み観測記録の互換（`observability.py`）だけである。

## 永続化面

```mermaid
flowchart TD
    CALLERS["ルーター / サービス / テスト"]
    FACADE["db.py\n互換・合成"]
    STARTUP["config / engine / schema\nmigrations / legacy_schema\ninvariants / backup"]
    SECURITY["access / accounts / groups\nsessions / identities"]
    PRODUCT["settings / history / search\nlineage / okugaki.py / feedback"]
    AUTHORITY["variation_authority\nauthority・アクション ACK・実行スナップショット・履歴リンク"]
    OBSERVATION["provider_observation.py\ndeveloper mode の送受信記録"]
    SQLITE[("正本 SQLite")]

    CALLERS --> FACADE
    FACADE --> STARTUP
    FACADE --> SECURITY
    FACADE --> PRODUCT
    CALLERS -->|"パイプラインホスト"| AUTHORITY
    CALLERS -->|"パイプラインホスト"| OBSERVATION
    STARTUP --> SQLITE
    SECURITY --> SQLITE
    PRODUCT --> SQLITE
    AUTHORITY --> SQLITE
    OBSERVATION --> SQLITE
```

`db.py` は既存呼出し元を一度に書き換えないための公開互換ファサードであり、同時に呼出し時依存を組み立てる合成の継ぎ目である。`persistence/schema.py` が ORM スキーマ、`config.py` と `engine.py` が SQLite 専用設定と接続 PRAGMA、`migrations.py` が版管理付きレジストリと起動判定、`backup.py` と `invariants.py` がスナップショットとデータ損失ガードを所有する。ドメイン CRUD とクエリは変更理由ごとのモジュールが所有する。共有パイプラインの状態（variation authority、アクション ACK、実行スナップショット、履歴リンク）は `persistence/variation_authority.py` が、developer mode のプロバイダー送受信記録は `provider_observation.py` が、ファサードを通らずに所有する。

現在の `db.py` に直接 SQL、トランザクション、マイグレーションセッション、メタデータ作成、commit、flush の実装所有者は残らない。互換の再公開と薄い委譲は意図した境界であり、参照元がゼロと証明されたものだけを削除する。新しい永続化処理をファサードへ戻さないことは、単なる行数削減より優先する。

## Rust コア内部

```mermaid
flowchart LR
    PYBIND["inku-render-python\nCPython: render + pipeline_*"]
    JNI["inku-render-android\nJNI: render + raster + pipeline"]
    UNIFFI["inku-pipeline-uniffi\nバイトファサード\nstep / canvas / 解決済みの色 / Macro catalog\nrender_saved / app_logic\nsaved_variants / chunk_moves / provider_wire / display"]
    PIPE["inku-pipeline\nmachine / protocol / authority\nprompts / core_boundary / hole_completion / replay\ncomposition / laws / colors / image_ddl / provider_wire\nsaved_variants / chunk_moves / identity"]
    APPLOGIC["inku-app-logic\n生成機械の外の共有アプリ規則\n作品パック・接続名札等"]
    DDL["inku-ddl\n型付きコンパイラ / 中間フィルタ / Plan / materializer\n下絵 / visible patch / 画面比の宣言 / 歳時記アセット"]
    DISPLAY["inku-display\nSkia の画面表示（skia feature は任意）"]
    DISPLAY_GPU["inku-display-gpu\nmacOS の拡大の窓（Graphite、別プロセス）"]
    SCORE["inku-score\nScore 型 / 正準ダイジェスト / 互換性\ncanvas レジストリ / 資源 authority"]
    RENDER["inku-render\nrender / checked + typed performance\ngeometry / marks / surfaces / SVG"]
    RASTER["inku-svg-raster\nSVG → premultiplied RGBA8"]

    PYBIND --> UNIFFI
    PYBIND --> RENDER
    PYBIND --> SCORE
    JNI --> UNIFFI
    JNI --> RENDER
    JNI --> RASTER
    UNIFFI --> PIPE
    UNIFFI --> APPLOGIC
    UNIFFI --> DDL
    UNIFFI --> SCORE
    UNIFFI --> RENDER
    PIPE --> DDL
    PIPE --> RENDER
    PIPE --> SCORE
    DDL --> SCORE
    RENDER --> SCORE
    UNIFFI -.->|"display feature"| DISPLAY
    DISPLAY --> RASTER
    DISPLAY_GPU -->|"graphite feature"| DISPLAY
```

11 crate のうち7つのホスト非依存 crate（`inku-score`、`inku-ddl`、`inku-pipeline`、`inku-app-logic`、`inku-render`、`inku-svg-raster`、`inku-display`）は `#![forbid(unsafe_code)]` で、残る4つ（`inku-pipeline-uniffi`、`inku-render-python`、`inku-render-android`、`inku-display-gpu`）は薄いアダプターかホスト用のプログラムである。`inku-display` の Skia は任意の feature で、Apple は UniFFI、Android は JNI の `display` feature から取り込む。`inku-display-gpu` は macOS が別プロセスとして起動し、標準入出力で窓の要求とピクセルを受け渡す。

依存は一方向である。`inku-score` が最下層で Score 型と資源 authority を持ち、`inku-ddl` と `inku-render` は互いに依存しない。`inku-pipeline` が両者を結び、`inku-app-logic` は生成の機械の外の共有アプリ規則を持つ。UniFFI・Python・JNI はこれらを呼ぶファサードであり、意味分岐を複製しない。パニックはプラットフォーム例外ではなく安定した `internal_invariant` エラーエンベロープへ閉じる。

```mermaid
flowchart LR
    SRC["document / parser / clause / numeric_range\n原文保持の字句・節"]
    EVID["noun_phrase / attachment\nrelation_reference\n意味中立の根拠"]
    MACRO["macro_resolution / macro_parameter_binding\nmacro_expansion / macro_seed / macro_definition"]
    SEM["semantic_association / semantic_instruction\nsemantic_document / composition\ngeometry / shape_constraint / fluctuation.rs"]
    LOCK["compiler_lock\n正準な意味・4状態のロック"]
    PROJ["execution_projection\n非正準時の sealed projection"]
    S15["stage15_transform\n意味の確定（中間フィルタ）"]
    PLAN["composition_plan / group_quantity\nplan_reference_extent"]
    RES["plan_resources\nhard policy + operational budget"]
    MAT["score_materialization / score_lowering\nscore_angle → compact Score"]
    AUX["work_plan / visible_patch / completion_record\ncanvas_ratio / saijiki\nオーサリング補助とアセット"]

    SRC --> EVID --> MACRO --> SEM --> LOCK
    LOCK -->|"canonical_ready"| S15
    LOCK -->|"それ以外"| PROJ --> S15
    S15 --> PLAN --> RES --> MAT
    AUX -.->|"型を埋める印字・hole patch・語彙"| SRC
```

`inku-ddl` の入口は `compile_ddl_to_score_with_resources`（`compiler_execution.rs`）で、元の `NormalizedDdlDocument` を一度だけコンパイルしてから、中間フィルタ（`stage15_transform`）、Plan、資源選択、materialize を順に行う。原文・来歴・Macro 定義の照合はロック構築時に済ませ、中間フィルタへ渡すのはロック検証済みの意味だけである。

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
| `render` | 16 | compose、interpret、render-score/svg、paint、paint stream、構図の範囲、てざわり・支持体・配色の候補と差し替え、はめ込み | `_current_user` |
| `feedback` | 3 | 未読語 | `_current_user` |
| `description` | 2 | 記述の音数・音節 | `_current_user` |
| `chatgpt` | 12 | 本人の接続状態・認可・プロフィール・モデル公開設定 | `_current_user`、操作は本人所有者判定 |
| `pipeline` | 22 | キャンバス形式、画像の受取、variation の開始・取得・記述からのフォーク、variation が送ったシステムプロンプト、実行コマンド、作者 DDL、補完の範囲の状態、履歴リンク・フォーク、作品の DDL 書き出し（名指すプラグイン定義つき）、旧作品の読取・フォーク、プロバイダー観測 | 各ルートで `_current_user`。プロバイダー観測はさらに developer mode だけ |

合計160。推敲の変奏シード採番と Vision の助言の入口は廃止した。公開 allowlist は `/health`、`/api/info`、`/api/auth/login`、`/api/notices`、`/api/notices/{notice_id}` の5パスである（`test_route_authorization.py`）。通知の2つは固定した配布ライセンスの読取りだけを提供し、任意ファイルや本人情報を返さない。それ以外はログインに必要な入口だけを公開する。

ルーター別の件数は、稼働アプリのルートを `test_route_authorization.py` と同じ数え方（`iter_route_contexts`）でエンドポイントのモジュールごとに数えた現行値である。合計の正本は `test_route_authorization.py` の `EXPECTED_ROUTE_COUNT`（160）で、稼働アプリの OpenAPI から作った `tests/data/api-surface-baseline.json` も 160 オペレーション（229 スキーマ）を記録する。OpenAPI（`/docs`）はルーターごとに1つのタグ（13）を付け、すべてのルートに要約と説明を、引数と要求・応答の欄に英語の説明を持つ（v2.15.243 から）。

## 主要フロー

- `/api/paint`、`/api/paint/stream`、`/api/interpret`、`/api/compose` は `pipeline_compat.py` を通って同じ `PipelineService` を使う。ストリームは実行を読み直して `sketch`・`stage1`・`score`・`done` を順に知らせ、最初のイベントの後の失敗を本文の `error` イベントで返す。補完案の承認が要る場合、ストリーム以外の3つは 409 と現在のビューを返し、ストリームは最初のイベントより前なら 409、後なら `error` イベントを返す。記述起点の開始は札を切った記述だけをコアへ渡し、札だけの記述を 400 で断る。
- `/api/pipeline/variations` は記述、direct DDL、画像（`kind: image`、`/api/pipeline/images` が預けた一時 ID）から variation を始め、`/executions/{id}/commands` が作者の操作（承認・辞退・補完要求・再生成・演奏・取消し）を、`/executions/{id}/author-ddl` が DDL 編集を受ける。設定が変わる DDL 編集は元を変えず親付きの variation を新設する。`/variations/{id}/fork-description` は記述を変えた子を、`/completion-range-states` は DDL エディタが示す補完の範囲の状態を返す。
- 保存作品の差し替え（`/api/render-tool-variant` 等）とはめ込み（`/api/render-canvas-fit`）は共有コアの `saved_variants` で、実行を作らずに子を描く。
- `/api/pipeline/history/{id}` は共有パイプラインで保存した作品の variation・リビジョンを返し、`/history/{id}/fork` はその時点の設定・ホストコンテキスト・Macro 定義から派生する。`/history/{id}/ddl-export` は作品の可視 DDL を、それが名指すプラグイン定義とともに書き出す。`/legacy/{id}` と `/legacy/{id}/fork` はリンクを持たない旧作品を読み、元行を変えずに派生する。
- `/api/render-score` と `/api/render-svg` は Score の版で分かれ、compact Score は `ProductPipelineEffects.replay`、0.10未満は `saved_score_compat.py` を通る。
- プロバイダー／モデルはリクエスト指定、ユーザーの段ごとの設定、マニフェストの既定を `resolved_stage_model` で解決する。

## 根拠対応

| 図要素 | Evidence ID | 根拠 |
|---|---|---|
| app/ルーター/deps | `SYS-API`, `API-ROUTERS`, `API-AUTH` | `api.py`, `api_core/routers`, `pipeline_api.py:pipeline_router`, `deps.py` |
| パイプラインホスト | `PIPE-HOST`, `PIPE-LIMITS`, `API-LIMIT`, `PIPE-IMAGE` | `pipeline_runtime.py`, `pipeline_api.py`, `pipeline_candidate.py`, `pipeline_product.py`, `pipeline_settings.py`, `pipeline_defaults.py`, `pipeline_images.py` |
| 差し替え | `PIPE-REFINE` | `routers/render.py` |
| 共有 Rust コア | `SYS-CORE`, `PIPE-MACHINE`, `PIPE-TYPED-DDL`, `PIPE-LOWER`, `PIPE-RENDER`, `PIPE-WIRE`, `PIPE-DISPLAY` | `core/Cargo.toml`, 各 crate の `lib.rs` |
| 旧 Score 互換 | `PIPE-COMPAT` | `saved_score_compat.py`, `render_engines/default/adapter.py` |
| 永続化 | `PIPE-HISTORY`, `SYS-DB`, `DATA-MIGRATION`, `DATA-AUTHORITY` | `pipeline_product.py:save_result`, `db.py`, `persistence/*`, `provider_observation.py` |
| 共有ラスタライザ | `SYS-FILES` | `shared/src/inku_analysis/rasterizer.py`, `api_core/thumbnails.py` |

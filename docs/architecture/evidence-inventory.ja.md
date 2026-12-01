# 根拠インベントリ

## スナップショット

| 項目 | 値 |
|---|---|
| 作成日 | 2026-08-10（JST）、全面更新 2026-08-17、Web・コアリファクタリング再照合 2026-08-24、SQLite 永続化リファクタリング完了を再照合 2026-08-27、Typed DDL Step 8 完了を再照合 2026-09-02、共有 Rust パイプライン cutover 後の全面再照合 2026-09-25、2026-10-24 までのコア更新を再照合 2026-10-24、2026-12-01 時点の現行実装へ全面再照合 2026-12-01 |
| ソースブランチ / 実装コミット | `main` / `1b6802193e7c7acdd10a67617dc03ac3bee62bd2`（本書更新前の実装ベースライン） |
| ソース状態 | 実装ベースラインでは clean。2026-12-01 の更新は文書だけで、実装を変えない |
| Project Context | `PROJECT_CONTEXT.ja.md`（版の表は正本を名指す。`known-differences.ja.md` F-13・F-14） |
| 日本語仕様 | `SPEC.ja.md`、文書版 `v1.92.0` |
| Web / アプリ | `web/APP_VERSION` = `v2.15.452`、`web/BUILD_NUMBER` = `1528` |
| Render Engine | `default` / `104`（`core/crates/inku-render/src/lib.rs`）、コア API `0.1.0` |
| DDL | `ddl_version=31` / `ddl_engine_version=79`（`server/src/inku_server/layer_versions.py`） |
| 共有パイプラインバインディング | binding `1.1.0`、protocol `1.0.0`（`pipeline_candidate.py:PipelineBinding` が一致を要求） |
| Score | 新作は resource-aware な compact 0.10 を基準に、使う表現に応じた最小版（0.10〜0.24）。旧作品の 0.1.0〜0.9.0 と版なし成果物は互換読取 |
| Android | `android/VERSION` = `2.1.4-android.106`、`android/BUILD_NUMBER` = `148533`、Room スキーマ 18、共有 Rust パイプラインと同梱コアの Render Engine |
| Apple（macOS / iPad / iPhone） | `apple/VERSION` = `1.1.6`、`apple/BUILD_NUMBER` = `22`（サーバー／Web と別の採番）、GRDB 物理スキーマ v13、`InkuMac` + `InkuIOS`、UniFFI で共有 Rust コア |
| サーバー DB | マイグレーションレジストリ version 10（`remove_legacy_history_fts`） |
| サーバー API | 160 ルート（`test_route_authorization.py` の `EXPECTED_ROUTE_COUNT`）、公開 allowlist 5 パス |

「公開可否」は、この表の記述をそのまま公開できるかを示す。環境変数は名前だけを扱い、値、資格情報、実 DB、配備先固有の識別子は調査対象外とした。

## インベントリ

| ID | 要素／境界 | 責任 | 実装上の根拠 | 仕様上の根拠 | 信頼度 | 公開可否 |
|---|---|---|---|---|---|---|
| SYS-USER | 作者・利用者 | 記述（型で描く・言葉で描く）、画像（サーバー・Web の画像タブ）、直接 DDL、補完案の承認、明示的な派生（推敲）、作品名、作品パック（`.inkupack`）の入出力、設定、書き出しを開始する | `web/src/routes/+page.svelte`; `cli/src/inku_cli/cli.py`; `android/app/src/main/java/app/inku/mobile/ui/InkuApp.kt`; `apple/Sources/InkuMac/`; `apple/Sources/InkuIOS/` | `SPEC.ja.md` §7, §12.6.6, §12.6.7, §12.7.1, §23 | 確認済み | 公開可 |
| SYS-WEB | Web フロントエンド | SvelteKit UI、同一オリジン API プロキシ、ブラウザ状態、共有パイプライン実行の表示と作者操作の転送 | `web/src/routes/+page.svelte`; `web/src/hooks.server.ts`; `web/src/lib/features/pipeline/`; `web/package.json` | §7, §12.7.1, §21 | 確認済み | 公開可 |
| SYS-CLI | CLI | 公開 HTTP API クライアント、機能試験とベンチ補助。画像から描く `paint --image` は `/api/pipeline/images` と `/api/pipeline/variations` を使う | `cli/src/inku_cli/cli.py` (`ApiClient`, parser); サーバー内部 import なし | §23 | 確認済み | 公開可 |
| SYS-ANDROID | Android | Kotlin / Compose UI、Room 履歴、プロバイダー転送、共有 Rust パイプライン・レンダラー・ラスタ・Skia 表示への JNI ホスト | `InkuRepository`; `AndroidWorkPipeline`; `SharedPipelineHost`; `NativePipelineBridge`; `SingleAttemptModelEffectProvider`; `AndroidRenderHost`; `RustArtworkRasterizer`; `AndroidDisplayRenderer`; `NativeDisplayBridge`; `InkuDatabase` | `android/ANDROID_SPEC.ja.md`; `SPEC.ja.md` §12.7.1 | 確認済み | 公開可 |
| SYS-MACOS | Apple アプリ（macOS / iPad / iPhone） | SwiftUI の UI（macOS `InkuMac` と iPad / iPhone `InkuIOS`）、GRDB 履歴（物理スキーマ v13）、プロバイダー転送、UniFFI で共有 Rust パイプライン・レンダラー・ラスタ・Skia 表示へ繋ぐホスト。サーバー API は呼ばない。macOS の拡大の窓は Apple silicon で別プロセスの Skia Graphite が描く | `apple/Sources/InkuMac/`; `apple/Sources/InkuIOS/`; `apple/Packages/InkuHost/Sources/InkuHost/{PipelineHost,ProviderTransport}.swift`; `apple/Packages/InkuCore/`; `apple/Packages/InkuPersistence/`; `core/crates/inku-display-gpu` | `apple/SWIFT_SPEC.ja.md`; `SPEC.ja.md` §12.7.1 | 確認済み | 公開可 |
| SYS-API | FastAPI アプリ | ミドルウェア、lifespan、用途別ルーターと共有パイプラインルーターの組立て | `server/src/inku_server/api.py` (`app`, `_lifespan`, `include_router`, `pipeline_router`, `register_pipeline_errors`) | §22; Project Context「server」 | 確認済み | 公開可 |
| SYS-CORE | 共有 Rust コア | Score 型、型付き DDL コンパイラ、制作ステートマシン、共有アプリの決まり、作品パック、Render Engine、SVG ラスタ、Skia の画面表示をホスト非依存に所有する | `core/Cargo.toml`（11 クレート）; `core/crates/{inku-score,inku-ddl,inku-pipeline,inku-app-logic,inku-render,inku-svg-raster,inku-display}` | §12.7.1, §12.14 | 確認済み | 公開可 |
| SYS-LLM | LLM プロバイダー | 写生、色カタログ選択、型を埋める（下絵）、言葉で描く（`description_ddl` の書く・見比べ）、構図の読み、法則の段、配色の段、作品名（`work_title`）、補完（known-hole）、画像からの色カタログ選び・DDL の書き・見比べ、奥書の外部推論 | `pipeline_provider.py` (`SingleAttemptProvider`, `resolved_stage_model`); `model_settings.py`; `vision_client.py`; 共有コア `provider_wire.rs`; Android `RoutingModelProvider` | §12.5–12.8 | 確認済み | 抽象化すれば可 |
| SYS-DB | サーバー DB | SQLite 正本とドメイン永続化（`persistence/` の 36 オーナーモジュール + `__init__.py`）。`db.py` は互換・合成ファサード | `persistence/{config,engine,schema,access,accounts,groups,sessions,identities,settings,history,search,history_search_index,lineage,ancestry,okugaki,feedback,variation_authority,work_title,workpack_history_fields}.py`; `provider_observation.py`; `db.py` | §21–22 | 確認済み | 公開可 |
| SYS-FILES | 作品ファイル領域 | SVG / JSON / DDL / 入力 / PNG の任意派生保存 | `api_core/rendering.py` (`_submit_history_artifact_save`); `pipeline_product.py:save_result` からのジョブ投入 | §21 | 確認済み | 抽象化すれば可 |
| SYS-LOG | ログ領域 | stdout とアプリ内ローテーションファイル。コンパイラ結果は診断の件数と安全な投影だけを記録する | `logging_setup.py` (`configure_logging`); `pipeline_product.py` (`pipeline_compiler_outcome`) | §21 | 確認済み | 抽象化すれば可 |
| SYS-BACKUP | DB バックアップ領域 | マイグレーション・手動・定時で共有する WAL 安全な SQLite スナップショットと世代管理 | `persistence/backup.py`; `db.py` の薄い委譲 | §22 | 確認済み | 抽象化すれば可 |
| DATA-MIGRATION | サーバースキーマライフサイクル | SQLite 専用事前検証、版付きレジストリ（v1 旧ベースライン → v2 共有パイプライン sidecar → v3 プロバイダー観測 → v4 単一の DDL 本文 → v5 画像入力の記録 → v6 `all_works_in_history` → v7 `draw_options_history` → v8 `work_title_history` → v9 `history_search_text` → v10 `remove_legacy_history_fts`）、許可済み旧フィンガープリント、単一ライター移行、PK / 正本履歴バイト不変条件、fail-closed | `persistence/{config,engine,migrations,legacy_schema,invariants,backup}.py`; 移植可能な永続化テスト | §22 | 確認済み | 公開可 |
| API-ROUTERS | ルーター群 | 用途別の 12 ルーターモジュールと `/api/pipeline` の共有パイプラインルーター。160 エンドポイント（件数の正本は `test_route_authorization.py` の `EXPECTED_ROUTE_COUNT`。ルーター別は `server-components.ja.md`） | `api_core/routers/{public,auth,me,plugins,settings,users,history,lineage,render,feedback,description,chatgpt}.py`; `pipeline_api.py:pipeline_router` | Project Context「server」 | 確認済み | 公開可 |
| API-AUTH | 認証・認可 | Bearer / Cookie セッション、権限グループガード、理由付きの公開 allowlist 5 パス。管理者でないリーダーは自分のユーザーグループの利用者だけを管理する。共有パイプラインルーターは `_current_user` を所有者として全操作へ渡す | `api_core/deps.py`; `routers/auth.py`; `routers/users.py`; `api.py`（`pipeline_router(_pipeline_service, _current_user, ...)`）; `test_route_authorization.py`; `test_a_leader_keeps_members_in_their_group.py` | §22 | 確認済み | 公開可 |
| API-LIMIT | 容量境界 | ボディ、リクエスト、描画、パイプラインワーカー・保持実行・effect 段数、エンベロープバイト、保存キュー、画像の受取（32 MiB、所有者ごとの一時 ID、待機 15 分）の上限 | `security.py`; `api_core/state.py`; `pipeline_api.py:PipelineService`; `pipeline_defaults.py` (`host_limits`, `envelope_limits`); `pipeline_images.py` | §12.6.6, §22 | 確認済み | 公開可 |
| PIPE-HOST | サーバーパイプラインホスト | 信頼済み設定・プロバイダー・保存 effect を共有コアへ供給し、実行スナップショットを直列化して保存する。画像の実行では受け取った画像を実行のメモリに置き、見比べの画を描く。意味分岐を持たない | `pipeline_runtime.py`; `pipeline_api.py:PipelineService`; `pipeline_candidate.py` (`PipelineBinding`, `CandidateExecution`); `pipeline_product.py:ProductPipelineEffects`; `pipeline_settings.py`; `pipeline_defaults.py`; `pipeline_compat.py`; `pipeline_images.py` | §12.6.6, §12.7.1 | 確認済み | 公開可 |
| PIPE-MACHINE | 共有制作ステートマシン | スナップショット + 入力エンベロープ → 次スナップショット + イベント + 最大 1 effect。再試行、フォールバック、authority 遷移、コンパイル契機を決める。入力は記述（型で描く・言葉で描く）・直接 DDL・画像・保存作品からの法則の手 | `core/crates/inku-pipeline/src/{machine,machine/image,description_ddl,protocol,authority,prompts,core_boundary,hole_completion,replay,byte_envelope}.rs`; `inku-pipeline-uniffi` (`step`) | §12.6.7, §12.7.1, §12.8 | 確認済み | 公開可 |
| PIPE-LIMITS | 資源 authority | hard policy と operational budget（既存 4 上限 + 新 6 上限）を解決し、作品へ保存し、個体化前に需要を検査する | `pipeline_defaults.py` (`ADDITIONAL_RESOURCE_LIMITS`); `limits.py` (`Limits`, `DEFAULT_LIMITS`); `pipeline_settings.py`; `inku-score/src/score_resources.rs`; `api_core/rendering.py:_limits_for_render`（再演） | §12.16 後段、Project Context「設計契約」 | 確認済み | 公開可 |
| PIPE-SKETCH | 写生 | 作者が選んだときだけ型を埋める（旧 Stage 1）前に場所と光を補う。失敗しても描画を止めない | `inku-pipeline/src/prompts.rs:build_sketch_prompt`; `machine.rs:finish_sketch`; `sketch.py`（保存済み状態の型だけ） | §12.6.1 | 確認済み | 公開可 |
| PIPE-CATALOG | 色カタログ自動選択 | `catalog_mode=auto` のときだけ記述からカタログを選び、失敗時は `default` へ落とす | `prompts.rs:build_catalog_selection_prompt`; `machine.rs:select_catalog`; `pipeline_product.py:prepare` | §12.7.1 | 確認済み | 公開可 |
| PIPE-S1 | 型を埋める（旧 Stage 1 下絵） | 記述から閉じた型の下絵 JSON を受け、可視 DDL へ決定的に印字する。コンパイラ不受理時は有限予算内で再正規化し、尽きたら描画可能な残部だけを採用候補にする | `prompts.rs` (`build_stage1_prompt_with_sketch`, `parse_stage1_response`); `inku-ddl/src/work_plan.rs` (`normalize_work_plan`, `print_work_plan`); `machine.rs` (`correct_stage1`, `residual_execution_preflight`) | §12.6, §12.8 | 確認済み | 公開可 |
| PIPE-COMPOSITION | 構図の読み | 型を埋める（下絵）の後に、記述が置き場所を言わない層の置き場所を記述から読み（`read_composition`、プロンプト `inku.composition-reading-prompt.v4`）、紙が見せられる値だけを数の範囲で印字する。保存作品の別の構図は可視 DDL だけから読み直す | `inku-pipeline/src/{composition_reading,composition,recompose}.rs`; `routers/render.py`（`/api/composition/ranges`） | §12.6.2, §12.6.3 | 確認済み | 公開可 |
| PIPE-LAWS | 法則の段 | 構図の後に、読み手が選んだ絵画・意匠・音楽の法則を当て、変えた層だけを数の形で印字し直してから確定する（`choose_laws`、プロンプト `inku.laws-prompt.v2`）。保存作品からの法則の手（入力 `SavedLaws`）と、作品に残す法則の記録（`laws_layers`・`laws_basis`）を持つ | `inku-pipeline/src/{laws,laws_record}.rs`; `inku-ddl/src/work_plan.rs`（数の印字） | §12.6.4 | 確認済み | 公開可 |
| PIPE-COLORS | 配色の段 | 法則の段の後に、色の法則から作品の配色を選び、描いた見え方（レンダラーの編集用 SVG から層ごとに見積もる）で地から見えない色や法則の成り立たない色を選び直す（`choose_colors`、プロンプト `inku.colors-prompt.v2`）。サーバーの記述起点の既定（2026-10-20） | `inku-pipeline/src/{colors,appearance}.rs` | §12.6.5 | 確認済み | 公開可 |
| PIPE-CANVAS | 画面比の宣言とはめ込み | 新しい DDL の 1 文目に組んだ比を宣言し（DDL 26 以降）、Score の `canvas.declared_ratio` に入れる。宣言は命令・文番号・種の材料にならない。宣言と違う比の紙では、ホストの `canvas_fit` で比を保って紙の中央にはめ込む（render engine 93 以降）。保存作品のはめ込みは保存 Score を版を変えずに描き直す | `inku-ddl/src/canvas_ratio.rs`; `inku-pipeline/src/{core_boundary,saved_variants}.rs`（`fit_render`）; `inku-render`（`CanvasSize.bleed`） | §19 | 確認済み | 公開可 |
| PIPE-TYPED-DDL | 型付き DDL コンパイラ | 可視 DDL のソース範囲、型付き意味文書、汎用 Macro の lock / binding / 有限展開、compiler lock（4 状態）、曖昧さの fail-closed 診断。形の無い文は、抱える穴が無ければ範囲つきの止める診断で名指して省く（DDL engine 71 以降） | `inku-ddl/src/{document,parser,clause,numeric_range,semantic_association,semantic_instruction,semantic_document,macro_resolution,macro_parameter_binding,macro_expansion,compiler_lock}.rs` (`compile_typed_ddl`) | §4.4–4.6, §12.4, §12.7 | 確認済み | 公開可 |
| PIPE-HOLE | 補完（known-hole 補完、旧 Stage 2） | 保存済み DDL の known hole と、作品の控え（A3）と比べて言葉だけを直した範囲を、範囲限定のパッチ候補として要求し、作者承認後に CAS 保存する。Score を出力しない | `machine.rs` (`complete_holes`, `hole_response`); `hole_completion.rs`; `completion_ranges.rs`; `inku-ddl/src/{visible_patch,completion_record}.rs`; `prompts.rs:build_hole_completion_prompt` | §12.7, §12.7.1 | 確認済み | 公開可 |
| PIPE-IMAGE | 画像から書く作品 | 記述の代わりに画像から始め（入力 `Image`）、Vision モデルが DDL を直接書く。コンパイラの所見で一度だけ聞き直し、ホストが描いた画と元の画像を見比べて一度直す（`select_image_catalog`・`write_image_ddl`・`draw_image_review`・`review_image_ddl`）。画像はコアに入らず、参照（形式・画素数・SHA-256・バイト数）だけを持つ | `inku-pipeline/src/{image_ddl,machine/image}.rs`; `provider_wire.rs`（画像の部品）; `pipeline_images.py`（サーバーの受取と見比べの画） | §12.6.6 | 確認済み | 公開可 |
| PIPE-WIRE | プロバイダーへの要求本文と答えの読み | OpenAI Responses・OpenAI 互換 chat・Anthropic Messages・Gemini の要求本文、スキーマ変換、画像の部品、答えの読み、ChatGPT でサインインの要求と SSE の読み・失敗の分類を共有コアが持つ（`inku.provider-wire.v1`）。ホストは鍵・HTTP・流量・観測だけを持つ | `inku-pipeline/src/provider_wire.rs`; `provider_wire/chatgpt.rs`; `pipeline_provider.py`; Android `providerWire`（JNI）; Apple `ProviderTransport.swift` | §12.5 | 確認済み | 公開可 |
| PIPE-REFINE | 保存作品の推敲の規則 | てざわり・支持体・配色の候補と差し替え（`inku.saved-variants.v1`）と、指示書のまとまり・まとまりの四角・作者が選んだ置き場への移し（`inku.chunk-moves.v1` の action `units`・`boxes`・`place`）を共有コアが持つ。saved variants はサーバー・Android・Apple が同じ規則を呼び、まとまりの 3 つの action は今はサーバーだけが呼ぶ。取り合わせ・AI 自動推敲・Vision 助言は 2026-11-13 に全アプリから廃止済み | `inku-pipeline/src/{saved_variants,retouch,chunk_moves}.rs`; `routers/render.py`; `composition_record.py` | §7.8; 削除した自律推敲の記録 | 確認済み | 公開可 |
| PIPE-MACRO | MacroDefinition | 汎用 Macro 定義、同梱 `Nature.leaves`、新作用カタログの解決。v2 ファイルと同梱の葉が名と note を渡し、旧文書の読み手は退役 | `inku-ddl/src/macro_definition.rs`; `NATURE_LEAVES_V2_JSON`; `inku-app-logic/src/macro_catalog.rs`; `macro_catalog.py`; `plugins/packages.py`（導入済みと同梱のパッケージ） | §4.5–4.6 | 確認済み | 公開可 |
| PIPE-S15 | 型付き中間フィルタ（旧 Stage 1.5） | `CanonicalReady` の meaning だけを受け、入力を検証して effective meaning の同一性を固定する（焦点と明示変奏は外した） | `inku-ddl/src/stage15_transform.rs` (`transform_stage15`); `compiler_execution.rs:prepare_stage15_execution` | §12.11, §12.13 | 確認済み | 公開可 |
| PIPE-LOWER | Plan・資源選択・実体化 | 検証済み effective meaning を一度だけ symbolic Plan へ下ろし、資源を選び、compact Score レシピへ写す。局所省略を診断に残す | `inku-ddl/src/{compiler_execution,composition_plan,plan_resources,score_materialization,score_lowering}.rs` (`compile_ddl_to_score_with_resources`) | §12.7, §12.16 後段, §18 | 確認済み | 公開可 |
| PIPE-COMPAT | 旧 Score 互換 | 0.10 未満の保存済み・外部 Score だけに構造的な既定、fill 表記の橋渡し、解決不能 relation の除去、記録上限を当てる。DDL や記述を受けない | `saved_score_compat.py:coerce_saved_score`; `coerce/observability.py`; `inku-score/src/compatibility.rs` | §12.14, §18 | 確認済み | 公開可 |
| PIPE-RENDER | Render Engine | Score、シード、解決済みホストオプション、資源 authority から SVG と描画メタデータを作る。compact Score は typed performance、旧 Score は従来の checked performance を通る | `inku-pipeline/src/core_boundary.rs` (`render_delivery`, `render_saved_score`); `inku-render/src/render.rs` (`render`, `render_with_resources`); `checked_performance.rs`; `typed_performance.rs`; `render_engines/default/adapter.py`（旧 Score 経路）; `inku-render-python`; `inku-render-android` | §12.14, §13.8 | 確認済み | 公開可 |
| PIPE-RASTER | SVG ラスタ表示 | 保存済み／演奏直後の正本 SVG をリソース非依存の premultiplied RGBA8 へ変換し、ピクセル形式・寸法・stride を明示する。サムネイルと PNG 書き出しはここを使う | `core/crates/inku-svg-raster`; `NativeRenderBridge`; `RustArtworkRasterizer` | §12.14; Android 仕様 | 確認済み | 公開可 |
| PIPE-DISPLAY | 画面表示 | 保存済み／現行 SVG を、Web の Chrome と同じ見え方で Skia に描く（照合表の外の作品は resvg）。Android と Apple の通常表示が使い、macOS の拡大の窓は Apple silicon で別プロセスの Skia Graphite が描く。保存 SVG とコアの演奏は変えない | `core/crates/inku-display`; `core/crates/inku-display-gpu`; `inku-pipeline-uniffi`・`inku-render-android` の `display` feature; Android `AndroidDisplayRenderer`; Apple `DisplayComposite.swift` | Android 仕様; Swift 仕様 | 確認済み | 公開可 |
| PIPE-3D | 実験的な 3D 表示の入力 | 保存作品から実験的な 3D 表示へ渡す入力（`inku.ddl3d.v1`）を共有コアが組む | `inku-pipeline/src/ddl3d.rs`; `web/src/lib/features/experimental-3d/` | Android 仕様; Swift 仕様 | 確認済み | 公開可 |
| PIPE-HISTORY | 履歴保存 | 共有パイプラインの演奏を履歴行へ保存し、authority revision とフォーク用 sidecar を link する。作品名（`work_title`）と作品パック（`.inkupack`）も扱う | `pipeline_product.py:save_result`; `db.py:add_item` ファサード; `persistence/{history,work_title,workpack_history_fields}.py`; `VariationAuthorityStore.link_history` | §12.7.1, §21; `persistence/workpack.ja.md` | 確認済み | 公開可 |
| DATA-AUTHORITY | Variation authority | origin・authority・revision の CAS、action ACK の冪等性、実行スナップショット、history link sidecar | `inku-pipeline/src/authority.rs`; `persistence/variation_authority.py` (`VariationAuthorityStore`); `persistence/schema.py`（`variation_authority`, `variation_authority_actions`, `pipeline_candidate_executions`, `pipeline_history_links`） | §12.7.1 | 確認済み | 公開可 |
| DATA-DH1 | `dh1` | 正規化した記述の同一性 | `identity.py:description_hash` | Project Context「設計契約」 | 確認済み | 公開可 |
| DATA-RH3 | `rh3` | Score、render seed、wild、エンジン、色カタログによるエディション同一性 | `db.py:render_hash_for_item`; `test_render_hash.py` | Project Context「設計契約」 | 確認済み | 公開可 |
| DATA-RH2 | legacy `rh2` | 旧エディションハッシュの互換保持 | `db.py:_legacy_render_hash_for_item`; `test_render_hash.py` | Project Context「設計契約」 | 確認済み | 公開可 |
| DATA-LINEAGE | 系譜ノード / 辺 | 明示された親と derivation kind だけを辺にする。過去の AI 自動推敲の子は辺に操作記録（`ai_move`）を持つ（2026-11-13 の廃止後も、過去の子記録は残る） | `LineageNodeRow`, `LineageEdgeRow`, `db.py:add_item`; `web/src/lib/features/history/ai-move.ts`; `test_lineage_acceptance.py` | §21、Project Context「設計契約」 | 確認済み | 公開可 |
| DATA-SAIJIKI | 歳時記 | 語彙の正本は共有コアのアセット。型を埋める（旧 Stage 1）投影、サーバーの表示表、Web／Android／Apple 歳時記、参照がそこから導出する | `core/crates/inku-ddl/assets/saijiki-v4.json`; `inku-ddl/src/saijiki.rs`; `saijiki.py`; `test_saijiki_api.py`; `test_saijiki_kt_is_current.py` | Project Context「語彙」 | 確認済み | 公開可 |
| DATA-FALLBACK | 層ごとの結果の記録 | 新作は写生を `sketch_state`、プロバイダー失敗を実行コンテキスト、コンパイラ結果と 4 診断を history link sidecar v2 へ残す。sidecar は補完の控え（`completion_ranges`）と法則の記録（`laws_layers`・`laws_basis`）も持つ。旧列 `interpret_fallback` / `compose_fallback` は旧作品の表示のためだけに残る | `pipeline_product.py` (`provider_for`, `save_result`); `variation_authority.py:history_link_records`; `db.py:HistoryRow`; `web/src/lib/composeFallback.ts` | §12.7.1, §12.8 | 確認済み | 公開可 |
| DATA-IMAGE | 画像入力の記録 | 画像から書いた作品は、来歴（`image_provenance`）とコアの記録（`image_ddl`。画像のバイト列は持たない）を履歴行に保存し、`input`・`source_text` は空にする。画像そのものは実行のメモリにだけ置く | `persistence/schema.py`（`HistoryRow.image_provenance`・`image_ddl`）; `persistence/migrations.py`（v5 以降）; `pipeline_images.py` | §12.6.6, §22 | 確認済み | 公開可 |
| WEB-FEATURES | Web 機能モジュール | ルートシェルから分離した Session・Work（画像タブを含む）・Batch・Demo・Refinement・Settings・history/lineage・viewport・pipeline オーナー、実験的 3D、ステートレス操作、責務特化キャンバス / 設定画面 | `web/src/routes/+page.svelte`; `web/src/lib/features/{session,work,batch,demo,run,history,canvas,settings,pipeline,experimental-3d}/`; `web/src/lib/components/{CanvasPanel,SettingsModal,DdlEditorDialog,PipelineStatus,InputPanel}.svelte`; 所有権テスト | §7.8、Project Context「web」 | 確認済み | 公開可 |
| WEB-REGISTRY | 3 設定登録簿 | localStorage、ユーザー設定、描画ペイロードを集約 | `persisted-settings.ts`; `user-settings.ts`; `render-payload.ts` | Project Context「web」 | 確認済み | 公開可 |
| WEB-I18N | UI 語彙・トークン | 日英 UI、英語用語集、CSS トークン | `web/src/lib/i18n/*`; `GLOSSARY.md`; `+page.svelte` `:root` | §6–7 | 確認済み | 公開可 |
| OPS-COMPOSE | Compose 配布 | API / Web の 2 サービスと永続ボリューム | `compose.yaml`; `deploy/compose.yaml`; `server/Dockerfile`; `web/Dockerfile` | §22 | 確認済み | 抽象化すれば可 |
| TEST-SERVER | サーバー検査 | pytest、API サーフェス、認可、ルート所在、共有パイプラインホストと authority ストア | `server/tests`; `test_api_surface.py`; `test_route_authorization.py`; `test_pipeline_{api,candidate,compat,product,provider}.py`; `test_persistence_variation_authority.py` | §11; Project Context「検査面」 | 確認済み | 公開可 |
| TEST-CORE | 共有 Rust 検査 | クレートごとの単体 / 統合テスト。制作フローはネイティブレンダラーを呼ばない代表フローで検査する | `core/crates/inku-ddl/tests/`; `core/crates/inku-render/tests/`; `core/crates/inku-score/tests/`; `inku-pipeline/src/focused_flow.rs` | §11 | 確認済み | 公開可 |
| TEST-CORPUS | 凍結コーパス | 明示的な全更新チェックポイントだけで新しい版のディレクトリを作る。最新の凍結は Render Engine 66 の 620 件と DDL engine 79 の 3 件（共有 Rust パイプライン）。DDL engine 1–26 は退役した展開・coerce・プラグイン層の履歴記録 | `server/reference/render-engine-66/manifest.json`; `ddl-engine-79/manifest.json`; `server/reference/README.md`; `reference-corpus.yml` | §11, §22 | 確認済み | 公開可 |
| TEST-ANDROID | Android 受入 | 共有パイプラインのホスト JVM テストと端末受入。同梱ライブラリの SVG・エンジン同一性・レンダラー参照を、ビルド時に同じコミットのホストコアが作る期待値と照合し、生ピクセルも照合する（凍結コーパスは Score 入力とラスタ入力だけに使う） | `SharedPipelineHostTest`; `AndroidSharedPipelineTest`; `SharedPipelineDeviceAcceptanceTest`; `NativeRenderDeviceTest`; `generateRustParityExpected`; `prepareRustParityAssets`; `inku-render-android/examples/render-parity-expected.rs` | Android 仕様 | 確認済み | 公開可 |
| TEST-WEBCLI | Web / CLI 検査 | Svelte check / 単体 / lint、CLI pytest | `web/package.json`; `web/src/**/*.test.ts`; `cli/tests/test_cli.py` | Project Context「検査面」 | 確認済み | 公開可 |
| CI-GATES | 現在の CI | サーバー / CLI lint + pytest（Rust ツールチェーン検査を含む）、Web check + 単体 + lint:i18n、日英文書と移植可能な永続化検証器、共有 Rust / ラスタ / JNI / Android ホストのパス限定ネイティブゲート、手動 dispatch だけのコーパス比較とイメージビルド確認 | `.github/workflows/checks.yml`; `android-native.yml`; `reference-corpus.yml`; `release.yml` | §11, §22; Android 仕様 | 確認済み | 公開可 |

## 退役したID

2026-09-14 の cutover で、次の ID が指していた Python 層は新作経路から外れた。過去の文書や CHANGELOG から辿れるよう、ID と後継を残す。

| 旧ID | 旧実装 | 後継 |
|---|---|---|
| PIPE-PLUGIN | `plugins/document_format.py:expand_plugin_ddl` による散文起点の決定的展開 | PIPE-MACRO |
| PIPE-S2 | `composer.py:compose` による LLM の Score 化 | PIPE-HOLE（known hole だけのパッチ候補）と PIPE-LOWER |
| PIPE-COERCE | `coerce/` の配達・統治・天井 | PIPE-LOWER（新作）と PIPE-COMPAT（旧 Score） |

## 信頼度の読み方

- **確認済み**: 入口、呼び出し、スキーマ、テストのいずれかで直接確認した。
- **仕様のみ**: 仕様にあるが、現行実装で対応を確認できない。
- **実装から推定**: 複数の静的根拠から推定した。推定理由を本文に添える。
- **未確認**: 実測または秘密情報が必要で、今回の境界では確認していない。

# 変更影響マップ

## 変更領域と検査

| 変更領域 | 仕様・契約 | 主コード | 直接テスト | 参照コーパス / 生成物 | 追加確認 |
|---|---|---|---|---|---|
| 歳時記語彙 | `SPEC.ja.md` §6, §12–14、語彙の正本は共有コアのアセット | `core/crates/inku-ddl/assets/saijiki-v4.json`（`saijiki-v1.json`〜`v3.json` は保存文書の移行用）, `inku-ddl/src/saijiki.rs`, `server/src/inku_server/saijiki.py`, 言語サポート | `inku-ddl/tests/{saijiki_asset,saijiki_derived,saijiki_migration}.rs`, `test_reference.py`, `test_saijiki_api.py`, `test_saijiki_kt_is_current.py` | Android `SaijikiGenerated.kt`（`gen_saijiki_kt.py`）、下絵の受理行列 | docs check、Web i18n |
| プラグインパッケージ v2 | `PLUGIN.ja.md`、`inku.plugin-package.v2`、`Nature.leaves` 2.1.0 | `core/crates/inku-app-logic/src/{plugin_package,plugin_picture,plugin_calls,plugin_diagnostics,plugin_name_migration}.rs`, `inku-ddl/src/{macro_definition,plugin_names}.rs`, `routers/plugins.py`, Web `PluginPackageInstaller.svelte` | `inku-app-logic` 単体テスト、`test_plugins*`、`docs/plugins/scripts/build_v2.py` | 配布同梱の `docs/plugins/*.ddl.json` / パッケージ | CLI `plugin validate` / `preview`、macOS プラグイン読込、歳時記サムネイル差し替え |
| 共有アプリ規則と既定値 | 全ホスト同一の既定値・制限値・音数・保存作品規則 | `core/crates/inku-app-logic/src/{shipping_defaults,saved_work,color_catalogs,description_meter,description_labels,settings_rules}.rs`, `server/src/inku_server/pipeline_defaults.py` | `inku-app-logic` 単体テスト（非 Android の `sudachi` 辞書フィクスチャ含む） | なし | Server・Android・Apple の既定値と上限が `shipping_defaults.rs` の単一正本に揃うこと |
| 型を埋める（旧 Stage 1）/ 下絵 | §12.6、下絵は一時物で可視 DDL が正本 | `inku-pipeline/src/prompts.rs`, `inku-ddl/src/work_plan.rs`, `assets/work-plan-capabilities-v3.json` | `inku-ddl/tests/work_plan.rs` | 受理行列は `examples/work-plan-capabilities.rs` でコンパイラから再生成 | 日英の性質試験、プロバイダースキーマ変換（共有コア `provider_wire.rs`、Android `GeminiJsonSchema.kt`） |
| 写生・色カタログ選択 | §12.6.1、§12.7.1 | `inku-pipeline/src/{prompts,machine,catalog_reading}.rs`, `pipeline_product.py:sketch_request_for`, `sketch.py` | `test_sketch_state.py`, `test_pipeline_product.py`, Web 写生テスト, Android `SketchChoiceTest` | なし | 保存列 `sketch_state` の旧値との互換、2段階色カタログ選択のフォールバック |
| 構図の読み・法則の段・配色の段 | §12.6.2〜§12.6.5、プロンプト `inku.composition-reading-prompt.v4`・`inku.laws-prompt.v2`・`inku.colors-prompt.v2` | `inku-pipeline/src/{composition_reading,composition,composition_rules,composition_theses,recompose,laws,laws_record,colors,appearance}.rs`, `inku-ddl/src/work_plan.rs` | `inku-pipeline/tests/{composition_*,laws_port,recompose*,color_*}.rs`, `test_composition_ranges.py`, `test_laws_layers_{host,children}.py`, `test_a_composed_description_takes_the_laws_a_reader_chose.py`, `test_a_run_asked_for_its_colors_prints_the_colors_a_reader_chose.py`, Android `LawsAndColorsPipelineTest` | なし | 共有既定マニフェスト（構図の読み true、laws・colors `{}`）、Android・Apple ホストが同じ段を呼ぶこと |
| 言葉で描く（書く・見比べ） | §12.6.7、`read_and_draw`（`description_ddl` 経路） | `inku-pipeline/src/{description_ddl,description_composition,description_laws,description_colors,machine/written}.rs` | `description_ddl.rs` の単体テスト, `focused_flow.rs` | なし | 型を埋める経路との `draw_route` 記録整合、見比べの回数上限 |
| 画像から書く作品 | §12.6.6、入力 `Image`、画像のバイト列はコアに入らない | `inku-pipeline/src/{image_ddl,machine/image}.rs`, `provider_wire.rs`（画像の部品）, `pipeline_images.py`, `persistence/{schema,migrations}.py`（v5 以降） | `image_ddl.rs`・`machine/image.rs` の単体テスト, `test_pipeline_images.py`, `test_pipeline_image_provider.py`, `test_image_history.py`, Web `image-progress.test.ts` | なし | 受取の上限 32 MiB・待機 15 分・期限切れの `image_missing`、画像のバイト列を保存も記録もしないこと、CLI `paint --image` |
| 作品名・作品パック（`.inkupack`） | 作品名 `title`（NULL 許可、子への継承）、作品パック v1（`persistence/workpack.ja.md`） | `inku-pipeline/src/{work_title,workpack}.rs`, `persistence/{work_title,workpack_history_fields,migrations}.py`（v8） | `work_title.rs`・`workpack.rs` の単体テスト, サーバー永続化・作品パックテスト | なし | 作品パック取り込みで保存 SVG・JSON・ハッシュを書き換えないこと、256 MiB / 行 64 MiB 上限 |
| プロバイダーの要求本文と答えの読み | §12.5、`inku.provider-wire.v1` | `inku-pipeline/src/provider_wire.rs`, `provider_wire/chatgpt.rs`, `pipeline_provider.py`, `vision_client.py`, Android `providerWire`（JNI）, Apple `ProviderTransport.swift` | `provider_wire.rs` の単体テスト, `test_provider_wire_core.py`, Android `SharedProviderWireJniTest`, Apple `ProviderWireMigrationChecks`・`ChatGPTWireFixtureChecks` | 共有の wire の事例 `server/tests/data/provider-wire-cases.json`（コア・サーバー・Android・Apple の試験が読む）と `inku-pipeline/tests/data/i756-wire-baseline.json`。本文やヘッダーを変えたらその行をコアの出力で書き直す | 3 つのホストが同じ本文とコアのヘッダーをそのまま送ること（ChatGPT でサインインは本文の `prompt_cache_key` と同じ値の `session-id`）、ホストは鍵・HTTP・流量・観測だけを持つこと |
| 作品のトークン数（`provider_usage`） | §12.5（作品のトークン数）、API の `ProviderStageUsage` | `inku-app-logic/src/provider_usage.rs`（`usage_add`・`usage_totals`）, `pipeline_product.py`, `api_core/models.py`, Android `SharedPipelineHost.kt`, Apple `ProviderObservation.swift` | `inku-app-logic/tests/host_tables.rs`, `test_provider_usage_fixture.py`, `test_work_token_usage.py`（`test_a_resent_paint_returns_the_same_tokens_by_stage`・`test_a_resent_paint_of_a_work_without_stage_usage_has_no_tokens_by_stage`）, Android `ProviderUsageCasesTest`, Apple `ProviderUsageFixtureTests`・`ProviderUsageRecordTests` | 共有の事例 `fixtures/provider-usage-cases.json`、`server/tests/data/api-surface-baseline.json` | 3 つのホストが送信ごとの stage と action（送りの tag）をコアへ渡すこと、全ての送信が action を名指せば stage の `actions` の和が stage と等しいこと |
| 作品の段の時間（`elapsed_stage`）と履歴の作品の段ごとの token | §12.5（送り直し）、API の `HistoryItem.elapsed_stage1_ms`・`elapsed_stage2_ms`・`tokens_in_stage1` ほか 4 欄、`PaintResponse` の同じ 2 欄 | `pipeline_product.py`（`save_result` が core の row の 2 値を保存済みの文脈の host に写す）, `persistence/variation_authority.py`（`_OPTIONAL_HOST_CONTEXT_KEYS`・`history_link_facts`・runなしで親から保存した子は継がない）, `pipeline_compat.py`（`_history_replay`）, `api_core/models.py`, Web `history/current-work.ts`・`work/state.svelte.ts`（`showSavedWorkNumbers`）・`+page.svelte`（`loadIterationItem`・`adoptListedNumbers`） | `test_work_stage_elapsed.py`, `test_work_token_usage.py`（`test_a_new_works_history_item_has_the_tokens_by_stage`）, Web `history/current-work.test.ts`・`work/state.test.ts`・`a-work-shows-only-the-stage-times-it-knows.test.ts` | `server/tests/data/api-surface-baseline.json` | stage1 の和（stage1＋sketch＋catalog）は core の `saved_row.rs` だけが持ち、Server は書き直さない。記録の無い作品は null。core・Android・Apple・DB の版は変わらない |
| 制作ステートマシン / バイトプロトコル | §12.7.1、§12.8、protocol `1.0.0` / binding `1.1.0` | `core/crates/inku-pipeline`, `core/crates/inku-pipeline-uniffi` | `inku-pipeline` の単体テストと `focused_flow.rs`, `test_pipeline_candidate.py`, Android `SharedPipelineHostTest` | 保存済み実行の replay | 版を変えるならサーバー `PipelineBinding` と Android / Apple バインディングの期待値を同時に更新 |
| 型付きコンパイラ / 中間フィルタ（旧 Stage 1.5）/ lowerer | §4.4–4.6、§12.4、§12.11、§18、DDL エンジン版 | `core/crates/inku-ddl`, `server/src/inku_server/layer_versions.py` | `inku-ddl/tests/*`（compiler_lock、stage15_transform、composition_plan、score_lowering、visible_patch 等） | DDL エンジンコーパスは明示チェックポイントだけで新設（最新は engine 79 の 3 件） | 変更した挙動を所有する入口での機能確認 |
| Score スキーマ / 資源 authority | §18、Score 版の最小選択（0.10〜0.24） | `core/crates/inku-score`, `server/src/inku_server/schema.py`, `pipeline_defaults.py` | `inku-score/tests/*`（schema_identity、score_boundary、score_0_12、compatibility 等） | 保存 Score 互換フィクスチャ | 旧 Score 0.10 未満の読取、保存予算の維持 |
| 描画コア / 筆致 | 同一 Score + シード + 解決済みオプション、エンジン前進、粗いネイティブ境界 | `core/crates/inku-render`; `render_engines/default/adapter.py`; `AndroidRenderHost` | `inku-render/tests/*`、アダプター / JNI 契約、参照 API、有界 Android 同版バイト標本 | Render Engine コーパスは明示チェックポイントだけで新設（最新は engine 66 の 620 件） | 版裁定、固定バインディングと Linux / 端末ゲート |
| Compat の塗る範囲の切り | `SPEC.ja.md` §12.14 の `compat`（台形の切り、予算を使い切った凸の範囲の輪郭の切り、断片の gradient の写し）、render engine 108 | `core/crates/inku-render/src/{compat_clip,render_fill_scopes,fill_geometry}.rs`、vendor の kurbo・svgtypes | `compat_clip.rs` の単体テスト（凸の範囲の切り・塗りの規則・穴・予算、radialGradient と `href` の写し） | なし | 台形で収まる範囲の Compat の SVG がバイトで同じこと（保存作品の全件を直す前後の Python binding で比べる）、Display・Editable・Live は変わらないこと、新しい計算は四則演算か `inku_score::math`・vendor の kurbo だけ |
| SVG ラスタ表示 | 正本 SVG 不変、明示ピクセル形式 / stride、割当上限 | `core/crates/inku-svg-raster`; `inku-render-android`; `RustArtworkRasterizer` | Rust ラスタ単体、ホスト / 端末生ダイジェスト、既知色 / alpha / stride | 有界標本だけで、全件ラスタコーパスは作らない | Android arm64 パッケージング、メインスレッド外実行、キャッシュキー、外部リソース非参照 |
| 画面比の宣言とはめ込み | §19、DDL 26 以降、render engine 93 以降 | `inku-ddl/src/canvas_ratio.rs`, `inku-pipeline/src/{core_boundary,saved_variants}.rs`（`fit_render`）, `inku-render`（`CanvasSize.bleed`） | `canvas_ratio.rs` の単体テスト, `inku-render/tests/canvas_fit.rs`, `test_canvas_fit_api.py` | なし | 宣言は命令・文番号・種の材料にならないこと、保存作品のはめ込みは Score の版を変えないこと |
| 題の行とまとまり | §12.4、§12.6.7、DDL 27 以降、DDL engine 72 以降 | `inku-ddl/src/chunk_title.rs`, `inku-ddl/src/clause.rs`（題の行を空白として字句解析）, `inku-pipeline/src/{description_composition,machine}.rs`, Web の `ddl-titles.ts`, CLI の `_ddl_title_name` | `inku-ddl/tests/chunk_titles.rs`, `chunk_title.rs` と `description_composition.rs` の単体テスト, `focused_flow.rs`, Web の `a-ddl-title-line-colours-no-word.test.ts` | なし | 題は命令・文番号・診断・種の材料にならないこと、Web と CLI の題の決まりの写しがコアに合うこと |
| 画面表示（Skia）・3D ビューア | 保存 SVG とコアの演奏を変えない、Web の Chrome と同じ見え方、照合表の外の作品は resvg | `core/crates/inku-display`, `core/crates/inku-display-gpu`, `inku-pipeline/src/ddl3d.rs`, `inku-pipeline-uniffi`・`inku-render-android` の `display` feature, Web `features/experimental-3d/`, Android `AndroidDisplayRenderer`, Apple `DisplayComposite.swift` | `inku-display/tests/{skia,support}.rs`, `inku-display-gpu/tests/graphite.rs`（macOS）, Android `NativeDisplayDeviceTest`・`SharedDisplayUiDeviceTest`・`DisplayScenePoolTest`, Apple AppCheck `--display-only`・`--canvas-detail-only`・`--ddl3d-only` | 照合表の SVG（`inku-display/tests/data`）、Apple `sync-ddl3d-viewer.py` | Skia の事前ビルドの SHA-256（`skia-binaries.sha256`）、Android のネイティブゲート |
| サーバーパイプラインホスト | ホストは意味分岐を持たない、effect は 1 回ずつ、クライアントは信頼済み状態を送れない | `pipeline_{runtime,api,candidate,product,provider,settings,defaults,compat}.py`, `macro_catalog.py` | `test_pipeline_{api,candidate,compat,product,provider}.py`, `test_pipeline_provider_observation_context.py`, `test_macro_catalog.py` | なし | `/api/paint` 等の互換応答形状、409 の現在画面 |
| authority・history link | §12.7.1、CAS、action ACK の冪等性、sidecar v2 | `persistence/variation_authority.py`, `persistence/schema.py`, `persistence/migrations.py`（v10） | `test_persistence_variation_authority.py`, マイグレーションテスト | なし | レジストリ版とチェックサム、旧作品の `legacy_unknown` |
| 旧 Score 互換 | 0.10 未満の保存 Score を一度だけ整え、通常描画は core に直接渡す | `persistence/legacy_score_backfill.py`, `coerce/observability.py` | `test_legacy_score_backfill.py`, `test_legacy_score_direct_core.py` | 過去の DDL engine 1–26 コーパスは履歴記録 | `/api/render-score`・`render-svg` の色・上限の出どころヘッダー |
| 同一性 / 履歴 | `dh1`, `rh3`, legacy `rh2`, DB 正本 | `inku-pipeline/src/identity.rs`, `identity.py`, `db.py`, `pipeline_product.py:save_result`, 描画 / 履歴ルーター | `identity.rs` の単体テスト, `test_identity_core.py`, ハッシュ・整合性・系譜受入 | Android パリティフィクスチャ | マイグレーションと既存行互換 |
| 保存作品の推敲の規則（および旧 AI 自動推敲の記録） | §7.8、削除した自律推敲の記録、`inku.saved-variants.v1`・`inku.chunk-moves.v1`（action `units`・`boxes`・`place`） | `inku-pipeline/src/{saved_variants,retouch,chunk_moves}.rs`（置き場への移しの数の書き換えは `description_laws.rs` の部品）, Web の `LineagePanel.svelte`・`features/history/ai-move.ts`（系譜のカードの `ai_move`） | `test_saved_variants_core.py`, `chunk_moves.rs` の単体テスト, Web `features/history/ai-move.test.ts` | なし | 取り合わせ・AI 自動推敲・Vision 助言は 2026-11-13 に全アプリから廃止済み。過去の子の `ai_move` と記述固定が残ること |
| API ルート / モデル | 定義上 161 ルート（自動ベースライン 160）、公開 5 パス、応答形状 | `api.py`, `api_core/*`, `pipeline_api.py` | ルート認可、モジュール分割、API サーフェスベースライン | なし | Web / CLI / Android の送り手点呼。ルート・スキーマが変わったら件数定数を直し、ベースラインを稼働アプリから作り直す |
| Web ルート / ワークフロー | オーナーはルートごとに 1 個、古い結果を現作品へ適用しない、ステートレス Paint 操作 | `+page.svelte`; `features/session/state.svelte.ts`; `features/work/state.svelte.ts`; `features/{batch,demo}/state.svelte.ts`; `features/run/current-work.ts`; `features/canvas/refinement-coordinator.svelte.ts` | ルート合成、current-work、バッチ / デモ、推敲所有テスト | なし | 対象単体テスト、`npm run check`、`npm run build` |
| Web パイプラインコントローラ | サーバースナップショットと revision が正、作者操作だけを転送、プロバイダー effect を再試行しない | `features/pipeline/{api,controller,diagnostics}.ts`; `components/{PipelineStatus,DdlEditorDialog}.svelte`; `features/ddl-editor/*` | `pipeline-state.test.ts`, `diagnostics.test.ts` | なし | 対象単体テスト、`npm run check`; 表示語変更時は `lint:i18n` |
| Web キャンバス / 履歴 / 推敲 | 履歴 / 系譜 / ビューポートの単一オーナー、対象同一性、責務特化キャンバス画面（推敲 7 ビュー） | `features/history/*`; `features/canvas/*`; `features/library/*`; `components/CanvasPanel.svelte` | 履歴状態 / 操作、ビューポート、推敲、責務特化画面テスト | なし | 対象単体テスト、`npm run check`、`npm run build` |
| Web 設定 | 集約が 5 スライス（ChatGPT 含む）を各 1 回生成、秘密値と下書きを専用画面外へ複製しない、3 登録簿境界 | `features/settings/*`; `components/SettingsModal.svelte`; `persisted-settings.ts`; `user-settings.ts`; `render-payload.ts` | 設定所有 / スライス / 専用画面、登録簿単体テスト | なし | 対象単体テスト、`npm run check`、`npm run build`; 表示語変更時は `lint:i18n` |
| Web 表示語・公開文書 | 日英語彙、トークン、日英構成一致と禁則語 | `i18n/*`, `docs/i18n/glossary.md`, `server/scripts/check_docs.py` | 型 / チェック、`check_docs.py`、`svgWeight.test.ts` | なし | `lint:i18n`、macOS 通知文言・公開リンク整合 |
| CLI フラグ / API フィールド | 公開 HTTP のみ、ヘルプ / マニュアル同時更新 | `cli.py`, CLI README / マニュアル | `cli/tests/test_cli.py`, 送り手点呼 | ベンチ成果物は別 | CLI 経由機能試験 |
| Android ホスト / パイプライン | 共有 Rust パイプライン・描画・ラスタ・Skia 表示、Kotlin はホスト、Room スキーマ 18 | `SharedPipelineHost`, `AndroidWorkPipeline`, `NativePipelineBridge`, `SingleAttemptModelEffectProvider`, `RoomSharedPipelineStore`, `AndroidRenderHost`, `RustArtworkRasterizer`, `AndroidDisplayRenderer` | 対象 JVM テスト（`SharedPipelineHostTest` 等）、ネイティブ CI、必要時計測テスト（`SharedPipelineDeviceAcceptanceTest`、`NativeRenderDeviceTest`） | 描画の期待値はビルド時に同じコミットのホストコアが作る（凍結コーパスは Score 入力とラスタ入力） | 端末データバックアップ規則、実機データを消さない |
| Apple ホスト（macOS / iPad / iPhone） | 共有 Rust パイプライン・描画・ラスタ・Skia 表示を UniFFI で呼ぶ、サーバー API を呼ばない、GRDB 物理スキーマ v13 | `apple/Packages/{InkuCore,InkuHost,InkuPersistence,InkuExport}`, `apple/Sources/{InkuUI,InkuMac,InkuIOS}/` | `InkuHostTests`, `InkuPersistenceTests`, `InkuExportTests`, `InkuUITests`, `InkuAppCheck` | XCFramework の `build-manifest.json`（product コミットとコアソースのフィンガープリント） | Universal リンク（arm64／x86_64）、iOS 実機 / シミュレータ、3D ビューア資産同期 |
| Docker / 実行系 | 2 サービス、永続ボリューム、`api` ヘルスチェック、ネイティブ wheel は `inku-app-logic` とレンダラーを含む | `compose.yaml`, `deploy/compose.yaml`, Dockerfiles / ロックファイル, `inku-render-python` | ビルド / ヘルス / 永続化 | コンテナイメージ | マイルストーン Compose 検証 |

## CI とローカルゲート

```mermaid
flowchart LR
    CHANGE["変更"]

    subgraph AUTO_CI["自動 CI（push / PR）"]
        CI_SERVER["checks.yml: Rust ツールチェーン検査\n+ server ruff + pytest"]
        CI_CLI["checks.yml: CLI ruff + pytest"]
        CI_WEB["checks.yml: web check + unit + lint:i18n"]
        CI_DOCS["checks.yml: check_docs.py\n+ portable persistence"]
        CI_ANDROID["android-native.yml（core / Android パス変更時）\nRust + Android arm64 .so + ホスト JVM"]
    end

    subgraph MANUAL_CI["手動 CI（workflow_dispatch のみ）"]
        MANUAL_CORPUS["reference-corpus.yml\nrender / DDL コーパス再生成比較\n+ Android デザインプレビュー"]
        MANUAL_RELEASE["release.yml\napi / web マルチアーキテクチャビルド検証\n（push: false、公開なし）"]
    end

    subgraph LOCAL["ローカル専用ゲート（CI 未実行）"]
        LOCAL_ANDROID["Android: Gradle 全 JVM / 実機計測テスト"]
        LOCAL_APPLE["Apple: SwiftPM / Xcode / Skia・Graphite / InkuAppCheck"]
    end

    CHANGE --> CI_SERVER
    CHANGE --> CI_CLI
    CHANGE --> CI_WEB
    CHANGE --> CI_DOCS
    CHANGE -->|"core / Android 関連パス"| CI_ANDROID
    CHANGE -.->|"明示チェックポイント"| MANUAL_CORPUS
    CHANGE -.->|"手動ビルド検証"| MANUAL_RELEASE
    CHANGE -.->|"ローカル確認"| LOCAL_ANDROID
    CHANGE -.->|"ローカル確認（macOS）"| LOCAL_APPLE
```

現行 CI は通常 push / PR で、サーバー（Rust ツールチェーン検査を含む）、CLI、Web、公開文書（`check_docs.py`）と移植可能な永続化検証器を実行する。`android-native.yml` は `core/**` または Android ネイティブ / ホスト / パイプライン / 表示関連パスが変わるときだけ、Rust ワークスペース（固定した辞書フィクスチャによる記述の音数の試験を含む）、ラスタ単体、Skia 表示を含む Android arm64 `.so` パッケージング（照合した Skia の事前ビルド）、対象ホスト JVM テストを実行する。Apple（macOS / iOS）の Swift・Skia（`--features skia`、`graphite`）・`InkuAppCheck` の検査は CI に無く、macOS でのローカル確認である。`reference-corpus.yml`（render / DDL コーパスの再生成比較と Android デザインプレビュー）および `release.yml`（`api` / `web` コンテナのマルチアーキテクチャビルド検証、`push: false` で公開は行わない）は `workflow_dispatch` だけで起動し、push、PR、タグプッシュ、エンジン版の更新では走らない。端末計測テストはローカル受入である。

## 決定的層の特別規則

`core/crates/inku-ddl/`、`core/crates/inku-pipeline/`、`core/crates/inku-app-logic/`、`core/crates/inku-score/`、`core/crates/inku-render/`、`core/crates/inku-svg-raster/`、`core/crates/inku-display/`、ネイティブ要求境界、`persistence/legacy_score_backfill.py`、`render_engines/default/`、`renderer.py`、`schema.py`、`saijiki.py`、`language_support/` は決定的層である。

凍結コーパスは版を上げるたびに作り直すものではない。全体の移行が終わった明示的な全更新チェックポイントでだけ新しい版のディレクトリを作り、保存済みディレクトリは上書きしない（`server/reference/README.md`）。チェックポイント以外では、変更した挙動から起こりうる具体的な失敗を定め、それを観測する最小の直接検査を選ぶ。pytest の参照テストは凍結ファイルとマニフェストを読むだけの部分があり、ジェネレータ再実行の代用にならない。

Rust の単体・所有権テストだけでは描画同一性を証明しない。出力へ影響するコア変更では、変えた挙動を観測する直接テストに加え、必要な場合にだけ有界な同版バイト標本を使う。ネイティブバインディング変更ではさらに、固定 wheel ビルド、import、バインディング版・プロトコル版・エンジン同一性、該当 Linux 実行系ゲートを行う。

## 根拠対応

`TEST-SERVER`, `TEST-CORE`, `TEST-CORPUS`, `TEST-ANDROID`, `TEST-APPLE`, `TEST-WEBCLI`, `CI-GATES`。ワークフロー（`.github/workflows/{checks,android-native,reference-corpus,release}.yml`）と各パッケージのマニフェスト / テストを一次根拠とした。

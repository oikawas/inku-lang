# 既知の差異と未確認事項

## 仕様・実装の不一致

### F-01 Render Engine版（調査中に解消）

- 調査開始時の `PROJECT_CONTEXT.ja.md` はRender Engine 28と記し、実装29と不一致だった。
- その後、公開commit `8b4d43cc` で同文書が29へ更新され、`render_engines/default.py` と `server/reference/render-engine-29/manifest.json` に一致した。
- 判定: **現在は解消済み**。本書群のsnapshotも更新後commitへ合わせた。

### F-02 Android仕様メモの版記述（解消）

- 2026-08-24に冒頭を当時の実装へ同期したが、現行の冒頭（最終更新 2026-09-25）は`2.1.4-android.80`、render engine `67`、DDL engine version `20`、serverの`ddl_engine_version` 21と記す。
- 実装はRender Engine `68`（`core/crates/inku-render/src/lib.rs`）、`ddl_engine_version` `47`（`layer_versions.py`）で、Androidは同じ共有Rust pipelineを使う。
- Android担当が2026-09-25に、冒頭をrender engineとDDLの版の数値を写さない書き方（render engineは同梱coreの`RENDER_ENGINE_VERSION`、DDL SpecとDDL engineは`layer_versions.py`が名乗る）へ改め、未使用だった`ReferenceCorpus.kt`の`ddlEngineVersion = "20"`を削除した（`ddb1e19a`）。
- 判定: **解消済み**。

### F-03 Android外部provider実行（解消）

- Android仕様メモの「未実装」節は、外部provider executionを未実装とし、provider recordをcompatibility data structuresと記す。
- 現行 `RoutingModelProvider` はenabled providerを解決し、`GeminiModelProvider`と`OpenAiCompatibleProvider`へ接続する。共有pipelineのprovider effectは`SingleAttemptModelEffectProvider`がこれらへ送る。同じ仕様メモの前半もGeminiとOpenAI互換への要求条件を記している。
- Android担当が2026-09-25に「未実装」節から外部provider executionを削除した（`ddb1e19a`）。2026-09-26にMessages APIの`AnthropicModelProvider`（`045897fe`）が加わった。providerへの要求と失敗の分類は2026-10-06にServerへ揃えた（ANDROID_SPEC「2026-10-06 Server／Webとの差の解消」）。
- 判定: **解消済み**。

### F-04 Stage 1.5の長い旧説明（解消）

- 旧snapshotでは `SPEC.ja.md` §12.11が、数学・音楽・絵画候補を追加する旧設計を詳述していた。
- 現行の§12.11は、`CanonicalReady`のtyped meaningだけを受けて入力を検証し、effective meaningの同一性だけを担うtyped transformationとして書き直されている（焦点は2026-09-27、明示変奏は2026-10-04に外した）。
- 判定: **解消済み**。

### F-05 Project Contextに残る古い記述（解消）

- 旧snapshotの`PROJECT_CONTEXT.ja.md`は、版の表（Render Engine 66、DDL 11 / 45、Android `2.1.4-android.78`）、android節（render engine 42、DDL engine 20、Android hostがStage 1 / 1.5 / 2とcoerceを所有）、検査面（`render-engine-42`・`ddl-engine-20`をCIが強制）、決定的な層（`coerce/`・`ddl_expander.py`）、RAW trace、語彙の正本（`schema.py`）で実装より古かった。
- 2026-09-25に日英とも現行へ直した。
- 判定: **解消済み**。

### F-06 route数の検査定数（解消）

- `test_route_authorization.py`の`EXPECTED_ROUTE_COUNT`は95のままで、`/api/pipeline/*`の11本の追加（2026-09-13、`2ad24df9`）と`/api/prompts`の削除（2026-09-14、`03bbd686`）を数えていなかった。`tests/data/api-surface-baseline.json`も同じ時点のままだった。
- 2026-09-25に定数を105へ直し、baselineをlive appから作り直した（105 operation、160 schema）。native wheelを入れた環境で`test_route_authorization.py`が通ることを確認した。
- 判定: **解消済み**。

### F-07 札だけの記述の門（解消）

- cutoverで旧`description_labels.py`が削除され、行頭の連番と角括弧のコメントがStage 1・写生・色カタログ選択へそのまま届き、札だけの記述も400にならなかった（`SPEC.ja.md` §12.16と不一致）。
- 2026-09-25に`description_labels.py`を戻し、`PipelineService.start`（記述起点の全経路）と記述からの再生成で、coreへ渡す記述だけから札を切るようにした。作品には書いたままの記述が残り、札だけの記述は400になる。
- 判定: **解消済み**。Androidは2026-10-06から、同じ規則の共有coreの写し（`pipeline_description`、JNI）で切り、札だけの記述を断る。

### F-08 streamの進行event（解消）

- cutover後の互換streamは、最終結果を`done` 1行だけで返していた（`SPEC.ja.md` §12.10と不一致）。
- 2026-09-25に、実行を読み直して`sketch`（写生を通した場合）・`stage1`・`score`・`done`を順に出す形へ戻した。最初のeventより前の拒否はHTTPの状態で、後の失敗（補完案の承認待ちを含む）は本文の`error` eventで届く。token数は共有pipelineが数えないためnullである。
- 判定: **解消済み**。

### F-09 実装内の古い説明文（解消）

- `core/crates/inku-pipeline/README.md`（effect tagの数、candidate APIがruntimeを切り替えない等）、`persistence/variation_authority.py`のdocstring、`inku-ddl`のdoc commentの「runtime-disconnected」が、共有pipelineが通常runtimeになった後も残っていた。
- 2026-09-25に直した。旧snapshotで挙げた`inku-score`の「Python由来のraw Score JSON Schema」は、`score.schema.json`が今もPythonの`Score`と照合される成果物なので、差異から外した。
- 判定: **解消済み**。

### F-10 Stage executorの残り（解消）

- `INKU_STAGE_WORKERS` / `INKU_STAGE_QUEUE_LIMIT`のStage executorは投入元が無く、`/api/settings/status`の`stage_execution`は使われないpoolと動かない件数を示していた。`SPEC.ja.md` §22とSETUPもこのexecutorを説明していた。
- 2026-09-25にexecutorを外し、`stage_execution`が共有pipelineのworker pool（`workers`は`max_workers`、`queue_limit`は`max_retained_runs`）とprovider effectの件数を示すようにした。応答schemaは変えていない（権限グループ導入前から凍結されたschemaである）。SPEC §22とSETUPも改めた。
- 判定: **解消済み**。

### F-11 Android端末受入の参照corpus（解消）

- `prepareRustParityAssets`と`NativeRenderDeviceTest`は`server/reference/render-engine-41`の少数caseを端末へ取り込み、SVG byteを照合する。同testは`NativeRenderBridge.renderEngineVersion()`が`"41"`であることも表明し、`android-native.yml`のpath条件も`render-engine-41`を名指す。
- 同梱libraryのRender Engineは68なので、この表明は成り立たない。期待SVGもEngine 41のもので、現行engineと同じbyteである保証が無い。
- Android担当が2026-09-25に、`NativeRenderDeviceTest`を、build時に同じcommitのhost core（`core/crates/inku-render-android/examples/render-parity-expected.rs`）が作るSVG・engine identity・renderer referenceとの比較へ改めた（`ddb1e19a`）。凍結corpusはScore入力とraster入力にだけ使う。Android担当の報告では、Pixel 9のsafe runnerで2件が通過した。
- 判定: **解消済み**。

### F-12 hole 補完の API テストの偽プロバイダー（解消）

- `server/tests/test_pipeline_api.py::test_managed_api_persists_approved_patch_reload_and_legacy_fork` の偽プロバイダーは、hole 補完要求の本文から `base_source_digest` 等を読んで応答していた。
- 当時の hole 補完プロンプト（`inku.visible-ddl-hole-completion-prompt.v3`、現行は `v5`）はダイジェストやバイト位置をプロバイダーへ渡さない（`SPEC.ja.md` §12.7.1）。このテストは修正前のコミット（`f910a11e`）でも `KeyError: 'base_source_digest'` で失敗していた。
- 2026-09-25 に、偽プロバイダーが当時の v3 の形（短い ID `h1` ごとの `proposed` と置換文）で答え、プロンプトが v3 であることを確かめるよう直した（その後のプロンプト改版に伴い、テストも現行の v5 へ追従している）。あわせて、承認待ちの時点で独立した描画（赤い円）の Score が `complete_with_omissions` として残ることを確かめる検査へ改めた（旧テストは承認待ちで Score が無いことを期待していた）。
- 判定: **解消済み**。

### F-13 Project Contextの版の表と古い記述（解消）

- 2026-10-24の再照合の時点で、`PROJECT_CONTEXT.ja.md`は冒頭で対象バージョンをv2.15.244 / Build 1320と名乗る一方、「版」の表はRender Engine 68、DDL `ddl_version` 13 / `ddl_engine_version` 47、Android `2.1.4-android.80`、Pythonパッケージ2.7.2のままで、用語の節にも「Render Engine 66」が残っていた。Androidの節は`rh3`の計算をAndroid hostの所有と記していた。英語版（`PROJECT_CONTEXT.md`）も同じだった。
- 実装はRender Engine 93（`core/crates/inku-render/src/lib.rs`）、`ddl_version` 26 / `ddl_engine_version` 71（`layer_versions.py`）、Android `2.1.4-android.105`（`android/VERSION`）、`server/pyproject.toml` 2.15.240である。`dh1`と`rh3`はAndroidも共有coreの`identity.rs`へ尋ねる（JNIの`descriptionHash`・`renderHash`）。版の一覧の`docs/spec/render-engine-history.ja.md`も、`server/pyproject.toml`を2.15.33と記していた（英語版も同じ）。
- 同日、作者の裁定（正本を名指す形に直す）で、版の表のRender Engine・DDL・Android・Pythonパッケージの行を、アプリの行と同じく値を写さずに正本の定数を名指す形へ改め、現在の値は版の一覧が持つと書き足した。用語の「Render Engine 66」から数を外し、Androidの節を「`dh1`・`rh3`の計算は共有coreへ尋ねる」へ直した。版の一覧は「現在」の列を持つ決まりなので、値を2.15.240へ直した。英語版も同じように直した。
- 判定: **解消済み**。

### F-14 Project Context の Score 版と歳時記の記述（解消）

- `PROJECT_CONTEXT.ja.md` は、パイプラインの図と「Score と資源」の項で、compact の基準 0.10 に対して鏡写しを持つ作品だけが 0.15 を要ると記していた。2026-10-24 当時の実装の `ScoreVersion`（`schema.py`）は 0.22.0 までを持ち（現行は 0.24.0 まで）、lowerer は使う表現に応じて 0.11 以降を選ぶ。
- 同じ文書は歳時記を 10 カテゴリ、`おもて` を 11 語と記していたが、2026-10-24 当時の共有アセット（`saijiki-v2.json`。現行の正本は `saijiki-v4.json`）は 15 のカテゴリと関係（あいだ）を持ち、`おもて` は 9 語だった。`SPEC.ja.md` §7.5 は 16 カテゴリと記す。英語版も同じだった。
- F-13 を直すときに見つけ、2026-10-24 に作者の裁定（正本を名指す形に直す）で直した。Score 版の 2 か所は「使う表現に応じてそれ以降の版」とし、版の範囲は `ScoreVersion`、規則は SPEC §18 と名指した。歳時記の文はカテゴリ数と語数を写さず、共有アセットが持つと書いた。英語版も同じように直した。
- 判定: **解消済み**。

## 文書間で注意が必要な語

- SPEC の「Renderer は非決定的」「同じ Score から違う SVG」は、render seed を変えた演奏の説明である。Project Context と実装の契約は「同じ Score + 同じシード + 同じ描画条件は同じ作品」。本群は後者を再現性の表現に使う。
- `SPEC.ja.md` の文書バージョン `v1.92.0` とアプリ版 `v2.15.452` は別名前空間として記録した。これ自体を不一致とは判定しない。
- 2026-11-04 に工程名が改称された。旧「Stage 1」は型で描くの「型を埋める」、旧「Stage 1.5」は「中間フィルタ」、旧「Stage 2」は「補完」と呼ぶ。あわせて、言葉で描く（`description_ddl`、SPEC §12.6.7）の工程として「書く」と「見比べ」が加わっている。旧実装の「Stage 2」は DDL から Score を作る LLM 段を指したが、現行の「補完」は known hole への可視パッチ候補だけを作る LLM 段を指す。Score の構造化は共有 Rust の lowerer が行う。
- 「coerce」は旧 Score 互換の文脈（`coerce_saved_score`）と保存済み観測記録（`coerce/observability.py`）にだけ残り、新作の制作段ではない。
- 「写生」（英語は必ず `Sketch from life`、単独の `Sketch` は使わない）は、旧 Stage 0.5（記述の代わりに写生文を後段へ渡す層）と、現行の任意 effect（記述の横に場所と光を補う）で意味が異なる。旧作品の `fine` / `coarse` は前者の記録である。

## 集中が疑われる箇所

### C-01 `web/src/routes/+page.svelte`

セッション、現在作品の送信・再実行・停止、バッチ・デモの非同期ライフサイクル、推敲オーケストレーションと対象同一性、設定管理スライス、最大のキャンバス・設定画面、共有パイプラインの実行画面にはルート単位または責務特化のオーナーができた。ページはルートライフサイクル、モーダル／表示状態、コンポーネント配線、履歴・系譜の横断操作、DDL 編集からパイプラインへの受け渡し、短い表示用投影を保持する。合成の継ぎ目ではあるが、高変更ワークフローの正本ライターではなくなった。

残る行数だけではオーナー違反を示さない。次の分割は、同じ変更理由が複数オーナーを横断する、可変状態が二重化する、または非同期の失敗境界がページへ戻る場合にだけ検討する。

### C-02 `server/src/inku_server/db.py`

現在の `db.py` は公開互換・合成ファサードである。スキーマ宣言、版付き起動、旧列調整、ベースラインコールバック、バックアップ、認証、設定、履歴、検索、系譜、variation authority の実装オーナーは `persistence/` 配下へ分かれ、ファサードは稼働時依存の組み立てと既存 import 名の委譲を担う。

残る行数や互換再エクスポートだけではオーナー違反を示さない。今後の縮小は読み手がゼロと証明されたラッパーだけを対象にし、公開 import や呼び出し時合成を行数目的で消さない。

### C-03 共有コアの大きいモジュール

旧 `api_core/routers/render.py` の集中は cutover で解け、ルーターは互換投影と旧 Score 再演の入口だけになった。変更の交差点は共有コアへ移っている。`inku-ddl/src/score_lowering.rs`（約 9300 行）、`semantic_association.rs`（約 5300 行）と `compiler_lock.rs`（約 4800 行）、`inku-pipeline/src/laws.rs`（約 6400 行）、`colors.rs`（約 6100 行）、`machine.rs`（約 5200 行。画像の段は `machine/image.rs` の約 920 行に分けた）が大きく、サーバー側では `pipeline_product.py:ProductPipelineEffects` が準備・プロバイダー・描画オプション・保存・再演の 5 つのホスト責任を 1 クラスに持つ。

行数だけではオーナー違反を示さない。分割は、独立した変更理由が同じモジュールで衝突する場合にだけ検討する。

## 実装から確認できなかったこと

- 実配備中のプロセス、DB バックエンド、キュー利用率、バックアップ・ログ・出力の実設定値。秘密・実環境を読まない境界のため未確認。
- 外部 LLM プロバイダーの現在の到達性、モデル利用可否、レイテンシ。静的プロバイダールーティングだけを確認した。
- Redis レートリミッターが実配備で有効か。`INKU_REDIS_URL` の値を読んでいない。
- Compose イメージの現在の稼働状態とボリューム永続性。設定は確認したが起動していない。
- Mermaid 図の実際の表示。本書群の全 44 図（日英各 22 図）は mermaid 11 のパーサーで構文を確認したが、GitHub／Gitea 上の表示は確認していない。

## 仕様だけに基づく部分

本群の主要node/edgeはすべて公開sourceの実装根拠を持つ。実配備状態を表すnodeは置いていない。

## 今後確認すべき質問

F-12までの差異は、2026-09-25時点ですべて解消した。F-13とF-14は2026-10-24の再照合で見つけ、同日に直した。新しい差異は見つけた時点で本書へ加える。

これらは本調査で実装・仕様を変更する課題ではないため、台帳への自動転記はしていない。

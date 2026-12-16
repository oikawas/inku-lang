# 保存した作品の文脈

保存した作品を推敲・描き直し・書き出しするために、ホストが作品ごとに保存する記録の形。名は `inku.saved-work-context.v1`。形と変換は共有 core の `saved_work` が持つ。ホストに残るのは、DB の読み書き、transaction、縮図、ID の付け替えだけ。

公開の口は UniFFI の `saved_work`、Python の `inku_render.pipeline_saved_work`、JNI の `NativePipelineBridge.savedWork`。どれも `{"action": ...}` の JSON の bytes を受け、`{"outcome":"ok",...}` か `{"outcome":"refused","code":...,"reason":...}` の JSON の bytes を返す。

文脈の bytes は core の正準 JSON（鍵の辞書順・空白なし・UTF-8 のまま）。答えの `bytes` はその文字列で、ホストは UTF-8 のまま保存する。`digest` はその bytes の sha256 の小文字 16 進。

core の各 action が使う形は従来どおり v1 で、定義の本体を含む。DB の保存形 `inku.saved-work-context.v2` は、`config.definitions` を同じ順の `{qualified_name, version, body}` の列に替え、`config.catalogs` を `[]` にする。`body` は定義全体の正準 JSON text の UTF-8 bytes の sha256 で、lock の digest ではない。他の欄は変えない。host は本体 text を書き換えず保存する。

## 1. 欄

| 欄 | 必須 | 中身 |
| --- | --- | --- |
| `schema` | はい | `inku.saved-work-context.v1` |
| `variation_id` | はい | 作品を描いた variation |
| `revision` | はい | 保存した時の revision（10 進の文字列）。`authority.revision` と等しい |
| `ddl_digest` | はい | `document.source` の UTF-8 の sha256 |
| `authority` | はい | `VariationAuthorityState`（`protocol_version`・`revision`・`origin`・`authority`） |
| `document` | はい | `VisibleDocument`（`source`・`language`・`macro_locks`・`saijiki`。v1 は `saijiki` を省く） |
| `config` | はい | snapshot の `PipelineConfig` |
| `render` | はい | `canvas`（`width`・`height`）と `clip`（`ClipPolicy`） |
| `placement_record`・`completion_ranges`・`laws_layers`・`laws_basis`・`description_ddl`・`image_ddl`・`catalog_reading` | いいえ | core の記録の型。作品に無ければ欄を省く |
| `image_provenance` | いいえ | 画像から描いた作品の出どころ |
| `diagnostics` | いいえ | 描いた時の診断（6 つの必須の鍵と、任意の `plugin_diagnostics`・`render_warnings`） |
| `host` | はい | ホストだけの物。core は中を見ない。取り込んだ作品は `{}` |

`placement_record`（`inku.placement-record.v1`）を優先する。旧 `completion_ranges` は読み込み用に残し、新しい控えは `placement_record` にだけ書く。未知の記録と最上位の追加欄も保持する。

- 推敲・描き直し・書き出しが読む物は、共通の欄と作品の history の列だけにする。`host` に推敲が読む物を置かない。
- `macro_catalog.definition_locks` は持たない。`document.macro_locks` と同じ集合（core が `config.definitions` から作る）。
- 描き直しの種・wild・色の表・画面の比・色の対応は、history の列から読む（§3）。`error_policy` と資源の方針・予算は `config.compiler` にある。
- 描いた時の道・写生・構図・色の表の選び方は、history の `draw_route`・`sketch_requested`・`composition_requested`・`catalog_mode` の列（契約の `optional_common`）。工程の語は `kotei_requested` の列（P9、2026-12-06）。保存の時に書き、子が引き継ぐ（`derivation_kind` を付けた `read`）。古い作品には埋めないので、この欄より前の作品は null のまま。
- 描いた端末と build は、history の `render_platform`・`render_build_number` の列（契約の `optional_common`、2026-12-07）。保存済みの文脈にも `host_options` にも入れない。各ホストが行を書く所で自分の端末の名と build を書くので、子が文脈から親の値を継がず、文脈のバイトと digest も変わらない。
- 記録と `config` は core の型として読む。読めない作品は書き直し（§5）で断る。

## 2. 作る・引き継ぐ・読む

- `build`：`snapshot`（`PipelineSnapshot`）、`render`、任意の `image_provenance`・`diagnostics`、`host` から作る。`delivery.source_digest` と `document.source` の sha256 が等しいこと。答えは `bytes`・`digest`・`variation_id`・`revision`・`ddl_digest`。ホストは link の行にこの 4 つを書く。
- `derive`：親の `parent`（bytes の文字列）から子を作る。`changes` に書けるのは次の物だけ。
  - `variation_id`
  - `config`（保存した config の全体を替える。色の表・カタログ・構図の種を替える描き直し）
  - `records`（記録の名から新しい値への対応。null はその記録を落とす。値は core の型で確かめる）
  - `authority`（`revision` も替わる）
  - `source`（`ddl_digest` を数え直す）
  - `canvas_format_id`・`canvas_fit`（`config.compiler.host` に書く）
  - `render`・`diagnostics`・`host`
  - `drop`（落とす記録の名）

  記録は既定で引き継ぎ、`drop` で名指した物か、`records` で null にした物だけを落とす。`config` を替えた後に `canvas_format_id`・`canvas_fit` を重ねる。
- `read`：`bytes` と任意の `expected`（`digest`・`variation_id`・`revision`・`ddl_digest`・作品の `ddl`）を確かめ、`context` を返す。古い形は `legacy_saved_context` で断る（`reason` はどの古い形か）。
- `compact`：使う形の `bytes` を受け、保存形の `bytes`・その `digest`・`bodies: [{sha256, text}]` を返す。本体は定義と同じ並びで、同じ入力は同じ bytes を返す。
- `read` に v2 の `bytes` を渡す時は `bodies` も渡す。各 text の sha256 と名札の名・版を確かめ、使う形の `context` と正準の `bytes` を返す。欠けは `definition_missing` と `need_bodies`、不一致は `definition_mismatch`。v1 の答えは変わらない。host は下流の action に、この使う形の `bytes` を渡す。

`build` の `row_input` は `host_options`・`performance_options`・`render_metadata` を必須とする。`input_kind`、`committed_description`、`metrics`、`provider_usage`、`plugin_context`（`enabled`・`disabled`・`plugin_names`）、`image_ddl`・`image_provenance`、`sketch_request`、`has_parent`・`derivation_kind`、`render_limits_source`、`interpretation_seed`・`seed_text` も受ける。`row_facts` は保存の列へ写す事実で、未指定なら null。実行からの保存のため `ddl_source_origin` と壁時計の経過時間を含めない。

`read` は任意の `diagnostics` も受ける。`plugin_diagnostics` は配列か、schema `inku.plugin-diagnostics.v1` と `plugins` 配列を持つ object とし、答えの `diagnostics` では配列に揃える。`host` の中の診断は host が渡す。文脈は変更しない。

`read` の `derivation_kind` と `history` を指定すると `inherit` を返す。記述を読み直す種類は image の記録と来歴を継がず、他は継ぐ。親の作品名は子が別の名を付けない時に使う。種類の省略時は null。`render_options` は history から描画に必要な値を組み立てられない場合 null。

`edit_decision` は `old_config`・`new_config`、`old_options`・`new_options`（各 `runtime` と任意の `record`）、`old_source`（null 可）・`new_source` を受け、`decision` に `commit` または `fork` を返す。runtime で比べる鍵は答えの `runtime_keys` に示す。

## 3. 描き直し

`render_request` は、`bytes`、作品の `history` の列（`score`・`render_seed`・`composition_seed`・`render_wild`・`render_color_catalog_id`（無ければ `catalog_id`）・`render_canvas_aspect_id`（無ければ `render_canvas_aspect`）・`render_color_map`）、任意の `overrides` から、`render_saved` に渡す要求を作る。

- `overrides` に書けるのは `render_seed`・`composition_seed`・`wild`・`svg_profile`、`catalog_id` と `color_map` の組、`canvas_aspect_id` と `canvas_height` の組。
- 画面を替える時の幅は、高さ × 画面の比を偶数への丸めで整数にする。
- `svg_profile` の既定は `display`。種は `render_saved` の数の形で渡す。

## 4. 作品パック

- `export_refinement`：`bytes` と作品の列（`id`・`catalog_mode`・`draw_route`・`ui_lang`）から、`workpack_encode_line` に渡す refinement の記録を作る。
  - `saijiki`：document に欄が無ければ `inku.saijiki.v1`。
  - `authority`：`{authority, origin}` だけ。
  - `definition_locks`：`document.macro_locks`。
  - `options.route`・`options.catalog_mode`：古い読み手のために書く。
  - 文脈が読めない作品は `{"outcome":"omit"}`。ただし v2 の本体の欠け・不一致は `definition_missing`・`definition_mismatch` で断る。v2 から復元した context の `config.catalogs` は `[]`。
- `import_work`：パックの `history` の行、任意の `refinement` の行、ホストが作る `variation_id`、ホストの `render_defaults`（`canvas_height`・`clip`）、任意の `color_maps`（色カタログの id から、その描画の色の表へ）から、次を返す。
  - `history`：作品に書く列の値。`draw_route`・`sketch_requested`・`composition_requested`・`catalog_mode`、`ui_lang`・`image_ddl`・`image_provenance`、版を移した時の `ddl`、埋めた時の `render_color_map`。
  - `context`：文脈の bytes と link の値。
  - `variation`：variation の行の値（`revision` "1"・`document_json`・`authority_digest` ほか）。
  - `definitions`：版を移した時の `config.definitions`。

  決まり：
  - 歳時記が今の版でなければ、core の移し替えで今の版へ移す。DDL が入力の上限（`INPUT_MAX_CHARACTERS`、100,000 字。code point で数える）を越える時は移さず、`context_skipped` を `ddl_too_long` にする。移し替えは DDL の長さに比例して時間がかかり（4 MiB で約 5 秒）、上限を越える DDL から描いた作品は無い。
  - 文脈を作れない時（refinement が無い、版が無い、版を移せない、移す DDL が長すぎる、DDL が無い、型として読めない）は、`context: null` と `context_skipped` を返す。作品は推敲の記録なしで入る。
  - `render_color_map` が無い・null・空の文字列で、作品の `render_color_catalog_id`（無ければ `catalog_id`）が `color_maps` にある時は、その表を正規の JSON の文字列にして返す。描き直しの要求はこの列が無い作品を断るので、古いパックの作品はこれで描き直せる。表が無い時・色カタログが表に無い時は返さない。
  - history の 4 つの欄は、行にあればそのまま使う。無い時だけ次の表で決める。

| 列 | 無い時の決め方 |
| --- | --- |
| `draw_route` | `options.route` |
| `catalog_mode` | `options.catalog_mode` |
| `sketch_requested` | 道が決まった作品だけ。`sketch_state` が `off` なら 0、null なら null、ほかは 1 |
| `composition_requested` | `image_ddl` のある作品は null。道が `stages` なら 1、`read_and_draw` なら `description_ddl.composition` がオブジェクトの時 1、ほかは 0 |

## 5. 古い形の書き直し（DB の移行）

`upgrade` は `from`（`server_v1`・`server_v2`・`server_v3`・`android_v2`・`swift_performance_v1`）、古い文脈 `context`、ホストの行の事実 `facts` を受け、新しい形の bytes を返す。

- `facts` に入れる物：
  - Server・Android：`link`（`variation_id`・`revision`・`ddl_digest`）、`history`、`variation`（`revision`・`origin`・`authority`・`document_json`）、`render_defaults`。
  - Swift：`variation_id` と `history`。
- 作り方：
  - Server の document は、作品の `ddl`・`config.language`・`config.definitions` の lock・variation の版で作る。variation が同じ revision なら、その document と source・language・版が等しく、lock が名・版・digest の集合として等しい（並びと `sha256:`・aliases の有無は数えない）ことを確かめ、variation に保存した document をそのまま使う。
  - Android の記録は `render_metadata_json` から移す。
  - Swift は、取り込んだ作品の revision が無ければ "1"。保存していた描き直しの options が、§3 で作り直す物と等しいことを確かめる。
- 歳時記の版は変えない。
- 断る理由は名で返す：`definition_locks_mismatch`・`document_mismatch`・`render_options_mismatch`・`record_unreadable`・`ddl_mismatch`・`link_mismatch`・`document_missing`・`canvas_unknown`。ホストの移行は断りを数えて止め、作者に伺う。
- `facts.fill` が true の作品（取り込んだ作品と Android の作品）には、空の列だけを §4 の表で補う値を `history_fill` で返す。

## 6. 作品 ID の検索

`history_id_search` は `query` が作品 ID の全体・頭・尾として当てはまるかを `{exact, prefix, suffix}` で返す。大小は区別しない。

- UUID の形：1〜36 字で、0 起点の 8・13・18・23 の位置が `-`、ほかは 16 進。
- Swift の形：
  - 全体：16 進 32 字か 64 字の後に `_` と数字。
  - 頭：`^[0-9a-f]{1,64}(?:_[0-9]*)?$`。
  - 尾：`^[0-9a-f]{0,64}_[0-9]+$`。

## 7. 共通 fixture

[saved-context/](fixtures/saved-context/) の `<名>.request.json` と `<名>.answer.json` の組。各ホストは要求を自分の口に渡し、答えとバイトで一致することを確かめる。core の答えを書き直す時は `INKU_BLESS_SAVED_WORK=1` で core の試験を回し、差分を読んでから保存する。

## 8. Server の停止中の移し

Server の registry v11 は owner ごとに定義本体を共有する表と、作品の link からの参照を作る。移しは `saved_work_context_v1` の印を要求し、v1 の link だけを v2 にする。孤立 link と v1 以外は数えて飛ばし、断りが一つでもあれば transaction 全体を戻す。VACUUM はしない。

配備時は Server の書き手を全て止め、新 build を入れる。止めたまま `INKU_DB_URL=sqlite:////絶対パス/inku.db` を明示して `python -c 'from inku_server import db; db.init_db()'` を新 build の環境で実行し、v11 の表を作る。registry の更新は移行前の backup を残す。次に `server/` から `python scripts/migrate_saved_context_compact.py apply /絶対パス/inku.db /絶対パス/未作成のbackup.db` を実行する。この script も移し前の backup を排他的に作り、`BEGIN IMMEDIATE` で書く。`recover` に同じ二つの path を渡すと backup の整合性と済みの印を確認できる。成功と結果を確かめてから Server を起こす。

旧 build は v2 と v11 の registry を読めない。旧 build に戻す場合は、停止したまま registry 更新前の backup に戻す。その backup 後の保存は失われる。v2 対応の build に戻す場合は v11 と v2 を扱える版を使う。将来 plugin の名や歳時記の移しが必要になった場合、本体の表と参照を含めて扱う。

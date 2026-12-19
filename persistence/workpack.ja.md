# 作品パック v1

各行の検証、取り込み対象と起点の決定、書き出しの正規 JSON 行は共有 core の `workpack_read_line`、`workpack_plan`、`workpack_encode_line` を使う。core は1行64 MiBまでを扱う。ファイル全体の256 MiB上限、行の切り出しと一時保管、DB の読み書きとトランザクションはホストが担う。

`.inkupack` は UTF-8、LF 区切りの JSON Lines。最初の行に `format: "inku.workpack"`、`format_version: 1`、`persistence_contract_version: 2`、`exported_at`（Unix ミリ秒）、`producer`（host、app_version、build、schema_version）、`counts` を置く。続く行は `kind` を持ち、history、lineage_node、lineage_edge、annotation、colophon、refinement の順に置く。counts はこれらの種類ごとの件数で、食い違えば不完全なファイルとして断る。最初の 5 kind の件数は必須。`counts.refinement` がなければ 0 と読む。同じ版の未知の欄と kind は無視し、より大きな format_version は断る。

Server の producer は host が `server`、schema_version は Server の `MIGRATION_VERSION` である。

history、lineage_node、lineage_edge の欄は [contract.json](contract.json) の対応する records の `required_common` と `optional_common` の論理名を使う。required は null も明示し、host_only は運ばない。保存済み SVG、JSON 文字列、ハッシュは書き換えない。history だけは、契約の `pack_fields`（`pack_optional`）の欄も運べる。どの host も専用の列に対応づけない、パックだけの欄で、今は歳時記 v5 への移行の印 `migration_placement`（`words` と `consumed` を持つオブジェクト。`words` の各語は空でなく 200 字以内。読み手も書き手も中身を検査する）だけである。Server と Swift はこの欄を作品の列でなく移行の記録として扱う。

## encoding と JSON の型

| encoding | JSON の型 |
| --- | --- |
| text、utf8_text、utf8_svg | 文字列 |
| unix_epoch_milliseconds、integer_milliseconds | 整数 |
| unsigned_decimal_text | 十進の文字列 |
| canonical_json_object | JSON オブジェクトを表す文字列 |
| boolean_0_1 | 整数 0 または 1 |
| finite_number | 有限の数 |
| null_or_legacy_expanded | null または文字列 `legacy_expanded` |
| rh3_or_legacy_text、dh1_or_legacy_text | 文字列 |

新しい encoding はこの表を更新してから使う。null を許す欄は null も書ける。Server の文字列の 0/1 は整数に変える。

annotation は `history_id`、`note`（null または前後の空白を除く 240 字以内の文字列）、`for_revision`（0/1）。旧 `for_share` は運ばない。colophon は `id`、`target_node_id`、`branch_snapshot`（JSON 文字列）、`model`、`at`、`language`（ja/en）、`body`、`warnings_json`、`fact_sheet_json`。Swift は任意で `generated_body`、`adopted_body`、`signature` を追加できる。body は採用文があればそれ、無ければ生成文。読めない host は annotation と colophon を飛ばせる。

同じ作品または節点の ID が既存なら作品を飛ばし、既存の印とコメントを保持する。ごみ箱の作品も既存として飛ばし、ごみ箱にあるために飛ばした数を別に数える。ただし、作品の ID が無く、節点が完全削除の tombstone として残っている作品は取り込む。その節点は同じ ID と元の起点のまま生きている節点に書き直し、新しい辺は足さない。その節点に触れる辺で、取り込み先に同じ親と子の辺があるものは、その辺の metadata をパックの値に戻す。親として戻した節点の子がパックに無い辺の metadata は空のまま残る。作品のない節点は入れない。両端が存在し子に親がない辺だけを入れ、起点は取り込み先で決め直す。全行の検証後、取り込みは一つの transaction で行う。上限は 1 ファイルあたり 256 MiB、1 行あたり 64 MiB。書き出しにはごみ箱の作品を含めない。取り込みは `trashed` を保存する。接続情報、設定、実行記録、サムネイルは含めない。

## 推敲の記録

`refinement` は同じパックに history がある作品につき 1 行まで。既存のために作品を飛ばすとき、その推敲の記録も飛ばす。旧版の読み手は未知の kind として末尾の行を飛ばせる。

| 欄 | 必須 | JSON の型と制約 |
| --- | --- | --- |
| `history_id` | はい | 空でない文字列 |
| `saijiki` | いいえ | 空でない文字列。書き出しは `inku.saijiki.v1`〜`inku.saijiki.v4` を許す。無ければ推敲の記録なしとして取り込む |
| `config` | はい | 保存した `PipelineConfig` のオブジェクト |
| `options` | はい | オブジェクト。任意の鍵は `catalog_mode`（`fixed`・`auto`・`random`）、`route`（`stages`・`read_and_draw`）、`ui_lang`（`ja`・`en`） |
| `authority` | はい | オブジェクト。 `authority` は `description_authoritative`・`ddl_authoritative`・`legacy_unknown` のいずれか、`origin` は `stage1_generated`・`user_authored_ddl` のいずれか |
| `definition_locks` | いいえ | 配列。各項の `qualified_name` と `version` は空でない文字列、`digest` は `sha256:` と小文字 16 進 64 字。任意の `aliases` は文字列の配列 |
| `placement_record`・`completion_ranges`・`laws_layers`・`laws_basis`・`description_ddl`・`image_ddl` | いいえ | 保存した記録のオブジェクト |
| `image_provenance` | いいえ | 文字列 |

`placement_record`（`inku.placement-record.v1`）を優先する。旧 `completion_ranges` は読み込み用に残し、新しい控えは `placement_record` にだけ書く。未知の記録と最上位の追加欄も保持する。

取り込み時は `config` と保存した記録の外側がオブジェクトであることを確かめる。中身は取り込み先でその作品を推敲するときに core が確かめる。読み手は未知の欄を無視する。書き手は未知の欄と `options` の未知の鍵を断る。

| Server の選び | 書き出し先 |
| --- | --- |
| `stage1_model`・`stage2_model`・`catalog_id`・`render_seed`・`composition_seed` | history の同名の欄 |
| `instruction_lang`・`instruction_lang_resolved` | history の `instruction_lang_requested`・`instruction_lang_resolved` |
| `canvas_aspect` | history の `render_canvas_aspect`・`render_canvas_aspect_id` |
| `wild` | history の `render_wild` |
| `sketch` | history の `sketch_requested`。写生の文は `sketch_text`・`sketch_grain`・`sketch_state` |
| `composition` | history の `composition_requested`（構図の on・off。形・主の法則・主題の選びは子に引き継がないので運ばない） |
| `kotei` | history の `kotei_requested`（効いた工程の語。型で描いた作品は 0） |
| `route`・`catalog_mode` | history の `draw_route`・`catalog_mode`。古い読み手のため `refinement.options` の同名の鍵にも書く |
| `canvas_fit` | `config.compiler.host.canvas_fit` |
| `ui_lang` | `refinement.options.ui_lang` |

診断、provider の使用量・計測値・個人の接続文脈・ChatGPT の固定、batch・保存・数え・developer の鍵、`catalog_reading`、`chunk_plugin_offers`、`presentation`、`clip` は運ばない。ホスト側の `variation_id`・`revision`・`ddl_digest`・`score_sha256`・`protocol_version` は取り込み先で作り直す。

書き出すホストは document の `saijiki` をそのまま書く。保存した document に欄がなければ、`inku.saijiki.v1` を明示する。取り込み時に refinement の版が無ければ、推敲の文脈を作らず、作品・節・注・奥書は従来どおり取り込む。版を推測しない。`workpack_plan` は版なしの行も返すので、ホストは `workpack_read_line` の identity の `saijiki` が null かどうかで判断する。

document を作り直すとき、`source` は history の `ddl`、`language` は history の `instruction_lang_resolved`（無ければ `config.language`）、`macro_locks` は `definition_locks`、`saijiki` は refinement の版を使う。`inku.saijiki.v1` は保存済み document の形に合わせて `saijiki` を書かず、従来と同じ手順で移し替える。

## 描いた時の選び（history の欄）

`draw_route`（`stages`・`read_and_draw`）、`sketch_requested`・`composition_requested`・`kotei_requested`（0/1）、`catalog_mode`（`fixed`・`auto`・`random`）は history の `optional_common` の欄で、作品を描いた時の記録をそのまま運ぶ。Server と Swift の文字の 0/1 は整数に直す。`workpack_read_line` は列挙の外の値を断る。Server はこれらの欄を値のある作品の時だけ書くので、値の無い作品のパックのバイトは変わらない。読み手は契約に無い history の欄を読み飛ばすので、`kotei_requested`（P9、2026-12-06）より前の build もこの欄のあるパックを読める。

## 描いた端末と build（history の欄）

`render_platform` と `render_build_number`（どちらも文字列、2026-12-07）は history の `optional_common` の欄で、作品を描いた端末と、その端末のアプリの build 番号を運ぶ。端末の名は `server`・`android`・`apple-macos`・`apple-ios` の 4 つで、header の `producer.host` と同じ綴り（iPhone と iPad はどちらも `apple-ios`、Web・CLI・バッチはどれも `server`）。build 番号の体系は端末ごとに別（Server は `web/BUILD_NUMBER`、Android は `BuildConfig.BUILD_NUMBER`、Apple は `CFBundleVersion`）なので、番号は端末の名と対で読む。どちらも描いた時の事実で、子はどの派生でも自分を描いた端末と build を記録し、親の値を継がない。`rh3` の材料にも入れない。

`workpack_encode_line` は 4 つの名の外の端末を断る。`workpack_read_line` は文字列かだけを見るので、後で端末の種類が増えても古い build はパックを断らない。値の無い作品は欄を省く（`null` も `""` も書かない）ので、値の無い作品のパックのバイトは変わらない。取り込むホストはパックの値をそのまま保存し、自分の端末の名や build で埋めない。

取り込むホストは、history の欄を先に読む。欄の無い古いパック（Build 1478・1479、Mac Build 409 など）では、core の `saved_work` の `import_work` が refinement と記録から決める（[保存した作品の文脈](saved-work-context.ja.md) の §4）。

共通 fixture は [従来の最小パック](fixtures/workpack-minimal.inkupack) と [推敲の記録を含むパック](fixtures/workpack-refinement.inkupack)。

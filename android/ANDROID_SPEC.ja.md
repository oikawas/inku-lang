# inku Android 実装メモ

## 2026-12-23 モデルの記録が無い作品

LLM を一度も呼ばずに直接の指示書を描いた作品には、モデルを記録しない。記録するかどうかの判定は共有 core の保存行（`SPEC.ja.md` の `provider_usage`・`parent_models_unrecorded` の規則）だけが行い、Android は判定に要る値を渡して答えをそのまま保存する。Room の版、保存済みの作品、作品パックの欄の名は変えない。

- 渡す値：新しい実行は `provider_usage` を空の object で始める。欄の無い旧保存の実行は `null` で渡し、送信が無かったとは扱わない。親の作品があれば、二つのモデル欄がどちらも空の時に `parent_models_unrecorded` を `true` にする。
- 保存前の実行を編集して分けた時：元の実行に送信が無く、その親も無いか記録なしなら `parent_models_unrecorded` を `true` にし、編集を重ねても引き継ぐ。
- 保存：core が返した `null` を、文字列の "null"、空文字、選択中のモデルに置き換えない（`recordedModel`）。
- LLM を呼ばない描き直し（保存した楽譜からの描き直し、再演の比べからの保存、紙に合わせる、タッチの変更など）：親の二つの欄をそれぞれそのまま子に写す。親が記録なしなら子も記録なし。
- 保存した楽譜だけでは描けない推敲：親に記録があればそのモデルを使う。無ければ画面で選択中のモデル、それも無ければ既定のモデルを使う（`refinementModel`）。モデルの見比べで選んだモデルは、どちらよりも優先する。
- 表示：生成情報のモデルの項は「—」、JSON の `stage1_model`・`stage2_model` は省かずに `null` とする。「モデルを変える」では、記録の無い作品はどのモデルも選べる。
- 直接描いた直後も、画面で選択中のモデルは変わらない。

## 2026-12-22 製図ペン

Android は共有 core の製図ペンを同梱し、歳時記 v5 の画材一覧に「製図ペン」を表示する。DDL 41・DDL engine 88、Score 0.27.0、render engine 112、onpu engine 12 に対応する。保存済み作品の DDL や歳時記を移行・書き換えない。

## 2026-12-16 位置の書き方

「描くときのデフォルト」では、記述と記述のバッチで別々に「位置の書き方」を選ぶ。「描き方」と同じく「言葉と数」（`words`）と「数だけ」（`numbers`）を横に並べ、選択中の方を強調する。初めて使うときも、保存済みの設定に `placement` がないときも「言葉と数」を選択する。描く画面には置かない。

「言葉で描く」で一作を描くときは「記述」の設定を使う。入力欄で開いた作品から子を描くときも、モデルの見比べ、構図の変更、記述の修正、写生の切り替えも、どの画面から開いたかにかかわらず同じ。バッチの再試行には開始時の方式を使い、方式のない旧バッチは「数だけ」で再試行して記録する。作品情報と系譜の詳細表には記録された方式だけを表示し、記録がないときは項を省く。系譜の札には表示しない。

## 2026-12-16 指示書の置き

主画面の絵にも「置きを見せる」で印を出せる。推敲メニューでは句を選んで結び直すか置き直す。全ての句を法則に合わせ直す操作と全ての句を置き直す操作もある。「置き直す」は対象とモデルを示し、確認してから送る。作品情報には置き手に送った決まりと入力が残る。

引用した位置の言葉と数字は一組で編集する。言葉を押すと数字が開く。数字を書き直した時や紙の印を引いた時は、必要なら「結び直す」で今の数字を言葉に結び直せる。「法則に合わせ直す」は端末内で計算する。印と前の位置は表示だけで、保存した絵には入らない。コピーと書き出しには数字を含む原文を使う。

置き手を呼ぶのは、直接描く時に「LLM を呼びます」と件数を示した句と、保存作品で「置き直す」を選んだ句。指示書と配置済みの形を描画モデルに渡す。記述と写真は添えない。移行で生じた空の句は、最初の送信開始と同じ取引で使用済みにする。引用のない範囲も、控えと比べて言葉だけを直した時は、編集欄の下に件数とモデル名を示す。日本語変換中でも「DDLから描画」を押せばその時の本文で描画に進む。置き手を呼ぶための確認窓は出さない。

「置き直す」の成功は子の作品に記録する。「配置を変える」は置き手を呼ばず、構図の控えを使い、選び直した指示書と控えを対で継ぐ。構図の控えがある作品で選び直しに失敗した時は、別の種で描き直さない。

## 2026-12-16 引用のない範囲の置き（A3）

札と件数は JNI の `placement_states` から読む。言葉だけを直すと「言葉を直した」と「LLM を呼びます」を表示する。通常の穴もある時は補完の承認後に改めて置く句を調べる。数を直すと、言葉も変えた場合を含めて「言葉から離れた」と表示し、自動で送らない。「結び直す」は端末内で行う。控えがなくても言葉付きの範囲なら印を動かせる。保存作品では明示して置き直せる。言葉のない範囲は対象にしない。

名と数が一致する範囲だけ点線で示して畳む。構図の印の位置、畳む位置、数に合わせた名の変更は core に従う。原文・コピー・選択・日本語変換に札を混ぜない。

読める `placement_record` を優先し、旧 `completion_ranges` は読み取り用に残す。新しい実行・保存文脈・派生・作品パックに二重に書かない。Room の表と既存パックの原本は変えない。旧 JNI `completion_range_states` の export は呼ぶ所が無いので消した。`range_words_not_kept` は過去の記録の表示にだけ使う。

## 2026-12-12 音譜 S8 と公開

設定の Build 表示を 7 回タップすると、開発者モードのスイッチが現れる。スイッチの表示は設定を開いている間保ち、オンの時は設定を開き直しても表示する。開発者モードは既定でオフ、端末に保存する。制作画面と全画面の保存作品に、公開リリースでも「聴く／止める」を出す。未保存、描画中、ごみ箱では使えない理由を示す。作品を切り替えたり、作品画面を離れたり、サインアウトすると停止する。

保存作品の DDL、Score、描画条件、言語と保存文脈から共有 core で音譜（engine 1）を作る。情報の画面に端末の音の engine の版を出す。記録のない seed は null。JNI の合成器は 48 kHz ステレオを生成し、AudioTrack の media 音量で鳴らす。出力が 48 kHz に対応しない場合は出力周波数へ変換する。再生開始は 2 秒、手動停止は 1.5 秒でフェードする。音声フォーカス喪失、イヤホン取り外し、バックグラウンド移行では直ちに停止する。継ぎ目の 10 秒前への移動は設けない。

## 2026-12-11 作品パック：完全に消した作品の取り込み直しと、ごみ箱の数

作者の決定（12-11）に従い、core・Apple・Server（Web）と揃えた。完全に消した作品は取り込み直せる。ごみ箱の作品は今までどおり飛ばし、ごみ箱にあるため飛ばした数を分けて知らせる。

- 既存の集め方（`WorkPack.existingIn`）：作品・節・辺を SQL で引き、core の plan の `existing` に `tombstones`（`lineage_nodes.state='tombstone'` の節。今までどおり `node_roots` にも入れる）と `trashed`（`history_items.trashed` の作品。今までどおり `works` にも入れる）を足して渡す。
- 生き返る節：core は tombstone の節を、出力の `node_roots` に元の root で出す。`insertNode` は REPLACE なので、パックの生きている行（`state`・`history_id`・hash・`at`、`deleted_at` は無し）で丸ごと置き換わる。`lineage_nodes` を指す外部キーは無いので、置き換えで他の表は消えない。
- 辺：系譜の形は DB のまま。core の `restored_edges` の辺は、親と子が同じ既存の辺の `metadata_json` をパックの値で書き直す（完全削除が `{}` にした値）。
- 推敲の記録（`pipeline_history_links` と `saved_context_body_refs`）：完全削除で、その作品の link と ref も消す（Server の `HistoryPermanentDeleteWriter` と同じ範囲。持ち主を問わず作品の id で消す）。本体（`saved_context_bodies`）は、ref が 1 つも残らない物だけを消すので、他の作品と共有する本体は残る。取り込みでは、受け入れる作品の id に前から残っている link と ref を、同じ transaction の中で書く前に消す（この直しより前の完全削除が残した物。受け入れる作品には保存された行が無いので、その id の link は残り物）。前は link の書き込みが主キーで失敗し、取り込み全体が戻っていた。
- 知らせ：取り込みの前の窓で、「既存のため飛ばす作品」を `skipped − skipped_trashed` にし、ごみ箱の数が 1 以上の時だけ、件数の下に「ごみ箱にあるため取り込めない作品 K 件（ごみ箱から戻してください）」を出す（Web の `historyWorkPackTrashed` と同じ文）。取り込みの後には数を出さない（Web と同じ）。
- Android には奥書の表が無いので、奥書の上書きは無い。
- 確かめ：`WorkPackReimportTest`（本物の Room 20 の表と host の SQLite で、ごみ箱の作品が飛ばされ数えられること、完全に消した作品が生きている節で戻り辺の metadata が戻ること、推敲の記録の付いた作品の完全削除と取り込み直し、前の完全削除が残した link からの取り込み直し）、`WorkPackTest`。

## 2026-12-07 作品の帯・色カタログの自動選択の失敗の印（I-730）

Web の作品の帯（`CanvasPanel` の `render-meta-strip`）を Android にも作り、色カタログの自動選択に失敗し既定にした作品を、帯と生成情報で示す（作者の選択「Android にも帯を作る」）。

- 帯（`WorkConditionStrip`、`ui/WorkConditionStrip.kt`）：`CanvasHeroCard` の 1 行目（★・ハッシュ・2D/3D・全画面）の下、キャンバスの上に置く。項目は Web の `INPUT_PANEL_ORDER` の順（キャンバス・描画モデル・色カタログ・描き方・写生・構図・法則・配色・筆致制限を外す）に、サイズ（Web の `formatCanvasCapacity` と同じ KB）と作成を続ける。画像の作品は描き方・写生・構図を出さず、モデルの名は「画像を読むモデル」にする。記録の無い項目は `N/A`。値は Web の帯（`CanvasPanel` と `drawOptionRows`）と一項ずつ同じにする：キャンバスは名、モデルは core の `model_label`（Web の `modelShortName`。2 つの段のモデルが違えば「解釈 …」「描画 …」の 2 行、記録の無い段は「-」）、色カタログは「名 (記述から自動選択／固定)」（名は Web の `statusCatalogName` と同じく、引退した id と色の記録の無い作品に注を添える）、写生は状態の略（Web の `sketchStateShort`、`Sketches.stateShort`）と「(オン／オフ)」、構図・法則・配色は 1 項目、作成は Web の `toLocaleString` と同じ形。文言は Web と同じ語（`workCondition*`）。Web は項目の名の代わりにアイコンを出すが、Android には同じ絵のアイコンが無いので、文字の名を出す。
- 値は core の `options_of_work` で作る（`catalogRequest`）。入力の record は Swift の `DrawOptionsCore.recorded` と同じ形で、列の名を core の名に写し（`color_catalog_id` → `render_color_catalog_id`、`canvas_aspect` → `render_canvas_aspect_id`）、写生・構図・工程の語・筆致制限の Boolean は `"1"`・`"0"` にし、画像の作品（保存文脈に `image_ddl` がある）は `image_ddl: {}` を入れ、保存文脈の `config.compiler.host.catalog_mode` を `resolved_catalog_mode` として渡す。
- 1 行目の描き方（「言葉で描く」「型で描く」「写真から」）は外した。Web は帯にだけ描き方を出すので、それに揃えた（作者の選択）。
- 失敗の印：要求が `auto` で、保存文脈の mode が `auto_fallback_default` の作品は、core が `catalog.fallback` を付ける。帯の色カタログは「inku Default (自動に失敗し、既定)」、生成情報の色カタログの行は、作者が選んだ見本の形で「inku Default — 記述からの自動選択に失敗し、既定にした」（画像の作品は「inku Default — 画像からの…」）にする。「(自動に失敗し、既定)」は帯にだけ出し、印のある作品の行には今の「名 (id)」の id の括弧も付けない（`generationInfoColorCatalogName`）。印の無い作品の行は今のまま。前からある「選び方：選びに失敗し既定のカタログ」の行は変えない。前に保存した作品も、保存文脈に mode があれば出る。DB と作品パックの形は変えない。
- 送りの直し（Sonnet の色カタログの段だけ `strict`）は core の `provider_wire` にあるので、Android は core を作り直して出すまで届かない。
- 確かめ：`WorkConditionStripTest`（record の写し、本物の core で印が付く・付かない、Web の順と文言、記述・画像の文、1 行目に描き方が無いこと）。画面の確かめは作品パックで f50a44a7 を取り込んで見る。

## 2026-12-06 工程の語・Room 20（相の筆 P9b）

Web・Server の P9a（Build 1585）に揃え、言葉で描くの書き手に工程の 3 語（削り跡・塗り残し・重ね描き）を使わせる切り替え `kotei` を出した。

- 設定「描くときのデフォルト」の「記述」と「記述バッチ」に「工程の語」のスイッチ（`drawKoteiSwitch`）を置く。並びは構図・法則・配色の次で、画像と画像フォルダには出さない。既定はオフで、`draw_defaults` の各タブに `kotei` として保存する。この鍵の無い保存済みの既定はオフとして読む。制作画面の入力の欄には出さない。
- 送り方（`PaintRequest.kotei`）：親の無い新しい記述の作品は記述の既定を、バッチは記述バッチの既定（始めた時の値）を送る。開いた作品からの描き直しと構図と法則の変更は送らず、`AndroidWorkPipeline` が親の `kotei_requested` を引き継ぐ（Server の `prepare` と同じ。記録の無い親ならオフ）。言葉で描く時だけ、`SharedPipelineConfigBuilder` が manifest に `kotei: true` を入れ、実行の `host_options` に `kotei: "on"` を入れる。オフの実行の設定と host の文脈は今までと同じ。
- 記録：core の保存行が効いた値を `kotei_requested` に書く（言葉で描くでオンの時だけ `1`、ほかの記述の作品は `0`、画像と DDL の直書きは無し）。`AndroidWorkPipeline` は名前で読み、写しの描き直しは元の作品の値を写し、`InkuRepository` が保存する。
- Room 20（`MIGRATION_19_20`）は null 可の INTEGER 列 `history_items.kotei_requested` を足す（Room 16 の描き方の列と同じ形）。既存の行は NULL のままで、後から埋めない（`SavedWorkContextMigration` は変えない）。新しい build が開いた DB を古い build は開けない。契約の `hosts.android` は `20.json` を読み、`kotei_requested` を対応付ける。
- 作品パック：記録の無い作品は `kotei_requested` を書かない（Server と同じ）ので、既存の作品のパックのバイトは変わらない。取り込みは値をそのまま保存する。
- 作品の画面：Android の生成情報には描き方の記録の一覧が無いので、工程の語の記録も出さない（記録は DB と作品パックに残る）。
- 確かめ：`KoteiRequestedMigrationTest`（Room 19 から 20、値を保ち `20.json` と同じ表になる）、`PipelineManifestCoreTest`（オンかつ言葉で描く時だけ鍵が付く）、`DrawDefaultsTest`、`WorkPackTest`。

## 2026-12-01 pipeline の画面と次の動作

pipeline の段、稼働・取消・再開、停止理由、承認案、通らなかった穴と写生は core の `view`、送信・commit・描画・待機と必要な画像は `next`、前の画の無効化は `render_invalidated` を使う。復元時は保存 snapshot と Android の事実を `pipeline_view` に渡す。通信・Room・描画中の表示・画像の保管と画像が無い時の取消は Android が行う。SVG 上限越えの扱いは従来どおり。

モデルへの送信前に、snapshot と共に送信印を原子的に保存する。復元時に印があれば再送せず取消を求める。印の欄が無い旧保存は印なしとして読み、明示的に不明な場合は送信しない。画像からの DDL 書き込み失敗・描画不能は従来の「写真から」の二つの文を使い、provider の原因を付けない。記述からの書き込み失敗は core の段に一致する原因を表示する。


## 2026-12-01 作品のプラグイン文脈と DDL の共有 core 化

新規・保存・実行中作品のプラグインの定義、lock、compiler、有効・無効、名前、取り込み診断と見本可否は、保存 context または実行 snapshot をそのまま `work_plugin_context` に渡して決める。記述からやり直す時の定義の引き直しと目録の上限・同梱 package の決定も core が行う。端末の打鍵待ち、設定、データベースとファイルの入出力は Android に残す。

DDL の書き出しと取り込みは `ddl_export`・`ddl_import` が組み立てと検証を行う。定義が一つでも壊れていれば全体を断る。空の note は取り込み時に空のままにし、新しい作品の目録で core が限定名を補う。旧 history JSON、旧 DDL 欄、null と `legacy_expanded` の由来を保持する。書き出しは歳時記 v4、旧版の取り込みは v4 に移す。保存作品の書き出し言語は core が返す保存 config の言語を優先し、通知名の言語は DDL 本文から判定する。


## 2026-12-01 モデルの送り先と一覧の共通化

モデルの送り先、公開・利用可否、鍵の要否は共通 core の `send_target` で、描画・Vision の一覧は `model_choices` で決める。送信ごとに現在の設定と鍵の有無を渡し、使えない時は理由を示して送らない。鍵そのものは core に渡さない。Android の端末内モデル資産と一覧の並び、HTTPS または loopback HTTP の制限は引き続き Android が扱い、URL は core の `url_valid` も通す。カメラからの描画は `camera`、写真の観察は `camera_observation`、明示的な鍵の検査は `model_inspection`（text）で判定する。公開前モデルの明示検査は維持する。

保存済みの前置きのない選択が ChatGPT プランの公開一覧だけにある場合は、従来の送り先を保つため `chatgpt:` を付けて保存する。描画の初期モデルは `initial_model_selection` の Android の答えを使う。Room の表や列は追加しない。


## 2026-11-28 「配置を変える」「構図と法則を変える」の保存を決まりに揃え、4 つの再試行の予算を書く

core のレビューの step 1（作者の 15:26 の裁定）。

- 「配置を変える」（物の置き場）：辺の種類を `layout_change`、metadata を `{"place": {title, thing, at_from, at}}` にした（SPEC §12.6.3）。`place` は core の `chunk_moves` の action `place` の答えをそのまま使い、metadata は core の構図の決まり（`composition_rules_json` の action `metadata`）に作らせる。親の描画の種と構図の種を引き継ぐ（Swift と同じ）。前は `chunk_move`・`{chunk, at}` で書き、Android の表に無い種類なので保存で断られていた。
- 「構図と法則を変える」：metadata を core が作る鍵にした。法則を変える時 `{main_law_from, main_law_to, form}`、型だけの時 `{form_from, form_to}`。from は親の作品自身の構図の答え（`description_ddl.composition.answer`、Server と同じ）。親の記述が指示書で固定されていれば、送る前に core が断る。
- 置き場（`place`）と物の箱（`work_boxes`）は、Swift と同じ入力で core に問う：作品自身の構図の記録（辺が写しの種類でなければ `description_ddl.composition`）、無ければ core の `walk` が名指す祖先の記録、作品の辺の種類、保存時の config。前は記録を渡さず（`work_boxes` は保存の文脈に無い最上位の `composition` を読んでいた）、`place.thing` が null になっていた。系譜の札の `layout_change` は「配置」（macOS・Web と同じ）。
- 派生の種類の表と、記述を読み直す種類（`DescriptionLock`）に `composition_form_change` を足した（Server と同じ 7 種）。札は「構図と法則」。
- JNI に `compositionRules` を足した（`inku-render-android` の口だけで、core の中身は変えない）。
- `sketch_retry`・`composition_retry`・`laws_retry`・`colors_retry` を Stage 1 の予算で書く（Server の `pipeline_defaults.py` と同じ）。

## 2026-11-28 「思考を表示」の設定を消した

作者の裁定（Server・Web のソースレビュー、08:22）「`include_thinking` は Server の欄と Web・CLI・Android の送る側を消す」による。Android は Server へ送っておらず、この値は描画に渡っていなかった（core も読まない）。モデル選択の窓の「思考を表示」の切り替え（qwen3 の時だけ出ていた）、状態の `includeThinking`、設定の `include_thinking` の保存と読み戻し、`model_selection` の `include_thinking` の欄を消した。保存済みの `include_thinking` の設定の行は消さず、読まない。

## 2026-11-28 カメラの現像の画面と、その仕組みを消した

作者の指示「3を削除」（呼ぶ所が無いまま残っていた現像の画面と ViewModel の現像の仕組み）。撮った写真は、11-26 から画像のタブの通常の描き方で描いている（Step 5）。この節は、下の節のうちカメラの現像（現像の表示の段・再試行・取消・撮影プレビューのモデル選択・保存前の写真の一時コピー）を書いた所を置き換える。

- 画面：現像のカード（`CameraDevelopmentSurface`）と描き方の関数、完成を見せるカード（`CameraRevealCanvasHeroCard`）、プレビューの上のモデルの欄（`CameraModelOverlay`）、リモートへ写真を送る旨の注（`CameraVisionRemoteNotice`）を消した。色の token（`CameraDevelopment*`）と寸法の token（カードの幅・信号の線・保存の枠・描線）も消した。
- ViewModel：撮影から保存までを自分で進める仕組み（`runCameraInstantPrint`・`retryCameraDevelopment`・`cancelCameraDevelopment`・`CameraInstantPrintCoordinator`）、再試行のための入力・保存前の写真・止まった実行の id の保持を消した。止まった描画の承認・再開に写真を渡す道も無くなった。
- 撮影プレビューのモデル選択（`openCameraModelSelection`、状態の `modelSelectionForCamera`）を消した。モデル選択の窓は描画モデルだけを出す。
- カメラの状態（`CameraCaptureState`）は、撮影中（`Capturing`）・カメラを起動できない（`Failed(CaptureUnavailable)`）・なし（`Idle`）と、前からの `ReadyToEdit` だけになった。現像の段の文言（「画像を準備中」など 7 件）も消した。
- 残した物：保存済みの作品の元の写真の表示（`CameraOriginalPhotoThumbnail`）と、その写真を作品と一緒に消す処理。前からどこも作らない `ReadyToEdit` と、それを読む描画の分かれ道（`CameraDrawRouting`）。リポジトリの `approvePipelinePatch`・`resumePipeline`・`composeFromDdl` の `originalPhoto` の引数（今は渡す所が無い）。

## 2026-11-27 描くときのデフォルトのモデルの選び方を iPhone に揃える

作者の指示「描くときのデフォルトのモデルの変更UIをiphoneと同じに揃えて」「iphone版に寄せて」。iPhone の `DrawDefaultsSettingsView` と `BatchModelPickerView` に合わせた。

- 行：記述・記述バッチは「描画モデル」、画像・画像フォルダは「画像を読むモデル」。右にモデルの名（core の `resolve_display`）を 2 行まで出し、「›」で選ぶ画面を開く。
- 選んでいないときのモデル（作者の選択「core の既定に揃える」「core ＋使えなければ未設定」）：iPhone の `DrawOptionsCore.normalized` と同じく core の `normalize_user` から引く。core の既定の上に、制作画面で前に選んだモデル（`stage1_provider`・`stage1_model`）を重ねる。Android は Vision のモデルを別に持たないので、画像・画像フォルダは core の既定の Vision のモデルになる。そのモデルが端末で選べない（選ぶ画面のカードに無い）ときは、行を「未設定」とし、選ぶ画面も何も選んでいない状態で開く。画像のタブとカメラは描く前に「画像を読むモデルを選んでください。設定 → 描くときのデフォルト の「画像」で選べます。」と止める。記述は、使えないときは制作画面のモデルで描く。画像のタブのモデルの一覧の空の項は「描くときのデフォルト」に従う。
- 作品の一覧は `message` を出さないので、カメラのボタンで止めた理由（この文と、モデルの準備ができていない旨）は `homeNotice` に入れ、一覧の描く欄の上の帯（`HomeNoticeBar`）に出す。「✕」か次にカメラのボタンを押すと消える。
- 選ぶ画面（`DrawDefaultModelPickerSheet`）：上に「モデル選択」と「✕」、用途の札、一行の案内（Vision は「画像を読むVision処理に使うモデルを選択します。」、記述は「選んだモデルをこの操作に使います。」）。接続ごとに見出しを付け、用途（`llm` か `vision`）で絞ったモデルをカードで並べる。カードは名前・選んだ印・ラベル・オススメ度。選べないモデルは薄くして押せない。下に「選択中 …」「キャンセル」「決定」。カードを押しても下書きが変わるだけで、「決定」で保存する。選べるモデルが無ければ「選べるモデルがありません。設定 → モデル設定 で使用するモデルを選択してください。」を出す。
- 端末内のモデル（`local-litert-lm`）は画像も読めるので、両方の用途に出す。
- 「現在のモデルを使う」の項は無くした（iPhone に無い）。選んでいない状態へは「デフォルト値に戻す」で戻る。

## 2026-11-27 Step 1〜8e の直し：データの復元・働かない設定・カメラの権限・文言

Step 1〜8e の確かめで見つけた問題を直した。下の Step 7・Step 8e の節のうち、ここに書いた所はこの節が置き換える。

- DB のバックアップ（`InkuApplication.backupDatabaseTo`）：開いた接続から `VACUUM INTO` で 1 つのファイルを作り、選んだ文書へ写す。WAL にまだある書き込みも写しに入る（前は `inku.sqlite` の本体だけを写していた）。
- DB の復元（`InkuApplication.restoreDatabaseFrom`）：選んだファイルを一時ファイルに写し、SQLite の頭と版（10〜`SCHEMA_VERSION`）を確かめる。版がその外なら、何も替えずに断る。今の DB を `noBackupFilesDir/inku-before-restore.sqlite` に 1 つだけ写し、Room を閉じ、本体と `-wal`・`-shm`・`-journal` を替えて、アプリを起動し直す。描いている間は復元できない（前は開いた接続の下でファイルを上書きしていた）。
- 自動バックアップのスイッチを外した。保存するだけで、写しを作る処理が無かった。
- 画面から外した物：ユーザープラグイン（取り込み・有効・削除。描画に渡っていなかった）、モデルの「制限・メモ」（レート制限・出力の上限・メモ。送信で使われていなかった）、手書きの制限値の表（core の値から引いていなかった）、手書きの第三者ライセンス一覧（6 件だけで、全ての依存ではなかった）。保存済みの `user_plugins_v1`・`provider_meta_v1` の設定の行は消さず、読まない。
- 設定の「プラグイン・歳時記・未読語」は「歳時記・未読語」（`SettingsPane.Saijiki`）になった。未読語台帳は組み込みの歳時記だけと照らす。
- カメラ：アプリ内カメラ（`InAppCameraCapture.kt`）と CameraX の依存を消した。マニフェストの `CAMERA` の権限の宣言も外した。宣言したまま許可を持たないアプリは標準カメラを起動できない（`ACTION_IMAGE_CAPTURE` が `SecurityException` になる）。現像の画面（`CameraDevelopmentSurface`）と ViewModel の現像の仕組みは、呼ぶ所が無いまま残っている。
- 文言：`InkuApp.kt` の日本語の直書き 62 件は、`InkuStrings` に移すか、外した項目と一緒に消した。英語の「artwork」は用語集に合わせて「work」にした。

## 2026-11-27 プラグイン・歳時記・未読語・DB バックアップ・制限詳細・ライブラリグループ化（Step 8e）

Step 8e として、設定とライブラリの管理・拡張機能を拡充した。

- ユーザープラグイン・歳時記・未読語台帳（`SettingsPane.Plugins`, `ui/settings/ManagementPanels.kt`）：`.json` / `.zip` 形式のユーザープラグイン取り込み・検査・有効切替・削除、設定内からの歳時記語彙検索・閲覧、保存作品から歳時記・有効プラグインに未登録の語を抽出する未読語台帳（コピー対応）を追加した。
- DB バックアップと復元（`SettingsPane.DataManagement`）：SAF（`CreateDocument` / `OpenDocument`）で `inku.sqlite` を手動バックアップ・SQLite ヘッダ検証付き復元でき、自動バックアップ設定と最終バックアップ日時を保持する。
- 描画処理制限値詳細とモデル設定の拡張（`DrawingLimitDetailsCard`, `ProviderMetaDialog`）：制限設定画面に描画処理制限値詳細（SVG 上限・バッチ上限・コンタクトシート上限・系譜ノード上限）を追加し、各プロバイダカードでレート制限（RPM）・出力上限既定値・サービスメモを保存できるようにした。
- ライブラリのグループ表示（`LibraryHome.kt`, `HistoryGroupMode`, `LineageDao.getHistoryRootPairs`）：ライブラリメニューから「グループなし / 記述ごとにまとめる / 系譜ごとにまとめる」を切り替え、グリッド上に見出し付きでグループ表示できるようにした。2026-12-07（I-755）から「記述ごとにまとめる」は Server・Web・Swift と同じ core の `description_groups` に従う：群の鍵は記述の全体（`source_text`、無ければ入力）から作り、画像から描いた作品と記述の無い作品は群に入らず、群もその中の作品も保存の時刻（`created_at`）の新しい順に並び、作品が 1 つの群も出し、見出しは群で一番新しい作品の記述の 1 行目の 48 字までとする。

## 2026-11-27 系譜の強化：全体図・子ブランチ開閉・複数選択・詳細シート・奥書・長押しメニュー（Step 8d）

Step 8d として、系譜画面（`LineageColumns`, `LineageNodeCard`, `ui/lineage/LineageEnhancements.kt`）を拡充した。

- 全体図と子ブランチ開閉：ツールバーに「全体図」トグル（カード幅縮小表示）を追加し、子を持つノードに「子を畳む / 子を開く（+N）」ボタンと「すべて展開」チップを備えた。
- 複数選択（一括書出 / ごみ箱）：系譜画面での複数選択モードを追加し、選択作品の作品パック一括書出（`exportWorkPackMany`）と一括ごみ箱移動（確認ダイアログ付き）を実装した。
- 系譜詳細シート・奥書を読む・長押しメニュー：ノード長押しメニュー（`combinedClickable` + `DropdownMenu`）から「系譜の詳細」シート（ノード情報・派生メタデータ・親/子ナビゲーション）、「奥書を読む」ダイアログ（起点から対象までの世代別来歴文・コピー対応）、推敲メニュー、複数選択、ごみ箱移動へ到達できるようにした。

## 2026-11-27 作品パック拡張と書き出し拡張（Step 8c）

Step 8c として、作品パックの複数作品対応・OS からの直接起動、および書き出し・クリップボード設定を拡充した。

- 複数作品パック書出と OS 直接起動（`WorkPackExport.many`, `AndroidManifest.xml`, `MainActivity.kt`, `InkuApplication.kt`）：ライブラリの複数選択バーから選択作品を一括 `.inkupack` 書き出しでき、OS のファイルアプリ等から `.inkupack` を開いた際（`ACTION_VIEW`）にそのままプレビュー・取り込みダイアログへ渡すようにした。
- 共有カードとコンタクトシート（`ui/export/ExtendedExports.kt`, `ExportSheet`）：書き出しシートに「共有カード（PNG）」（作品に記述と色カタログを添えたカード画像）を追加し、ライブラリ複数選択バーから最大 24 作品の「一覧画像（コンタクトシート PNG）」を書き出せるようにした。
- クリップボード画像サイズ設定（`ExportSettingsPanel`, `WorkViewer.kt`）：画像コピー時の長辺高さ（`1080px` / `2160px`）を設定・永続化し、ビューアの画像コピーへ反映した。

## 2026-11-27 推敲の高度な手：構図と法則を変える・配置の物選択パッド（Step 8b）

Step 8b として、推敲メニューへ「構図と法則を変える（`composition-form`）」と「物の置き場を変える（配置の物選択パッド）」を追加した。

- 構図と法則を変える（`CompositionFormSheet`）：`PaintRequest` と `AndroidWorkPipeline` の `compositionJson` を拡張し、7 種の画の型（`one_corner / all_over / bands / dividing_line / grid / flock_and_stray / unequal_triangle`）および主の法則（`B1`〜`B10` 等）を指定して親作品から描き直せるようにした（推敲メニューの LLM グループに配置）。
- 配置の物選択パッド（`RefinementPlaceSheet`, `NativePipelineBridge.chunkMoves`）：Rust 共有コアの `inku_pipeline_uniffi::chunk_moves` を JNI 公開し、`work_boxes` で抽出した動かす物一覧と 3 つの置き場パッド（黄金分割の交点・三分割の線・中心）から、LLM 送信なしで指定位置へ移動して描き直せるようにした（推敲メニューの非 LLM グループに配置）。

## 2026-11-27 作品アノテーション（Room 18・コメント・推敲の印・作品パック連携）（Step 8a）

Step 8a として、作品ごとのコメントと推敲の印を保存できるアノテーション機能を Room 18 スキーマ移行とともに実装した。

- Room 18 スキーマ移行（`WorkAnnotationEntity`, `WorkAnnotationDao`, `WorkAnnotationsMigration`）：独立テーブル `work_annotations`（`history_id`, `note`［最大 240 文字］, `for_revision`, `updated_at`）を `MIGRATION_17_18` で追加し、完全削除時は連動して削除する。
- 作品パック（`.inkupack`）連携（`WorkPackExport.kt`, `WorkPackImport.kt`）：共有コアの `annotation` レコード形式で書き出し・取り込みに対応した（空アノテーションは omit）。
- UI（`WorkInfoSheet`, `WorkViewer`, `LibraryHome`）：作品情報シートからコメント編集・推敲の印 ON/OFF を保存でき、ビューアメニューからも推敲の印を切り替えられる。ライブラリ一覧では「推敲マークのみ」フィルタとコメント文の検索、タイル上の推敲印（`✎`）表示に対応した。

## 2026-11-27 設定画面の再構成・表示と操作拡充・色カタログシート・About 拡充・描画ログ（Step 7）

iPhone UI 移植の Step 7 として、設定画面の情報設計をカテゴリ別に再構成し、表示と操作・色カタログ選択・inku について・描画ログを拡充した。

- 設定トップの再構成（`SettingsHomePanel`）：最上部にクイック切替（テーマ／言語／UI モード［標準・シンプル・カスタム］）を配置し、カテゴリグループ（表示と操作／制作・描画／接続とモデル／書き出しと制限／inku について・ログ）で整理、最下部に「描画ログ」と Build 番号を配置した。
- 「表示と操作」拡充（`MiscSettingsPanel`）：文字サイズ 5 段階スライダー、カスタム UI モード項目別トグル、詞書き設定（表示・縦横・左右位置）、描画モーション ON/OFF（`draw_motion_enabled`）を追加した。
- 色カタログ選択の独立シート化（`ColorCatalogSelectionDialog`）：`ModalBottomSheet` へ刷新し、全カタログのスウォッチ展開と和名表示（`paletteNamesJa`）を備えた（`CatalogSelection.AUTO_ID` の位置・自動選択規約は維持）。
- 「inku について」拡充（`VersionInfoPanel`, `ui/settings/AboutInkuExtensions.kt`）：バージョン・キャンバススキーマ・プラットフォーム情報に加え、コンセプト・用語集・作者紹介・全依存の第三者ライセンス一覧ダイアログ（`ThirdPartyNoticesDialog`）を追加した。
- 「描画ログ」画面（`ui/settings/DrawingLogPanel.kt`）：直近 100 件の描画履歴一覧から詳細ボトムシートを開き、処理時間・モデル・色カタログ・キャンバス・SVG サイズ・Score version・トークン数・作品 ID コピーを確認できる。

## 2026-11-27 作品情報・生成情報 3 タブ・推敲シート刷新・DDL エディタ改善（Step 6）

iPhone UI 移植の Step 6 として、作品情報と生成情報の整理、推敲メニューと推敲シートの刷新、DDL エディタの機能拡充を実装した。

- 作品情報シートと生成情報 3 タブ（`ui/info/WorkInfoSheets.kt`, `GenerationInfoSheet`）：作品のサムネイル・ハッシュ・作成日時・キャンバス・色カタログ・記述コピー・技術メトリクス（SVG サイズ、Score version、Build 番号、トークン数、由来）をまとめた「作品情報」シートを新設し、ビューアおよび制作画面から開けるようにした。「生成情報」シートは `詳細 / プロンプト / Score JSON` の 3 タブ構成へ刷新した。
- 推敲メニューの 3 グループボトムシート化（`ui/refinement/RefinementSheets.kt`）：`WorkActionsDialog` を `ModalBottomSheet`（`絵を練り直す / 記述・モデルから描き直す / 作品管理`）へ刷新し、LLM を使う項目へ `LLM` バッジを付け、記述のない作品や指示書主導作品ではロック理由を表示する。
- 写生シートの独立刷新（`WorkSketchBottomSheet`）：対象作品カード、モデル選択、筆致制限を外す（Wild）トグルをボトムシート内に備えた。
- 推敲候補 UI と画材変更シートの統一（`RefinementPanel`, `ToolChangeDialog.kt`）：対象作品カード（`RefinementTargetWorkCard`）、候補タップによる拡大比較ダイアログ（`RefinementCandidateCompareDialog`）、複数候補でのチェック一括保存を双方に統一した。
- DDL エディタ改善（`DdlEditorDialog`）：保存時 DDL へ戻す「編集を破棄」ボタンと、選択中作品の常時縮小プレビュー＋範囲ヒントを追加した（既存の歳時記語彙バーは維持）。

## 2026-11-26 制作画面 3 タブ化・画像タブ・描くときのデフォルト設定・カメラ統一（Step 5）

iPhone UI 移植の Step 5 として、制作画面の 3 タブ構成（記述／画像／バッチ）、画像タブ、描くときのデフォルト設定、およびカメラ導線の iPhone 統一を実装した。

- 制作画面 3 タブ構成（`StudioInputTabs`）：制作画面に `記述 / 画像 / バッチ` の 3 タブ切替を配置し、ヘッダへ選択中作品の「系譜」ショートカットとツールメニュー「画像」項目を追加した。既存の DDL 直書き・補完確認・上書き確認・IME ピン留め・バッチ履歴/リトライは維持する。
- 画像タブ（`ui/studio/ImageDrawPanel.kt`）：Android Photo Picker（`PickVisualMedia`）およびファイル選択（`OpenDocument("image/*")`）から画像を読み込み、プレビュー・送信寸法・画像に近いキャンバス候補を表示する。来歴メモ編集、Vision モデル・色カタログ・キャンバス（「画像に合わせる」＋全比率）選択、初回リモート送信時の同意確認ダイアログ（`image_upload_notice_ack`）を備える。
- 描くときのデフォルト設定（`ui/settings/DrawDefaults.kt`・`DrawDefaultsPanel.kt`）：設定に「描くときのデフォルト」を追加し、4 用途（記述／画像／記述バッチ／画像フォルダ）ごとの条件（描き方・写生・構図・Wild・色カタログ・キャンバス・モデル）を `draw_defaults` へ即時保存する。新規作成（`clearPrompt`）・クイック描画（`startQuickDraw`）では「記述」の既定値を、画像タブ初期選択・カメラ撮影では「画像」の既定値を反映する。
- カメラ導線の iPhone 統一：アプリ内 CameraX（`InAppCameraCapture`）、プレビュー上モデル切替、現像カード演出（`CameraDevelopmentSurface`）、新規撮影時の元写真保存を廃止し、標準カメラ（`ActivityResultContracts.TakePicture`）のみとした。撮影後は一時ファイルを読み込んで即削除したうえで制作画面の画像タブへ渡し、「画像」デフォルト条件のまま通常の描画進捗で描画する（既存の保存済み元写真ファイルは削除しない）。

## 2026-11-26 クイック描画シート・全画面描画待機・完了通知（Step 4）

iPhone UI 移植の Step 4 として、ホーム下部バーからのクイック描画シート、全画面待機画面、完了バナー・ハプティクス・バックグラウンド通知を実装した。

- ホーム下部カード状態解決（`QuickDrawState.kt`）：接続・モデル準備・実行中・補完確認待ち・未保存候補・失敗に応じて案内文と遷移先（クイック描画シート／待機画面／制作画面／モデル設定／ChatGPT 設定）を出し分ける。
- クイック描画シート（`QuickDrawSheet`）：複数行入力、文字数・行数目安、「詳しく描く」（記述を制作画面へ引き継ぐ）、「描画する」（親なしの新規作品として開始）を備える。描き始めの文が欄に残っていれば保存時に欄を空にし、途中で書き直した文や失敗・停止・確認待ちの文は残す。
- 全画面描画待機画面（`DrawingWaitScreen`）：黒背景固定で、戻る（閉じても裏で継続）・停止、`記述 → 指示書 → 楽譜 → 画` 4 ステップバー、工程ログ・マスコット・経過秒数、確認待ち時の「開く」、失敗時の「再試行」を表示する。待機画面のまま保存が完了すると、触覚フィードバック後に全画面ビューアへ自動遷移する。
- 完了バナー・通知：待機画面を離れていた間に完了した場合は「描き上がりました／見る」バナー（ホーム・ビューア・設定）を表示し、アプリがバックグラウンド時は `POST_NOTIFICATIONS` 許可済みの Android ローカル通知を送る。表示設定 `draw_motion_enabled`（既定オン）も保存・復元する。

## 2026-11-26 全画面作品ビューアの刷新（Step 3）

iPhone UI 移植の Step 3 として、全画面作品ビューアを `CanvasHeroCard` から独立した `WorkViewerScreen`（`ui/viewer/WorkViewer.kt`）へ分離し、iPhone の見る画面に合わせた操作と配置へ刷新した。

- 背景・上下バー：黒背景固定（`PresentationDarkBackground`）。上部バーに閉じる（`‹`）、3D 中のみ「2D に戻る」、`⋯` メニュー（描画中は直下に `CompactRunStatusBar`）。下部バーに通常作品時は「スター」「推敲する」「共有」、ごみ箱作品時は「復元」「完全に削除」を配置する。
- ジェスチャ：シングルタップでオーバーレイ切替、ダブルタップで 3D 切替（3D 利用可能時）、ピンチで拡大・パン、左右スワイプで前後移動（端末傾き自動回転維持）、下スワイプで閉じる（ズーム中誤爆防止）、長押しで `⋯` と同一のメニューを表示する。
- 詞書（キャプション）：表示 ON/OFF・縦書き／横書き切替・縦書き時の左右位置切替（`caption_visible` / `caption_vertical` / `caption_position` に永続化）と fit 時の余白確保に対応。
- メニュー・ごみ箱：生成情報・系譜（「系譜 最大-今」維持）・制作で開く・書き出す（作品パック書き出し含む）・クリップボードに画像コピー・作品 ID コピー・ハッシュコピー（`renderHash != null` 時のみ）・最新へ／最古へ・ごみ箱へを配置。ごみ箱一覧からのタップでも全画面閲覧できる。

## 2026-11-26 ライブラリ中心シェルとホーム一覧刷新（Step 2）

iPhone UI 移植の Step 2 として、起動時のルート画面を作品一覧（ライブラリ）へ変更し、固定 4 ボタンのボトムバーを廃止した。

- ルートシェル：`AppTab.History` を初期画面とし、`BackHandler` は選択モード解除 → ごみ箱を閉じる → 設定／系譜／制作からホームへ戻る → ホームで終了の順に扱う。制作画面の左上にはホームへ戻るボタンを置く。
- ホーム固定ヘッダ：`すべて｜スター` セグメント、`⋯` メニュー（件数・選択・順序[新しい順/古い順]・表示形式[サムネイル/リスト]・ごみ箱・作品パックを取り込む・更新）、右上の歯車（設定）を配置する。一覧先頭を下に引くと検索欄（`HistoryIdSearch` 対応）が開く。
- 一覧表示：サムネイルは 3 列固定正方形グリッド（タイトル非表示・左下スター印・右上選択チェック・長押しメニュー）、リストは 1 作品 1 行（サムネ・題・日時・スター・モデル）。複数選択モードでごみ箱移動・復元・完全削除・ごみ箱を空にするを一括実行できる。
- 下部バー：通常時は常駐「描く」入力カード（制作画面へ遷移）＋右端カメラボタン。描画実行中はライブラリ下部および設定画面下部にコンパクトな進捗・停止バーを表示する。

## 2026-11-26 テーマ基盤（ライト／ダーク／システム追従）と文字サイズ・3D テーマ同期

iPhone UI 移植の Step 1 として、ライト／ダーク／システム追従のテーマ基盤と文字サイズ・3D テーマ同期を整備した。

- テーマ設定（`ThemePreference`：`system` / `light` / `dark`、既定 `system`）を `ui_theme` に保存し、`inkuColorScheme(darkTheme)` と `LocalInkuColors`（`inkuExtendedColors(darkTheme)`）で全画面の配色・枠線・ステータス色・システムバーの明暗を切り替える。
- 文字サイズは iPhone と同じ 5 段階（`90% / 100% / 110% / 120% / 130%`）とし、`inkuTypography` は最小 `12sp` の下限を保つ（旧設定値は最も近い段階に正規化）。
- 3D ビューア（`Ddl3DController` / `Ddl3DCanvas`）は現在のテーマに応じて `load-work` に `"dark"` または `"light"` を送る。

Room 17では保存作品の `render_hash`・`color_catalog_id`・`canvas_aspect` がNULLを許す。値が無い作品の再描画は既定の色と画面を使い、hashを計算して保存しない。

## 保存作品の文脈と検索

保存作品の文脈は共通coreの `inku.saved-work-context.v1` で作成・検証し、子へ引き継ぐ。描き直しの要求もcoreが作る。Room 16は描画の道・写生・構図の選択を列に保持する。起動時に旧Android文脈を一括して書き直し、断りがあれば更新せず報告する。作品のないリンクは数えて保持する。作品一覧とキャンバスの検索は作品IDの全体・頭・尾に対応する。

Room 19は保存文脈をDB内でv2に圧縮し、プラグイン定義の本体を内容のSHA-256で共有する。読み出し時にcoreがv1の使う形へ戻し、作品パックや子作品に渡す。旧文脈のv1化の完了後に既存行を移し、断った行はv1のまま保持して件数を報告する。作品のないリンクは移さず保持し、VACUUMは行わない。

## 2026-11-15 「ChatGPT でサインイン」の action を一般の名にし、host のコピーを消す

step 6（共通 core の片付け）。作者に見える変化は無い。

- Android は core のサインインの action を、サービスを付けた一般の名で送る：`sign_in_<名>` と `"service": "chatgpt"`（`ChatGptCore.call`。provider wire へは `sign_in_request`・`sign_in_stream`・`sign_in_error`・`sign_in_transport`・`sign_in_failure`）。古い `chatgpt_*` の名と、core の手順だけが使う部品の名は core が断る。
- 消したもの：`ChatGptEmailJson`、host の `/models` の送り（`chatGptModelsSend`）、`chatGptResponseError`、`chatGptFailureFor`、`modelArray`、`UrlConnectionChatGptHttp` の自前の header と form の本文（送りは全て core の答えで行う）。
- コピーをやめて core から引くもの：答えと失敗の本文の上限（既定を持たない。流れは `wire_limit` で守る）、戻りの頭の上限（`sign_in_auth_constants`）、登録の名札と状態、未完了の登録（core が読む形の保管を 1 回で作る）、公開（`ChatGptCore.publication` の 1 か所で問う）。core が書いた本文に host が当てていた 2 MiB の上限は消した。診断の行は、core の表のコピーでなく、形で印と失敗の種類を確かめる。
- host に残すもの：token を送ってよい host の表（`api.openai.com`・`auth.openai.com`。core の issuer・resource と食い違わないことを試験で確かめる）、`"chatgpt"` の id、試みの取り消しと前に出てからの交換、流れを受ける間の 1 秒ごとの確かめ、描画中の ChatGPT のモデルの横の状態の文、「モデルの選択」を押せる条件。

## 2026-11-14 「ChatGPT でサインイン」の接続は端末ごとに 1 つ

作者の指示（「選択　再認証　接続解除　削除　の部分の挙動がゴミ」「複数登録ある前提がいらない」、範囲は Web・Android も揃える、登録は client_id を捨てない）と、作者の答え 3 問（アカウントが替わった時は操作を 1 つ出す、`id_token_hint` を送る、片付けで残すのは今選んでいる登録）による。

- 接続の画面は、共通 core の `sign_in_connection_view` の 1 つの接続の答えで出す。
  - 状態の文（`status`）と名札（`label`）、その状態の操作（`primary`）を 1 つ出す。
  - `primary` は 4 つ。`sign_in`（ChatGPTで続ける）、`grant_plan`（プランの利用を許可する。同意を付けたサインイン）、`retry`（利用枠を確認して再試行。core の `resume`）、`new_sign_in`（新しい登録でサインイン。状態「前と違うアカウントです」の時）。
  - サインインの最中は「キャンセル」だけ（Android は同じ頁を開き直せない）。接続済みの時は案内と「モデル設定を開く」、どの時も「利用枠を管理」。
- 「サインアウト」は離れた所に置き、確かめの窓（題「サインアウト」、本文「この登録からサインアウトします。もう一度使うにはサインインが必要です。」、ボタン「サインアウトする」）の後に行う（2026-12-10 に「接続を解除」から語を替えた。Web と同じ語）。失効を送って token を消し、登録（`client_id`）・host の id・公開モデルの設定は残す。次のサインインは同じ登録で行い、認可の URL に `id_token_hint` が入る（URL は log に出さない）。その所に「ChatGPT の設定で inku の接続を外せます。外した後のサインインは、新しい登録になります。」の案内（`notice`）を出す。
- 消したもの：登録の選択、削除、「接続状態を確認」、未完了の登録の一覧、「アカウントを追加」。core の `select`・`delete` の手順も無くなった。
- `login` は登録の id を渡さない（core が保管の 1 つの登録を引く）。新しく登録するのは「新しい登録でサインイン」（`new_registration`）の時だけ。
- 起動の時に 1 度、core の `tidy` を回す。今選んでいる登録（無ければ接続済みで世代の一番新しい物）を残し、ほかの登録と未完了の登録を消す。OpenAI 側の項目は ChatGPT の設定で外す。
- 状態の文は毎回、接続の答えの `status` から出す。操作の失敗も `status` に出し、画面の下の一時の文には残さない。
- 保管：サインアウトと再認証が要る時の登録に `retained_id_token` が増える（そのまま書いて読む）。

## 2026-11-14 「ChatGPT でサインイン」の手順を共通 core の「次にすること」で回す

step 5。作者の答え（一度に作る、食い違いは項ごとの推奨の表）による。

- ログイン・token を使う・更新・一覧の取り直し・接続の解除・削除・選択・利用枠の停止と再開は、共通 core の `sign_in_flow_start`・`sign_in_flow_next` が答える `todo` を 1 つずつ行う（`ChatGptPlanManager.runFlow`）。Android に残るのは次のもの：
  - lock：`edit`（保管の読み書き）・`refresh`・`wire`。
  - 暗号化した保管の読み書き（ミリ秒と秒の直し）。
  - `UrlConnectionChatGptHttp` での送受信（締め切りと上限は `todo` のまま、入出力の失敗は `timeout`・`unavailable`・`too_large`）。
  - JCA での署名の確かめ（鍵の形の確かめを含む）、乱数、その日時の時差。
  - `127.0.0.1` の待ち受け（受けた要求の頭のバイトを core に渡し、core の答えをそのまま書く）と Chrome。
- token の交換（`purpose: token_exchange`）は、今までどおり inku が前に出てから送る（Android 17 の裏の通信の停止）。戻りの頁は core の `respond_before_exchange` で、受け取った時に「ChatGPTでの許可を受け取りました」「inkuへ戻ると接続を完了します。」の頁を返す。
- 保管の形：sign-in が終わっていない登録は `registrations_pending` に置く（前は `sub` の無い登録として `profiles` の中にあり、次に書く時に移る）。`refresh_owner`・`issuer` は保管の値のまま core に渡す（前の登録には無いので、`runtime` と core の issuer を足す）。
- 食い違いの表で変わる所：verifier は 64 バイト（前は 32）、戻りの頁は core の日英の HTML、一覧の取り直しの待ちは 15 秒（前は 30 秒）、日付だけの更新の時刻にもその日の時差を渡す、登録の数は完了と未完了を分けて数える。
- 戻りの要求の頭の読み、state・client id の確かめ、試みの数、登録の上限、discovery・JWKS・claim・名札・世代・保存の決まりは core が持つ。`CHATGPT_ISSUER`・`CHATGPT_TOKEN`・`CHATGPT_RESOURCE`・`CHATGPT_USAGE`・`CHATGPT_SCOPE` の写しは消した。

## 2026-11-14 「ChatGPT でサインイン」の送信の道と入出力の失敗を共通 core から

step 4。作者の答え（時間切れの文を足す、`Accept` は両方に付ける、読めない流れは再試行する）による。

- 送信先・method・header・鍵の付け方・答えと失敗の本文の上限は、共通 core の答えで送る。`/responses` は `sign_in_request` の答え、`/models` は core のモデル一覧の手順（`catalog`）。送る前の host の確かめ（`api.openai.com`・`auth.openai.com` の https だけ）は残す。ログイン（token の交換・更新・失効）は今のまま（step 5）。
- 失敗の答えは `x-request-id` を読み、本文の文字列のまま `sign_in_error` に渡す（JSON でない本文は、状態で決まる印になる）。`/models` の答えは core の手順が読み、読めない一覧は core の `chatgpt_response_invalid` になる。
- 入出力の失敗は新しい `sign_in_transport` で名付ける。読み・接続の時間切れと、締め切りの全体の時間切れは `chatgpt_transport_timeout`（`transport_timeout`・再試行）、ほかの入出力の失敗は `chatgpt_transport_unavailable`、上限を超えた答えは `chatgpt_response_too_large`。流れの `malformed` は core の印・種類・次の行動を使う（UTF-8 でない時は `provider_rejected`、ほかは `malformed_payload`）。
- `ChatGptException` は印と種類に加えて次の行動（`retry`・`diagnose`・`usage` など）を持つ。
- 時間切れの文「ChatGPTの応答が制限時間内に返りませんでした。時間を置いて再試行してください。」を足した（今までは「通信が途切れました」）。
- 送るバイト（本文・`Authorization`・`Accept`・`Content-Type`）と送信先の字は今と同じ。ChatGPT の Vision の送信は Android に無いまま。

## 2026-11-14 「ChatGPT でサインイン」の接続の見せ方と公開の編集を共通 core から

作者の決定（接続の状態の見せ方は Web に揃える、文言の表はホストに残す）で、step 2 として直した。

- 接続の画面：見せる物と押せる物は共通 core の `sign_in_connection_view` の答え。
  - 登録ごとに状態の文を出し、再認証・プラン利用の許可・接続の解除・削除を、選んでいない登録にも出す。利用枠の上限の時は「利用枠を確認して再試行」（core の `resume`、Server の `/retry` と同じ）。
  - 上の操作に「接続状態を確認」（保存した登録を読み直し、直前の失敗を消す）を足した。
  - カードの頭にはいつも知らせの文（`chatGptPlanDescription`）を出し、状態の行は直前の失敗の印がある時だけ出す。初めての時の「ChatGPTプランを使います」の窓は外した（作者の答え「Web に揃えて外す」）。
  - 「モデル設定を開く」は、選んでいる登録が接続済みでプラン利用の許可がある時だけ、案内の文とともに出す。`canUsePlan` もこの答え（`guide`）から読む。
  - sign-in が終わっていない登録（`sub` の無い仮の登録）は、登録の一覧と分けて「再認証（client id）」で出す。
  - 接続の解除は今までどおり確かめの窓を出す（core の `confirm`）。削除は今までどおり 2 段の確かめ。
  - 描画中のモデルの横の状態の文は今のまま。
- 公開するモデルの選び：行・下書き・押せるか・保存の本文は、`sign_in_publication` の行を入力にした共通 core の `sign_in_publication_draft` の答え。保存は全てのモデルの用途を送り、一覧の順で公開する（Web と同じ）。評価の出どころは `sign_in_publication` の行だけにした（評価は同梱のカタログの行を観測の記録で上書きした物で、保存の決まりと画面で同じ関数 `SignInServices.chatGptAssessments` から作る）。並ぶのは本人の一覧のモデルだけ。
- 変えないもの：接続の手順（Chrome での認証、token の交換）、送信・保存、失敗の印。

## 2026-11-14 「ChatGPT でサインイン」を一覧の先頭に、名札を共通 core から

作者の指示（「web/swift/androidのモデル設定、モデル選択で、chatGPTを先頭に変更」。先頭は端末内のモデルより前の全ての先頭）と正式の名（日本語「ChatGPT でサインイン」、英語「Sign in with ChatGPT」、略称「SIWC」）で、Web・Server・Swift と同じく直した。

- 並び：設定のモデル選択（接続の選び）・モデル設定・描くモデルの選びの一覧の 3 つで、「ChatGPT でサインイン」の群を先頭に置く。並べ方は共通 core の `provider_groups`（`model_catalog_json`）。ほかの群の並び（端末内のモデルを前に出す並べ方、モデル設定の「サービスを追加」と端末内の LiteRT を下に置く並べ方）は変えない。サインインしていない時の接続の案内のカードも、モデル設定の先頭に置く。
- 名札：接続の名は共通 core のサインインのサービスの記述（`sign_in_services`）から言語ごとに読む。画面の文言 `chatGptPlan` と、2 つあった ChatGPT の仮の provider の行（`displayName = "ChatGPT"`）を 1 つの作り方（`SignInServices.chatGptProviderSetting`）に揃えた。
- 文言：未接続の失敗（`chatgpt_not_connected`・`chatgpt_session_required`）は「ChatGPT でサインインしてください。」、`chatgpt_reserved_provider` と「切断する」の確認の文は接続の名を「ChatGPT でサインイン」にした。利用者のサブスクのプランそのもの（「ChatGPTプランの利用枠」「ChatGPTプランを使用中」など）は替えない。
- 変えないもの：id `chatgpt`、モデル名 `chatgpt:…`、失敗の印、送信・保存。下の節の「ChatGPTプラン」は、その時の画面の名で書いた記録として残す。

## 2026-11-13 作品編集メニューから「取り合わせ」と「AIに自律推敲させる」を消す

作者の決定（「メニューについては10種類に削減」「3 つのアプリとも消す」）で、Web・Server と同じく 2 つを消した。推敲の項目は 11 から 9 になる（Android に「構図の形を変える」は無い）。

- 消したもの：取り合わせのダイアログと一文を選ぶ口、自律推敲のダイアログ・実行・実行中の行の「AIに自律推敲させる」、その 2 つだけが使った Vision のモデルの選び（`VisionModelPicker`）、法則の stage だけをやり直す道（`saved_laws`）、保存の SVG を 768×768 の PNG にして Vision へ送る道（OpenAI 互換・Gemini・Anthropic・ChatGPT プラン）、JNI の `juxtaposition`・`autonomousRefine` の呼び。
- 残したもの：古い記録の読み手（種類 `laws_change` の札、辺の `ai_move`・`juxtaposition` の欄はそのまま保存に残り、系譜は今までどおり読む）。描くモデルが Vision に使えるかの判定（記述の実行とバッチの読み直し）。
- 端末の保存物は消さない。`files/autonomous-refinement-runs.json` と設定の行 `autonomous_refinement_settings` は残り、読まなくなる。
- 下の節（2026-10-21 の自律推敲、2026-10-20 の取り合わせ、2026-10-18 の自律推敲、2026-10-24 の Vision のモデルの選び、Vision 助言の PNG の段落）は、この節で置き換わる。

## 2026-11-12 モデルを選ぶ画面に評価の詳細を出さない

作者の指示（「モデルの選択時に出るフロートは全て廃止」「android版も同様に表示を廃止」）で、Web が浮かぶ評価のカードとツールチップを外したのに合わせた。Android には浮かぶ表示が無く、同じ中身をカードの中に並べていたので、それを外した。

- 描くモデルの選択（設定の描くモデルの一覧）と Vision のモデルの選び（取り合わせ・自律推敲）：推奨度の行・平均秒数・概算コスト・速度ラベル・評価コメントを出さない。Vision のカードの LLM・Vision の用途の札も外した。残すのは名前・★・状態の札。
- 公開モデルの選択（管理）：LLM・Vision のボタンの下の注記（「赤枠の用途は…推奨しません」、ChatGPT プランの「薄い用途は…選べません」）を外した（作者の選択）。推奨度・平均秒数・概算コスト・コメントは今までどおり「モデル詳細 ▸」で見る。
- 上の 2026-10-26 の節の「描くモデルの選択の詳細の表示は変えない」「赤枠…の注記を出す」と、2026-10-24 の節の「LLMとVisionの用途の札、カタログの数字を出す」は、この節で置き換わる。

## 2026-11-07 Room schema 15：作品の大きな列を別の表に

作品の `score_json`・`display_svg`・`render_metadata_json` を `history_payloads`（id で `history_items` と 1 対 1）に移す。作品を丸ごと読む問い合わせは 2 つの表を join し、一覧・星・ごみ箱・縮図の問い合わせは小さな `history_items` だけを読む。作品を書く・消す時は 2 つの表を 1 つの transaction で扱う。値は移行で変えない。索引は `starred`・`trashed` の単独（複合の索引の頭と重なる）と `render_hash`・`render_hash_short`（呼ばれない検索だけが使っていた）を外し、縮図の路・系譜の親・変奏の id に足す。行の無い `color_catalogs` の表を落とす。起動の時に、終わった実行（完了・失敗・取り消し）の保存した状態を、最新の 1 件とこの process の中で書かれた物を除いて消す。続けられる `needs_user_edit` は残す。

## 2026-11-02 色カタログの読みと選び

記述からの自動選択には描画の種を渡し、読みと選びの送信文を別々に記録する。作品情報には選び方・色の読み・記述に無いため落とした項目を出す。固定カタログや画像からの選択に記述用の種を残さず、読みの記録を子へ引き継がない。Room の版は変えない。

## 2026-11-18 作品に結び付かない文書の整理

案を捨てた時、作品を完全に削除した時、起動時に、作品に結び付かない文書とその受け取り・実行の記録を整理する。子の文書、実行中の文書と親、復元した実行、起動後に書かれた記録を守り、起動時は消せる葉から片付ける。完全削除では他の作品と版を確かめ、復元の印となる履歴リンクは残す。整理はトランザクションで行い、失敗はログに残す。

## 2026-11-01 歳時記 v3・描画エンジン 95

本文の移行言語は保存された instruction_lang_resolved を優先する。空なら同じ作品の保存 config の言語を使い、それも無ければアプリと共通の本文の言語判定で補う。英語の本文を日本語に固定して旧い道具を残さない。

作品の移行で core が表から補った `recovered_definitions` は、既存の派生記録の `config.definitions` に重複を除いて保存し、その元の digest が合う catalog の lock も付け替える。変奏文書には定義の保存欄を新設しない。

作品を読む前に `SaijikiMigration` が保存した v1・v2・v3 を一つの transaction で移し、従来の印を残して `saijiki_v4_saved_records` を記録する。版の無い文書は core の v1、v2・v3 の文書はそれぞれの版の口を使い、文書と一緒の定義も同じ口で移す。v4 はそのまま、ほかの版は断る。作品の本文と定義だけの単位は、v3 の印があれば v3、無くて v2 の印があれば v2、どちらも無ければ v1 の口を使う。例外では全てを戻す。断られた単位、文書の寄せた語の位置、定義の寄せた参照の位置（`approximated_ref_records`）を `files/saijiki-v4-migration.json` に記録し、断られた単位はそのまま残す。実行の状態は捨て、楽譜・SVG・記述は保持する。

定義は同じ変奏の完全な lock、ほかの文脈で同じ名前・version・digest に結ばれ一つに決まる Nature の定義、core の旧定義の表の順に補う。派生記録の lock は `(qualified_name, version, old_digest)` の一致時だけ付け替える。

DDL と作品 JSON の書き出しに `saijiki: inku.saijiki.v3` を付ける。v2（版の無いものを含む）は、定義を移して元の digest を得てから文書と定義を移す。ほかの版と core の拒否は読み込み失敗を、書き換えがあれば箇所数を知らせる。本文だけの DDL は現在の歳時記で読む。てざわりは銀筆・鉛筆・ペン・チョーク・オイルパステル・ガッシュ・水彩・油彩・ペインティングナイフ・エッチング・コンピュータの11語。保存した楽譜のロットリング・クレヨン・細筆・太筆・ビュラン・ドライポイントの値も読める。

このディレクトリは、ネイティブ単体 Android アプリのワークスペースであり、Git 管理対象とする。
ローカル専用成果物、端末ID、ダウンロード済みモデル、ログ、秘密情報は追跡対象に含めない。

最終更新: 2026-10-27。

## 2026-10-27 言葉で描く

制作とバッチの条件は「言葉で描く」を既定とし、選ぶと写生が点く。端末内LiteRTでは選べず、型で描く。構図・法則・配色は言葉で描くでは任意、型で描くでは常に通す。描き方と構図は設定に保存せず、作品を開くと保存された記録から戻す。筆致制限の切り替えは制作条件に置く。

モデル・色カタログ・キャンバスは見出しと変更の下に名前を出す。描き方は一体の選択帯、通す段とオプションは点灯・消灯と鍵を図形で示すスイッチ。流れは段を区切って並べ、任意の段はアクセント色、両端は薄い色で示す。表示文言は日英の言語パックに置く。

共通coreの`read_and_draw`へ札、写生、任意の構図を渡す。公開モデルにVision用途があるときは、指示書を描いたPNGを添えて見直す。読み、各回、構図と配色の記録を`description_ddl`として作品に保存し、読みの文を写生として扱う。Room schemaは変えない。

## 2026-10-27 DDLの題の行（DDL 27）を見出しとして見せる

行の前後の空白を除いた全体が`「名」`・`"名"`・`“名”`の行は題で、描かない（共有coreの`ddl_title_lines`・`without_ddl_title_lines`をJNIで呼ぶ）。DDLの編集欄と範囲つきのDDL表示は題の行を太字にし、中の語に色を付けない。語彙バーの「検出した語」は題の行を除いたDDLから拾う。描く画と楽譜は題の無いDDLと同じ。

## 2026-10-26 モデル設定を、モデル選択を先頭にした形に整理する

作者の指示（「頻繁に操作するのはモデル選択なので、それを前提にUIデザインを整理」）で、設定のモデル設定をWebのモデル設定（`ModelAdministrationSettings`）に合わせた。

- 並び：外部のサービス（ChatGPTプランを含む）、ChatGPTプランの接続の案内（未接続の時）、「サービスを追加」、端末内のLiteRTの順。LiteRTを一番下に移した。
- 接続のカード：名前の下に「Service ID · APIキーの状態」を出す（Webの接続の選びの`model-provider-choice-meta`）。先頭は「ユーザーに公開するモデル」と「N モデルを公開中」、塗りの「モデル選択」のボタン。その下に公開中のモデルをLLMとVisionの行に分けて出す。Base URL・APIキー・サービスの削除は「接続設定 ▸」に畳み、区切り線の下に置く（Webの`model-connection-details`）。端末内のLiteRTは設定するURL・キーが無く削除もできないので、この折りを出さない。ChatGPTプランのカードもモデル選択を先頭にし、アカウントの画面へは下の「ChatGPTプラン ▸」から移る。
- 公開モデルの選択：画面のほぼ全体（幅96%・高さ94%）の枠にした。上から検索、取得・全選択・全解除、「x / y モデルを表示」、モデルの一覧、下に「N モデルを公開中」と変更がある時の「未保存の変更」、キャンセルと保存（Webの`model-picker-footer`）。
- モデルの行：1つのモデルを1つの枠に入れ（Webの`model-picker-entry`）、公開に選んだモデルは枠と地を色付きにする。名前・ID・札は常に出し、推奨度・平均秒数・概算コスト・コメントと、「モデル詳細 ▸」に畳む。描くモデルの選択の詳細の表示は変えない。
- LLM・Visionのボタン：押されている時は塗りつぶしの「✓ LLM」（太字）、押されていない時は枠線だけの「LLM」にした。前のMaterialの`FilterChip`は淡い地の違いだけで、選ばれているかが分かりにくかった（作者の指摘）。

## 2026-10-26 計測で応答の無かった用途を、推奨しないもの（赤枠）として選べる（2026-12-05 に取り下げ）

作者の指示（2026-12-05、catalog 4.2.0）で取り下げた。計測で応答の無かった用途の考え（`unsupported_purposes`・`allowed_unsupported_purposes`）は全ての host から消えた。モデルが何の用途に出るかは `purposes` だけで決める。赤枠も「推奨しません（計測で応答なし）」の注記も、応答の無いモデルを後に並べる順も無い。保存済みの行にどちらかの欄が残っていれば、読み込む時に捨てる。共有の`model-catalog-cases.json`から`unsupported`の答えは消え、`Dimens.notRecommendedFrame`は`Dimens.selectedFrame`（2dp）に改め、選んだモデルのカードの枠にだけ使う。

## 2026-10-24 ChatGPTプランでカメラを使う

カメラの撮影のモデル選びに、公開したChatGPTプランのモデルも並べる（並ぶのは、ほかの接続と同じくLLMとVisionの両方の用途を持つモデル）。ChatGPTプランのモデルで撮った写真は、外部のVisionモデルと同じく共通coreの画像の実行で描く。画像の段（`select_image_catalog`・`write_image_ddl`・`review_image_ddl`）は、Serverの画像タブと同じく共通coreの`chatgpt_request`に`prompt.images`と画像の`data:` URLを渡し、写真（見比べの回は写真・見比べの画の順）を`input_image`として送る。答えの上限は他の段と同じ。実行の始めに本人の接続を固定し、プランが使えないときは撮影の前に「撮影の準備ができていません」で止める（ほかの接続と同じ準備の検査）。撮影の前にChatGPTプランを断っていた決まりと、その文言は廃止した。

## 2026-10-24 カメラを共通coreの「画像から描く」で描く

外部のVisionモデルで撮った写真は、共通coreの画像の実行（SPEC §12.6.6）で描く。観察記述・詩的な記述・記述から指示書を書く工程は通らず、選んだ1つのモデルが写真からDDLを書き、描いた画と写真を見比べて直し、DDL編集として確定する。色カタログが自動なら、先に写真からカタログを選ぶ。作品はDDLが正本で記述を持たず（記述固定）、写生と暴れるは使わない。端末内モデル（LiteRT）は写真を添えてDDLを書かせる道を持たないため、従来の観察記述・詩的な記述と、その記述から指示書を書く道で描く（2026-10-24 作者の選択）。

写真はcoreの決まり（`image_input_policy`・`image_canvas`。長辺1568、JPEG品質90、4 MiBまで）で向きを補正し、透明部を白に置き、送る大きさにしてJPEGにする。紙は写真の比に近い11形式の紙（`nearest_format_id`）で、DDLの1文目に写真の比を宣言し、はめ込み（contain）で描く。書く回と見比べの回の答えの上限は共通coreの`answer_budget`（16384 token。Serverの`image_max_tokens`の既定と同じ）、カタログ選びは型を埋めると同じ2048 tokenの上限（`stage1_max_tokens`）のまま。見比べの画は、作品と同じ色・種・紙でcoreが返すSVG（`image_review_svg`）を、指定の大きさのPNGにして写真の後に送る。画を作れなければcoreへ`image_review_undrawn`を返し、書いたDDLを確定する。

写真と見比べのPNGは実行の間だけメモリに持ち、snapshot・Room・ログには参照（形式・大きさ・SHA-256・バイト数）だけが入る。アプリが止まるなどで画像が無い実行は、送らずに取り消して`image_missing`とする。確定の後の記録`image_ddl`（送った画像の参照、宣言した比、近い紙、回ごとの記録、見比べる前のDDL、見比べの画の参照、除いた行）を作品のrender metadataに保存し、`input_provenance`の経路を`image_ddl_to_pipeline`（出力の形は`ddl`）とする。Room schemaは変えない。JNIには`imageInputPolicy`・`imageCanvas`・`imageReviewSvg`を足した（uniffiの関数の包みで、coreの動作は変えない）。

現像の表示は「写真を準備しています」→「写真から指示書を書いています」→「絵を仕上げています」→「作品を保存しています」と進む。描画だけの再試行は、保持した写真から書き直す。止まった理由には「写真から指示書を書けませんでした」「写真から書いた指示書では何も描けませんでした」を足した。headlessの`input_mode=image`も、外部のモデルでは同じ道で描き、`timings.json`と`image_ddl.json`（参照と回の記録だけ）を書く。

## 2026-10-23 画面比の宣言とはめ込み

DDL 26・DDL engine 70・描画エンジン93に合わせ、親の無い新しいdirect DDLの開始にだけ `declare_canvas: true` を渡す。保存作品の編集・描き直しでは渡さず、モデルが記述や画像から指示書を書くときの宣言はcoreが自分で足す。

DDLの「描く」、保存作品のDDL編集、新しいDDLでは、宣言した比と今の紙が違うときにWebと同じ「はめ込んで描く」「この紙に合わせて描く」「キャンセル」を出す。宣言が無く、手を入れていない保存作品では、記録した描画の紙の比を使う。比が分からないときと同じ比では問いを出さない。キャンセルは入力と編集欄を保ち、描画・保存を始めない。通常のDDL変換では、はめ込みを選んだときだけ `compiler.host.canvas_fit: "contain"` を渡す。既存実行と設定が違えば、保存設定からの新しい実行にする。

手を入れていない保存作品のはめ込みは、共有 `saved_variants` の `fit_render` に保存Score・描画した紙・今の紙を渡す。返ったScoreをバージョンを変えずに描き、DDL・色・種・暴れるを保った `canvas_fit`（はめ込み / Fit）の子として保存する。新しいDDLの変換やモデル送信は行わず、記述固定は親から継承する。保存時にもcoreの結果と親・Score・DDL・派生の記録を照合し、通常の描き直しがScoreを変えられない規則は保つ。

歳時記は画面比 / aspect ratioを生成された類「じ」の8語目・末尾に表示し、16類・110語、日英220語の検出になる。独立した類や色を足さず、あいだを含む既存の類の色を保つ。例は `画面比16:9。` / `Aspect ratio 16:9.` とし、DDLの言語に合わせる。語の解析・描画の意味は共有coreが持つ。

## 2026-10-23 歳時記の刷毛目と刷きの説明

おもての刷きの直後に刷毛目を表示し、Webと同じ日英の説明・DDLの例・小画を使う。刷きの説明と図は、各掃きが道具の不透明度の0.6倍の一枚の膜になる形に揃える。刷毛目の図はfilterを使わず、帯を一本ずつ0.5の不透明度で重ねる。説明はUIの言語、例はDDLの言語に従う。類は16のまま、表示は109語、日英の検出は218語になる。類の色は変えない。語の意味と対象は共通coreのDDL 25・描画エンジン91に従い、端末に独自の描画処理を足さない。

## 2026-10-22 歳時記のきめ・したじ

生成済みの歳時記の16類・108語に合わせ、きめ（細かい・粗い・密な・疎な）としたじ（下塗り）の5語に、Webと同じ日英の説明・DDLの例と比較の小画を表示する。説明はUIの言語、例はDDLの言語に従う。図は左が既定の点描、右が語の効き方で、下塗りでは画材の色の上に明るい点を重ねる。きめ・したじには類の色を2つ足し、さばきの後ろの既存の類は追加前の色を保つ。語の意味・対象・描画は共通coreのDDL 24・描画エンジン89に従い、Androidの独自の処理や生成表の変更は加えない。

## 2026-10-21 AI自動推敲を共通coreの法則の手・取り合わせの手に移す

作品編集メニューの自律推敲は、Server・Webと同じ`inku.autonomous-refine.v1`（JNIの`autonomousRefine`）を使う。AndroidはServer APIを呼ばず、端末の中で送り・描き・保存する。次の手と止め時、見える差のゲート、子の辺の記録は共通coreだけが決める。以下は、10月18日と17日に記したVisionの方式を置き換える。

- 手数は1〜10、既定5。法則・取り合わせの手を1つ以上選ぶ。方向性は前後の空白を除いて1,000字まで。モデルは取り合わせと同じVision用途のモデル選びで1つ選び、一文の選択、指示書を書く送信、補完、法則の段にそのモデルを使う。言語は画面の言語、暴れるは指定しなければ各親のまま。画の無い親からは始めない。
- 法則の手は、保存した親の指示書と記述、設定・種・色・比・限り、`placement_record`・`laws_layers`・`laws_basis`を共有pipelineの`saved_laws`へ渡す。指示書を書く送信と構図の読みはやり直さず、親の保存した設定に`colors`があれば法則の段の後に配色の段も行い、無ければ行わない（作者裁定、2026-10-21）。`direction`はcoreの答えのまま。子は記述固定で、派生は`laws_change`（札は「法則」）。送った後の`laws_refused`・`laws_compile`・`laws_unavailable`はfailed、ほかの断りはunavailableとしてcoreへ返す。
- 取り合わせの手は、既存の取り合わせで一文を4つ選ぶ。coreのexcludeと同じ系譜で足した一文を除き、reuseなら同じ手番の答えを使い、rankの一文のjoinedから子を描く。派生は`description_edit`。辺には`edited_from_history_id`と`juxtaposition`を残す。
- 子のSVGを親と比べるmeasureと、辺の`ai_move`（取り合わせなら`juxtaposition`も）はcoreの答えを保存する。keptの子だけを次の親にする。すべての子は系譜だけに保存し、runが終わる・止まる・失敗する・途切れると、最後のkeptだけを通常履歴へ出す。停止と保存が重なっても、保存した子の記録を終えてから止める。
- runは同時に1つ。補助の進捗はアプリ専用`autonomous-refinement-runs.json`に原子的に保存する。作品の正本は作品DBと系譜の辺で、DBのschemaは変えない。ダイアログを閉じてもrunは続く。起動時に残ったrunningはinterruptedへ変え、最後のkeptを履歴へ出す。
- 画面はWebと同じ順（題と説明、記述固定の注記、モデル、使う手、手数、暴れる、方向性、開始）。実行中は手番・試みの小画・手・結果・差・一文または主の法則・断りの理由、継続の注記と停止を出す。終了後は終わり方と「最後に残った子を開く」を出す。前回の手数・手・方向性とモデルは既存の設定`autonomous_refinement_settings`に覚える。
- Visionが色カタログか配置を選ぶ旧実行・文言・設定は削除する。過去の`autonomous_refine_mode`、`vision_model`・`vision_observation`・`vision_next_direction`の辺は変更せず読めるままにする。差のゲートは品質の判定ではなく、保存・スター・採否は作者が決める。

## 2026-10-21 「記述から描く」の法則の段・配色の段

作者の「現行描画エンジンへの対応」により、Serverの「記述から描く」と同じく、構図の読みの後に法則の段（`choose_laws`、root `SPEC.ja.md` §12.6.4）と配色の段（`choose_colors`、§12.6.5）を通す。2つの段の頼む文、答えの確かめ、送り直し、退きは共通coreが持ち、Androidはhostの側だけを持つ。

- 設定：新しい作品の設定に`laws`（空）と`colors`（その実行のrender seedを10進の文字列で）を足す（Serverの`default_manifest`）。構図を読む設定のときだけ足すので、端末の中で動くモデルには2つの段を頼まない。保存した作品から走る実行は保存した設定のまま走り、`colors`があればseedだけをその実行のものにする。2つの段の無い古い作品の子には足さない。
- 絵具の名前：設定に`colors`があるときは、各カタログの解決済みのpaletteに`paints`を足す。観測した絵具のカタログでの名前を観測の順に並べ、指示の言語がjaなら日本語名、そうでなければ英語名、カタログに無い絵具はnull（Serverの`_paint_names`）。
- 送り：2つの段は描画モデルへ送る。答えのtagは`laws_chosen`・`colors_chosen`。ChatGPTプランでも送る。時間と失敗は`laws`・`colors`の段に、指示書を書く送信（`stage1`）と分けて記録する。
- 送信プロンプト：実行は`sketch, stage1, composition, laws, colors, stage2`の段を記録し、法則の段・配色の段も送ったメッセージを残す。作品の情報の送信プロンプトの欄は、「構図」の後、「効果」の前に「法則の段」「配色の段」を同じ形（システムプロンプトと送信メッセージ）で出す。
- 描いている間の札：法則の段は「法則の選択中…」、配色の段は「配色の選択中…」（Webの`stageChoosingLaws`・`stageChoosingColors`）。
- 法則の記録：法則を当てた実行の`laws_layers`・`laws_basis`は、`placement_record`と同じく作品の情報に保存する。実行の無い子（配色・支持体・てざわり・描き直し）は親の記録を受け継ぐ。DDLから描く子（DDLの編集、配置を変える）は、Serverと同じく親の記録を実行の始まりに渡し、配置を変えるときは`laws_layers`をcoreの`recompose`に渡す。記録は今の画面では使わない。
- 2026-10-21の主の層の廃止と地の選択：新しい法則の記録の`main_layer`はnullで、Androidはnullのまま保存し、自動推敲の`ai_move.laws`へも渡す。保存済みの番号を持つ記録はそのまま扱う。配色の対象の層と、記述が地の色を言っていない時の任意の`ground`はcoreの応答の型に従う。Androidは主の層や地を独自に選ばず、coreが返す背景の文を含む指示書を保存する。
- 自動推敲とその法則の手（`saved_laws`）は上の同日付の節に従う。

## 2026-10-20 設定のモデル選択で、LLMとVisionの用途を選ぶ

作者の指示により、Serverのモデル管理と同じく、接続先ごとの「モデル選択」で、公開するモデルをLLMとVisionのどちらに使うかを作者が選べるようにした。

- 「モデル選択」の各モデルの行に、「LLM」「Vision」の切り替えを置く。最初の状態は、前に選んだ用途で、選んでいなければカタログの用途。両方を外すと公開から外れ、片方を入れると公開に入る（Webの`toggleModelPurpose`と同じ）。公開のチェックを入れたときに用途が空なら、カタログの用途に戻す。
- 選んだ用途は、アプリの設定`model_purposes`（`{"<接続先>": {"<モデルID>": ["llm", "vision"]}}`）に保存する。DBの形は変えない。ChatGPTプランの公開モデルも同じ形で`chatgpt`の下に入れる。
- 接続先のカードの公開モデルは、ServerのまとめのようにLLMとVisionの2つの行に分けて出す。両方に使うモデルは両方の行に出る。端末の中で動くモデルの接続先は、前のまま1つの行。
- 用途は一覧に効く。描画のモデルの選びとモデル検分にはLLMに使うモデル（Serverの`drawing_catalog`）、取り合わせと自律推敲のVisionのモデルの選びにはVisionに使うモデル（`vision_catalog`）だけが並ぶ。Visionの選びのカードの用途の札も、この用途で出す。カメラのモデルの選びには、LLMとVisionの両方に使うモデルだけが並ぶ。カメラは1つのモデルで写真を読み、そのまま描くため。端末の中で動くモデルは用途を持たず、前のまま。

## 2026-10-20 作品編集メニューの「取り合わせ」

Webの「取り合わせ」（root `SPEC.ja.md` §7.8）をAndroidにも入れた。作者の判断で、決まりが共通coreに入るまで見送っていた。候補の一文の集め方、頼む文、答えの確かめ、一文の足し方は、共通coreの`inku.juxtaposition.v1`（`inku-pipeline/src/juxtaposition.rs`）が持つ。Androidは、候補の元になる作品を決め、作品の画をVisionへ送り、子を描く。

- メニュー：作品編集メニューの「モデルを変える」の後に「取り合わせ」を置く。記述が空の作品（DDLから直接描いた作品）では出さない。DDLをもとに描く作品（記述固定）では押せず、理由を下に出す。理由の文はWebの`descriptionLockedReason`と同じ意味で、記述から作り直す道として、Webの記述タブの代わりに同じメニューの「記述を変える」を名指す。固定はメニューを開いたときに読み、読み終わるまでは押せない。
- 候補の元：端末の作品のうち、ごみ箱にあるもの、系譜だけに残るもの、記述が空のもの、`[demo] `で始まるもの、記述固定のもの、今の作品を除く。ラベル（行頭の番号と角括弧の注記）は共通の`pipelineDescription`で除く。Androidには表示の札とコメントの欄が無いので、Serverの「DDL」の札は空の記述で、「[demo]」の札は入力の頭で見分け、「test data」のコメントは見ない。系譜の根から今の作品までの記述と、系譜の辺に記録した一文（`juxtaposition.sentence`）も渡し、coreが除く。上限は400（Serverの初期値）で、設定は置かない。種は要求ごとの64 bitの乱数を10進の文字列で渡す。
- 頼む：作品の画を768×768のPNGにし、coreの頼む文とともにVisionへ送る（温度0.35、上限1200、actionは`juxtaposition_vision`）。coreが答えを断ったら、理由を添えて1回だけ送り直す。2回目も断られたら誤りを出す。候補が4つ未満なら送らない。答えの確かめには、ラベルを残した保存の記述を渡す。子の記述が作者のラベルを持つため。
- ダイアログ：Webと同じ並び。記述、一文を選ぶVisionのモデル、「{件数}文から選んだ4つ」（選択文と選択理由）、選んだ後の「足した後の記述」。待つ間は経過時間と「停止」を出す。「選び直す」は、このダイアログで出した文を除いて頼み直す。Visionのモデルは「AIに自律推敲させる」の選びと同じ値で、どちらで選んでも両方が変わる。保存はせず、アプリが動いている間だけ残る。文言はWebの`juxtapose*`の鍵（日英）。
- Visionのモデルの選び：取り合わせと「AIに自律推敲させる」は、Webの`ModelCardPicker`（`purpose="vision"`）と同じ形の選びを使う。作者の指示で、一覧から選ぶ形を置き換えた。ボタンには選んだモデルと接続先を出し、一覧に無ければ「一覧にない」と出す。押すと、接続先ごとの見出しの下にカードが並ぶ。並びは、選べるものが先、次にVisionの推奨度の高い順、次に名前の順。各カードには、Visionの推奨度の星、ラベル、LLMとVisionの用途の札、カタログの数字を出す。札は、選べない用途（その用途に無い、または答えないと測った用途）を薄くする。公開を止めるラベルが付いたモデルと、どちらの用途にも答えないモデルは、薄く出して押せない（2026-10-26から、どちらの用途にも答えないモデルは押せる。Visionに答えないモデルは赤枠で後に並ぶ）。並ぶモデルは、公開したモデルのうち用途にVisionがあるもので、Serverの`vision_catalog`と同じ。端末の中で動くモデルは含めない。
- 描く：「この記述で描く」でダイアログを閉じ、写生の描き直しと同じく系譜の画面のまま子を描く。進行と停止は系譜の画面の実行中の行にある。Webは描く間もダイアログを開いたままにする。`derivation_kind`は`description_edit`、metadataは`edited_from_history_id`と、Webの`juxtapositionMetadata`と同じ`juxtaposition`（`sentence`・`history_ids`・`rank`・`reason`・`position`・`candidates`・`model`）。暴れる、色カタログ、キャンバス、写生の状態は親のもの。記述が変わったので、写生は新しく頼む。
- 試験：共通の表`server/tests/data/juxtaposition-cases.json`のsame・join・gather・check・promptの36行を、Androidの口から本物のcoreに通す（first_sentenceとlanguageの13行は単独のactionが無く、gatherの中でcoreが使う）。
- DBの形は変えない。

## 2026-10-18 自律推敲のランダムの方式を廃止

作者の判断（作者はサイコロを勝手に振る機能を望まない）により、作品の「AIに自律推敲させる」からランダムの方式を外した。正本はroot `SPEC.ja.md`の「自律推敲の方式」。Webの`cc0972a71`に合わせた。2026-10-17の節の「ランダムまたはVision」はこの節で置き換わる。

- 方式の選択は出さない。Visionのモデルの選択と方向性の欄は、いつも出す。開始にはVisionのモデルを選ぶ必要がある。
- 各世代の種類は、Visionの助言の`suggested_kind`で決める。許可されていない要素は、許可した要素の先頭に戻す。乱数で選ぶ道は無い。
- 記述が空の作品（DDLから直接描いた作品）では、Visionへの元の指示の代わりに保存した指示書を渡す（Web・macOSと同じ）。
- 新しい世代の`autonomous_refine_mode`は`vision`だけになる。前にランダムで作った世代の記録（`random`）は読めるまま残す。

## 2026-10-18 作品の3D表示（実験）

作者の依頼により、WebとmacOSの作品の3D表示（実験）をAndroidにも入れた。形を描くのはWebと同じビューアの配布物（Three.js・Worker・WASM）で、Androidは作り直さず、WebViewで開いて作品を渡すつなぎだけを持つ。正本は`experiments/ddl-3d/README.md`と、やり取りの決まり`inku.ddl3d.v1`。

- 配布物：Gradleの`syncDdl3dViewer`が、buildのたびにWebの登録`web/src/lib/features/experimental-3d/installation.json`を読む。登録された`web/static/experimental/ddl-3d/<build>/`を、変えずに生成のassets（`ddl3d/`）へ写し、登録と共有の親ページも一緒に写す。Gitに写しは入らない。Webが登録を変えれば、次のbuildに入る。`viewerUrl`が空なら登録だけを写し、3Dの切替は出さない。JVM試験は、写しがWebの配布物とファイルごとに一致することを確かめる。
- 親ページ：ビューアは「親が同じoriginの別の窓」であることを確かめる。そのため`experiments/ddl-3d/host/`の親ページを挟む。このページはネイティブに依らず、AppleとAndroidで同じものを使う。WebViewは`https://appassets.androidplatform.net/`で親ページと登録されたbuildのファイルだけを返す（ほかは404で、ネットワークへは出ない）。メッセージはmountごとのMessagePortでJSONの文字列として送る。待ち時間15秒はネイティブ側に置く。
- 入力：作品のScoreと保存した描画の記録を、Webの`snapshot()`と同じ14の欄に写す。これは共有coreの`ddl3d_snapshot`が行う（JNIは`NativePipelineBridge.ddl3dSnapshot`、Swift用にUniFFIの`ddl3d_snapshot`）。値は保存したときの書き方のまま、空白だけを除いて写す。2^53を超える種も書いたとおりに渡す。数で書かれた安全でない種は断る（`unsafe_numeric_seed`）。16 MiBを超える入力は`input_budget_exceeded`。Webの実装と4件でバイト単位で一致した。
- 画面：作品表示の上の行で、ハッシュの隣に「3D」／「2D」の札を出す。全画面では操作の列に同じ札を出す。3Dの間は枠の中をビューアに替え、スワイプでの送りと2Dのタップを止める。全画面の倍率の表示と戻しはビューアのものになる。準備中は「3Dを準備中…」と「2Dに戻る」、失敗は文と「詳細」「再試行」「2Dに戻る」を出す。端末の戻るは3Dから2Dへ戻す。見せ方は立体が既定で、最後に選んだ立体・ガラスの設定を端末に保存し、別の作品を開いたときやアプリを開き直したときにも使う。カメラなど、ほかの表示状態は同じ入力の間だけメモリに残す。ビューアにオブジェクトを選択する機能はない。文言はWebの`ddl3d*`の7鍵。
- 最初の正面の視点：2Dの枠で絵が見えていた箱（縦横比で枠に収めた大きさに、全画面の倍率とずらしを掛けたもの。dp＝CSS px）を`initialView`で渡す。押した場で2Dの絵に奥行きが付いたように見え、絵の全体が入る。WebとmacOSと同じ渡し方。全画面が絵を横倒しに回しているときは渡さず、ビューアが自分で収める。全画面では、ビューアを状態表示とカメラの安全な余白の下から始める。ビューアの「3D操作」のボタンが時刻に重ならないようにするため。2Dの絵は枠全体の中央にあるので、最初の視点は余白の半分だけ上へずらして、同じ位置に置く。
- ビューアのPNG／GLBの保存は、親ページが同じoriginのblobを読んでアプリへ渡し、書き出しと同じ共有シートに出す。
- 第三者表示：設定の「バージョン」に「3D表示（実験）のライセンス」を置く。APKの写しの`THIRD_PARTY_NOTICES.txt`をその場で読んで全文を出す。
- DB・保存作品・2Dの描画は変えない。3Dを選ぶまでWebViewは作らない。

## 2026-10-18 導線と制作の流れの見直し

コードと実機の点検で見つかった導線の食い違いを直した。

- 推敲の候補を新しい作品の親にするのは、その推敲を開いたまま同じ作品から描くときだけとする。作品を選ぶと候補の印は外れる。別の作品から描いた作品が、未保存の候補の子として保存されることはない。候補を保存できなければ、宣言した親のまま描く。
- 描画の実行中（連作・デモ・指示書から描く・承認後の続きを含む）は、作品の前後送り・「最新」・系譜カードの選択を受け付けない。以前は選択が描画を黙って止めていた。作品一覧から開いた全画面での送りは、従来どおり実行を止めずに使える。
- 全画面の「‹」は新しい作品へ、「›」は古い作品へ進む。右スワイプ・Webの左右のボタンと同じ向きにした。
- 指示書を手で直した後に「描画する」を押すと、「DDLの編集結果が失われます」を出す。選べるのは「記述から描き直す」「キャンセル」「DDLから描画」。指示書の編集ダイアログの描画ボタンは「DDLから描画」と名乗る。
- 系譜画面で走る描画（写生なし／ありの描き直し、指示書から描く）は、系譜画面に進行行と停止を出す。終わった後は、結果または失敗の理由を系譜画面に出す。推敲を開くとき・閉じるときは系譜を読み直し、1案ずつ保存した子も見えるようにする。
- AIサービスの追加、名前・Base URL・APIキー・公開モデルの保存が断られた場合、追加ダイアログは入力を残したまま理由を出す。接続先カードは保存済みの値を表示し、理由を出す。
- 承認待ちの変更案がある間、下部の「制作」は案を捨てない。「新規作成」が実行を取り消して捨てる。承認・停止に答えることが必要になった実行は、全画面を解いて制作画面に出す。全画面の操作で答えが隠れることもない。停止した実行の変更案と承認・辞退は画面から消す。
- 連作の行やデモの周回がパイプラインで止まった場合は、その実行を取り消して失敗行として数え、次の行・周回へ進む。失敗行の手動再実行と自動再試行の対象になる。変更案の承認が必要で止めた行は「DDLの変更案の承認が必要なため、止めました。」とする。
- カメラの描画がパイプラインで止まり、答えるもの（変更案・再開できる停止）が無い場合は、その実行を取り消して現像の失敗とする。詩的な記述からの再試行と撮影前への取消を残し、停止の理由を詳細に出す。答えるものがある場合は、従来どおり制作画面で答える。撮影した写真は、その撮影の実行の承認・再開にだけ渡す。現像の失敗を表示している間は、下部の操作を隠す。
- 作品表示の操作の行に「検索」を置き、キャンバスの作品検索を開けるようにした（2026-10-17の入口は表示されない部品の中にあった）。
- 全画面の「⋯」に「書き出し」と「生成情報」を加えた。作品一覧から開いた作品も、全画面のまま書き出せる。
- ごみ箱の表示での戻るは、作品一覧の表示へ戻る。全画面の作品をごみ箱へ移すと、その場で推敲の入口が消える。
- キーボードを閉じると記述欄のフォーカスを外し、下部の操作を戻す。
- 描画中は、結果表示の「推敲する」「新規作成」を押せない表示にする。
- （2026-10-24に廃止。「ChatGPTプランでカメラを使う」を参照）選んでいるモデルがChatGPTプランのものなら、カメラは撮影の前に止め、「撮影の準備ができていません」と、写真を読めるモデルを選ぶ案内を出す（ChatGPTプランはカメラのVisionの候補ではない）。以前はシャッターの直後に理由なしで失敗していた。撮影前の準備不足は「画像処理に失敗しました」と名乗らない。
- 作品一覧（一覧・全画面）から別の作品の系譜や推敲へ入り直した場合、戻る先はその入り直した画面にする。保っておく制作の草稿は、最初の作品に入る前のものとする。
- 「記述を変える」から入った作品は、指示書が正本の作品（推敲の子・指示書を直した作品）でも記述欄を編集でき、記述から描ける。記述欄がロックされたまま「描画する」を押した場合は、黙らずにロックの理由を出す。
- 描画を「停止」したときのChatGPTの接続断を、ChatGPTの通信の失敗として記録しない。
- ChatGPTプランの「切断する」は確認を出す。
- 保存していない推敲の候補を捨てる操作（推敲を閉じる・戻る・下部の「制作」・面の切替・色カタログへの切替、てざわりを閉じる）は、すべて「保存していない候補を破棄しますか」を出し、「破棄」で捨てる。てざわりの「保存か破棄をしてから閉じる」の拒否は、この確認に置き換えた（作者 2026-10-18）。作品で開いた指示書の編集を、直したまま閉じる場合も「指示書の編集を破棄しますか」を出す。「破棄」で保存した指示書に戻る。
- 作品カードの長押しで星を切り替えない。星はカードの印だけで切り替える（作者 2026-10-18）。

## 2026-10-17 ChatGPTプランの失敗の分類とモデル一覧を共有coreへ

Androidが自分で出すChatGPTプランの失敗の印の分類を、共有coreの失敗の表（`chatgpt_failure`）から引くようにした。coreが読む失敗も同じ表を使う。Androidでの分類は変わらない。モデル一覧は、空の名前や長すぎる名前があっても一覧全体を断らず、重複するslugもhostでは除かない。coreがその行だけを落とし（`slug`はUTF-8で256バイト、`display_name`は512バイトまで）、Androidはcoreが返した行をそのまま保存する。流れのresponseと呼び出しのIDもcoreが確かめる。表の次の行動はAndroidの画面には出さない。

## 2026-10-17 ChatGPTプランの本文と流れを共有coreへ

ChatGPTプランの描画と推敲のVision助言の本文、SSEの流れの読み、失敗の分類、本人のモデル一覧の読みを、JNI経由の共有core `inku.provider-wire.v1`（`chatgpt_request`・`chatgpt_vision_request`・`chatgpt_stream`・`chatgpt_error`・`chatgpt_catalog`）へ移した。Serverと同じバイト列を書き、同じように読む。作者の決定により、Androidは流れを最後まで受け（受けている間に守るのはcoreが返す`wire_limit`だけ）、coreが全体を1回で読む。1つのeventと答えの上限はcoreが読むときに確かめる。UTF-8でないバイトは断り、形の違うeventと引数は`malformed_payload`とする。道具の形の診断は、本文と引数を含めずにLogcat（tag `InkuProvider`）へ`chatgpt_tool_shape`の1行で書く。`OrderedSchemaJson.kt`は消した。

送る前の確かめ（`chatgpt:`の名前、描画の効果、推敲の助言の768×768 PNG）、OAuthとtoken、sessionの世代、取消、使用量の上限での一時停止、HTTPはhostに残す（一覧の長さの上限と重複の除去は、上の失敗の表の節からcoreが行う）。host JNIの試験は`server/tests/data/provider-wire-cases.json`の`chatgpt`の69行も読む。

## 2026-10-17 provider本文・応答の共有core化

OpenAI互換・Anthropic・Geminiの要求本文と応答の読み方は、JNIの`providerWire`から共有coreの`inku.provider-wire.v1`を呼ぶ。描画は`pipeline_request`/`pipeline_response`、Visionとデモの指示文は`text_request`/`text_response`を使う。URL、鍵を含まないheader、認証headerの名前と前置き、出力予算、思考・sampling、schema変換と順序、本文の文字列、答え・切れ・malformed・HTTP拒否の分類をcoreが決める。hostは返った本文のUTF-8 bytesを再書式化せずに送り、鍵を指定headerへ足す。

推敲のVision助言は作者の決定によりtoolを付けず、文字の答えからJSONを切り出す。画像は従来の768×768 PNGを保つ。カメラのremote Visionもcoreのtext応答を使い、LiteRTのstream整形をremote応答へ適用しない。鍵・HTTP・timeout・流量・観測記録と端末内LiteRT-LMはhostに残す。Geminiの`count_tokens` descriptorはcoreが返すが、従来Androidに無かった事前HTTP要求は加えない。

ChatGPTプランの要求とSSEは次の段（上の節）で移した。専用Vision助言の受付だけをtoolなしに合わせ、ChatGPTの本文とSSEの形式は変えない。共通fixture `server/tests/data/provider-wire-cases.json`の要求246行・text要求81行・応答97行をhost JNIの試験で読む。

## 2026-10-17 保存作品の推敲3種の共有core化

てざわり・支持体・配色の候補と差し替えは、JNIの`savedVariants`から共有coreの`inku.saved-variants.v1`を呼ぶ。Kotlinは入力の転送と応答の表示・保存だけを持ち、道具・支持体の一覧、既定値、候補の抽選、Scoreの書換え、配色の列挙を複製しない。てざわりの候補を求めるたびにhostが新しい64bit乱数seedを渡す。断りはcoreの`detail`をそのまま伝える。

支持体の地の文を新しく足すときは、保存した指示言語があれば使い、無ければ共通の指示言語判定に従う。配色のindex・cursor・totalは`BigInteger`で保持し、coreが返すu64数値とそれを超える文字列の整数を丸めない。配色の子の付記はcore応答の`{color_arrangement_index, catalog_id}`を使う。てざわり・支持体の保存時の検証もcoreで再計算する。Room schema・migrationと既存作品の保存値は変更しない。

共通の`server/tests/data/saved-variant-cases.json`をhost JNIのJVM試験で読む。APK作成・採番・端末への反映と画面受入は別の作業とする。

## 2026-10-17 構図読み・provider解決・Vision助言画像のServer追随

**端末内のVisionモデルでは構図を読まない（作者の決定 2026-10-17）。** `composition.read`は`!isLocalVisionModel(modelId)`とし、外部providerのモデルではtrueを保つ。E2Bで構図読取りの4回の試行に約114秒を費やして既定読みに切り替わった受入結果により、端末内モデルだけ元の動作へ戻した。Serverが常にtrueとする点との意図的な差である。新規実行と保存作品からのforkの設定に同じ規則を使う。外部providerの再試行・応答の判定・fallbackは既存の共有pipelineを使う。

providerは、明示した`provider:model`、そのモデルを一覧に持つ有効なproviderが1つ、利用者の段の既定provider、の順で共通coreが選ぶ。`complete_visible_ddl_holes`（補完）は`stage2`の既定、それ以外の要求は`stage1`の既定を使う。モデル選択の確定時に`model_selection`へ`stage1_provider`・`stage2_provider`も保存する。旧設定は各段の修飾付きモデルからproviderを読めるためRoom移行は不要。初回の既定は従来の端末内モデルを引き継ぎ、解決できない設定や無効な既定から端末内へ勝手に切り替えない。ChatGPTプランも同じ解決順で選び、開始時に固定したsession参照を使う。

自律推敲のVision助言は保存SVGを縦横比を保って768×768に収まるよう画像化し、透明な正方形の中央へ置いてPNGで送る。本文のMIMEは`image/png`、IHDRは768×768である。カメラ画像のJPEG前処理と端末内モデルへの写真経路は変えない。

## 2026-10-17 作品識別・正準JSON・指示言語の共有core化

`dh1`、`rh3`、正準JSON、指示言語の正規化と判定は`NativePipelineBridge`（JNI）から共有coreの関数を呼ぶ。`PythonJson.kt`とKotlin側のハッシュ・言語判定規則を削除し、系譜の正準JSONもcoreへ委譲する。KotlinはJSON転送時の小数・整数の型と保存フィールドの対応だけを保つ。保存済みハッシュの書換えやRoom移行は行わない。

JVM試験はhost用のJNIライブラリを作り、`server/tests/data/identity-cases.json`と`instruction-language-cases.json`をそのまま読む。端末用APKの作成・採番・インストールは伴わない。

## 2026-10-17 保存作品の推敲・検索・実行表示

保存作品の操作に「色の配置を変える」「下地を変える」「保存Scoreを再演して比較」を加える。色の配置は、保存SVGで実際に使われた色と保存カラーマップから、同じカタログ内で元と異なる割当を重複なく作り、8案ずつ次へ進む。下地は現在のものを除く名前付きの支持体を候補にし、保存ScoreとDDLの下地を替える。どちらも候補を作るだけでは保存せず、選んだ案をそれぞれ `color_arrangement_change`、`ground_change` の子作品として保存する。保存した描画seedなど親の描画条件を引き継ぐ。

保存Scoreの再演は元のSVGと現行rendererによる再描画を並べ、記録されたengine版、現行版、双方のSVGバイト数を示す。保存seedがない旧作品は `0` を用いた暫定表示と明示する。「描き直しを子として保存」は比較した再描画そのものを `replay` の子として保存し、親・Score・render hash・SVG SHA-256を再確認する。同じ比較の保存再試行で子作品を重複させない。

配置の次の4案を作る際は、チェック済みで未保存の候補を先に保存する。保存に失敗したら候補と選択を残し、次の描画へ進まない。色カタログ変更は開いた時点で現在以外のカタログ候補を作る。モデル検分は描画済みモデルを再実行せず、新しい成功候補を既存候補へ追加し、あるモデルが失敗しても別の選択モデルを続け、失敗をモデルごとに表示する。公開・接続条件を満たすChatGPTプランのモデルも検分候補に含める。カメラ撮影用のVisionモデル候補には引き続き含めない（2026-10-24に廃止。「ChatGPTプランでカメラを使う」を参照）。推敲のWildは「継承」「オン」「オフ」を選べ、継承は親作品の値を使い、指定した値はその推敲に適用する。

作品一覧はUUIDとそのprefixでも探せる。キャンバスの検索は記述文、render hash、description hash、完全UUIDで保存作品を探し、入力を250ms待ってから絞り込む。検索結果から作品を開け、消去・0件・失敗を区別して表示する。生成情報には保存作品のUUIDを表示してコピーでき、未保存作品と区別する。保存作品の「prompt」表示は、その作品に結び付く実行の送信済みsystem promptを工程別に読む。欄は「色の読み」「色カタログの選択」「写生」「型を埋める」「構図」「法則の段」「配色の段」「補完」「読み」「構図と法則」「書く」「見比べ」（`SavedWorkParityStrings.kt`の`sentPromptStages`）で、写生と構図のmessageも示す。未記録、未呼出し、読取り不能を混同せず、保存sourceやDDLから送信文を推測しない。

進行表示は `read_composition` の間「構図の読み中…」と示す。連作は元の行番号・本文・描画条件を保持し、失敗行のみを手動で再実行できる。自動再試行は既定0回、設定範囲0〜5回で、停止した実行を自動で再開しない。歳時記は語の説明図、描画への効果、指示書の例を表示し、効果はUI言語、例は指示書言語に従う。モデル選択の見出しには用途に応じた推薦星を表示し、元のカタログ評価をそのまま使う。

Anthropicの対象Claudeモデルは、通常描画とVisionを含むrequestで回答枠へ思考用の8,192 tokenを加える。pipelineの応答が `max_tokens` で終わった場合は、tool inputやJSONが完成して見えても成功として採用せず、出力上限の診断を残す。

保存作品の「AIに自律推敲させる」は、ランダムまたはVision、1〜10世代、色カタログ・配置の許可要素、Wildの継承・上書きを実行前に選ぶ。開くだけでは描かない。各世代は直前の保存作品のDDLから進め、途中の世代は系譜専用、最後の世代は通常の作品一覧にも見える子として保存する。ランダム方式は許可要素から選び、Vision方式は現在の作品画像を768×768のPNGにして選択したVisionモデルへ送り、観察・次の方向・許可要素からの提案を受ける。空の助言は失敗とし、許可外の要素は許可先頭へ戻す。進行、観察、次の方向、停止と失敗をダイアログに示す。Vision助言だけの画像付きrequestでは既存の接続とChatGPTプランのsession pinを使い、通常のpipeline画像要求やカメラのモデル選択へ経路を広げない。

## 2026-10-14 てざわりを変える

この追加時点の保存作品の編集メニューでは、色カタログを変えるの次に「てざわりを変える」を置いた。独立したダイアログに既定の「すべての文を同じ筆記具にする」と「文ごとに違う筆記具にする」のラジオを置く。開くだけでは描かず、「4案を作る」で選んだ方式の4案を描く。もう一度押すと、並んでいる案を捨てて新しい4案に替える。すべての文を同じ筆記具にした案は筆記具名、文ごとの案は番号と各文の変更行を表示する。候補を保存または破棄するまで閉じず、保存済みの作品は破棄しない。

候補と差し替えは共有coreの`saved_variants`（`inku.saved-variants.v1`）を呼び、その中で`retouch`を使う。替えられる文と12の筆記具、保存Scoreの`source_instruction` ownerが実際に描いた筆記具はcoreから読む。Scoreの該当文の`weight`だけ替え、親の配置・色・支持体・キャンバス・seed・wild・描画条件を保つ。プラグイン所有の命令は替えない。指示書はcoreが書いて読み直したものだけを使い、LLMは呼ばない。

保存時も親と選んだ筆記具から描き直し、`tool_change`と`{tool_mode, tools, changes}`を記録する。managed作品の子は、書き換えた指示書の独立したDDL権威と親のfork contextを専用transactionで保持する。従来の同一DDL/Scoreのreplay guardを緩めない。Room schema/migrationは変えない。削除済みの「タッチ」や語によるseed変更とは別の操作で、調整の色カタログ・配置の2要素は保つ。

## 2026-10-14 タッチ推敲の削除

作者の決定により、推敲の「言葉でタッチを変える」を削除した。同日の読み取り削除後、推敲の要素は色カタログ・配置の2つ。語の入力欄、語を種にする計画、専用の文言を持たない。保存した選択が旧`touch`・`reading`・`variation`なら配置を表示し、旧設定の記録自体は削除しない。

新しい描画要求と実行のoptionsには`seed_text`を載せず、語からseedを作らない。保存済み作品の再描画は保存した`render_seed`を使う。過去の`seed_text`は作品の生成情報と保存記録に残し、保存済み`touch_change`の系譜とタッチ/Touchラベルも保持する。Roomの欄・schema・migrationを変更しない。この削除時点ではAndroidにAI自動推敲の画面・実行入口・Vision助言の`enabled_kinds`はなかった。

## 2026-10-14 読み取り推敲の削除

推敲の「読み取りを変える」と作品編集メニューの「描画パラメータの編集」を削除した。「配置を変える」「色カタログを変える」は対象作品の既存の推敲workspaceを開き、開くだけでは描画・保存しない。残る要素は色カタログ・配置で、配置を既定とする。色候補は親の保存Scoreを別の色カタログで描き、記述から指示書を書き直さない。

新しい描画要求と実行optionsに`interpretation_seed`を載せず、その採番も行わない。保存した`reinterpretation`の系譜の辺と解釈/Readingラベル、作品の`interpretation_seed`の生成情報は読取り用の記録として保持する。記述の編集とモデル比較による描画は従来の入口を保つ。

## 2026-10-13 モデル情報の正本と札

プロバイダ表、設定の正規化・更新・検査、モデル参照、一覧取得・更新、用途とアクセス判定は共有coreの `modelCatalog` を使う。Roomの暗号化済み鍵は復号せずcoreへ渡し、そのまま保存する。端末内モデルは端末の資産一覧をcoreへ渡す。URLはcoreの検査に加え、AndroidでHTTPSまたは端末自身へのHTTPに制限する。ChatGPTプランの登録は従来どおり別管理する。

モデル情報の正本は `core/crates/inku-pipeline/data/model_catalog.json`（`inku.model-catalog.v2`）。
共有coreが一覧を埋め込み、AndroidはJNIの`modelCatalog`から一覧・札・選択の判定を受け取る。Androidには
評価・候補・初期公開モデル・札の文言の写しをcommitしない。既存の公開選択は起動時に保持する。
ChatGPTプランも`providers.chatgpt`の評価を使い、本人の一覧と公開選択は従来の登録内に保つ。

モデル管理は、札の表の順に5つの折りたたみを並べ、件数を付けて初めは閉じる。
全ての札を行と説明に表示し、公開できない札は警告色、公開できる札は控えめな色にする。
最後の札が折りたたみを決め、coreの`selection`が公開・選択の可否を決める。並べ順もcoreの用途・stageごとの鍵を使い、Webと同じ名前の照合順にする。
用途が残らないモデルには`no_response`を付ける（2026-10-26から公開できる札で、警告色のまま）。計測の無いモデルには札を付けず、普通の一覧に並べる。
推奨度（LLM・Stage 1・Stage 2・Vision）、平均秒数、概算USDコスト、コメントを
正本にある範囲でモデル管理と描画のモデル選択に表示する。未確認の値は作らない。

端末で一覧を取り直した結果に無いモデルは`eol`、再提供されたモデルはその札を外す。
以前の一覧のモデルも保持し、消えたモデルを一覧から隠さない。有料プラン限定の札は2026-12-05にやめたので、自分の鍵での要求の成功も402／403も札を変えない。モデルごとの確かめのボタンは置かない。
問い合わせが要る提供元（Ollama Cloudだけ。coreの`access_enabled`が決める）の一覧を取り直すと、提供中の各モデルについて
`/api/show` を1回ずつ、提供元の並列の上限まで確認する（鍵もモデルの呼び出しも使わない）。410は終了日を記録して`eol`を付け、
他の状態や通信失敗は未決で札を変えず、取り直しは続ける。取り直しの確かめのほかに自動の大量プローブ・実測は行わない。
観測は既存の`app_settings`に保存し、鍵・接続先の変更で無効化する。正本・評価は変更しない。
Roomの表・migrationは追加しない。共通15件の照合とPixel 9の表示確認を受入とする。

## SVG生成上限（I-375）

「設定 → 制限値」でSVG生成上限を1〜32 MiBの整数として端末内へ保存する。既定・推奨は12 MiBで、取消と既定値の入力は保存まで適用しない。実際の描画時に現在値を読み、共有rendererの出力予算とSVG本文のUTF-8 byte検査へ渡す。SVGをJSONから分離した追加JNI入口を使い、通信JSONのescape量を作品のサイズと混同しない。超過作品を保存せず、当該試行の上限値と失敗を実行状態へ記録し、再起動後に旧成功を今回の成功として扱わない。設定はcompiler budget・Score・作品identityへ混ぜず、Serverから端末へ自動同期しない。保存済み作品の表示・書き出しには生成設定を遡及適用せず、独立した64 MiBのconsumer枠を使う。

**追随状況**: Android は `2.1.4-android.80` の世代にある。DDLの変換とScore → SVGの描画は、
同じcommitの共有Rust core（`core/crates/`）を同梱してServerと同じ実装で行い、Android独自の版定数を持たない。
render engineの版は同梱した`core/crates/inku-render/`の`RENDER_ENGINE_VERSION`をJNI経由で名乗り、
DDL SpecとDDL engineの版はServerの`server/src/inku_server/layer_versions.py`が名乗る。本書には版の数値を写さない（写すと古びる）。
以前`ReferenceCorpus.kt`が名乗っていたDDL engine `20`は、撤去済みのKotlin Stage 1.5展開層のfixture版であり、現行の版ではない。
実機の`NativeRenderDeviceTest`は、同梱ライブラリのSVG・版・renderer referenceを、同じcommitのLinux host coreが`render-parity-expected`で生成した期待値と比べる。Linux以外でその比較を組み込む場合は、生成済みのディレクトリを`-PinkuRustParityExpectedDir=<directory>`で明示して取り込む。通常の実機計装ビルドはMacで比較画像やSVGを生成しない。凍結corpusはScore入力とraster入力にだけ使い、render engineの版上げで期待値を作り直す必要はない。

**共有Rust切替は完了した**: productionのScore → SVG / metadataは
`AndroidRenderHost`から1回のJNI requestで`core/crates/inku-render/`を呼ぶ。作品の大きな表示は
共有`inku-display`のSkia、thumbnailとPNG出力は`inku-svg-raster`のresvgで生成する。
Androidはpremultiplied RGBAをNDK Bitmapへ直接転送する。Kotlin Engine 35とAndroidSVGはproductionから撤去済み。
保存済みSVG、Room schema、Score schema、DDL engine、`rh3`の意味は変更しない。

**ただし「層の版が同じ」は「移植が終わった」ではない。**
版の数字は描画の同一性を主張するものであって、UI・保存・語彙の差までは覆わない。
**残っている差は台帳の領域 `android` の項目が持つ**（本書には写さない。写すと古びる）。
差分の追随は段階的に行う（末尾の各 Phase 節を参照）。

## 更新ルール

- `ANDROID_SPEC.ja.md` を Android 仕様メモの正本とする。
- `ANDROID_SPEC.md` は英語版として、`ANDROID_SPEC.ja.md` の意図を保った翻訳・要約として更新する。
- Android 仕様を更新するときは、先に `ANDROID_SPEC.ja.md` を更新し、その後で `ANDROID_SPEC.md` を同期する。
- 英語版だけに存在する仕様・要件を追加してはならない。

## 2026-10-13 Gemini以外へ送る型の欄の順序

OpenAI Responses・OpenAI互換Chatの関数parameters、ollamaのresponse_formatのschema、
Anthropicのinput_schema、ChatGPTプランのnamespace関数parametersも、送信時に
propertyOrderingの順でpropertiesを書き出す。items・配列・入れ子も同じ規則を使い、
指定に無い欄は元の順で後に続ける。他の鍵と値、propertyOrderingそのものは保持し、語を選別しない。
構図の読みはthesisが先になり、全欄が指定されたC5の型ではjointsが最後になる。
OpenAI互換・Anthropic・Geminiの順の計算・投影・圧縮は共有coreが行う。ChatGPTプランも2026-10-17のChatGPTの節から同じ処理を使う。
JSONObjectへ入れ直すだけで済ませず、送信文字列の順を指定して書く。
順序の変更が無いJSONは従来のtoStringをそのまま使うため、propertyOrderingの無い
指示書を書く送信・補完などの本文は同じバイトになる。

## 2026-10-13 OpenAI APIの描画と推論指定

接続先のhostが `api.openai.com` のときだけ、描画pipelineを `POST /v1/responses` に送る。
store=false、instructionsとuserのinput、coreのschemaをそのまま持つ平坦なfunction tool
（strict=false）、tool_choice=required、parallel_tool_calls=falseを使う。ストリームは使わない。
推論系 `^(gpt-5|gpt-6|o\d)` はtemperatureを送らない。
`^(gpt-5\.\d|gpt-6-(sol|luna)(-|$))` はeffort=noneと元の出力枠を使う。
ほかの推論系（GPT-6 Astra、GPT-6.1 Sol、GPT-5無印、o系）はeffort=lowで枠に25,000を足す。
非推論系（GPT-4.1等）はtemperatureを送り、推論を指定しない。
描画ではmax_output_tokensとreasoning.effort、ほかのVision・写真の記述・奥書・デモは
Chat Completionsのmax_completion_tokensとreasoning_effortを使う。自律推敲専用のVision助言は、
このOpenAI公式接続では画像付きResponses requestを使う。

Responsesはstatus=completedだけを答えにする。function_callが1つで要求したnameと一致し、
argumentsが文字列ならそれを読む。関数が無ければmessageのoutput_textだけを連結する。
reasoningやrefusalを本文へ混ぜない。incomplete/max_output_tokensはmalformed_payloadと
output_limit_reachedにし、provider_output_limitへ要求枠・output_tokens・reasoning_tokensと
本文／関数の有無を記録する。ほかの未完了も答えにしない。usageのinput_tokensとoutput_tokensを読む。
他のOpenAI互換providerとChatGPTプランのSSEは、この切替の対象にしない。

## 2026-10-13 NVIDIA NIMのGemma 4の思考指定

接続idが `nvidia` で、接続名を除いたモデル名の最後の `/` より後ろが
`^gemma[-_]?4([-_]|$)` に合う場合（大文字小文字を問わない）だけ、
`chat_template_kwargs: {"enable_thinking": false}` を送り、NIMのGemma 4の思考を切る。
描画・Vision・写真の記述・デモは共通の要求処理を使う。
ほかのNIMモデルや他の接続にはこの指定を付けず、max_tokensとtemperatureは変更しない。
Androidは生のJSONで要求するので、指定は最上位へ置き、SDK用のextra_bodyは使わない。

## 2026-10-13 Ollamaの推論指定と出力枠

接続idが `ollama` または `ollama-cloud` の要求は、描画・Vision・写真の記述・デモで
Serverの `openai_sampling()` と同じ規則を使う。接続名を除いたモデル名が
`^gpt-oss(:|-|$)` に合うときは `reasoning_effort: low` を送り、元のmax_tokensへ8,192を
加える。ほかのモデルは `none` と元の枠を送る。他の接続のgpt-ossへこの規則を広げない。
Androidの描画／写真の枠2,048は10,240、デモの枠256は8,448になる。
temperature、画像の形式、localのresponse_format、Cloudのtool_choiceは変更しない。
OpenAI互換の描画応答は、finish_reasonがlengthなら本文・関数引数が揃っていても答えにせず、
malformed_payloadとoutput_limit_reachedを返す。Logcatの `provider_output_limit` は
操作・接続・モデル・要求枠と出力／推論token数、推論・本文・関数の有無だけを残し、本文を記録しない。
HTTP402／403の利用拒否や画像非対応の扱いは変えない。

## 2026-10-13 ChatGPTプランのストリームエラー

エラーのcodeはHTTP本文の `error`、`response.failed` の `response.error`、
`type="error"` のイベント自身の順に読む。objectではない本文・responseは空として扱い、
ほかのイベントの最上位codeはエラーとして採用しない。
ストリームの `subscription_sharing_usage_limit_exceeded` も利用上限として接続をquotaにし、
プランでの新しい要求を止め、既存の利用状況への案内を出す。
`subscription_sharing_usage_unavailable` と `subscription_sharing_user_unavailable` は
一時的な通信不能として扱い、接続と資格情報を保って再試行できる。

## 2026-10-13 Geminiのモデル別思考レベル

Geminiの描画・写真分析・写真からの記述生成・デモは、Server ca0fb583の `gemini_thinking()` と
同じ対応を使う。2026-10-12の表を更新した。接続名と `models/` を取り除いて照らす。

| モデル | thinkingConfig |
| --- | --- |
| gemini-2.5-flash-lite／image（名前の後はハイフンか終端）、antigravity-で始まる名前 | 送らない |
| 下の13名の完全一致、gemma-で始まる名前 | thinkingLevel: minimal |
| ほか（latestのFlash／Pro、3.7 Flash、未知の名前も含む） | thinkingLevel: low |

minimalの完全一致はgemini-3.6-flash、gemini-3.5-flash、gemini-3.5-flash-lite、
gemini-flash-lite-latest、gemini-3-flash-preview、gemini-3.1-flash-lite、
gemini-3.1-flash-lite-preview、gemini-3.1-flash-image、gemini-3.1-flash-image-preview、
gemini-3.1-flash-lite-image、gemini-robotics-er-2-preview、nano-banana-pro-preview、gemini-nano-banana-2.1。

思考レベルを送る場合は本文の予算に8192を加えてmaxOutputTokensとし、送らない場合は加算しない。
Geminiのすべての要求はtemperatureを送らず、既定samplingを使う。
描画のMAX_TOKENSは、関数引数が揃って見えても答えにせず、malformed_payloadとして、
coreの読み（`read`）を添えて共有coreへ失敗を返す。`output_limit_reached`の名はcoreが付け、その段の残りを
思考を浅くして送る（2026-11-27）。Androidはactionの`thinking`を読まずに`pipeline_request`へ渡す。
切れた送りと浅く送った送りは実行の文脈の`output_limits`に段ごとに数え（Serverの`provider_usage`と同じ鍵）、
作品の保存のメタへ写して、生成情報にWebと同じ「出力の上限」の行を出す。カメラの記述生成は従来どおり打切りを拒む。
デモの指示文はthoughtを除いた本文だけを読む。デモのClaudeもtemperatureを送らず、
ServerのClaude5系・Mythos Previewの規則に当たる場合はmax_tokensに8192を加える。
根拠はGoogleの[思考資料](https://ai.google.dev/gemini-api/docs/thinking)、
[Gemini3の案内](https://ai.google.dev/gemini-api/docs/gemini-3)とServerの実測に基づく要求規則。

## 2026-10-12 作品表示中の補完承認と停止理由

制作画面の承認・停止の欄は記述編集欄から独立した共有位置に出す。
補完前に保存した安全な演奏を表示しているときも、現在の指示書・変更案・補えなかった理由・
承認と辞退を表示する。承認や停止への回答がある間は、作品だけの全画面表示でも欄を隠さない。
停止理由は実行の状態から表示し、既存の再開可能な段階（score_ready、未保存completed）には
再開を出す。原文修正が必要な停止のcoreの状態遷移は変えない。
承認には既存の実行・revision・案の digest を渡す。承認して確定した範囲は `placement_record` に保存し、札は `placement_states` から表示する。
承認・辞退を画面表示だけで自動実行しない。実機で待つ案の受入と導入は別の確認とする。

## 2026-10-12 linearGradientの表示

共有の表示の照合表は `linearGradient` と `color-interpolation="sRGB"` を受ける。
地の墨のにじみの帯とcomputerの塗りも、Androidの通常表示でSkiaを使う。
ほかのcolor-interpolation値は符号 `attribute` で照合表の外となり、従来どおりresvgへ回す。
出力とthumbnailは引き続きresvgを使う。AndroidのGraphite導入ではない。
Pixel 9の最小確認は、共有coreの合成2件を通常のAndroidDisplayRendererで描き、
Skiaの使用とChrome基準との画像比較を観測する。作者の保存作品はfixtureにしない。

## 2026-10-06 補完の理由の表示（A1）

補完の表示は共通 [SPEC §12.7.1](../SPEC.ja.md) の「補完の理由の表示」に従う。
JNI の既存 byte envelope から、snapshot の `hole_completion_check.results` にある
穴ごとの `source`・`status`・`reason` を画面の view へ通す。`source` は作者の原文であり、
モデルの案や現在の指示書で代用しない。保存した snapshot の復元でも同じ欄を読む。

補完が `hole_completion_failed`・`hole_completion_context_limit` で止まったときと、
一部だけ補えた承認画面では、「補えなかった箇所」に `rejected`・`unresolved` の穴の原文と
平易な理由を示す。承認画面では承認／辞退のボタンの前に示す。`validated` の穴は示さない。
理由の日英の文は共通SPECの表に合わせ、未知codeはcodeを添えて「検査で断られた」とする。
文脈の上限で止まった理由も平易な文で示す。古い検査結果に `source` がない場合は、
原文を作り足さず、残っている理由だけを示す。

JNI の `provider_attempt` の `asked_again` を読み、問い直しは
「断られた案を理由を添えて問い直し中（2/4回目）」と示す。欄のない従来の試行は
`false` として読み、通信の再試行の表示を使う。coreの検査、問い直しの回数、通信の再試行、
保存・承認の意味は画面側で変更しない。

## 2026-10-06 共有Skiaによる作品表示

制作の作品域、全画面、指示書エディタの作品、推敲・モデル比較の候補画像は、共有coreの
`inku-display`を`NativeDisplayBridge`から呼ぶ。Skiaの互換変換は表示直前のメモリ上だけで行う。
通常表示は長辺2048pxまで、候補は512pxまで。粗い256pxの全体を先に出し、共通APIが決めた
512pxのタイルで完成させる。全画面では拡大・移動・回転から見える範囲を求め、元のSVGから
画面密度で窓を描き直す。hostは座標変換と交差を行い、密度制限・外向きの丸め・タイル合成は共有coreが行う。

表示は専用の2 threadで行う。取消はタイルの境目で判断し、別の作品・要求になった後の結果を画面へ採らない。
途中の窓は約150msごとにコピーした画像を出す。描画中は表示の印を出し、失敗は作品域に短い文を出す。
窓だけの失敗では全体画像を残す。全画面の操作と範囲枠は既存のhost UIを使う。
完成Bitmapのcacheは64MiB、同時要求は2件、sceneのcacheは16MiBで1件までとする。
sceneのcache退避は使用中の参照を閉じず、最後の要求が終わってから解放する。
窓は長辺8192px・約4Mi画素まで（共通上限以下）、仮想全体は長辺120,000pxまで。
上限で密度を落とした要求は診断へ数える。

共通APIの`Unsupported`だけ一度resvgへ戻し、理由を診断へ数える。`Refused`、捕捉panic、
JNI／Bitmap作成失敗は戻さず表示エラーにする。macOSの既存の広い戻し方とはhost方針が異なる。
入力のconsumer上限は両表示経路とも64 MiB。最大32 MiBの生成本体に説明・書き出しwrapper用の最大32 MiBを加えた枠で、pixel・寸法等の独立上限は保持する。履歴・系譜の保存thumbnail、歳時記の小さな画像、PNG出力、
LLM画像とheadless画像化は既存resvgを使う。表示のrollbackは`AndroidDisplayRenderer.drawsWithSkia`で選ぶ。

Androidの固定Skia配布物は共通SHA一覧と`scripts/skia-binaries.sh`で毎build照合する。
配布物はganesh・vulkanを含むが、描画はCPUのみ。`no-compile`によりsource buildへ戻らない。
native通知は`core/crates/inku-display/licenses/`と`scripts/skia_notices.py`を正本とし、
Android固有のFreeType・VMA・静的C++ runtimeもrelease通知へ加える。
公開SVG4件のChrome参照と窓の比較は`NativeDisplayDeviceTest`で行う。比較libraryと素材は
計装APKだけに入り、判定はRustの`tests/common/difference.rs`を既存Skia試験と共用する。

## 2026-10-06 Server／Webとの差の解消

Server／Webとの差の監査で見つけた差を、次の規則に揃えた。本節は以前の節の同じ項目より優先する。

- **記述の札**: 行頭の連番と角括弧の注記は、共有coreの`pipeline_description`（JNI。Serverの`description_labels.py`と同じ規則で、行は`\n`だけで区切る）で切ってからcoreへ渡す。作品には書いたままの記述を残す。札だけの記述はWebと同じ文で断る。
- **指示文の言語**: 記述から描くときは札を切った記述、DDLから描くときはDDL本文で判定する。指定が無ければ親の`instruction_lang_requested`を継ぎ、親も無ければ`auto`とする。UI言語も親から継ぐ。実行中のDDL編集で言語が変われば、新しいvariationへforkする。
- **保存した種**: 語からrender seedを決める要求は2026-10-14に削除した。再演は保存した`render_seed`を使い、過去の語は生成情報だけに残す。
- **forkの色**: 保存作品や実行からforkするときは、今日のカタログ定義から全カタログの色を解く。保存作品の再演は従来どおり作品自身の色を使う。
- **別の構図**: coreへ渡す作品の識別子は`sha256:`＋可視DDLのSHA-256、seedは`composition_seed`、無ければ`render_seed`とする（Serverの`/api/compose`と同じ）。
- **入力の長さ**: 記述・DDL・写生文は100,000文字（code point）までとし、超えれば何も送らずに断る（Serverの互換APIと同じ上限）。
- **補完前の安全な演奏**: known holeの補完を求める前に、成立したScoreを描いて保存する。補完の承認待ち・辞退・失敗のあいだも絵が残る。Scoreがあり未描画のまま止まった実行（`needs_user_edit`／`failed`）も描いて保存する。保存はrevisionごとに1作品で、承認後の完成は別の作品になる（系譜は兄弟。Serverと同じ）。推敲の候補は保存しない。
- **補完の承認と辞退**: 画面に出ている変更案のrevisionとdigestを送り、変更案が変わっていればcoreが断る。承認待ちのあいだのDDL編集はhostで辞退を作らずcoreに任せ、断られたら「補完候補に答えてから、DDLを編集してください。」と出す（作者の決定、2026-10-06）。
- **止まった理由**: `needs_user_edit`／`failed`の理由と、その段のmodelの失敗をWebと同じ文で出す（`attention.ts`）。APIキーが無いときは「モデルのAPIキーがありません」と出す。
- **provider**:
  - OpenAI互換では、構図の読み（`read_composition`）も型を埋める（`generate_normalized_ddl`）と同じ温度0.3で送る。
  - 応答の形が欠けたら`malformed_payload`とする。設定の誤り（鍵・Base URL・provider・httpのURL・未取得の端末モデル）は`provider_rejected`とし、coreに再試行させない。
  - 鍵が要るproviderはServerの定義（openai・anthropic・gemini・nvidia・ollama-cloud）に従う。OpenAI互換は鍵が空なら`Bearer none`を送る。
  - 成功の応答は1 MiB（bytes）まで読み、エラーの本文は先頭16 KiBで分類する。ChatGPTの引数の上限は1 MiBとし、失敗の分類とSSEの区切りはServerと同じにする。
  - GeminiのモデルIDは、Pythonの`quote(model, safe="")`と同じに符号化する。
  - 外部 provider の流量制御は共有coreの受付を使う（ChatGPT プランを除く）。既定の Gemini は分27回・分14,400入力トークン・日14,400回で、送信前に `countTokens` を1回呼ぶ。429後の待ちは共有coreが決め、`provider_rate_usage:<id>` に保存する。設定が壊れていれば送信せず、上限の変更画面は設けない。ollama-cloudの同時2本も保つ（作者の決定、2026-10-28）。
- **保存する記録**:
  - 新作には`render_color_profile`、`compiler_outcome`、`render_limits`（4値）、`render_limits_source`（新作は`settings`、保存した設定から派生した作品は`work`）、`ui_lang`、`elapsed_stage1_ms`／`elapsed_stage2_ms`／`elapsed_total_ms`（modelの時間の段ごとの合計）を記録する。
  - 再演には、カタログの名前とsub、`render_color_source`、`render_color_profile`、`seed_text`、`render_limits`／`render_limits_source`を記録する。
  - `ddl_version`／`ddl_engine_version`はServerのPythonの定数、`render_build_number`はWebのBuild番号であり、Androidには対応する値が無いので記録しない。
- **`rh3`**: hashする本文を、Pythonの`json.dumps(ensure_ascii=False, sort_keys=True, separators=(",", ":"))`と同じ書き方にした（`/`をescapeせず、小数はPythonの`repr`と同じ）。保存済みの行のhashは書き換えない。
- **推敲**: 記述の無い作品でも、色カタログと配置の推敲はできる。配置にはDDLが要り、モデル比較は記述が要る。色カタログの推敲は親以外の全カタログを一覧の順に1案ずつ描き、候補名はカタログ名とし、1案／4案の切替を出さない。進捗の枠は描く案の数だけ4つずつ並べる。
- **記述の固定**: 保存作品はServerの`description_lock.py`の系譜の規則で、未保存の作品はauthorityで決める（Webと同じ）。
- **書き出し**: PNGの高さは64〜2160pxとする（作者の決定、2026-10-06）。範囲の外は縮めずに断る。幅はキャンバスの比から描く前に求め、`inku-svg-raster`の上限（一辺8192px・16,777,216画素）を超えれば断る。既定のテンプレートは`PNG 1080px`・`PNG 2160px`とし、組み込みの`png-4320`は起動時に消す（作者が作ったテンプレートは残し、2160pxを超えるものは書き出し時に理由を示して断る）。PNGにはWebと同じく作品の作成日時を`eXIf`とtEXt `Creation Time`で入れる。表示用SVGの書き出しは、Webと同じく最初の`<svg>`の直後に記述を`<desc>`で入れる。SVG・PNG・共有カード・コンタクトシート・クイック共有・クリップボードの書き出しでは、共通 core の電子透かし（`WatermarkCore` 経由で `SavedWorkCore.call` の `watermark_svg` / `watermark_png`）を適用する。設定は Room の `app_settings`（`"watermark_settings"`）に保存し、`ExportSettingsPanel`（`InkuStrings` で日英対応）から切り替える。見えないメタデータと `render_hash` のみ既定オン、インスタンス特定項目（`work_id`・`created_at`・`export_kind`・`author`）と右下の見える署名は既定オフとする。PNG で見える署名がオンの時は同梱の Noto Serif JP（`ensureShareCardFont`＋`rasterizeRawWithFonts`）で描画し、共有カードでは刻印との重複を避けて角の署名を省略する。共有カードは共通 core（`SavedWorkCore.call` の `card_svg`、`ShareCard.kt` の `composeShareCardSvg`）が幅 1080px・周囲余白 32px・地色 `#fcfbf8` の下に淡い情報帯（`#f4f0e8` と上罫線 `#e6e0d5`）を配して組版し、同梱 `NotoSerifJP-Variable.ttf` で描画する。記述（`headnote`）と右下の印（`inku_card_seal`、公式 5×5 カラーモザイクロゴ 15 マス＋`inku`）を既定オンとし、任意の題（`title`）・日付（`date`）・モデル（`model`）は `composeShareCardSvg` の任意引数として受け付け既定オフとする。
- **変えずにAndroidの判断とした点**:
  - 終わった実行の取消: 終端のphaseではcoreへcancelを送らない。Androidは描画の後で保存するので、Serverと同じく常に送ると、競合したときに未保存の完成が消える。
  - fork contextの形: `inku.pipeline-history-fork-context.v2`の名前のまま、`authority`と`color_maps`を足した10鍵を端末内でだけ読む。hostをまたぐ経路は無く、名前を変えると全行の書き換えになる。
  - MLXの接続: 端末のloopbackは端末自身で、LANのhttpは断るので、MacのMLXに届かない（ローカルOllamaと同じ理由）。
  - 開発者向けのprovider入出力の記録と再試行の無効化: Androidには開発者モードが無い。
  - 版0.1.0のScoreの再演: Serverは型検証とcoerceを通してから描き、Androidは共有coreの`render_saved`で描く。2026-10-06のバックアップにある28件をLinuxで比べ、27件はSVGが一致した。1件は、Serverが読むときに範囲の座標を0〜1へ収めていた（`1.0001`を`1.0`へ）ために違い、coerceの4段はどれも発火しなかった。2026-10-06の作者の裁定でServerもこの範囲の丸めを撤廃し、保存された範囲の値をそのまま使う。Androidにも丸めを足さない。完全な見た目の互換は保つ条件にせず、描けなくなるのを防ぐ最小限の互換処理と資源の上限は保つ。

## 2026-10-05 数で書いた範囲の表示と編集

新しいDDLに `［構図］` / `[composition]` の印を書かない（共有SPEC §12.6.3・§18）。JNI `compositionRanges()` は共有coreの `composition_ranges()` の表（`inku.composition-ranges.v1`）をそのまま渡す。Androidは範囲の名前や座標の表を写さない。関数の無い古いbindingでは原文を表示する。

指示書の表示は、名前と有理数の座標が表に一致する括弧付きの範囲だけ数を畳む。名前の全体を場所の語の色にし、点線の下線を付ける。日英の名前、分数の約分、小数、日本語の全角数字・小数点・斜線・括弧を読む。日本語の数のつなぎは `〜`・`～`・`~`・`-`・`－`、英語は `to`・`-`・`–` とする。英語のハイフン前後の空白は任意で、`~` は範囲として読まない。入力のエラーには、表示の言語の書き方の例とつなぎを示す（英語の表示は英語の例だけ。2026-10-06、作者の決定）。名前と数の不一致、独自範囲、数だけの範囲は畳まない。古い印は一致した表示でだけ名前と一緒に畳む。推敲候補、DDLの変更案、保存した指示書の閲覧も同じ表示を使う。

名前を押すと控えめな色の数が開き、絵の実際の表示矩形に範囲の枠が出る。マウスのhoverでも枠を出す。現在の指示書では、その場の数値欄で打ち直せる。これは「指示書を編集」と同じDDLの下書きを更新する。表の別の範囲と数が一致すれば名前も追従する。成り立つが表に無い数では、表の名前を「指定の範囲」（英語は the chosen place）に替え、数を開いて表示する。ユーザーが自分で書いた語は開いたときの語を保ち、途中で表の数を通っても、一致しなくなればその語へ戻す。打ち直していない範囲の名前は変えない。0から1の外、始まりが終わり以上、読めない入力には日英の説明を出し、名前を変えず、枠は最後の有効な範囲を保持する。閲覧中の候補と変更案は既存どおり読み取り専用とする。

枠は絵の実際の表示矩形を使い、全画面の回転にも追従する。その場の確認用previewと候補はSVGの縦横比を保って収め、枠に余白を含めない。通常キャンバスの従来の表示方法は保持する。打鍵でDDLを描画・保存せず、通常の「DDLから描画」を明示して描き直す。保存・コピー・書き出しと全文の編集欄は、数を含む原文を使い続ける。表示で保存済みDDL・Score・SVGを書き換えない。Room・binding・Android版とBuildは変更しない。Pixel 9 E2Bの数値範囲の無い作品は従来の表示のまま。

「指示書を編集」の欄はComposeの `TextFieldState` と `OutputTransformation` を使う。`DdlRanges` とJNIの範囲表で同じ判定を行い、欄の中で名前と数が一致する範囲の数と旧印を表示だけ畳む。名前は場所の色と点線で示す。名前を押すかカーソルを範囲へ入れると開き、数を普通の文字として打てる。カーソルが離れると、打ち直した数が表に一致する場合は名前を追従させて畳み直す。成り立つが表に無い数では、表の名前を「指定の範囲」に替え、ユーザーが書いた語は保ち、数は開いたままにする。開いただけの範囲の名前は変えない。編集中の不完全な軸や括弧でも、最後の有効な枠と既存の日英の入力エラーを保持し、ダイアログ内の現在の作品の小さな絵で確認する。

カーソル・選択の位置は標準fieldが対応させる。日本語の変換中は変換の範囲を畳まず、名前を自動で書き換えない。変換が終わってから離れた範囲を処理する。選択した範囲はメニューへフォーカスが移っても開いて保持し、標準のコピー・切り取りに数と旧印を含む原文を渡す。歳時記の色付け、語の選択・挿入、ファイルの読み込み、スクロール、描画中の読み取り専用を引き継ぐ。編集は既存のDDL下書きへ同期し、閉じる／「DDLから描画」は最新の原文を受け取る。依存とSDKの版を追加・変更しない。

## 2026-10-05 別の構図（原理に沿う／偶然に委ねる）

推敲の「配置」の下で「原理に沿う」か「偶然に委ねる」を選ぶ。既定は原理に沿うで、選択は現在の画面の状態として保持する。候補ごとに新しいcomposition seedを決め、組み立てに使う設定・保存した指示書・モード・同じseed・作品の識別子を、JNIの純粋な `recompose` へ渡す（共有SPEC §12.6.3）。LLMは呼ばず、読みを保存しない。

新しい直接DDLの実行と、既存実行からの分岐の両方で、組み立ての前に選び直す。`recomposed`なら返った指示書を、`unchanged`なら元の指示書を、同じ候補seedで通常どおり組み直す。読めない要求やcoreのエラー、古いbindingで使えない場合も元の指示書で進む。共有coreは書いた人や旧印の有無にかかわらず数で書いた範囲を選び直し、記述の位置の語と隅を保つ。`author_range`を返さない。Androidに残した旧理由の文言は古いbindingとの互換用であり、動かす範囲をAndroidで判断し直さない。

候補の札に選んだモードと、文ごとの動き（例「1: 右下 → 左上」。文番号は1から）か、構図が動かない理由を表示する。理由は日英の文言とし、`nothing_to_move`は「この作品には数で書いた範囲が無い。」、`unsolved`は「組み合わせが多すぎて別の構図を探せない。」とする。範囲を保った場合も通常どおり描き直したことを示す。動きの範囲名は指示書の言語、理由とモードの札は画面の言語を使う。英語のモードの札は作者指定の `By principle` / `By chance`。

選んだ候補だけを保存し、`layout_change`辺のmetadataに `composition_seed` と `recompose_mode`（`principled` / `chance`）を残す。候補のモードは生成時のplanに固定され、後から画面の選択を変えても保存する値は変わらない。Roomの列・schemaとbindingの版は変えない。Pixel 9のE2Bの作品はI-714どおり構図の範囲を持たず、`nothing_to_move`になる。角度・隅・群は従来どおりcomposition seedで選び直す。

## 2026-10-04 変奏の廃止

推敲の変奏を廃止した。現在の要素は2026-10-14のタッチ・読み取り削除により色カタログ・配置の2つ。変奏の選択、注記、強度とseedの採番・入力を外し、新しい描画の要求・結果・保存へ変奏値を渡さない。組み立ての設定へ `stage15_variation` を送らず、`variation_pair_required` の確認も行わない。保存済み設定から新しい作品を作る場合は、設定のコピーから旧欄を除く。元の保存済み設定は書き換えない。

Room schema 14の `variation_amplitude`・`variation_seed` の列と既存値、過去のschemaと移行は保持し、この廃止のためのDB移行を行わない。新しい作品の旧列はNULLとする。保存済みの系譜の `variation` は「変奏（旧）／Variation (retired)」として読めるままにし、新規保存ではこの種別の辺を作らない。旧作品の生成情報は、記録済みの強度とseedだけを同じ旧札で表示する。値がない作品にはその行を出さない。

DDLの正本と記述からの新規作成を説明する画面文言は「作品／work」とする。作品の版を識別する `pipeline_variation_id` やauthority、Scoreの線の揺れを表すvariationは変更しない。以前の推敲要素の設定が `variation` なら、配置へ戻して表示する。旧設定の値や保存作品を削除しない。2026-09-27の、動かない変奏の選択と注記を残す判断は、この廃止に置き換わる。

## 2026-10-04 ChatGPTプランの本人接続

認証の戻りは共有coreで道と重複を検査し、空の値を除く。不正な戻りは断り待ち受けを続ける。公開設定も共有coreで件数・ID・用途を検査する。設定の各登録は行内の確認後に削除でき、接続解除を先に行い、登録と公開設定を消す。選択中の登録を削除すると選択も消える。

Androidは端末で本人が使うsingle-user hostとして、Serverを介さずChatGPTプランへ直接接続する。設定の独立した「ChatGPTプラン」から「ChatGPTで続ける」を押し、端末のChromeで本人認証を行う。Macの移送アプリやAPIキーは使わない。接続が完了したらinkuへ戻り、初回の利用枠の案内を確認して「モデル設定を開く」へ進む。

Android は裏の通信を止めることがあるため、認可の戻りに先に返事をし、token の交換は認証の期限内に inku が前に出てから行う。

設定「モデル」のChatGPTプランで「モデル選択」から本人の一覧を取得し、使うモデルを選んで保存する。取得だけでは公開しない。公開済みかつ本人の一覧にあるモデルだけが描画候補に現れ、指示書を書く工程と補完に同じ`chatgpt:<slug>`を使う。提供終了の公開指定や保存済み作品のモデルIDは保持する。設定画面を開くだけではモデル一覧を取得しない。共有のAPIキー設定、bare名の所有、カメラ写真の観察、デモ指示文の生成にはこの接続を提供しない（Androidは奥書を持たない）。2026-10-24から、カメラは共通coreの画像の実行でこの接続を使える（「ChatGPTプランでカメラを使う」）。モデル検分と自律推敲の専用Vision助言には、公開済みの本人モデルを使える。

登録を複数保持でき、本人確認済みのアカウントと発行client IDをラベルで見分けて選ぶ。再認証と明示した再同意、認証中止、切断、利用枠を管理するリンクを提供する。描画画面にも利用中のプランと登録を示す。本人確認だけではプラン利用を許可せず、`chatgpt.tokens.use.direct`のscopeを確認する。上限に達した後は追加描画を止め、一覧の明示した再取得で利用可能性を確認できる。切断は端末のtokenを先に除去し、遠隔の失効が確認できない場合はその旨を示す。公開モデルと登録の識別情報は保持する。

ChatGPT の認証、セッションとモデル公開の判定は共有 core を使う。暗号化した登録の保管、ブラウザと listener、HTTP、署名の暗号検証は端末が受け持つ。公開モデルは選んだ用途に対応し、本人の一覧にある必要がある。用途の選択は端末のモデル設定に保持する。ログイン成功後は、返事を待たせず本人のモデル一覧をバックグラウンドで更新する。

ログインと自動の一覧取得の失敗は、手順・失敗の印・例外の種類・端末のソース位置を Logcat に 1 行で残す。認証 HTTP の応答があれば状態番号も残す。認証情報、戻りの値、URL、本文、本人情報と例外の message は出さない。

OAuthは端末の`127.0.0.1`の一時listenerを先に開き、dynamic registration、PKCE S256、state、nonce、OpenAIのJWKSによるID token署名とissuer/audience/期限の照合を行う。host UUIDはアプリの保存領域で固定し、発行されたclient IDを再認証・refreshに使う。refreshは直列化し、更新されたrefresh tokenと`earliest_refresh_at`を保持する。token・本人情報・本人の公開モデルはAndroid Keystoreで暗号化した`noBackupFilesDir`内のAtomicFileへ保存する。URLやtokenをLogcat、作品JSON、Roomへ書かない。Room14と既存の作品データは変更しない。

描画は七つの共有pipeline effect（2026-10-21に法則の段・配色の段を足した）を専用のResponses/SSEへ送り、`store:false`・`stream:true`と、一つの`inku.submit_pipeline_response`関数を要求する。本文の最後には、共有coreがsystem promptと応答schemaのdigestを`prompt_cache_key`として付ける（2026-10-25。書く回・見比べはsystemのうち応答schemaの行の終わりまでのdigest。2026-12-08、Serverの`SPEC.ja.md`のとおり）。system promptは最上位の`instructions`ではなく`input`の先頭の`developer`のmessageに置き、coreのヘッダには`prompt_cache_key`と同じ値の`session-id`が入る。clientは他のcoreのヘッダと同じくそのまま送る（2026-12-10。Visionの要求も同じ。Serverの`SPEC.ja.md`のとおり）。promptと応答の型、構図の読み、retryとfallbackは共有coreに委ねる。APIキーや端末モデルへ自動で切り替えない。完了イベントのoutputが空・NULL・省略なら完了itemの関数を採用するが、途中のdeltaやassistant本文だけでは採用しない。実行に保存するのは登録ID/generationだけで、アカウント切替・再認証・切断後に古い実行の応答を採用しない。DDLに穴がなくmodel呼出しが不要な描画は、プランの切断中も行える。

公式の[認証](https://developers.openai.com/siwc/token-sharing-open-source/sign-in)、[モデル一覧と推論](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference)、[登録とsession](https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions)の契約に沿う。実際のOpenAIへの接続には本人のChromeでの認可が必要で、局所の試験成功とは区別する。

## 2026-10-03 端末モデルの応答をJSONの型へ沿わせる（I-713、2026-10-21更新）

LiteRT-LMは0.17.1を使う。端末providerは `ModelRequest.tool.parametersJson` を `ResponseFormat.json(schema)` へ渡す。応答の型を持つ要求だけ、会話の `enableResponseFormat` と送信時の `responseFormat` を同時に設定して、SDKのJSON Schema制約を使う。型の無い文章の要求と写真の観察文ではこの制約を有効にしない。

2026-10-21の作者裁定によるcoreの下絵の層数制限の廃止に合わせ、端末の `generate_normalized_ddl` の型に足していた `properties.layers.maxItems` と値8の写しを外した。型を埋めるも構図の読みも、共有coreから受けた型を加工せずSDKへ渡し、端末独自の層数上限は置かない。これは2026-10-04の、coreの8層の上限を端末だけに写す裁定を置き換える。

共有coreのprompt/schemaと再試行の判断を使い、GPU、4096 tokenの窓、temperature0.0を含む既存sampling設定を維持する。端末Gemma 4 E2Bの構図は `read: false` のままで、既定の読みを使う。

2026-10-04の作者裁定により、Engine生成前に `ExperimentalFlags.enableSpeculativeDecoding = false` を設定する。SDKはEngine生成時だけこの値を読むため、Engine全体（型のある要求、文章の要求、写真の観察）で無効にする。SDK 0.17.1と応答の型の指定は維持する。

## 2026-10-03 下絵の後の構図と読み

共有SPEC §12.6.2の構図を新規設定へ取り込む。雲のモデルは `composition: {"read": true}` とし、下絵の後・可視DDLのcommit前に `read_composition` を描画モデルで、型を埋めると同じ最大token・sampling（OpenAI互換は温度0.3、2026-10-06に揃えた）で送り、`composition_read` を返す。読みの再試行は共有coreが `composition_retry` の予算で行う。Androidは `composition_retry` を Server と同じく Stage 1 の予算（`stage1_retry` と同じ値）で書く（2026-11-28。前は書かず、coreが `catalog_retry` の 1 回 120 秒に落としていた）。端末のLiteRT Gemma 4 E2Bは作者の判断どおり `read: false` とし、読みの要求を送らず既定の読みで構図を入れる。

Geminiへ渡す応答の型は、各objectの `propertyOrdering` に沿って `properties` を書き、要旨 `thesis` を先頭にする。指名されない項目も残す。読みが使えない場合と構図を入れられない場合はcoreの既定の読み／下絵のままのcommitへ進み、Android hostは止めない。新しいsnapshot欄と出来事は共有coreの記録として保持し、読みの段を進み具合やプロンプトのタブへ加えない。

構図が置いた層の数値範囲は、可視DDLに名前と数で保存する。2026-10-05から新しい出力に `［構図］` / `[composition]` の印を付けず、指示書の表示で数を畳む。既存の保存config・DDL・Scoreを再演時に書き換えない。compositionの無い古い設定はそのまま使い、既存compositionを持つ作品からモデルを変更して新しい実行を作る場合は端末／雲のreadを合わせる。DDLの版・描画coreの版・Room schemaは変更しない。記述が名指す隅を読む変更はこの2026-10-03の取り込みには含めない。

## 2026-10-02 保存指示書を一つのDDLに統合

保存・表示・編集・再描画の本文を一つのDDLに揃える（SPEC §21、共通保存契約v2）。Room schema 14では物理名`history_items.normalized_ddl`をNULL可のまま維持し、`expanded_ddl`を削除、NULL可のTEXT列`ddl_source_origin`を追加する。13→14は明示列で表を非破壊コピーし、本文があるDDLを全文そのまま優先する。DDLに本文がない場合だけ旧expanded本文を全文移し、`legacy_expanded`の由来を記録する。両方に本文がなければ元のDDLのNULL・空文字・空白を保持する。本文なしの判定は共通契約の固定Unicode White_Space集合で行い、trim・改行変換・Unicode正規化はしない。U+001CとU+200Bは本文に含む。

移行はcompile・LLM・描画を呼ばず、保存Score/SVG・ID・版・seed・色・権限・系譜・pipeline linkとauthority・その他の列・表・indexを保持する。起動前gateは13を非破壊でRoomへ通し、未知・未来版や読めないDBは拒否する。旧版1–9だけのreset境界と歴史的12→13移行・schemaは保持する。Roomを開いた後の歳時記v2変換は統合DDLだけを読み書きし、既存の済み印・了承済みの変換・保存描画を保つ。

指示書エディタと再描画は保存した統合本文を使い、本文なしの描画入口を無効にする。記述をDDLの代わりに用いない。保存Scoreの再演・コピーは元のNULL・空文字・空白と由来を保ち、新たな共有pipelineの描画は確定document.sourceと新しいauthorityを保存する。由来から過去の入力やauthoring authorityを推測しない。旧expanded本文は旧エンジンの補完出力であり、現行エンジンとの100%互換は保証しない。

現行作品JSON（`inku.history_item`、形式0.2.0）と`inku.ddl-export.v2`は`ddl`と`ddl_source_origin`を出力し、旧二本文のキーを出さない。JSONの指示書読込みでは旧`ddl`／`normalized_ddl`と`expanded_ddl`にも同じ選択規則を当て、由来を読み書きで保持する。読込んだ本文から描く作品は新しい作品であり、旧authorityは復元しない。画面・テキスト書出しはNULLを空文字として扱う。

## 2026-10-01 DDLの無い作品をNULLで保存

Room schema 13では、`history_items.normalized_ddl`と一覧用の`HistoryListItem.normalizedDdl`をNULL可とする。12→13の移行は作品の表を作り直し、既存の空文字だけをNULLへ変える。通常のDDL、記述、Score、SVG、seed、サムネイルの参照、系譜、その他の表とindexは保持する。新たにDDLの無い作品を保存するときもNULLにする。

画面・検索・コピー・指示書編集欄・テキスト書き出しではNULLを空文字として扱い、文字列`null`を表示しない。schema 13当時は指示書のJSON書き出しが空の`ddl`、作品のJSON書き出しが`normalized_ddl: null`を持った（現行の形式は上のschema 14の節）。保存Score・SVGを使う表示・書き出し・再演はDDLが無くても行える。記述からの描画・推敲・フォークは保存した記述を使う。保存Scoreの再演で、記述を欠けたDDLの代わりに保存しない。

## 2026-09-30 撮影から詩的な記述へ・モデルの統一

撮影後は、写真から観察記述を得る呼出しに続き、同じモデルへテキストだけを渡して絵画のための短い記述へ書き換える。`camera-poetic-description-v1`は「視覚的な短歌」「主張しない、提示する」に従い、焦点を一つ、観察した具体的な手掛かりを二つか三つ残す。光・色・形・物質・繰り返し・余白の関係を省略と対置で提示し、口述の単なる短縮、感情の説明、評価、擬人化、観察にない物や出来事を求めない。日本語は一〜三文・六十〜百二十字程度、英語は二十〜五十語程度を目安とする。完成した記述は通常の記述として描き、作品の記述として保存する。

写真の読取り・記述の書き換え・描画の全ての送信は単一の選択モデルを使う。制作と撮影プレビューの「モデル選択」は同じ値を変更し、プレビューとダイアログにモデルを一つだけ表示する。正本は既存の`model_selection`であり、旧`camera_vision_model`は読まず、設定「その他」の独立した記述生成モデル選択を廃止する。撮影プレビューで確定した値を撮影runへ反映し、シャッター後と描画の再試行では変更しない。

書き換え中は「絵になる言葉を紡いでいます」と表示し、取消を受け付ける。追加段の出力枠は2048 tokenとする。空応答、提供元が出力上限による途中終了を返した応答、書き換えの失敗は「記述をまとめられませんでした」として止め、観察記述へ戻して描画しない。描画だけが失敗した再試行は完成した記述から始め、写真の読取りと書き換えを繰り返さない。`input_provenance`には実使用の`description_model_id`と`description_prompt_version`を任意の対として追加する。旧作品では両項目を要求せず、観察文・写真・パスを由来metadataに保存しない。Room schemaと共有描画coreは変更しない。

debug headlessの`image`入力も同じ二段の処理を使う。`skip_draw`は両段の後に止まり、`observation.txt`と`description.txt`、段ごとの所要時間を出す。旧`vision_model`指定は全段で使うモデルの別名であり、`stage1_model`／`stage2_model`の指定があればそちらを優先する。

## 2026-09-30 Serverとのprovider要求・応答の同期

描画と画像の記述生成はJNI経由で共有coreの`provider_wire.rs`を呼び、Serverと同じprovider種別ごとの要求・応答規則を使う。鍵の追加とHTTP送受信はAndroidが行う。

- Anthropic: モデルによらず`temperature`を省き、モデルの既定値を使う。写真の記述生成・デモ用記述も同じである。Sonnet 5.5が写真の記述生成の`temperature: 0.2`をHTTP 400で拒否していた不具合を修正した。回答ツールは`auto`で提示し、呼出しがあれば指定したツール1つの`input`を読む。テキストでの回答はJSONオブジェクトを読む。自由文のテキストブロックは改行で結び、thinkingは読まない。
- OpenAI互換: `stream: false`を明示し、OpenAI自身のAPIでは既存の`openai_sampling()`相当の出力上限・sampling・思考指定を使う。回答ツールの呼出しがあれば指定したツール1つの引数だけを読む。呼出しが無い場合はメッセージのテキストを読む。
- Gemini: 画像要求の思考は接続名によらず上の「Geminiのモデル別思考レベル」に従い、記述の後にJPEGの`inlineData`を置く。Geminiの画像・記述・デモ・描画ともtemperatureを省く。描画応答は指定した関数1つの`args`オブジェクトだけを読む。自由文のテキストは改行で結び、thoughtは読まない。

外部モデルによる写真の記述生成でHTTPエラーが起きた場合も、描画と同じ秘匿処理済みの拒否理由を、共通の記述生成境界からLogcatの`InkuProvider`へ`vision`の操作名で残す。

## 2026-10-22 作品を見ながら記述を直す制作

制作は、作品と記述を同時に保って編集を続けるworkspaceとする。保存作品の記述編集でも、新しく描いた作品でも、作品を表示したまま記述欄と次の描画条件を使える。狭い画面では作品域を編集欄のスクロールの外に置き、キーボードが出たときも残す。幅のある画面では作品と編集欄を左右に並べる。作品域の拡大・生成情報・書き出しなどは従来の表示部品を使い、キーボードを閉じると作品域の補助操作を表示する。

下部の「制作」は、今の記述・表示作品・親と描画条件を保って制作へ戻る。空から始めるのは明示の「新しい作品」とする。作品編集へ入る前の草稿と戻り先は引き続き別に保ち、「戻る」で復帰する。記述固定の作品は固定のまま示し、既存の記述から新しい作品を作る操作で編集へ進む。DDL編集の上書き確認、候補の破棄確認と系譜の記録は変更しない。以下の2026-09-30の「制作は草稿へ戻る」「記述編集は入力欄を先頭に置く」は、この節で置き換わる。

## 2026-09-30 制作・鑑賞・推敲の遷移

起動時は保存作品を自動選択せず、記述から書き始める制作画面を表示する。未完了の実行の復旧は従来どおり維持する。下部の「制作」は推敲対象を閉じて制作の草稿へ戻る操作とし、完成済み作品を入力欄へ自動復元しない。設定のアイコンは中央に穴のある歯車とする。

下部のグローバルナビゲーションは「制作・カメラ・作品・設定」とする。カメラは、目の前の現実を撮って一枚の抽象画を受け取る、モバイル版の主要な創作の入口である。制作・作品・設定と作品の編集画面から、制作画面へ移動することなく一操作で撮影を始める。カメラは撮影開始の操作として扱い、選択中のタブとは扱わない。画像入力はカメラ撮影のみとし、Photo Pickerと入力元を選ぶダイアログを表示しない。撮影確定後は、記述の編集や段の選択を挟まず、観察記述・詩的な記述への書き換え・描画・保存・完成表示まで自動で進む。撮影前の共通モデル選択、実処理に沿う現像表示、取消による開始前画面と入力の復元、失敗後の再試行を維持する。過去の写真選択で作った作品の元写真・由来情報の閲覧と再演は継続する。

作品表示・ビューア・系譜は同じ対象作品の「推敲する」メニューを開き、「配置を変える」「色カタログを変える」「記述を変える」「指示書を編集」「写生なし／ありで描き直す」「モデルを変える」から既存の操作へ直接進む。Android独自の「連作」の名称と独立タブは持たず、作品の操作から「系譜」を開く。系譜の起点操作・スター・ごみ箱と、制作のバッチ・指示書の編集、設定のデモは維持する。Serverに存在するAndroid未実装の推敲を追加しない。

記述編集は入力欄を画面の先頭に置き、対象作品を明示する。制作中の入力・選択作品・色カタログ・キャンバスと、閲覧・編集する作品の状態を分け、作品編集を閉じると元の画面へ戻す。設定を開いたときの画面と各画面のスクロール位置を保持する。候補の生成、サブビューの変更、対象変更、終了時の候補の寿命と保存条件は既存処理に従う。画面移動だけで候補を別作品の親として使わない。

APKを作るときは、必要ならGradleの`inkuAndroidBuildFloor`で最低Buildを指定できる。パッケージ作成は、ソースの現在値と指定した最低値の大きい方から一つ進め、通常の自動採番で`BUILD_NUMBER`へ書く。コンパイルだけでは採番しない。

作品一覧の各カードと全画面ビューアのメニューに「系譜 最大-今」を表示する。最大は系譜のいちばん深い世代、今はその作品の世代を表し、起点を1として共通coreで数える。系譜の無い作品は「系譜 1-1」、対象作品が無いか計算中は「系譜」と表示する。長押しで説明を表示し、作品一覧では表示中のカードだけを計算する。系譜はServerの表示にならい、世代の見出し、作品カード、親から子への矢印、表示中の印、縦／横の向き切替で示す。スター作品へ至る経路を強調し、削除済みの節点につながる線は破線にする。カードのメニューから既存の推敲・ごみ箱の操作へ進む。系譜から「制作」を押した場合も、推敲画面を再表示せず制作の草稿へ戻る。

## 2026-09-27 SVGの画像化と表示キャッシュ

同梱resvgの`feTurbulence`は、seedごとの格子と勾配を最大8組再利用し、行・列とoctaveごとの座標と補間係数を先に計算する。座標表は合計200,000要素までとし、それを超える場合は従来の画素単位の処理へ戻る。Androidは行を呼び出し元の描画threadで逐次処理する（共有workerによる行並列化はPixel 9で遅くなったため無効）。ほかのtargetは十分大きな領域だけ、全描画で共有する最大2 workerのpoolで処理する。乱数、各色の演算順と丸め、解像度は保つ。

Androidへの転送は、Rustのpremultiplied RGBAをNDKの`RGBA_8888` Bitmapへstrideに従って直接コピーする。Javaの中間配列とKotlinの画素単位の色入れ替えは行わない。旧転送にあった赤・青の入れ替えも修正する。保存済みサムネイルは版を付けた別名で元のSVGから少量ずつ作り直し、更新されたpathを表示キャッシュのキーに含める。

作品のpreviewと推敲の候補は64MiBの画像キャッシュを共有し、同じhash・raster API版・描画寸法への同時要求を一回の描画にまとめる。同時処理は最大2件。回転前の画像も残して向き変更に再利用する。待つ画面がすべて閉じた要求は、開始前なら取り消し、すでにJNIで実行中なら終了後の結果をキャッシュへ入れない。

## 2026-09-26 現行の接続先・描画設定・書き出し

接続形式ごとに、Serverの`pipeline_provider.py`と同じ形で送る。`openai-compatible`はOpenAI APIの描画を除き`/chat/completions`、`gemini`は`/v1beta/models/{model}:generateContent`、`anthropic`（Claude API）は`/v1/messages`で、`x-api-key`と`anthropic-version: 2023-06-01`を付け、描画の応答は強制したtool呼び出しの`input`（ただし`anthropic`はServerと同じく、どのClaudeのモデルにも答えのtoolを`tool_choice` `auto`で渡し、その呼び出しを答えとし、本文で答えたときは最初の`{`から最後の`}`までを読む。thinkingのブロックは読まず、対象が無ければ`malformed_payload`。Claude Opus 5.5は強制したtoolを断るため）、写真はbase64の画像ブロックで送る。既定の接続先はServerの一覧と同じで、ovmsを持たず、Ollama Cloud（`ollama-cloud`、`https://ollama.com/v1`、キー必須）を持つ。ただしローカルのOllama（`ollama`、`http://127.0.0.1:11434/v1`）はAndroidでは持たない（作者の裁定、2026-09-27）。端末自身にOllamaは動かず、LANのOllamaへの平文のhttpは断るためである。接続先のモデル選択で一覧を取得する前に出す候補も、Serverの組み込みの一覧と同じにする（Geminiは`gemini-3.5-flash-lite`と`gemma-4-31b-it`。2.5系は提供終了の後に作ったAPIアカウントでは呼べない）。一覧から外したovmsとローカルのOllamaの行は、キー・名前・Base URL・モデル一覧のどれかを作者が設定していれば作者の接続先として残し、既定のままなら起動時に消す。`openai-compatible`の描画の答えは強制した関数呼び出しで求めるが、`ollama`だけはJSON schemaの`response_format`で求める。Ollamaの推論指定と出力枠は上の「Ollamaの推論指定と出力枠」に従う。hostが`api.openai.com`の描画はResponses APIを使い、推論と補助機能の要求も上の「OpenAI APIの描画と推論指定」に従う。提供元がpipelineの呼び出しをHTTPで断ったとき、pipelineが残すのは失敗の分類だけなので、Serverと同じく提供元の理由をLogcat（tag `InkuProvider`）に`provider_http_error`の1行で残す。行には、操作・モデルid・状態と、提供元のエラーの`code`・`type`・`param`・`status`、鍵に見える文字列を伏せた短いmessageを入れる。既定の接続先は起動時に不足分を補うだけで、作者が変えたサービス名とBase URLを保持する（接続形式は既定のまま、端末内の接続先のBase URLは目印なので変えない）。既定の接続先の「サービス削除」は行を消さず、Serverと同じく無効にして一覧から隠し、APIキーを消す。同じIDで追加すれば戻る。作者が追加した接続先は行ごと消す。端末内の接続先は消せない。APIキーは伏せ字とパスワード用キーボード（予測・学習なし）で入力し、「AIサービスを追加」は閉じると入力値を消す。「ローカルLLMはキー無しで使える場合がある」の注記は、キーが必須でない接続先にだけ出す。

描画表現「暴れる（Wild）」（画面の名は「筆致制限を外す」、英語 Lift the stroke limit。点けると外れ、既定は消えた状態。生成情報は「外した」・「外さない」。2026-10-27に作者が改めた。Webと同じ）は`app_settings`の`render_wild`（`{"enabled":bool}`）に保存し、記述からの新しい描画（単発・バッチ・デモ・カメラ）に載せる。作品からのDDL描画は作品のWild（`render_metadata.render_wild`）を、推敲の候補は親作品のWildを継ぐ（Webの`targetWild`・`effectiveRefineWild`と同じ）。作品を選ぶと、その作品の色カタログ（自動で描いた作品は自動）とキャンバスを次の描画に使う。起動時に作品が表示されていれば、保存済みの色カタログ・キャンバスより作品の値を優先する。「履歴選択時のキャンバス・色カタログ」「DDL再描画を新しい履歴として保存」は処理を持たなかったため削除した。色カタログ選択ダイアログの戻る・外側タップはキャンセルで、キャンセルは保存値も元に戻す。作品画面・全画面の送り・検索は全作品を対象にする（以前は新しい100件だけ）。

書き出しの表示用SVGは保存したSVGそのもの、編集用SVG・汎用SVG・ライブ用SVG（`live`。編集用の構造に表示用の質感とタッチを持ち、Webの「ライブ用」と同じ）は保存Scoreを作品の色・seed・Wildでそのprofileに描き直したもの（Serverの`GET /api/history/{id}/svg?profile=`と同じ）。共有用に`cacheDir/exports`へ書いたファイルは、1日を過ぎたものを次の書き出しで消す。

キーボード表示中は、描画を始める前に記述の「描画する」とバッチの「バッチ描画」をキーボードの上に出し、スクロールの末尾にその高さの余白を置く。描画中はその帯と旧い進捗・停止を出さず、日誌の停止を使う。「AIサービスを追加」と接続先のモデル選択ダイアログはキーボードに合わせて縮む。推敲を開いた状態の戻るは推敲を閉じ、「この作品を推敲」の編集中の戻るは作品の表示へ戻る（カメラと上書き確認の戻るはそちらが優先）。

推敲のサブビューは「調整」と「モデル」の二つで、系譜カードの入口は「描画要素」「DDL編集」「モデル」。言語比較（「言語」）はWebが2026-08-29に廃止したので持たない。保存済みの`language_comparison`の作品は系譜のカードに「言語」と出る。推敲の実行中に対象を変えるか閉じると、止めた実行が後で終わっても新しい対象の状態には触れない。

作品の完全削除は、Serverの`HistoryPermanentDeleteWriter`と同じく同じtransactionで系譜ノードを墓標（`tombstone`、履歴・hashを消し`deleted_at`を記録）にし、触れる辺の`metadata_json`を`{}`にする。サムネイルは同じrender hashの作品が残っていなければ消す。画面ではごみ箱の「完全削除」から使い（debugのheadless（`save_history=false`）も使う）、ごみ箱の作品にだけ効く（Serverの`require_trashed`と同じ）。

作品のごみ箱は、Webの作品管理のごみ箱と同じ操作を作品ごとに持つ。系譜カードの最後の「ごみ箱へ移動」（ほかの操作と区別した色）は確認のあと`trashed`だけを立て、系譜ノードはそのまま残し、結果をその画面に5秒出す。ごみ箱の作品のカードには「ごみ箱」と出て、編集の入口を出さない。表示中の作品を移したときは表示を続けてごみ箱の印を付け、「この作品を推敲」を押せなくする（Webも表示中の作品を`trashed`にして残す）。作品画面の「ごみ箱 (N)」で一覧をごみ箱に切り替え、作品ごとに「復元」または「完全削除」を確認のあと行う。

起動時に表示する最新作品は表示のためだけで、次の描画の親にしない（Webは起動時に作品を戻さない）。作品画面・系譜で選んだ作品が親になる。起動時の「前回の描画の復元」は、実行中か作者を待っている実行と、完了したが作品が保存されていない実行だけを戻し（失敗・取り消しの実行は戻さない。Webは起動時に何も戻さず、これはシステムに止められたアプリのためのもの）、推敲を開いている間や候補を作っている間は行わない。この端末ですでに動かしている実行（起動の直後に始めた描画など）は動かさず、状態を読むだけにする（二つ目の駆動が次のモデル呼び出しを取り合い、描画が途中の状態で返っていた）。描画の表示へ切り替えるときは推敲の実行を止める。推敲の候補が作者の判断を要する状態で止まったときは、Webの`failGrid`と同じく失敗を推敲の中に出し、その実行を取り消す。保留中の実行を表示しているときの「新規作成」は、その実行を取り消す。書き出し設定の「白背景時アルファチャンネルを有効にする」はWebと同じ文言で、SVGが全面の背景を持つため見た目には影響しない。

共通モデルは制作画面のモデル選択ダイアログで選ぶ。ダイアログは記述欄の下に常に出るモデルのボタンから開く（2026-09-30、作者の指示。それまでは「描画設定」の行を押して開く折りたたみの中にあった。色カタログ・キャンバスのボタンも同じ行に並ぶ）。カメラの撮影画面では、プレビューの右上に同じモデルを一つ表示し、「モデル選択」から撮影前に変えられる。選んだ値は保存し、その撮影の読取り・書き換え・描画にも使う。シャッターの後にもう一度使える状態かを確かめる。どの画面からも開けなかった設定画面のモデル選択パネルと、どこからも呼ばれていなかったキャンバス下の作品サムネイル列は削除した。そのパネルだけが使っていたAndroid独自の推奨モデル一覧（モデル名の後ろの「(推奨: S1)」）も削除した。作品は作品画面・系譜・全画面の送りで選ぶ。Webはモデルを選ぶ画面にサーバーのモデル一覧のオススメ度（Stageごとの★）・速度・コメントを出すが、Androidのダイアログはモデル名だけを出す。

描画中の行は、描画が待っているモデル呼び出しの試行を、共有coreの`providerAttempt`から「応答待ち（1/4回目）」、2回目からは「再試行中（2/4回目）」（目立つ色）と出す（Webの`RunStatus`と同じ文言、ServerのレビューW4）。上限は共有coreが各Stageの再試行の方針から出し、hostは写さない。再試行を待つ間もすでに「再試行中」と出す。推敲の候補を作っている間は出さない。

共通 pipeline の描画では core の進行に従い、モデル、終了した段と各段の使用量、今の段、試行・経過・受信量、合計を日誌として表示する。未報告の送信を含む合計は一部不明とし、今の段だけを強調する。各行は折り返さず、数を切らない。バッチでは枠の上に行番号と開始からの経過を出す。進行を取得できない時は従来の表示を使う。

端末内モデル（LiteRT-LM）はGemma 4 E2Bだけを持つ。高品質の選択肢としていたGemma 4 E4Bは、2026-09-26にサポート対象から外した。Pixel 9ではメモリが足りず、5月の計測では初回のengine初期化中にプロセスが終了し、9月26日には写真の記述生成の途中でシステムのサービスが次々に落ち、アプリも前面のまま止められた。起動時に、カタログにない端末内モデルの`model_assets`の行と、その行が指すモデルファイル（取得途中の`.part`を含み、`files/models`の中のものだけ）と、そのファイル名で始まるLiteRT-LMのcache（`cacheDir/litert-lm`）を消し、端末内の接続先の公開モデルからも外す。保存済みの描画モデル（`model_selection`）と記述生成モデル（`camera_vision_model`）がE4Bなら、E2Bとして読む。E4Bで描いた作品は、保存したモデル名のまま表示する。

## 2026-09-25 現行のプラグイン（draw-system04）

下絵の任意`plugins`とその個数（`count`）、指示書を書く頼む文の登録プラグイン節、正式名と別名（DDL Spec 14、同梱`Nature.leaves` 2.1.0）の照合と、語に書いた個数の受け取り（SPEC §4.6）は、同梱した共有Rust coreがそのまま行う。lockの任意`aliases`はRoomへそのまま運ぶ。

同梱パッケージ`Nature.leaves`の有効・無効は、設定「その他」の「同梱プラグイン」で切り替える（Serverの文書単位と同じ粒度）。値は`plugin_settings`のキー`bundled:Nature.leaves:enabled`に`{"enabled":bool}`で保存し、欠落・壊れた値は有効とする。無効なら新しい作品のcatalog解決の`bundled_packages`から外す。保存済み作品は自分のconfigの定義で描き直す。v2 の語は `｛若葉｝`／`{young leaves}` と書く。設定には共有coreの資産から絵、日英の主の名、ほかの名、種類、説明、例文を出す。

選んだ作品から記述で指示書を書き直す派生は、今有効なプラグインと読み込んだ定義から catalog を作り、保存した指示書を保つ派生は作品に保存した定義を使う。

作品を保存するとき、上流診断が1件以上あれば共有`explain_plugin_diagnostics`（JNI `NativePipelineBridge.explainPluginDiagnostics`）を呼び、結果を`pipeline_diagnostics.plugin_diagnostics`に保存する。`enabled`・`disabled`には定義の識別名、`plugin_names`には全ての語の名を正規化し、識別名と有効状態を添えて渡す。作品自身の定義は有効として扱う。保存時の検査は必須チャンネルの完全一致に加え、任意チャンネル`plugin_diagnostics`を配列として受け付け、この項目の無い保存済みの行も読む。描画の診断は、同じ範囲の上流診断の代わりに、Webの`pipelinePluginDiagnostic`と同じ文言で理由（未登録・無効・名前の不一致と候補・版の不一致）を示す。

描画coreが描画を止めずに残す警告（描画のmetadataの`render_warnings`。`#rrggbb`でない色表の値を既定の色で描いた`invalid_color`と色の名前、および相の筆の7つの`process_…`と命令の番号。SPEC §13.5）は、Logcat（tag `InkuRender`）に記録し、作品の描画の診断にWebの`pipelineRenderWarning`と同じ文言で示す。警告があれば`pipeline_diagnostics.render_warnings`（配列）にも保存し、保存時の検査はこれも任意チャンネルとして受け付ける。保存Score再演（`renderSaved`）が断ったときは、coreの理由コードを「このScoreは描けません:」に続けてWebの`renderRefusalReason`と同じ文言で示し、coreの`message`はLogcatにだけ記録する。

DDLの書き出しは、保存作品の書き出しシートの「DDL（プラグイン定義付き）」で、`inku.ddl-export.v2`（DDLと、保存した lock の名前と版に一致する定義だけを note と共に運び、`exported_from`はbuildとrender engine）を`inku-<id>-<日時>.inku-ddl.json`として共有する。DDL編集の「読込」でv2の書き出しファイルを読むと、DDLを編集欄へ入れ、定義を次の新しい作品のcatalog解決だけに先頭の候補として渡す（登録しない、既存作品の編集には渡さない）。v1 は再書き出しを求めて断り、編集欄を変えない。登録済みに無い名前は`imported_plugin_not_installed`、中身が違う名前は`imported_plugin_differs_from_installed`のcatalog診断を付ける。書き出し形式でないファイルと旧`inku.history_item`は従来どおり読む。描画のseedとキャンバスは書き出しに含まれないため、読み込んだ作品は同じ構図（Scoreが同じ）で描かれる。制作画面のDDL欄は、読み取り専用のテキスト欄がタップを取り、DDL編集を開けなかったため、欄全体でタップを受けるよう直した。

起動時に一度、共有coreで保存済みDDLの古いプラグイン名を移し、作品・variation と関連 digest を一つの transaction で更新する。定義、lock、Score、SVG、記述は変更しない。断った単位と部分移行は報告に記録する。編集欄は共有coreのプラグイン呼出しを強調・診断し、有効な語の補完を出す。作品詳細には保存した提示の記録を出す。

DDL SpecとDDL engineの版はServerの`layer_versions.py`が名乗り、Androidは版の定数を持たない。

## 2026-09-25 カメラ撮影・観察記述・描画（09-30追記を優先）

モデル選択の一本化、観察記述から詩的な記述への書き換え、Photo Pickerの入口廃止は上記09-30の現行契約に従う。以下の独立した記述生成モデルの設定は過去の実装記録である。

下部「カメラ」はアプリ内カメラ（CameraX、背面カメラのプレビューとシャッター）を開き、撮影した写真を`cacheDir/camera/`のアプリ専用一時ファイルへ直接書く。標準カメラアプリの起動と確認画面は通らない。初回は`CAMERA`権限を求め、拒否された場合やCameraXを開始できない場合は、従来の標準カメラ（`ActivityResultContracts.TakePicture`）へ切り替える。Photo Pickerの入口と、元写真の保持・削除の契約は変えない。

写真から記述を作る「記述生成モデル」は、設定「その他」で選ぶ。既定は端末内の`local-litert-lm:gemma-4-e2b`で、有効な外部providerのモデルも選べる。値は`app_settings`の`camera_vision_model`に保存し、欠落・壊れた値と、サポート対象から外した端末内モデル（Gemma 4 E4B）は既定へ戻す。設定画面からは撮影中に変更できない（撮影画面の「モデル選択」からは変えられ、その撮影に使う）。端末内モデルでは写真は端末の外へ出ない。外部モデルを選んだ場合に限り、向き補正・長辺1280px・JPEG品質85で再エンコードした画像（元のEXIF・位置情報を含まない）を、そのproviderへ送る。Geminiは`inlineData`、OpenAI互換は`image_url`のdata URIで送り、元ファイル、URI、path、表示名は送らない。設定画面は外部モデルの選択中、送信先と送る内容を常に表示する。Gemini種別の画像要求は、Serverと同じく上の「Geminiのモデル別思考レベル」の最も低い段を使う（既定の思考は時間を倍以上にし、出力上限を使い切って空応答になることがあった）。記述プロンプトは`camera-description-v4`で、構図、主な対象とその単純な形・数、面積順の色と差し色、光・時刻・季節・天気、質感と繰り返しを3〜5文・180字程度で書かせる。端末内モデルは字数の指示を守らず時間が字数に比例して延びるため、日本語180字（英語450字）を超えた後の最後の文末で生成を止め、途中の文を残さない。

記述からの描画は、NVIDIA NIM・`vivid_material`・写生なしの固定経路を廃止し、撮影開始時の描画設定（描画モデル、色カタログ（自動を含む）、写生）を使う。設定はrun単位で固定し、再試行も同じ値を使う。撮影前に、記述生成モデルと描画モデルについて、端末内モデルは取得済みか、外部providerは有効でBase URLと必要なAPI keyがあるかを確かめ、不足時は撮影を始めない。端末内の記述生成モデルは、撮影画面を開いている間に読み込みを始める。新しい作品の`input_provenance.route`は`description_to_pipeline`、`vision_provider_id`は実際に使ったproviderである。旧値`local_description_to_nim`／`local_ddl_to_nim_stage2`／`ddl_to_pipeline_stage2`の作品は従来どおり表示する。

写真は常に記述を経て、通常どおり指示書を書く工程へ渡る。記述生成モデルにDDLを直接書かせる「DDL直接」モード（`camera-ddl-v2`）は廃止した。この指示文はStage 1の文法と語彙だけを渡し、構図の計画も文数の上限も持たなかったため、実機では外部の`gemini:gemma-4-31b-it`が「中心に緑のコンピュータの塗りの四角を1個置く。」を112回繰り返して出力上限で切れ（全121文中119文が「中心」、描画まで270秒）、端末内のE2Bも角括弧付きの崩れたDDLや語彙の羅列を出した。設定のモード選択は削除し、保存済みの`camera_vision_output_mode`は読まない（`ddl`を選んでいた端末も記述で描く）。headlessの`vision_mode`指定も削除した。

## 2026-09-25 現行の色カタログと保存作品

Androidの固定色カタログ13件はServerと同じID、色map、paletteを持つ。`moss_bark`の`white`は`#f2efe8`である。通常描画では固定選択または記述からの自動選択を解決し、履歴には解決済みIDと要求時の`catalog_mode`を保存する。旧履歴行の`catalog_mode`はnullを許し、欠落からautoか固定かを推定しない。既存のRoom schema 11は起動時に拒否・初期化せず、schema 12へ移行する。

保存作品の再描画では、作品自身の`render_color_map`を色の正本とし、描画時のカタログIDを維持する。廃止済みIDでも有効な保存色snapshotがあれば再描画できる。色snapshotのない旧作品でIDが現行一覧に無ければ、現在の`default`カタログで描画する。旧IDから現行IDへの別名解決は履歴の表示名だけに使い、描画IDや保存色を変更しない。対応先も廃止されたIDは、保存名または元のIDを表示する。

## 2026-09-25 現行の写生（方式A）

共有仕様§12.6.1に従い、写生は描画ごとに作者が選ぶ。既定は「なし」で、記述ごとに要否を決める自動modeは置かない。開始入力と記述からの再生成には`sketch`を渡し、`{"mode":"off"}`、作者が選ぶ`{"mode":"on"}`、作者が直した文または保存済み文を使う`{"mode":"supplied","text":"..."}`を区別する。suppliedでは写生providerを呼ばない。

`on`では描画モデルで、指示書を書く前に`generate_sketch`を任意effectとして実行し、prompt `inku.sketch-supplement-prompt.v1`への応答JSON `{"sketch":"..."}`から`sketch_generated`を作り、その文を下絵へ渡す。失敗時の再試行予算は`sketch_retry`を使い、Androidは Server と同じく Stage 1 の予算で書く（2026-11-28。前は書かず、`catalog_retry`に落ちていた）。写生を作者確認で止めず、provider失敗は`fallback`として記述だけで続行し、空の応答は`not_needed`として記述だけで続行する。snapshotの状態は`pending`、`supplemented`、`not_needed`、`fallback`、`supplied`を表す。保存時は`supplemented`または`supplied`の文を`sketch_text`へ保存し、`sketch_grain`はnullとする。`not_needed`と`fallback`はそれぞれ状態だけを保存し、写生記録がない場合は`off`である。`sketch_state`には`supplemented`と`not_needed`を含める。

通常のなし／あり選択はAndroidの描画設定に置き、既定をなしとする。作品からの「写生なし／ありで描き直す」は選択作品の子を系譜へ保存し、派生種別には既存の`sketch_grain_change`を使う。metadataは`from_sketch_state`と`to_sketch_mode`を記録する。旧`fine`／`coarse`は保存済み作品の表示と再描画時の選択判定にのみ使い、新しい写生の入力や保存には使わない。

この写生pipelineの描画結果は、Androidに同梱した`core/crates/inku-render/`を共有pipelineのJNI経由で実行して生成する。render engineの版は同梱coreが名乗る。

Gemini provider の生成要求は Gemini API の `models/{model}:generateContent` に送る。Serverと同じく`{model}`は設定した名前全体をpercent encodeしたもので、先頭の`models/`も残す（`models/models%2F...`）。外すのはモデル一覧の取得だけである。API key は `x-goog-api-key` で渡し（モデル一覧の取得も同じヘッダーで渡し、最後のページまで読む）、共有pipelineの構造化応答は native function declaration と `functionCall.args` を使う。モデル一覧の取得だけが成功しても、生成要求の到達確認とは扱わない。

共有pipelineのprovider要求は共有coreの`provider_wire.rs`が生成し、Androidは返された本文バイト列をそのまま送る。以下のtemperature・思考量・schema変換・出力予算もcoreが決める。Geminiではtemperatureを送らず、思考は上の「Geminiのモデル別思考レベル」に従い、`allowedFunctionNames`で応答関数を1つに固定し、core のresponse schemaをServerと同じGemini対応subsetへ変換する（`const`は1要素の`enum`へ、hole補完の`oneOf`は平坦化する。厳密な検証は共有Rustが行う）。OpenAI互換providerでは型を埋める（`generate_normalized_ddl`）、構図の読み（`read_composition`）、法則、配色、言葉で描くの読み・構図・書く・見比べをtemperature 0.3、他の要求を0.0とする。本文予算は、型を埋める・写生・カタログ選択・構図の読み・法則・配色が2048（`stage1_max_tokens`）、言葉で描くの読み・構図・書く・見比べと画像から書く・画像との見比べが8192、hole補完が2048とする。Geminiの思考を送る要求は上の規則で8192を足す。

Room DBのhistory用cursor windowは160 MiBとする（生成SVG32＋Score/snapshot32＋metadata/protocol64＋他field余裕32 MiB）。この枠を超える旧行を無制限に読む保証ではない。実行状態のBLOBはcursorへ全量を載せず、固定digestを指定した1 MiBのchunkで読み、全量のSHA-256を検証する。最新実行・実行metadata queryもBLOBを含めない。新しいhost stateはrenderedをJSON objectで保持して二重escapeを避け、旧文字列形式も読み戻せる。

## 2026-09-24 現行の下部操作・写真入力・作品一覧

下部の半透過操作エリアには「制作」「カメラ」「作品」「連作」を置く。カメラは画面切替ではなく撮影開始の操作であり、押すと写真入力元や既存内容の上書き確認を挟まず、端末のカメラへ進む。撮影を取り消した場合は、開始前の画面と制作内容に戻す。制作画面内の従来の写真入力元選択は、Photo Pickerを使う入口として残す。

作品一覧の右端には、現在位置が見え、タップとドラッグで移動できるスクロールバーを置く。Pixel 9の画面幅では作品の2列表示を維持する。制作ツールの操作には開閉方向を示す矢印を添え、読み上げでも開閉状態を伝える。

写真分析の取消時には実行中の処理とモデル準備を止め、端末内Visionモデルを解放する。次回の撮影時には必要に応じて再初期化する。別アプリの音楽再生を操作しない。

## 2026-09-24 現行の写真入力・進行表示・元写真保持

この節は、新しく撮影またはPhoto Pickerで選択する写真についての現行契約である。末尾に残す2026-08-26および2026-08-27の各実装記録のうち、「写真を保存しない」「photo persistenceを追加しない」という制限を、以下のアプリ内保持に置き換える。過去の実装・受入記録は履歴として維持する。

進行表示は実際の処理状態に追随する。写真の準備、端末内モデルの準備、写真内容の確認、構図の検討、色と形の組立て、描画の仕上げ、作品保存を区別し、その段階で行っていることを短い文で伝える。写真を用いる演出は表示専用のプレビューへ適用し、入力写真や保存写真を書き換えない。写真内容の確認中はプレビュー写真を揺らし、横帯ごとにずれた写真片、走査線、移動する光帯、断続的な信号ノイズを重ねる。仕上げ中は大きな幾何学図形を多彩な色で重ね、順に積み上がる様子を見せる。構図・色・輪郭などの演出は処理段階を表すものであり、未完成の描画結果とは扱わない。文字と元写真を読める明度を保ち、画面全体を急に点滅させない。架空の中間SVG、進捗率、残り時間、演出のための待ち時間を加えず、Direct DDLで行わない指示書を書く工程を表示しない。システムのアニメーション無効時は同じ段階を静止表示し、実際の保存完了後に作品を見せる。

撮影結果またはPhoto Pickerから受け取った写真のbytesを、そのままアプリ専用の`filesDir/original-photos/`へ保持する。元写真の保存には縮小・再圧縮・メタデータ除去を行わないため、元のEXIF等が含まれていればそのまま残る。端末内Visionには従来どおり向き補正、長辺1280px、JPEG品質85の正規化写真を渡し、保存する元写真と区別する。NIMへ渡すのは従来どおりテキストだけで、写真、URI、ローカルパス、EXIFをremote modelへ送らない。

元写真は成功したカメラ経路の作品に、履歴IDから導く不透明なファイル名で関連付ける。Roomの新列・スキーマ版・migrationは追加せず、写真bytesやローカルパスを既存の履歴metadataへ入れない。記述画面は関連する元写真を小さくプレビューし、後で作品を選び直しても参照できる。表示用の縮小・向き補正はプレビューだけへ適用する。既存作品への写真の補完は行わず、写真を持たない作品にはプレビューを出さない。

`cacheDir/camera/`の撮影・読取用一時ファイルと、保存前のアプリ専用一時コピーは別に管理する。取消・失敗・再試行の境界では必要な入力を保持または回収し、保存失敗で作品に結び付かない確定写真を残さない。保存済み作品を完全削除すると関連写真も削除する。Photo Pickerで選んだ元のファイルは変更・削除しない。

## 確定事項

- Kotlin + Jetpack Compose によるネイティブ Android 実装。
- Room を正式な DB レイヤーとする。
- SQLite ファイルはアプリサンドボックス内に保持する。
- シングルユーザーの独立アプリケーションパッケージとする。
- デフォルト provider はローカルモデル provider とする。
- Web 参照実装との互換性のため、外部 provider も維持する:
  OpenAI、Claude、Gemini、NVIDIA NIM、Ollama Cloud。
- Android の通常パイプラインは共有Rustのauthoring state machineを使う。
  モデルの送信が指示書を visible DDL として書き、compile がそれを typed meaning と Score、
  さらに SVG にする。描き方ごとの工程はこの一覧の後の表に置く。
  Stage遷移、有限語彙、parse／meaning、known-hole補完判断、Score compile／coerce／repairは共有Rustが決める。
- JSON Score、render metadata、履歴 import/export、色カタログ、canvas aspect、SVG profile、
  render hash は Web 実装と互換にする。
- production の Score -> SVG と演奏metadataは、serverとAndroidが同じ
  `core/crates/inku-render/` を使う。Androidはnative境界から1 requestで共有coreを呼び、
  Kotlinに別の正本engineを持たない。
- main preview、thumbnail、headless、DDL replayを含むproduction描画入口はRustが返すSVGとmetadataを使う。
  Compose CanvasはUI表示の補助になれても、別のengine versionやrender identityを生成しない。
- 保存済み作品のSVGは切替時に書き換えない。過去作品の表示は保存済みSVG、明示的なreplayは
  その時点の最新Rust engineで担保する。
- Kotlin hostはprovider transport、カメラ画像前処理と端末内Vision、Roomの原子保存、
  承認UIと表示を担当する。Provider actionごとのretry／timeout判断と次のStageは共有Rustが所有する。
- Gemma 4 E2B を端末内モデルとする（Gemma 4 E4B は 2026-09-26 にサポート対象から外した）。
- 初回起動時は、ライセンス同意後に選択されたローカルモデルをダウンロードする。
- 対象端末クラスは Pixel 9 以降とする。

| 描き方 | 通る工程（順） |
|---|---|
| 言葉で描く（既定） | ［写生（読み）。既定で通る］→［構図の読み・法則］→ 書く →［見比べ］→［配色］→ compile → 描画 |
| 型で描く | ［写生］→ 型を埋める → 構図の読み → 法則 → 配色 →（穴が残れば）補完 → compile → 描画 |
| 画像から描く（カメラ） | ［画像の色カタログ］→ 画像から書く → 画像との見比べ → compile → 描画 |

［］は札や設定で通るかが決まる工程。言葉で描くの見比べは、描画モデルが画像を読める時だけ通る。画像から描くの見比べは、書いた指示書を描けない時は飛ばす。記述から色カタログを自動で選ぶ時は、どの描き方も最初に色カタログを通る。プラグインの書き下し、中間フィルタ（旧 Stage 1.5）、lowerer はモデルを使わず compile の中で行う。端末内の LiteRT のモデルは型で描くだけを通り、構図の読み・法則・配色は通らない（`read: false`）。

識別子との対応：設定と保存した作品の `stage1_model`・`stage2_model` などの `stage1_*` の欄、headless の extras `stage1_model`・`stage2_model` は名を変えない。`stage1_*` は補完以外の送信の設定、`stage2_*` は補完の設定を言う。答えの上限は送信によって別に持つ（書く・見比べ・読みは画像の上限。上の出力枠の項を参照）。

## 現在の実装状態

Android ワークスペースには、namespace `app.inku.mobile` の build 可能な単体アプリがある。

2026-09-13時点でAndroid用Rust binding、Cargo/Gradle packaging、arm64 native library、
Rust authoring pipelineとraster presentationを導入済みである。以下は切替後の現行状態を記す。

実装済み:

- Kotlin、Jetpack Compose、Room、KSP を使う Gradle Android project。
- `MainActivity` と `InkuApplication`。
- アプリサンドボックス内の Room DB `inku.sqlite`。
- Room entity / DAO:
  - history items
  - app settings
  - model assets
  - provider settings
  - color catalogs
  - plugin settings
  - export templates
- 描画、バッチ実行、デモ実行、履歴選択、ローカル設定、モデル取得状態を扱う Repository / ViewModel 層。
- Gemma 4 E2B のローカルモデルカタログと取得状態管理:
  - 公式 LiteRT-LM Hugging Face `.litertlm` URL
  - SHA256 metadata
  - Room に保存するライセンス同意状態
  - アプリサンドボックス内への再開可能な `.part` download
  - progress bytes、total bytes、ready、failed、cancelled、interrupted、verifying states
  - 最終モデルファイル化前の SHA256 検証
  - 検証済みの完全な `.part` file からの復旧
  - 中断された in-progress download の `.part` file からの再開
  - HTTP 206再開時の`Content-Range` startと保持済み`.part` byte数の一致検証
  - response終了時の実download byte数と宣言済みtotal byte数の完全一致検証
  - 空き容量予約では同一downloadの保持済み`.part`だけを控除し、512 MiBの安全余白を維持
  - download cancel中はjob ownershipを解放せず、cancel cleanup完了前の再downloadを拒否
  - app sandbox final storageとnative model loadをcanonical `files/models/`配下に限定
- 共有Rust authoring pipelineへのstandalone host接続:
  - 記述と直接DDL、batch／demo、推敲、カメラ出力を同じversion付きsnapshotへ送る
  - provider actionはKotlin hostが一回だけtransportし、継続判断は共有Rustへ返す
  - visible DDLとauthority revisionをRoomへ原子保存し、known-hole patchは作者承認後だけ確定する
  - raw Score、render metadata、opaque execution、当該履歴revisionのcontextを保持する
  - 保存済み作品からの記述描画を最初の作品保存前に停止しても、画面の表示選択とは別にその保存済み親を保持する。停止・描き直しを繰り返しても同じ親へ系譜をつなぎ、親なしなら新しい根とする。停止した未保存の描画は親にしない。
  - 最初の作品保存（途中の安全な演奏の保存も含む）の成功で親の保持を終了する。保存作品の採用、新規制作、系譜の明示的な切断、ほかの描画操作でも古い保持を残さない。
- `AndroidRenderHost`が、coerce済みScore、解決済みcanvas／色map、catalog、profile、seed、`wild`を
  1個のcanonical JSON requestへまとめ、`NativeRenderBridge`から共有Rust描画engine（Serverと同じ`inku-render`。版はbindingが名乗る）を呼ぶ。
- `inku-svg-raster`は`core/Cargo.toml`で固定した`resvg`（0.50.0、`core/vendor/resvg/`に同梱）を使い、保存済み／現行SVGを明示的な
  premultiplied RGBA8、width、height、strideへ変換する。Android側はNDKのRGBA_8888 Bitmapへstrideに従って直接コピーする。
  同梱版の`feTurbulence`はRGBAに共通する座標・補間の計算をまとめ、4色の勾配を連続した領域に置く。
  乱数・色ごとの演算順・丸め・出力解像度は維持する。差分と更新手順は`core/vendor/resvg/INKU_PATCHES.md`に記す。
- main previewとrefinement previewは`AndroidDisplayRenderer`（共有Skia）を使い、履歴thumbnailとPNG exportは`RustArtworkRasterizer`を使う。
  display cache keyはSVG内容のhash、API版、寸法、回転、窓を含み、通常recompositionで再描画しない。
- Rust render/raster native処理はbackground dispatcherで実行する。Skia表示の対応外だけ既存resvgへ戻す。
- Androidの通常描画は共有Rustが返すvisible DDL、typed meaning、Score、診断を使用し、
  Kotlin hostがprovider transport、SVG演奏要求、render hash生成、Room履歴保存とUI副作用を実行する。
- Web/server 比較用 headless render execution:
  - exported `HeadlessRenderActivity`
  - adb から起動可能な run ID と prompt/model/catalog/canvas extras
  - app sandbox artifacts under `files/headless/<run_id>/`
  - `result.json`、`normalized.ddl`、`score.json`、`output.svg` の抽出
  - `INPUT_MODE=ddl` で指示書を書く工程を通さず、入力済み正規化DDLを共有coreへ直接流せる（穴が残れば補完、compile、描画）。
    LLM 出力の揺れを切り離し、DDL -> Score -> SVG の server 差分確認に使う。
  - server CLI も `inku-cli paint --input-mode ddl` を持ち、`/api/compose` 経由で
    DDL -> Score -> SVG を実行する。`--save-history` 指定時は `/api/history` へ保存する。
  - `inku-cli` 相当の local comparison runner として `android/scripts/headless_render_compare.sh`
  - 複数 prompt を連続比較し、retry と aggregate summary を作る
    `android/scripts/headless_batch_compare.sh`
  - `COMPARE_WEB=1` のとき、server-side generation は `inku-cli paint` で実行する。
    比較経路で `/api/paint` を直接叩いてはならない。
  - `android/scripts/headless_render_compare.sh` は server-side CLI 描画結果を後から通常履歴で参照できるよう、
    `CLI_SAVE_HISTORY=true` をデフォルトとし、`inku-cli paint --save-history` を付与する。
    `summary.json` と batch aggregate summary には server-side `history_id` を含める。
- LiteRT-LM は共有pipelineのmodel effectを実行するデフォルトlocal providerとして接続済み。
  provider は Room から選択済み Gemma 4 E2B `.litertlm` path を読み、
  model state が `ready` であることを確認し、cached LiteRT-LM `Engine` を初期化し、
  coreが作ったbounded promptを `Conversation` に一度送って返却 `Message` をtext化する。
  Timeout、再試行、別actionの要否は共有Rustが決定し、Kotlin providerは独自fallbackへ分岐しない。
- 指示書を書くための有限語彙と出典、catalog選択、visible normalized DDL schemaは共有Rustが構成する。
- DDL parse、typed meaning／中間フィルタ、known-hole検出とpatch制約（補完）、Score compile、
  coerce／repair、診断と資源policyは共有Rustを正本とする。
- 旧Kotlin Stage 1／1.5／2、Score coerce／repair、deterministic fallbackの実装は2026-09-14（`03bbd686`）に撤去し、
  比較用にも残していない。
- Kotlinはprovider／camera、Room／history、承認と表示のhost副作用を所有し、
  描画geometry／material／surface／stroke／SVG serializerは共有Rustだけが所有する。
- Dark Compose UI は、Pixel 9 で記述から制作へ進み、保存作品を結果から見直せる構成とする:
  - 下部 navigation は「制作」「作品」「連作」の3つの実画面とし、記号文字ではなく線画アイコンを使う。共通headerから設定へ進める
  - 新規制作は記述欄を最初に表示し、空の作品canvasを先行表示しない。記述欄のカメラ操作から撮影またはPhoto Pickerへ進む。モデル、色カタログ、canvasは記述欄の下に小さいボタンで常に表示し（2026-09-30、それまでは要約行から展開）、その下に写生を置く。指示書（DDL）は折りたたんで表示する
  - 「制作ツール」menuから記述、バッチ、デモへ進む。保存済み作品の「新規制作」は独立した操作とする
  - 保存済み作品は作品画像と元の記述を先に表示する。「この作品を推敲」から既存編集欄を開き、「新規制作」から記述をリセットする。指示書（DDL）は独立して展開でき、閲覧だけではrevisionを作らない
  - 作品一覧は画面幅に応じた2列以上のthumbnail gridとし、Pixel 9では2列で作品名を複数行表示する
  - チャコールと紙色を基調とし、角丸と線画iconを抑制して作品画像の視認性を保つ
  - 設定の表示項目で文字サイズを100%、115%、130%、150%から選ぶ。選択はRoomへ保存し、端末の文字倍率に加えてCompose文字を拡大する
- saved-work result はcanvas全画面表示、JSON / Prompt表示、作品情報sheet、系譜への移動を保持する。従来のcanvas下thumbnail stripは表示しない。
- 作品画面の選択 item に対する Star／解除、soft trash、Android `FileProvider` 経由のJSON共有。
- 保存済み作品の生成情報sheetは、写生、モデルと言語、seedと記録済みの変奏（旧）、色カタログと色map、
  canvas、render hash / engine、作成日時、処理時間を読み取り専用で表示する。
- DDLはWebと同じく「指示書」と呼ぶ（「解釈」は記述を指示書へ読み解く行為だけを指し、工程の名でもDDLの名でもない、2026-09-28）。制作の指示書の見出し、作品を見ているときに「指示書を見る」で開いた指示書、推敲の候補のDDLの見出しを、Webの`ddlLabelIn`と同じ「指示書（日本語DDL）」「指示書（英語DDL）」とし、長押しでWebと同じ説明を出す（押せそうに見える小札にはしない）。保存した作品のDDLのままならその作品の`instruction_lang_resolved`、編集したDDLはServerの`auto`と同じ規則（仮名・漢字が1字でもあれば日本語）で決める。
- 系譜cardは保存済みDDLの編集とStar／解除を持ち、focus外cardの操作でも現在focusを変えない。
- 起動時、最新選択履歴 item を prompt、DDL、catalog、canvas settings へ復元する。
- Pixel 9 status bar / navigation bar safe-area handling。

未実装:

- background continuation、notification progress、metered-network policy、low-storage recovery を含む production-polished model download UX。
- import/export、plugin management、advanced settings、user-management equivalents、admin/server-only web features の full web feature parity。
- Web-compatible JSON export からの import。

## 実機検証状態

最新の検証済み device class:

- Device: Pixel 9 connected by USB。
- APK: debug build from `android/app/build/outputs/apk/debug/app-debug.apk`。

実機確認済み:

- 同梱`arm64-v8a` JNIを通したcanonical Engine 41の5ケースがserver corpusのSVG byteと一致する。
- current 3ケースとhistorical Engine 21の1ケースが64 px targetのraw pixel、寸法、stride、SHA-256で一致する。
- native identityはdefault engine `41`、renderer reference `11`、core / raster API `0.1.0`を返す。
- App installs and launches。
- launch 後 process は running のまま維持される。
- Draw action が新しい Room history item を作る。
- Batch-generated / single-draw history entries が `inku.sqlite` に永続化される。
- Latest checked history count: `4`。
- Latest checked render hash short: `6D8E`。
- Stored JSON Score と render metadata は JSON render tab から確認できる。
- Main preview と history thumbnails は保存済みcanonical SVGを共有Rust rasterizerでpixel化する。
- Star state update は Room に永続化され、選択中 history UI に反映される。
- JSON share export は app cache に `inku-<render_hash_short>.json` を書き、
  `FileProvider` 経由で Android share sheet を開く。
- Gemma 4 E2B/E4B model records は launch 時に Room へ seed される。
- Gemma 4 E2B license acceptance は `ready_to_download` として永続化される。
- 確認した logcat window では fatal Android runtime crash は観測されなかった。
- Headless Android render は Compose UI を開かずに完了した。
  確認 run は Stage 1 / Stage 2 に NVIDIA Gemma 4 31B を使い、
  artifacts を `/tmp/inku-headless/codex-headless-test3/` に出力し、
  render hash short `8097` を報告した。
- VPN 経由で local reference server の frontend port への web access を確認した。
  backend API port への direct CLI access はこの検証では応答待ちになったため、
  比較には frontend base URL 経由の `inku-cli` を使った。
- 最新の Android-vs-server comparison:
  - input: `青い背景に白い横線を三本引く`
  - Android device: Pixel 9 over USB
  - Stage 1: `nvidia:google/gemma-4-31b-it`
  - Stage 2: `nvidia:google/gemma-4-31b-it`
  - color catalog: `ink_porcelain`
  - canvas aspect: `square`
  - comparison runner: `android/scripts/headless_render_compare.sh`
  - server generation: VPN-reachable frontend URL に対する `inku-cli paint`
  - artifacts: `/tmp/inku-headless/codex-cli-compare-vpn2/`
- 比較は完了したが parity は未達:
  - Android render hash short: `8097`
  - server/inku-cli render hash short: `77FE`
  - `same_render_hash`: `false`
  - `same_ddl`: `false`
- その run で観測した parity gap:
  - Android normalized DDL は末尾 clause を重複した:
    `黒い細い斜め線を右上がりに三本並べる。細かく震える。`
  - server/inku-cli normalized DDL にはその duplicate clause がない。
  - Android Score は 3 instructions。
  - server/inku-cli Score は 4 instructions。`color_cycle` repair と white ellipse composition anchor を含む。
  - Android render metadata は `render_engine_version: 1`、server は `render_engine_version: 2`。
- 32文字の日本の四季テーマ指示を5件生成し、Android headless CLI 相当経路と
  server `inku-cli paint` の描画結果を比較した。
  - batch id: `season32-compare-003`
  - artifacts: `/tmp/inku-headless/season32-compare-003/`
  - prompt count: `5`
  - success count: `5`
  - error count: `0`
  - same render hash count: `0`
  - same DDL count: `1`
  - 入力は全て32文字で確認済み:
    - `春の雨に濡れた桜の影を白い余白へ淡く静かに散らす細い銀の線たちよ`
    - `夏の夜に光る海風を青い円と赤い点で遠く揺らす透明な波音として置く`
    - `秋の夕暮れに舞う落葉を金の線と黒い余白で斜めに重ねる細い影二本を`
    - `冬の朝に凍る池の息を白い弧と灰の点で静かに結ぶ細い影青く遠く残す`
    - `梅雨明けの雲間に虹の欠片を緑の弧と青い粒で軽く浮かべるそっと置く`
  - hash short comparison:
    - `season32-001`: Android `18E1`, server `FDCE`, DDL mismatch
    - `season32-002`: Android `5BF6`, server `CAA0`, DDL mismatch
    - `season32-003`: Android `588C`, server `E2BC`, DDL mismatch
    - `season32-004`: Android `2033`, server `2357`, DDL mismatch
    - `season32-005`: Android `E590`, server `5D2D`, DDL match
  - `season32-001` は自然言語からの数値抽出が Android と server で大きく異なった。
  - `season32-002` は DDL の意味は近いが、Android 側に `細筆` / `鉛筆` の material detail が追加された。
  - `season32-003` は Android 側で `二本数を二本並べる` という不自然な重複表現が出た。
  - `season32-004` は背景色、配置、個数、追加線の有無まで異なり、Stage 1/1.5 parity gap が大きい。
  - `season32-005` は DDL が一致したが render hash は不一致であり、renderer / metadata / SVG generation parity が未達である。

最新の local verification screenshot:

```text
/tmp/inku-android-workbench.png
```

## Data Source of Truth

Room database を local history / settings の source of truth とする。
Generated SVG、JSON export files、PNG files は derived artifacts とする。

重い user-visible export は Android Storage Access Framework を使う。
Internal model files と app-owned artifacts は app sandbox に置く。

## Compatibility Boundary

Android app は multi-user authentication を持たない。
Web user-scoped records は、1つの implicit local user に対応する。
User-management / admin-only features は、Android single-user equivalent として意味がある場合のみ local settings として表現する。
login や role handling は追加しない。

Server-only web features は、clear local single-user equivalent がない限り Android runtime から外す。

## Web/Server Master Policy

Android 版のUI、host orchestration、保存の参照実装は `web/` と `server/` である。
pipelineの意味は共有Rust（`core/crates/inku-pipeline/`・`inku-ddl`・`inku-score`・`inku-render`）が正本で、
指示書を書くための語彙とprompt、中間フィルタ、known-holeの補完、Scoreのcompile、coerce／repair、診断と資源policy、
SVGと演奏metadataをServerとAndroidが同じcoreから使う。Kotlinはhostの責務だけを持ち、coreの規則を写さない。
coreにある規則（記述の札など）は、Kotlinに写さずJNIで呼ぶ。

今後 web/server 側を更新するときは、Android 側の追従可否を同じ変更単位で確認する。
hostの責務の対応は次のとおり。

| 責務 | Server／Web | Android |
| --- | --- | --- |
| 実行の駆動・effectの実行・snapshot保存 | `pipeline_api.py`／`pipeline_candidate.py`／`pipeline_product.py` | `SharedPipelineHost.kt`／`AndroidWorkPipeline.kt`／`RoomSharedPipelineStore.kt` |
| coreへ渡す設定と入力 | `pipeline_product.py`（`prepare`）／`pipeline_settings.py`／`pipeline_defaults.py` | `AndroidWorkPipeline.kt`（`prepare`）／`SharedPipelineConfigBuilder.kt` |
| provider transport | `pipeline_provider.py`／共有coreの`provider_wire.rs`／`chatgpt_provider.py` | `RoutingModelProvider.kt`と各provider／`SingleAttemptModelEffectProvider.kt` |
| 描画 | `render_engines/default/adapter.py` | `AndroidRenderHost` → `NativeRenderBridge`（旧9:5形式）、共有pipelineの`Render`と`renderSaved` |
| 画像化 | `shared/src/inku_analysis/rasterizer.py` | `RustArtworkRasterizer`（`inku-svg-raster`） |
| `rh3`／`dh1`／seed正規化／正準JSON | `inku-pipeline::identity`（Serverもbinding経由） | `AndroidWorkPipeline`／`CoreIdentityJson` → `NativePipelineBridge` → 共有core |
| 指示言語の正規化・判定 | `inku-ddl`（Serverもbinding経由） | `InstructionLanguages` → `NativePipelineBridge` → 共有core |
| 履歴保存 | `pipeline_product.py`（`save_result`）／`api_core/rendering.py` | `InkuRepository.kt::saveResult`／Room entities |
| 記述の固定 | `persistence/description_lock.py` | `data/lineage/DescriptionLock.kt` |
| headless | `inku-cli paint --save-history` | `HeadlessRenderActivity.kt` |

Serverのpipeline・保存を変えるときは、対応する行を同じ変更単位で確かめる。
Android 固有の UI / Room / LiteRT-LM / provider routing は native implementation としてよいが、
生成される DDL、Score、SVG、render metadata、history persistence の user-visible behavior は
web/server との parity を優先する。

Saijiki parity は生成で担保する。Android UI の word groups は手で写さず、
`server/scripts/gen_saijiki_kt.py` が `saijiki.py` から焼く `SaijikiGenerated.kt`（日英各 10 分類 73 語）
を画面が読む。鮮度は `server/tests/test_saijiki_kt_is_current.py` が見る。指示書を書くための語彙とScoreのcoerce／repairは
共有Rustが行い、Androidは歳時記の補完を独自に持たない。

## Web Component Porting Matrix

`web/src/lib/components/` 配下の全 Web component を Android port の検討対象とする。
Android 実装は mobile-native layout を使ってよいが、button action、state transition、persistence target は、
local single-user equivalent と明記されたものを除き、Web component と一致させる。

| Web component | Android status |
| --- | --- |
| `AppRail.svelte` | top header と bottom navigation に対応。Settings と app state entry point は可視のまま維持する。 |
| `AuthPanel.svelte` | local single-user equivalent。Login UI は出さず、local user は admin-equivalent settings access を持つ。 |
| `ProfileModal.svelte` | local single-user equivalent。Account/password editing は意図的に表示しない。 |
| `InputPanel.svelte` | Compose mode tabs、prompt input、canvas/catalog/model buttons、clear/draw action、batch/demo panels に移植。 |
| `PaintButton.svelte` | primary draw buttons に移植。 |
| `StopButton.svelte` | cancellable jobs backed active draw/batch/demo stop action に移植。 |
| `BatchPanel.svelte` | local batch text execution、progress message、selected latest result、Room history save として移植。 |
| `DemoPanel.svelte` | one-shot local demo generation として移植。Interval loop parity 用 persisted local settings は予定。 |
| `CanvasAspectPlugin.svelte` | Canvas settings panel と plugin enable flag の Room settings 永続化として移植。 |
| `ColorCatalogModal.svelte` | cancel/confirm semantics を持つ color catalog selection panel として移植。 |
| `DdlEditor.svelte` / `DdlEditPanel.svelte` | inline DDL editor、editor dialog、auto-repair toggle、DDLからの描き直し、stop action として移植。 |
| `SaijikiInline.svelte` | 同じ word groups を使う inline Saijiki panel として移植。 |
| `SaijikiDrawer.svelte` | Android では inline Saijiki panel が mobile equivalent。drawer layout は使わない。 |
| `CanvasPanel.svelte` | artwork/prompt/score tabs、star、hash copy、render metadata、zoom/pan controls、SVG share、PNG share として移植。 |
| `OutputTabsContent.svelte` | saved Room history item からの prompt / JSON views として移植。 |
| `HistoryStrip.svelte` | キャンバス直下のthumbnail stripとして移植したが、表示しなくなったため2026-09-26に削除した。作品は作品画面のgrid・系譜・全画面の送りで選ぶ。 |
| `HistoryManager.svelte` | thumbnails/list modes、search、starred filter、selection、trash、restore、permanent delete として移植。 |
| `HistoryThumbnail.svelte` | history tiles / list rows の `ArtworkPreview` 経由で移植。 |
| `ConfirmDialog.svelte` | DDL overwrite と destructive history operations に移植。Non-history destructive settings confirmations は parity test backlog。 |
| `SettingsModal.svelte` | model connection settings、plugin setting、DB status、export templates、misc settings に移植（model selection は制作画面のダイアログ）。Server-only logs/output-save は local-only equivalents として表現。 |
| `IncuMascot.svelte` / `YuragiMascot.svelte` | MascotWidget および IncuMascotView / YuragiMascotView として 5x5 ピクセルグリッドとアニメーションを純 Kotlin / Compose Canvas へ移植。 |

## 実装順序

完了または概ね実装済み:

1. Project skeleton、Room schema、compatibility data models。
2. Local settings、model download state placeholders、provider abstraction。
3. engine `35`までのKotlin renderer portをretireし、共有Rust Engine 41とRust raster presentationへ切替。
4. Deterministic fallback を含む Stage 1 / Stage 1.5 / Stage 2 pipeline shape。
5. Single drawing、batch、demo、history、settings shell、render previews、prompt view、JSON view の Compose UI。

次の残作業:

1. Pixel 9 上で、downloaded Gemma 4 E2B/E4B `.litertlm` model files を使った LiteRT-LM inference を end-to-end verify し、
   provider failure を silent fallback ではなく UI/log surface に出す。
2. foreground service または WorkManager、notifications、metered-network policy、user-visible storage recovery で model download UX を harden する。
3. JSON Score parserをfull web surfaceまで拡張する。描画アルゴリズムはKotlinへ拡張しない。
4. 現在の single-item share export から、Android Storage Access Framework を使う full history import/export flows へ export compatibility を拡張する。
5. Non-history settings operation の destructive confirmation を完了し、Android UI state transition の automated parity coverage を追加する。

## 2026-05-07 Server Parity 修正記録

同一 DDL から描画した server CLI / Android CLI の比較で、DDL 正規化までは概ね一致していた一方、JSON Score と SVG 描画結果に差が残っていた。
調査の結果、主因は Android 側に残っていた server と異なる Stage 2 入力、Score tool schema、coerce chain、renderer seed/hash、独自補助レイヤーだった。

今回の修正で、Android のハードウェア非依存ロジックは原則として server 実装を master とし、以下を server source に合わせた。

- Stage 2 user message は `server/src/inku_server/composer.py` の `_build_user_message()` と同じ形式にする。
  `originalText` と DDL が同一の DDL 入力では、余計な `[原文]` block を付けず DDL のみを送る。
- Stage 2 tool schema は Android 独自の簡略 schema を廃止し、server の `_score_tool_schema()` から生成した `ServerScoreSchemaJson` を使用する。
- Stage 2 後の Score 補正は `server/src/inku_server/coerce.py` の `coerce_score()` の段階構成に合わせる。
  `material_hint`、`variation_hint`、DDL coverage、color delivery、shape delivery、complex motif、composition diversity、structural duplicate、context energy、presence auxiliary、density governor、motion energy、density budget を通常フローへ接続する。
- `material_hint` / `variation_hint` は server の `_with_material_hint()` / `_with_variation_hint()` と同じ marker と default variation を使う。
- server にない Android 独自補修として入っていた、`震える` を motion context として扱う追加条件と、membrane haze 補助レイヤー自動追加は削除する。
- renderer の arrangement 展開、scatter / path / clustered 配置、`preserve_space` margin、density radius、cluster axis / bend / jitter は `server/src/inku_server/renderer.py` に合わせる。
- renderer seed は `Instruction.model_dump_json()` 相当の field order と default/null 表現から作り、line variation の seed も同じ seed source を使う。
- variation / material jitter の signed hash は server の `_hash_to_unit()` と同じ SHA-256 + little-endian signed 64-bit 由来にする。

検証:

- `gradle :app:compileDebugKotlin` 成功。
- `gradle :app:assembleDebug` 成功。
- Pixel 9 へ debug APK を再インストールして headless DDL render comparison を実行。
- 最終確認 run: `/tmp/inku-headless/history-ddl5-after-final-parity-fix-20260507/history-ddl5-final-002`
  - `same_ddl: true`
  - `same_render_hash: false`
  - 残差は主に LLM Stage 2 出力揺れによる `variation.dimensions` と `arrangement.density` の差として確認した。

今後の比較で同一 Score からの描画差が出た場合は、renderer の Kotlin 実装差分として扱う。
Score 自体が異なる場合は、Stage 2 model response、tool schema、coerce chain の順に server source と照合する。

## 2026-05-07 Renderer Parity 追加修正記録

同一 Score を入力にした server CLI / Android headless renderer の PNG 比較で、DDL 正規化や Score 生成を介さない純 renderer 差分を切り分けた。
この比較では server 側の `inku-cli render-score` と Android 側の `HeadlessRenderActivity input_mode=score` を使用し、過去履歴から選んだ 5 件の Score を同一入力として描画した。

調査の結果、差分は SVG 文字列ハッシュの不一致ではなく、実際の PNG 上でも確認できる rendering behavior の差だった。
Android 側のハードウェアに依存しない描画処理は server 実装を master とし、以下を `server/src/inku_server/renderer.py` / `server/src/inku_server/color_catalogs.py` に合わせて修正した。

- renderer hash / noise:
  - `hash01` は server の `struct.unpack("<I", digest[:4]) / 0xFFFFFFFF` と同じ little-endian unsigned 32-bit にする。
  - signed hash は server の `struct.unpack("<q", digest[:8]) / 2**63` と同じ little-endian signed 64-bit にする。
  - smooth noise は `hash01 * 2 - 1` ではなく server の `_hash_to_unit()` 相当を使う。
- color catalog / color resolution:
  - render 用 color map は基本 6 色だけでなく `palette:<name>` entries も含める。
  - `color_hint` と palette label / hue hint から最終色を再解決する `_resolve_color()` 相当を Android に移植する。
  - `material inferred from DDL: ...` などの hint 文字列に含まれる token も、現行 server と同じ scoring rule で扱う。
- color cycle:
  - `arrangement.color_cycle` 展開時は server の `_apply_color_cycle()` と同じく、色選択に関係する hint を落とし、描画効果に関わる hint だけを残す。
  - `count == 1` の arrangement でも color cycle を適用する。
- arrangement effect hint:
  - `_shift()` 相当のタイミングで `density=<value>`、`fade=<value>`、`preserve_space` を `color_hint` に追記し、透明度制御に反映する。
- coordinate conversion:
  - server の `_px()` は 0..1 clamp を行わず、キャンバス外へ伸びた geometry は clip-path に任せる。
  - Android でも `px()` の clamp を削除し、配置展開後の line / shape が server と同じ座標で描かれるようにする。
- blur / texture:
  - `quality=pink` の blur は stroke attrs へ直接入れず、server と同じく描画 element/group に後段で filter として適用する。
  - material texture filter と blur filter の責務を分ける。
- SVG stroke defaults:
  - server が明示していない `stroke-linejoin="round"` の Android 常時付与を削除する。

検証:

- `gradle :app:compileDebugKotlin` 成功。
- `gradle :app:assembleDebug` 成功。
- Pixel 9 へ debug APK を再インストールして、同一 Score 5 件の server / Android PNG 比較を再実行。
- 最終確認 run: `/tmp/inku-headless/score-render-server-vs-android-after-linejoin-fix-20260507`

最終 PNG 差分:

| run | mean absolute difference | RMS difference | note |
| --- | ---: | ---: | --- |
| score-render-001 | 0.0% | 0.0% | PNG 上は一致。 |
| score-render-002 | 0.0487% | 0.9241% | 極小差分が残る。 |
| score-render-003 | 0.0033% | 0.0965% | 実質一致に近い。 |
| score-render-004 | 0.1387% | 1.4994% | 残差最大。次回は material / filter rasterization と shape outline を優先確認する。 |
| score-render-005 | 0.0137% | 0.2947% | 実質一致に近い。 |

関連 commit:

- `0999489 fix: align android renderer hashes with server`
- `0a61e66 fix: align android renderer style with server`
- `3871dd5 fix: match server stroke join defaults`

今後の renderer parity 作業では、まず同一 Score 入力で PNG 差分を確認し、Score が同一でない場合のみ Stage 2 / coerce chain 側へ戻る。
同一 Score で残る差分は、SVG element 属性、filter 注入位置、material outline、SVG rasterizer 差の順に server source と比較する。

## Local Commit Record

- `f34852b feat: add android headless render comparison`
  - Android headless render entry point と adb-driven comparison script を追加。
  - OpenAI-compatible provider routing、encrypted local provider API key storage、
    web-compatible Stage 1 / Stage 1.5 / Stage 2 prompt and tool support を追加。
  - Web DDL expander port の Android-side tests を追加。
  - Pixel 9 UI、model/provider selection、batch/history/settings flows、renderer support を Android parity checkpoint として更新。
  - `gradle :app:compileDebugKotlin` と `bash -n android/scripts/headless_render_compare.sh` で確認。

この commit は local-only artifacts、具体的な device IDs、local server addresses、downloaded models、API keys を意図的に含めない。
無関係な `manual/` files は untracked のまま残した。

## Build And Deployment Notes

repository workspace からの既知の debug build command:

```sh
cd android
GRADLE_USER_HOME=/tmp/inku-gradle-home JAVA_HOME=/Applications/Android\ Studio.app/Contents/jbr/Contents/Home gradle :app:assembleDebug
```

USB deployment commands は local environment の target device serial を使う。
具体的な local device ID を commit してはならない。

```sh
adb -s "$ANDROID_SERIAL" install -r android/app/build/outputs/apk/debug/app-debug.apk
adb -s "$ANDROID_SERIAL" shell am force-stop app.inku.mobile
adb -s "$ANDROID_SERIAL" shell am start -n app.inku.mobile/.MainActivity
```

Room は WAL を使う。接続中 debug device から database を確認するときは、
main database と WAL files をまとめて pull する。

```sh
adb -s "$ANDROID_SERIAL" exec-out run-as app.inku.mobile cat databases/inku.sqlite > /tmp/inku-android.sqlite
adb -s "$ANDROID_SERIAL" exec-out run-as app.inku.mobile cat databases/inku.sqlite-wal > /tmp/inku-android.sqlite-wal
adb -s "$ANDROID_SERIAL" exec-out run-as app.inku.mobile cat databases/inku.sqlite-shm > /tmp/inku-android.sqlite-shm
```

## 2026-05-07 Pixel 9 UI / Canvas 操作更新

Claude Design DDL4 の S1 Compose（記述）案を参考に、Android 版の描画タブ UI を更新した。
ただし、モバイル UI 方針として横スクロールは使用禁止とし、すべての選択肢・チップ・メニューは折り返し表示または縦方向の配置で構成する。

今回の更新での UI 要件:

- 描画タブの主表示は S1 Compose（記述）を優先し、キャンバス、条件チップ、指示入力、正規化 DDL の順に自然に確認できる構成にする。
- 画像プレビュー上にボタンやメニューを重ねない。
  - star / render hash / zoom 操作は画像の上側へ配置する。
  - 描画 / Prompt / JSON / SVG / PNG の操作は画像の下側へ配置する。
  - SVG / PNG の展開メニューも画像上へ被せず、画像下のインライン選択肢として表示する。
- 画像本体のタップは no action とする。
- 画像本体のジェスチャは、ピンチイン / ピンチアウトによる zoom と、zoom 時の pan のみに使う。
- 既存のタブ、設定、履歴、歳時記、モデル選択、色カタログ選択などのボタンは、見た目だけでなく必ず遷移先または実処理へ接続する。
- 日本語 IME 表示時に入力欄が隠れないよう、入力欄は bring-into-view / IME padding 前提の実装を維持する。

SVG / PNG 共有の挙動:

- SVG / PNG / JSON の共有は、重いファイル生成処理を main thread で実行しない。
- PNG 生成は SVG rasterize と PNG encode を background dispatcher で実行し、完了後に Android share sheet を開く。
- SVG は server / web 版と同じ利用意図を持つ profile 選択を提供する。
  - 表示用 SVG
  - 編集用 SVG
  - 汎用 SVG
- PNG は server / web 版の保存テンプレートに合わせ、少なくとも以下の Y 軸サイズを提供する。
  - 1080px
  - 2160px
  - 4320px
- Android 版ではブラウザ download ではなく Android の share sheet を使うが、ユーザー操作上は Web 版の SVG / PNG メニューと同じ役割を持つ。

実機確認:

- `gradle :app:compileDebugKotlin` 成功。
- `gradle :app:assembleDebug` 成功。
- Pixel 9 へ debug APK を install し、起動を確認。
- スクリーンショットで、画像上に操作ボタンやメニューが重なっていないことを確認。
- PNG 1080px export を実行し、Android share sheet が表示されることを確認。
- PNG export 実行後の logcat で `FATAL EXCEPTION`、`ANR in`、`Input dispatching timed out` が出ていないことを確認。

## 2026-05-07 Android 履歴画面の明示的な server/web 差分

Android 版は Pixel 9 以上を想定したシングルユーザー用ネイティブアプリであり、server/web 版を開発上の master としながらも、モバイル操作で不要または重い管理導線は明示的に削除する。

今回、履歴画面について以下を server/web 版からの明示的な差分として定義する。

- ごみ箱機能は Android UI では提供しない。
  - 履歴画面に Trash / ごみ箱の表示切替を置かない。
  - 履歴を Trash へ移動するボタンを置かない。
  - Trash からの復元ボタンを置かない。
  - 履歴の完全削除ボタンを置かない。
  - ごみ箱操作の確認ダイアログを出さない。
- 履歴画面のリスト表示は Android UI では提供しない。
  - 履歴表示は S4 History（履歴）に寄せた 3 列サムネイルグリッドを標準かつ唯一の表示形式とする。
  - サムネイル / リストの表示切替ボタンを置かない。
- ごみ箱削除を前提にした一括選択操作は Android UI では提供しない。
  - 全選択ボタンを置かない。
  - 各履歴カードのチェックボックス表示を置かない。
- 履歴画面に残す操作は、検索、星付きフィルタ、履歴選択、選択中履歴の Star / Star 解除、JSON 共有に限定する。

この削除は未実装ではなく、Android 版のモバイル UI とシングルユーザー前提に基づく意図的な仕様差分である。

## 2026-05-07 LiteRT-LM MTP と Gemma 4 再取得導線

この節のMTP有効化は当時の記録である。2026-10-04以降のEngine設定は上のI-713節に従い、speculative decodingを無効にする。

Android 版の LiteRT-LM は GPU backend を必須とし、CPU fallback は行わない。
Gemma 4 E2B / E4B のローカル実行では、LiteRT-LM の speculative decoding / Multi-Token Prediction (MTP) を有効化する。

実装要件:

- LiteRT-LM Engine 初期化前に `ExperimentalFlags.enableSpeculativeDecoding = true` を設定する。
- backend は `Backend.GPU()` のままとする。
- GPU 初期化に失敗した場合は描画を継続せず、ユーザーへエラーを返す。
- CPU fallback を入れてはいけない。
- Engine 初期化 log には GPU backend と speculative decoding 有効状態を確認できる情報を出す。

Gemma 4 モデル取得 UI:

- モデル設定の LiteRT-LM / Gemma E2B / E4B パネルに、既存のライセンス同意 / ダウンロード導線とは別に `再取得` ボタンを用意する。
- `再取得` は、端末内の完成済み `.litertlm` と中断中の `.part` を削除し、同じ Hugging Face URL から最初から取得し直す。
- ライセンス未同意のモデルでは `再取得` を実行できない。
- 取得中、接続中、検証中など busy 状態では `再取得` を実行できない。
- 再取得中の進捗は通常ダウンロードと同じ Room の `model_assets` 状態で管理する。

モデルファイルに関する扱い:

- 2026-05-05 より前に取得した Gemma 4 LiteRT-LM ファイルは MTP 対応前の可能性があるため、ユーザーは `再取得` で最新ファイルに更新できる必要がある。
- 2026-05-07 時点で、E2B / E4B の Hugging Face `x-linked-etag` は Android 実装に保持している SHA-256 と一致している。
- そのため、現時点では download URL と SHA-256 を変更せず、端末内の古いファイルを破棄して同じ URL から取り直す方針とする。

確認:

- `gradle :app:compileDebugKotlin` 成功。
- `gradle :app:assembleDebug` 成功。
- Pixel 9 へ debug APK を install し、起動を確認。

## 2026-05-08 記述パネル描画表示の Android 固有履歴スワイプ

Android 版の記述パネルでは、モバイル操作に合わせた server/web 版との明示的な差分として、描画画像そのものへの左右スワイプで表示中の履歴を切り替えられる。

- 描画画像上の右スワイプは、履歴を 1 件前へ戻す。
- 描画画像上の左スワイプは、履歴を 1 件後へ進める。
- 画像タップには操作を割り当てない。
- ピンチイン / ピンチアウトによるズームと、ズーム時のパン操作は維持する。
- ズーム中は履歴スワイプより画像操作を優先する。
- 通常表示時の履歴スワイプは描画画像の表示範囲内だけを対象とする。
- 1 回の横スワイプで複数履歴へ連続移動しないよう、短時間の連続履歴送りを抑制する。
- アプリ起動時に最新履歴を復元した直後でも履歴一覧を参照できるよう、ViewModel は履歴一覧を起動時から保持する。

この操作は Android 版の片手操作性とモバイル履歴確認のための追加仕様であり、server/web 版との parity 対象ではない。

確認:

- `gradle :app:compileDebugKotlin` 成功。
- `gradle :app:assembleDebug` 成功。
- Pixel 9 へ debug APK を install し、記述パネルの描画画像上で左スワイプ / 右スワイプによる履歴切替を確認。

## 2026-05-08 Android 固有のモデル選択一本化

Android 版のモデル選択 UI は、モバイル操作の単純化を優先し、Stage 1 / Stage 2 を別々に選ばせず単一の「描画モデル」選択として扱う。

- 記述画面のモデル選択ダイアログ、設定画面のモデル選択パネルは、Stage 1 / Stage 2 個別選択ではなく 1 つのモデル選択を表示する。
- 記述画面のモデル選択ダイアログは、モバイルでの即時選択を優先し、server/web 互換メタデータ維持に関する説明文を表示しない。
- 記述画面のモデル選択ダイアログは、単一選択に必要な provider / model list / OK / cancel に絞ったコンパクトなサイズにする。
- ユーザーがモデルを選択した場合、Android 内部状態では `selectedModelId` と `selectedStage2ModelId` の両方へ同じ model id を設定する。
- 設定保存は従来通り `model_selection.stage1_model` と `model_selection.stage2_model` を保持し、常に同じ値にする。2026-09-30 の作者の決定で、1 つのモデルが両方の段を描く（段ごとに別のモデルは使わない）。
- 描画・推敲・モデル比較は、依頼の Stage 1 のモデル（空なら Stage 2 のモデル）を両方の段に使い、作品にもその 1 つを両方の欄へ記録する（`PaintRequest.drawingModel`）。この決定より前に 2 つのモデルで描いた作品の記録は変えず、その作品を推敲したときは Stage 1 のモデルで描く。モデル比較は、選んだ各モデルで両方の段を描く（「Stage 1 固定」「Stage 2 固定」は削除した）。
- 履歴 DB、JSON 表示、JSON export、render metadata の `stage1_model` / `stage2_model` は server/web 互換のため維持する。
- Repository / pipeline の引数も `stage1ModelId` / `stage2ModelId` を維持し、Android UI の単一選択値を両方へ渡す。
- 既存設定に Stage 1 / Stage 2 の異なる値が残っている場合、Android UI 復元時は Stage 1 側を優先して単一選択へ正規化する。

この仕様は Android UI の独自差分であり、サーバー互換の保存形式と履歴メタデータを変更するものではない。

## 2026-05-08 Android 固有のプレゼンテーション表示

Android 版では、描画画像をダブルタップするとプレゼンテーション表示へ移行する。

- プレゼンテーション表示中は、描画画像以外のアプリ内 UI を非表示にし、画像表示領域を画面全体へ広げる。
- 画像は画面中央に配置し、拡大率は画像全体が切れずに表示される最大サイズへ自動調整する。
- 表示中 SVG の `viewBox`、または `width` / `height` から画像の実縦横比を判定する。
  取得できない場合のみ、保存済み履歴の `canvas_aspect` を `CanvasAspects` 定義で解決する。
- 横長キャンバスの画像は、Pixel 9 の縦画面に合わせて 90 度または 270 度回転し、画の長辺がスクリーンの長辺方向へ必ず揃うように表示する。
- プレゼンテーション表示中は、端末の物理的な上下向きを検出し、画像の上方向を端末の向きに合わせて動的に補正する。
  ただし横長画像では長辺合わせを優先し、回転角は 90 度または 270 度のどちらかに保つ。
- プレゼンテーション表示の余白背景は、表示中 SVG の背景 `rect fill` を画像の支配的な背景色として扱い、それに合わせて変更する。
- 画像背景色が白系の場合は、余白背景を Android ダークモード背景へ切り替える。
- 画像背景色が黒系の場合は、余白背景を Android ライトモード背景へ切り替える。
- 白 / 黒以外の背景色では、抽出した画像背景色の輝度で明暗を判定する。
- 白 / 黒以外でも明色の場合は Android ダークモード背景、暗色の場合は Android ライトモード背景を余白背景に使用する。
- プレゼンテーション表示中は、ピンチ / パンによる拡大移動を行わず、ダブルタップで通常表示へ戻る。
- プレゼンテーション表示中のダブルタップと左右スワイプは、画像の表示範囲内だけでなく、余白を含むプレゼンテーション画面全体で有効とする。
- プレゼンテーション表示中の左右スワイプは、端末の現在向きに合わせて判定する。
  Activity は portrait 固定のままでも、端末を横向き / 上下反転で持った場合は、物理端末基準の左右として履歴移動方向を解釈する。
- プレゼンテーション表示中は、右スワイプで履歴を 1 件後へ進め、左スワイプで履歴を 1 件前へ戻す。
  これは通常表示時の画像内スワイプ方向とは逆であり、全画面鑑賞時のページ送り感覚を優先する Android 固有仕様とする。
- server/web 版 `CanvasPanel.svelte` の presentation controls に合わせ、プレゼンテーション表示の下部に操作コントロールを表示する。
  Android 版でも、履歴を 1 件前へ戻す、最新履歴へ移動する、履歴を 1 件後へ進める、現在位置 / 全件数の枚数表示、Star / Star 解除、指示文字幕表示切替、終了を同じ役割の操作として提供する。
- 指示文字幕は、Stage 1 送信用に拡張された内部 prompt ではなく、表示中履歴のユーザー入力原文を使う。
  字幕は画像表示の下部に重ね、プレゼンテーション画面内で左右余白を持つ表示とする。
- 字幕表示ボタンは、表示できる指示文原文がない場合は無効化する。
- 通常表示時のピンチ拡大、パン、左右スワイプによる履歴切替は維持する。

この挙動はモバイル閲覧用の Android 独自 UI であり、履歴 DB、SVG/PNG 書き出し、render metadata の内容は変更しない。

## 2026-05-08 Render metadata のキャンバス比率値

server/android 共通仕様として、render metadata に従来の `render_canvas_aspect` に加えて `render_canvas_aspect_id` と `render_canvas_aspect_ratio` を追加する。

- `render_canvas_aspect` は互換性のため従来通り保持する。
- `render_canvas_aspect_id` は明示的なキャンバス比率識別子であり、Android の新規 render metadata / JSON 表示 / headless result に含める。
- `render_canvas_aspect_ratio` は実際にレンダリングされたキャンバスの幅÷高さの数値であり、例として `square=1.0`、`oban=0.666666...`、`wide=2.35` を記録する。
- Android の render hash 計算は、server と同じく `render_canvas_aspect_id` と `render_canvas_aspect_ratio` を含める。
- 旧履歴で新フィールドが存在しない場合、表示時は保存済みの `canvas_aspect` / `render_canvas_aspect` から補完する。

比率値の取得元:

- server 版では、system plugin の `canvas_aspect` 定義にある `ratio_w` / `ratio_h` から `render_canvas_aspect_ratio` を算出する。
- Android 版では、server の `canvas_aspect` 定義を移植した `CanvasAspects` を唯一の取得元とし、同じ識別子から `ratioW / ratioH` を算出する。
- JSON、履歴、headless result、render hash に記録する比率値は、描画時に実際に選択された `render_canvas_aspect_id` に対応する定義値から作る。
- 旧履歴や外部入力で比率値が欠落している場合も、保存済み識別子から同じ定義を使って補完する。
- Android 側で、plugin 定義に存在しない独自のキャンバス比率値を後付けしてはならない。

## 2026-05-08 描画パネルのキャンバス選択導線

Android 版の描画パネルでは、モバイル操作に合わせ、画像表示の右上にあるズーム操作行へキャンバス選択ボタンを配置する。

- キャンバスボタンはズーム率表示の右隣に置く。
- ボタン表示は選択中キャンバスの名前とし、長い名前は描画パネル内に収まるよう短縮する。
- ボタン押下でキャンバスサイズ選択ダイアログを表示する。
- キャンバスを選択した時点で設定を保存し、ダイアログを閉じる。
- この導線は記述 / バッチの描画パネルから使用でき、`canvas_aspect` 設定を更新する。
- server/web 版には独立した「キャンバス」設定タブはなく、キャンバス比率の選択は入力パネルの `CanvasAspectPlugin` から行う。
- Android 版でも `設定 > キャンバス` は廃止し、キャンバス選択は描画 / 記述画面のボタンと共通の選択ダイアログに集約する。
- server/web 版のプラグイン有効 / 無効設定はサーバー運用・プラグイン管理機能であり、シングルユーザー Android 版には移植しない。

## 2026-05-09 色カタログ選択導線

Android 版では、server/web 版 `InputPanel` と `ColorCatalogModal` に合わせ、色カタログ選択を設定メニューではなく記述 / 描画画面のボタンから開く共通ダイアログへ集約する。

- server/web 版には独立した「色カタログ」設定タブはない。
- `設定 > 色カタログ` は廃止する。
- 色カタログ選択ダイアログは維持し、記述 / 描画画面の色カタログボタンから開く。
- 固定13カタログの先頭に「記述から自動選択」を置く。autoは設定`color_catalog`へ保存・復元するが、履歴には描画時に解決した実カタログIDだけを保存する。
- autoは通常描画ごと、バッチ各行ごと、デモ各回ごとに、選択中のStage 1モデルへ記述を追加で1回送り、serverと同じcard、temperature 0.3、最大200 tokenで実IDを選ぶ。JSONを先に、次に本文中の既知IDを読み、空・例外・未知IDは`default`へ落とす。
- 写生層が出力した文があれば通常描画の選択入力にはその文を使う。固定選択、DDL直接描画、保存作品の再演、推敲では追加の選択呼び出しをしない。NIM APIは無料だが、NIM以外の外部providerでは利用料金が発生し得る。
- Room schema、render metadata形式、JSON表示、render hash、既存13カタログのrender map／色コードは変更しない。
- 履歴選択時に履歴の色カタログを反映するかどうかの設定は、server/web 版と同じく表示設定側に残す。

## 2026-05-08 モデル設定パネルの接続先 UI

Android 版のモデル設定パネルは、server/web 版のモデル接続先設定に合わせ、各サービスを独立した接続先パネルとして表示する。

- `AI SERVICE CONNECTIONS` などの英字セクション見出しは表示しない。
- 各サービスパネルでは、パネル名の右側に `変更` ボタンを表示し、サービス名変更ダイアログを開く。本文側に `サービス名` ラベルと値は重複表示しない。
- 接続形式はドロップダウン選択とし、server と同じ `openai_compatible`、`anthropic`、`gemini` に Android 固有の `litert-lm` を追加する。
- `Base URL` は表示専用行とし、横の `編集` ボタンから URL 変更ダイアログを開く。
- `APIキー` は server/web 版と同じ状態遷移に寄せ、設定済みの場合は入力欄を表示せず単一ボタンを `削除` とし、未設定の場合は単一ボタンを `追加` として新しいキーを設定できる。
- ユーザーに公開するモデルを表示し、横の `モデル選択` ボタンからモデル選択ダイアログを開く。
- モデル選択ダイアログは、server/web 版と同じくモデル一覧取得、全選択、全解除、検索、チェック式モデル一覧、保存 / キャンセルを持つ。
- モデル一覧取得ボタンは、接続先サービスから最新のモデル一覧を取得し、公開モデル候補へ反映する。
- モデル一覧取得中および取得結果のステータスは、ダイアログ下部に表示する。
- モデル検索入力欄は、モデルID検索に合わせて英数字入力を優先するキーボード設定にする。
- モデル一覧取得後の選択状態は server/web 版に準拠し、既存候補かつ取得前に選択済みだったモデルだけを選択済みとして維持し、新規候補は自動選択しない。
- モデル一覧取得で得た候補リストは、ユーザーに公開するモデルの保存値とは分離して保持する。描画画面のモデル選択には、公開済みとして保存されたモデルだけを表示し、未選択の取得候補を混入させない。
- 旧 Android 実装で初期候補リストが公開済みモデルとして保存されていた場合、既知の初期候補リストと完全一致する行だけを起動時に正規化し、移植時の初期値混入を取り除く。
- 各サービスパネルの最下段には `サービス削除` と `保存` を配置する。
- Android 版ではユーザー管理を持たないため、このパネルで設定した公開モデルは単一ユーザーが描画モデルとして選択できるモデル一覧へ反映される。
- LiteRT-LM の取得中断ボタンはモデル設定パネルには表示しない。

## 2026-05-08 デモパネルの S3 レイアウトとランダム色カタログ

Android 版のデモパネルは、Claude Design DDL4 の `S3 — Demo（デモ）` を基準に、画像表示以降の構成を `状態表示`、`生成された指示文`、`シードフレーズ`、`デモ設定`、`開始 / 停止` の順に配置する。

- 画面上部から画像までのヘッダー要素は Android 既存ナビゲーションに従い、S3 の `inku` ラベル等は移植対象外とする。
- デモ開始後は、server/web 版と同じく `指示生成 → 描画 → 表示間隔待機` のループとして動作する。
- 指示文生成に使用するモデルは Android のメインモデル選択に従う。デモパネル内に指示文生成モデル専用の設定エリアは表示しない。
- デモ描画ではランダム色カタログを Android 独自仕様として常時オンにし、デモ設定パネルにオプション行は表示しない。各描画サイクルで `repository.paint` へ渡す色カタログを都度ランダムに選ぶ。
- 表示間隔行は `-`、`xx秒`、`+` の順で表示する。
- 画像のダブルタップでプレゼンテーションモードへ移行した場合もデモ描画は継続し、画面右下に現在画像の残り表示時間を表示する。
- LLM 状態表示は、Android の単一モデル選択が指示文生成 / Stage 1 / Stage 2 に共通適用されることを示すため、`指示文生成/Stage1/2共通` と表示する。
- 旧設定で `demo_random_color_catalog` が保存されていても、デモでは常時オンとして復元する。
- シードフレーズと表示間隔もデモ設定として保存し、再起動後に復元する。
- デモ履歴は既存 Android 実装に合わせて通常履歴へ保存し、入力履歴には `[demo] ` prefix を付ける。

## 2026-05-08 描画パネルの SVG / PNG エクスポートメニュー

Android 版の描画パネルでは、server/web 版 `CanvasPanel` の SVG / PNG エクスポート操作に合わせ、`SVG` ボタンと `PNG` ボタンを単発アクションではなくメニュー形式にする。

- `SVG` ボタンは `SVG ▾` と表示し、押下でメニューを開く。
- SVG メニューには `表示用SVG`、`編集用SVG`、`汎用SVG` を表示する。
- `表示用SVG` は `svg_profile=display` として共有シートへ渡す。
- `編集用SVG` は `svg_profile=editable` として共有シートへ渡し、編集用途のメタデータと ID を含める。
- `汎用SVG` は `svg_profile=compat` として共有シートへ渡す。
- SVG メニューには server/web 版と同じ意図でヘルプ導線を置き、各形式の用途を確認できるようにする。
- `PNG` ボタンは `PNG ▾` と表示し、押下でメニューを開く。
- PNG メニューは固定値を直書きせず、Room に保存された `export_templates` を表示する。
- 初期テンプレートは server/web 版と同じ `PNG 1080px`、`PNG 2160px`、`PNG 4320px` とする。
- PNG メニューの各項目はテンプレート名と説明を表示し、選択したテンプレートの `height_px` を PNG 生成の Y 軸ピクセル数として使用する。
- SVG / PNG の選択後は Android の共有シートを開く。履歴 DB、render metadata、render hash は変更しない。
- 旧 Android 実装のように、ボタン押下後にチップを横並び展開する UI は使用しない。
- `設定 > 出力ファイル` は server/web 版に同等の設定タブがなく、Android 側でも固有の保存設定を持たないため廃止する。
- SVG / PNG / JSON の共有機能は描画パネルの各メニューから実行し、PNG 背景と PNG テンプレート管理は `設定 > エクスポート` に集約する。
- server/web 版の `server_misc` にある出力ファイル自動保存設定はサーバー運用機能であり、シングルユーザー Android 版には移植しない。

## 2026-05-09 Android version / build 管理

Android 版は web/server の `web/BUILD_NUMBER` とは独立した Android 用 version / build を持つ。

- `android/VERSION` を Android `versionName` の正本とする。
- `android/BUILD_NUMBER` を Android `versionCode` とアプリ内 build number の正本とし、単調増加する整数として管理する。
- `android/app/build.gradle.kts` は `versionName` / `versionCode` を直書きせず、上記2ファイルから読み込む。
- v1.48 世代の初期値は `versionName=1.48.0-android.1`、`versionCode=148001` とする。
- `assemble*` / `bundle*` / `install*` の Android アプリ build タスクを実行するたびに、Gradle が `android/BUILD_NUMBER` を 1 増やし、その増えた値を同じ build の `versionCode` と `BuildConfig.BUILD_NUMBER` に使う。
- `compileDebugKotlin` などのコンパイル確認タスクでは `android/BUILD_NUMBER` を増やさない。
- server/spec 世代への追従、DB schema、履歴 JSON、render metadata、export 互換性に影響する変更では、`android/VERSION` も更新する。
- 設定メニューには `バージョン情報` パネルを置き、`versionName`、`versionCode`、build number、build type、application id、render engine version を表示する。固定表記の source spec（`inku v1.48`）は、更新されず実際の版と食い違っていたため削除した（2026-09-25）。DDL Spec と DDL engine の版は Server の `layer_versions.py` が名乗り、Android は版の定数を持たない。
- version / build metadata には API キー、端末 ID、ローカルサーバー情報、個人環境パスを含めない。

## 2026-05-09 モデル設定パネルの追加整理

Android 版のモデル設定パネルは、接続形式をサービス追加時にのみ設定する。

- 既存サービスパネルから `接続形式` の表示とドロップダウンを削除する。
- 既存サービスの接続形式は `provider.kind` として保持し、サービス名、Base URL、APIキー、公開モデルの保存時にも変更しない。
- 接続形式の変更保存だけを担っていた各サービスパネル下部の `保存` ボタンは削除する。
- サービス追加ボタンを接続先一覧の末尾に表示し、追加ダイアログでサービスID、サービス名、接続形式、Base URL、APIキーを入力する。
- 各サービスパネルの `有効` / `無効` 表示は、接続確認結果ではなく DB の `isEnabled` 表示にすぎないため UI から削除する。
- `サービス削除` ボタンは小型化し、各パネル下部の右側へ配置する。

## 2026-05-09 DDL 編集ダイアログのモバイル語彙編集 UI

Android 版の DDL 編集ダイアログは、限られた画面サイズで歳時記語を参照しながら DDL を直接編集するため、server/web 版とは異なるモバイル専用の語彙編集 UI を持つ。

- DDL 本文中の歳時記語は、カテゴリごとの色を持つチップ風ハイライトとして表示する。本文の視認性を優先し、余白は最小限、角丸はわずかに留める。
- ハイライト色と候補チップの色は同じカテゴリ色を使い、本文中の語と候補一覧の関係を視覚的に揃える。
- 本文タップ時は自前の座標推定ではなく、Compose `BasicTextField` が確定したキャレット位置をもとに、その位置が歳時記語の内側なら語選択へ変換する。これにより折り返し、IME、スクロール、フォントサイズ変更によるタップ位置ずれを避ける。
- 選択中の語は本文ボックス上部と素材バーに明示表示し、候補タップでその語を置換する状態であることを示す。
- 候補タップ時は、語が選択されている場合は選択範囲を置換し、選択語がない場合は現在キャレット位置へ挿入する。
- 語が選択されている場合、候補列は選択語と同じ歳時記カテゴリの代替候補を先頭に表示する。選択語自身は候補から除外し、本文に出現済みの語はその後ろへ重複なしで続ける。
- 素材パネルを開いた場合も、選択語と同じカテゴリを最上段に並べ替え、カテゴリ名には代替候補であることを示す。
- この UI は Android 独自の編集体験であり、DDL、Score、SVG、履歴保存、JSON メタデータの server/web 互換性には影響させない。

## 2026-05-09 記述画面の補正状態と IME 復帰

Android 版の記述画面では、モバイル入力中の状態管理として以下を仕様化する。

- `補正` ボタンは DDL 自動補正 / Stage 1.5 相当の DDL 拡張を許可する状態を表す。
- 新規インストール時の `補正` は OFF をデフォルトとする。
- `補正` のON/OFFは Room 設定 `ddl_auto_repair` に保存し、アプリ再起動後も復元する。
- `補正` が OFF のとき、Stage 1 後および DDL から描画時に `expandIntermediateDdl()` を実行せず、表示される DDL に Android 側で追加フレーズを付与しない。
- `補正` が ON のときのみ、server/web 互換の DDL 拡張・補正経路を使う。
- 記述画面の `新規作成` は指示文だけでなく指示書（DDL）も同時にクリアし、`ddlEditedAfterGeneration` を false に戻す。
- IME 表示時は、フォーカス直後の単発スクロールではなく複数タイミングで `bringIntoView()` を再試行し、日本語IMEの候補欄やキーボード高さ変化後も入力領域が見えるようにする。
- 描画完了時は入力フォーカスを解除してIMEを閉じ、記述画面のスクロール位置を画像エリアへ戻す。

## 2026-05-09 Pixel 9 Landscape Safe キャンバス

Android 独自仕様として、Pixel 9 実機の横向き表示に合わせた `pixel9_landscape_safe` キャンバス比率を追加する。

- Pixel 9 実機の物理解像度は縦向き `1080 x 2424 px`、横向き `2424 x 1080 px`、density `420 dpi`、density scale `2.625`。
- カメラホールは portrait 上端中央にあり、landscape では左右端側の回避対象になる。実機の display cutout は portrait 座標で `Rect(485, 0 - 595, 173)` であり、landscape では片側へ約 `173 px` 食い込む。
- カメラホールと丸角を十分に避けるため、landscape 横幅 `2424 px` に対して左右それぞれ `240 px` 程度の安全マージンを想定する。
- 有効表示領域は `2424 - 240 * 2 = 1944 px`、高さ `1080 px` なので、最大化に近い安全比率は `1944:1080 = 1.8`。
- 実装上のキャンバス比率は簡潔な `9:5` とし、`CanvasAspects` では `id=pixel9_landscape_safe`、`label=Pixel 9 Landscape Safe`、`ratioW=9.0`、`ratioH=5.0` とする。
- この比率は Android 独自の表示最適化であり、server/web の canvas aspect plugin には存在しない。履歴、JSON、render metadata、render hash には通常の `render_canvas_aspect_id` / `render_canvas_aspect_ratio` として記録する。

## 2026-05-09 デモ設定パネル

Android 版では、デモ画面のシードフレーズ編集を画面本体から外し、`設定 > デモ設定` に移動する。

- デモ画面本体は画像、状態、生成された指示文、開始 / 停止、表示間隔の確認に集中させる。
- `設定 > デモ設定` では、シードフレーズと表示間隔を編集できる。
- シードフレーズは Room 設定 `demo_seed_phrase` に保存し、アプリ再起動後に復元する。
- デモ開始後、各描画サイクルではシードフレーズを現在選択中のメインLLMへ投入し、その回答を `生成された指示文` box に表示する。
- `生成された指示文` box に表示したLLM回答を、そのまま通常の指示文として Stage 1 DDL生成、Stage 2 Score生成、描画へ接続する。
- デモ用の固定テンプレートから指示文を組み立てる旧Android実装は使用しない。
- デモ描画で使用するキャンバス比率は Android 独自の `pixel9_landscape_safe` 固定とし、通常の記述画面で選択中のキャンバス設定には従わない。
- デモ描画の色カタログは常に各描画サイクルごとにランダム選択し、通常の記述画面で選択中の色カタログ設定には従わない。
- デモ画面下部のメタ情報では、`Color` にその描画サイクルで実際に使用した色カタログ名を表示する。起動直後など既存履歴を表示している場合は履歴に保存された色カタログIDから表示名を解決する。
- デモ画面下部の `Canvas` は内部IDではなく、`CanvasAspects` のユーザー向け表示名を表示する。`pixel9_landscape_safe` は `Pixel 9 Landscape Safe` と表示する。
- シードフレーズの既定値は以下とする。

```text
世界の人と動物、自然と都市を主題として96文字の短文を作って。感情豊かに、季節や、人生と人のつながり、人生、世代、神。色々な観点から。
```

- `デフォルト値に戻す` ボタンを置き、編集後でも上記の既定値へ戻せるようにする。

## 2026-05-10 LiteRT-LM 0.11.0 固定と性能計測ログ

Android 版の LiteRT-LM 実行は、比較再現性と調査容易性を優先し、依存バージョンと実行時ログを明示的に管理する。

- LiteRT-LM Android dependency は `latest.release` を使用せず、`com.google.ai.edge.litertlm:litertlm-android:0.11.0` に固定する。
- Stage 1 / Stage 2 の system prompt は user prompt に連結せず、LiteRT-LM の `ConversationConfig(systemInstruction=...)` として渡す。
- `Conversation.sendMessageAsync()` には各 stage の user prompt のみを渡す。これにより prompt 包装の重複を避け、LiteRT-LM 公式 API の会話モデルに合わせる。
- GPU backend 必須、CPU fallback なし、speculative decoding / MTP 有効の方針は維持する。
- LiteRT-LM provider は `InkuPerf` log tag で以下を出力する。
  - `litert_request_start`: `model_id`、`prompt_chars`、`system_chars`、`max_tokens`、`engine_max_tokens`
  - `litert_engine_init`: `model_id`、`backend`、`speculative_decoding`、`engine_init_ms`、`max_tokens`
  - `litert_request_done`: `model_id`、`elapsed_ms`、`output_chars`
- pipeline は `InkuPerf` log tag で以下を出力する。
  - `paint_start` / `paint_done`: 選択 model、prompt length、catalog、canvas、total elapsed、render hash
  - `stage1_start` / `stage1_done` / `stage1_failed`
  - `stage2_start` / `stage2_done` / `stage2_failed`
  - `stage2_invalid`: 初回 Stage 2 出力が retry へ回った理由、response length、instructions 有無、短い preview
  - `render_start` / `render_done`
- LiteRT-LM Stage 2 では、Gemma が `0. 0`、`0. 01`、`50 0` のように JSON 数値の内部へ空白を混入させることがあるため、Stage 2 system prompt に数値内部空白の禁止例を明記する。
- Stage 2 JSON 取り込み側では、strict parse、JSON object substring parse、LiteRT-LM 数値空白補修後 parse の順に試行する。さらに `org.json` が壊れた数値を文字列として受けた場合も、key と文字列 value を trim し、数値に見える文字列だけを `Int` / `Long` / `Double` へ正規化する。key 内の改行・空白崩れは schema 互換の snake_case へ正規化する。
- これらのログは performance investigation 用であり、履歴 JSON、Score、SVG、render metadata の server/web 互換形式を変更しない。
- `engine_init_ms`、`stage1_ms`、`stage2_ms`、`render_ms`、`model_id`、`prompt_chars` は adb logcat から収集し、必要に応じて Git で管理しない場所に保存する。計測ログは commit しない。

2026-05-10 時点の Pixel 9 実機計測では、同一指示文、`ink_season`、`pixel9_landscape_safe`、GPU backend、MTP 有効で以下を確認した。

- E2B: `engine_init_ms=6741`、`stage1_ms=18422`、`stage2_ms=89507`、`render_ms=13`、total `107956ms`。Stage 2 は再投入が発生した。
- E4B: 初回 `perf-litert-e4b-003` は Stage 1 engine init 中に process 終了。再実行 `perf-litert-e4b-004` は `engine_init_ms=12011`、`stage1_ms=29937`、`stage2_ms=41931`、`render_ms=47`、total `71933ms`。Stage 2 は再投入が発生した。
- `ConversationConfig(systemInstruction=...)` 化により user prompt 側の `prompt_chars` は Stage 1 で 31、Stage 2 で 132 程度まで短縮されるが、system prompt は別枠で渡るため、総処理時間の改善は model output と retry の有無に強く依存する。
- Stage 1 prompt 最適化 ON、E2B、同一指示文で `perf-litert-e2b-opt-002` を実行したところ、初回 Stage 2 出力は `0. 0`、`0. 01`、`50 0` のような数値内部空白を含む JSON で、`stage2_invalid reason=json_extract_failed` により retry へ回った。
- 数値内部空白禁止 prompt と JSON 取り込み補修を追加後、同一条件の `perf-litert-e2b-opt-004` は retry なしで完了した。実測は `engine_init_ms=3644`、`stage1_ms=10223`、`stage2_ms=28124`、total `38466ms`、render hash short `DCB9`。
- 同じ指示文を server 側 `inku-cli paint` で `nvidia:google/gemma-4-31b-it`、`ink_season`、server 有効 canvas `wide` にて実行した `server-stage2-retry-001` では、`compose_retry_count=0`、`compose_retry_reasons=[]`、`compose_fallback_used=false`、`elapsed_stage2_ms=26060`、`tokens_out_stage2=351` であり、server 側 Stage 2 retry は発生しなかった。
- 以上から、今回観測した retry は server 共通の Stage 2 仕様問題ではなく、Android LiteRT-LM / Gemma E2B の自由テキスト JSON 出力が壊れる局所問題として扱う。ただし JSON 補修は provider 非依存の Score 取り込み層に置くため、他 provider が同種の壊れた JSON を返した場合にも防御的に有効とする。

## 2026-05-10 LiteRT-LM Stage 1 プロンプト最適化オプション

Android 独自仕様として、`設定 > モデル設定 > LiteRT-LM` パネルに `プロンプト最適化` チェックボックスを追加する。

- 設定値は Room `app_settings` の `litert_stage1_prompt_optimization` に保存し、再起動後に復元する。
- デフォルトは OFF とする。
- ON の場合でも、対象は Stage 1 model が `local-litert-lm:` のときだけとする。OpenAI / Claude / Gemini / NVIDIA / Ollama / OVMS などの非ローカル provider には影響させない。
- ON の場合、Stage 1 system prompt は web/server 版の巨大な Stage 1 prompt ではなく、LiteRT-LM 専用の圧縮版を `ConversationConfig(systemInstruction=...)` に渡す。
- 圧縮版 Stage 1 prompt は、以下の契約を維持する。
  - 正規化DDL本文のみを出力する。
  - Saijiki 語彙、属性保持、数量具体化、配置明示、ランダム禁止、点/粒/星/雨/雪/砂/花びらの真円固定禁止、人/顔/動物の非具象化、背景コントラスト保持、灰背景禁止を保持する。
  - 入力に近い Stage 1 変換例を少数だけ選び、prompt size を抑える。
- DDL、Score、SVG、履歴 JSON、render metadata の保存形式は変更しない。
- headless render でも同設定を参照する。CLI/ADB extras の `litert_stage1_prompt_optimization` が指定された場合は、その値を優先する。
- 圧縮版 prompt の導入にあたり、通常 Stage 1 prompt より十分短いことと、主要 fixture の変換例出力が一致することを unit test で確認する。

## 2026-05-10 Prompt タブ表示と LiteRT-LM 圧縮 prompt 表示

描画画面 / 履歴画面の `Prompt` タブは、原則として server/web 版の `/api/prompts` 表示に合わせる。

- 非 LiteRT-LM 描画では、履歴の保存時点の system prompt 文字列を DB に保存せず、表示時点の Android 実装が持つ通常の Stage 1 / Stage 2 system prompt を再構成して表示する。
- この通常表示では、履歴の model 種別による Stage 2 prompt 分岐や、入力文に応じた Stage 1 example 再選択を行わない。server/web の `OutputTabsContent` と同様に、通常の Stage 1 input、Stage 1 system、Stage 2 input、Stage 2 system を表示する。
- Android 独自仕様として、`stage1_model` または `stage2_model` が `local-litert-lm:` で始まる履歴は LiteRT-LM 描画として扱い、`Prompt` タブに LiteRT-LM 用 prompt を表示する。
- LiteRT-LM 描画の Stage 2 system prompt は、常に LiteRT-LM 専用の圧縮版 Stage 2 prompt を表示する。
- LiteRT-LM 描画の Stage 1 system prompt は、表示時点の `litert_stage1_prompt_optimization` 設定を反映する。ON の場合は LiteRT-LM 専用の圧縮版 Stage 1 prompt を表示し、OFF の場合は通常 Stage 1 system prompt を表示する。
- この仕様は Android の表示上の独自差分であり、DDL、Score、SVG、履歴 JSON、render metadata、render hash の保存形式は変更しない。

## 2026-05-10 安定性・セキュリティ強化

Android 版の安定性とローカルデータ保護のため、以下を実装する。

- `HeadlessRenderActivity` は Android 開発・外部検証に必須のため、debug build では `exported=true` を維持する。一方、release build では manifest placeholder により `exported=false` とし、通常配布版では外部アプリから起動できないようにする。
- debug build の `HeadlessRenderActivity` は外部起動可能性を維持するが、アプリ内部領域 `files/headless-auth-token` に生成した debug 専用ランダム token を `auth_token` または `headless_auth_token` extra として渡さない限り、描画処理へ進まない。
- `HeadlessRenderActivity` 用に `app.inku.mobile.permission.HEADLESS_RENDER` を signature permission として定義する。release build ではこの permission を activity に設定する。
- headless `run_id` は `[A-Za-z0-9._-]{1,80}` のみ許可し、出力先 canonical path が `files/headless/<run_id>` 配下であることを検証する。
- headless `text_file` は任意ファイルパスを許可しない。`text` extra 直接指定、または `app:headless-inputs/<file>` 形式でアプリ内部の専用入力ディレクトリ配下だけを読む。
- headless 入力は最大 250,000 文字に制限する。`text_file` も全量 `readText()` で読むのではなく、上限を超えた時点で拒否する。
- headless 出力 artifact は `files/headless` 配下に限定し、最大 50 run、または 7 日を超えた古い run を起動時に削除する。
- headless failure logはThrowableを直接渡さず、exception classとredaction済み・240文字以下のdetailだけを記録する。
- アプリバックアップは無効化する。DB、履歴、provider 設定、暗号化済み API key、ローカルモデル状態、headless 出力を cloud backup / device transfer の対象にしない。
- remote provider の Base URL は HTTPS、または端末内loopback (`localhost` / `127.0.0.1` / `::1`) のHTTPのみ許可する。userinfo、query、fragment、hostなしURLは、credentialを非暗号化Base URLへ混入させないため拒否する。Network Security Configはbase cleartextを禁止し、3個のexact loopback destinationだけを許可する。Ollama / OVMSのローカル検証用途は維持し、LAN / 外部HTTPへのprompt・API key平文送信は許可しない。この検証は保存時と使用時の両方で行う。
- remote provider requestはautomatic redirectを追わず、設定済みprovider originの`Authorization` headerをredirect先へ再送しない。
- remote provider の HTTP エラー本文は UI 表示前に redaction し、Bearer token、NVIDIA API key、OpenAI key、Google API key、`api_key` / `authorization` / `token` らしき値を伏せる。
- remote provider の HTTP response body は無制限に読み込まない。成功応答は最大 2,000,000 文字、エラー応答は最大 16,384 文字まで読み、超過時は拒否または切り詰めて表示する。`HttpURLConnection` は成功・失敗に関わらず `disconnect()` する。
- headless result と remote provider error display には共通 redaction を適用し、API key、Bearer token、端末内データパスをそのまま表示・保存しない。
- UIへ表示するprovider／platform exceptionも同じredaction境界を通し、batch、demo、license、SVG／PNG exportを含むstatus textへtokenとapp-private pathを露出しない。
- LiteRT-LM provider は明示的な `close()` を持ち、ViewModel 破棄時および headless render 完了時に cached Engine を閉じる。ViewModel 破棄時の close は UI thread を `runBlocking` で止めず、Application scope の IO coroutine で実行する。
- 描画、DDL描画、バッチ、デモは run id を持ち、古い Job の完了・失敗通知が新しい描画状態を上書きしないようにする。
- バッチ実行は最大 100 件までとする。100 件を超える入力は実行前に拒否する。
- デモ実行は開始 1 回あたり最大 100 サイクルまでとし、上限到達時に停止する。
- 2026-08-24の作者裁定により、Room v1–9はこの移行に限り一度だけ明示的にresetする。通常のRoom singletonを開始する前にreset coordinatorが`inku.sqlite`を判定し、v1–9だけをallowlistして、open handleを閉じた後にAndroidのdatabase APIでDB本体とjournalを削除し、派生`files/thumbnails` treeを削除する。旧rowはmigration、export、保存しない。その後は既存bootstrap ownerでfresh v10を通常起動する。missing/0-byte DBはfresh v10を作成し、既存v10は削除せず通常openする。ダウンロード済みmodel file（`files/models/`）はSQLite外であり、このresetで削除しない。v11以上、non-empty v0、SQLiteとして読めないDBは、DB・thumbnail・modelのbyteを変更せずfail closedし、安全説明とretryだけを表示する。retryは同じ判定を再実行するだけでclear/deleteしない。v10以後のschema変更は明示的なRoom migrationまたは新しい作者裁定を必要とし、generic destructive fallbackは使わない。
- ローカルモデル download は `ModelDownloadSpec.maxDownloadBytes` を持ち、Content-Length 判明時と stream 中の両方で上限を超える download を中断する。
- 履歴サムネイルの decode は `files/thumbnails` 配下の canonical path のみ許可する。DB破損や想定外 path による任意ファイル decode を避ける。
- Compose の artwork / history thumbnail cache は entry 数ではなく推定 bitmap byte 数で制限する。
- PNG exportは成功・失敗の両方でraster Bitmapを`finally`解放し、encodeまたはFileProvider URI生成に失敗したpartial cache fileを削除する。
- Android build number は APK / bundle / install など package 生成系 task のみで increment する。clean な作業ツリーが必要な確認では assemble/install を不用意に実行しない。

## 2026-05-10 Android 性能最適化

Android 版は Pixel 9 実機での履歴表示、描画 preview、ローカルモデル初回実行の体感速度を改善するため、以下を実装する。

- 履歴一覧は `HistoryListItem` DTO で取得し、一覧表示に不要な `display_svg`、`expanded_ddl`、`score_json`、`render_metadata_json` を SELECT しない。
- 履歴詳細、再描画、JSON / Prompt 表示など完全な履歴内容が必要な操作では、履歴 ID から `HistoryItemEntity` を遅延取得する。
- 履歴サムネイルは描画保存時に 384px の WebP としてアプリ内部領域へ永続化し、Room `history_items` に `thumbnail_path`、`thumbnail_width`、`thumbnail_height` を保存する。
- 既存履歴でサムネイルが存在しないものは、起動時に最大 100 件までバックフィルする。
- この DB schema 変更は Room version 2 とし、`MIGRATION_1_2` で上記 3 列を追加する。この当時のv2変更では破壊的 migration を使わなかった。
- 記述 / 履歴のメイン描画 preview は SVG を毎 recomposition で再描画せず、表示サイズと回転状態を key にした `LruCache` 上の bitmap を再利用する。
- Renderer の hot path では、色適用時の不要な JSON stringify / parse deep copy を避ける。ただし server/web 互換の Score、SVG、render metadata、render hash の意味は変更しない。
- LiteRT-LM モデルが選択され、かつ取得済み `ready` の場合、設定復元後、モデル選択後、モデル取得完了後に background で Engine warmup を試行する。
  - warmup は初回描画待ちを短縮するための先読みであり、描画の成功判定や GPU 必須方針を変更しない。
  - warmup で初期化済みの Engine は通常描画時に再利用する。
- 設定復元は `app_settings` を一括取得し、起動時に多数の `getSetting()` を逐次発行しない。
- PNG 共有 / 書き出しは最大高さ 4320px、推定 bitmap メモリ 128MB までに制限する。超過時はエラーとして扱い、巨大 bitmap 生成による OOM を避ける。
- これらの変更は Android 内部の性能最適化であり、DDL、Score、SVG、履歴 JSON、render metadata、render hash の server/web 互換形式は変更しない。

## 2026-05-10 Android 性能最適化 第2段

Android 版は追加の性能改善として、以下を実装する。

- Room DB を version 3 に上げ、履歴一覧で使う `trashed, created_at` と `starred, trashed, created_at` の複合 index を追加する。migration は `MIGRATION_2_3` で行い、この当時のv3変更では破壊的 migration を使わなかった。
- `HistoryListItem` は検索用の lower-case 連結文字列を生成済み property として持ち、履歴検索入力ごとの全文連結・lowercaseを避ける。
- 履歴 Flow はトップレベルで常時 collect せず、履歴タブ表示時にのみ collect する。これにより記述 / デモ / 設定操作時の履歴リスト更新による不要な compose work を減らす。
- 描画保存時は履歴本体を先に保存し、384px WebP thumbnail 生成は repository 内の IO coroutine で非同期実行する。thumbnail列更新後に履歴一覧へ反映する。
- 起動時の既存履歴 thumbnail backfill は一度に100件処理せず、8件ずつ少量バッチで間隔を空けて実行する。
- Renderer / pipeline の hot path では、`JSONObject(item.toString())` による stringify / parse deep copy を top-level copy helper に置き換える。server/web 互換の Score 意味論は変更しない。
- LiteRT-LM streaming response の結合は `StringBuilder` ベースにし、Stage 2 の長い出力で文字列コピーを減らす。
- Stage 1 system prompt 生成は通常版 / LiteRT-LM圧縮版とも小さなLRU cacheを持ち、同一・近似入力での例選択と巨大文字列再構成を抑える。
- モデル設定 UI の公開モデルID parse は小さなLRU cacheを通し、同じ `publishedModelsJson` の再parseを避ける。
- PNG export 中は progress indicator と状態メッセージを表示する。大きなPNG出力時にUIが無反応に見えないようにする。
- Compose の artwork / history thumbnail cache は引き続き推定bitmap byte数で制限し、今回の追加変更でも保存形式・render hash・履歴JSONの互換性は変更しない。

## 2026-07-23 web/server v2 追随 Phase 1（Score schema / coerce / hash parity）

Android 版は `1.48.0-android.1` / render engine version `2` の世代にあり、master である
web/server は v2.4.2 / engine 10 に達している。差分は `CHANGELOG.ja.md` の
`### v1.49` 〜 `### v2.4.2` に対応し、描画コアの方式転換（絶対 px から比例系への改修、
閉図形輪郭・塗り・弧の手描きストローク化）と、変奏・プラグイン・系譜・添景の追加を含む。

追随は段階的に行う。**Phase 1 は「Score が新しい情報を運べるところまで」に限定し、
描き方（Renderer）には触れない。**

作者裁定（2026-07-23）:

- 描画コア（Score schema / coerce → Renderer）を優先し、系譜・UI は後続とする。
- **`render_engine_version` は engine 10 に到達するまで `"2"` を申告し続ける。**
  部分移植の途中で中間の値を名乗ると `render_hash` が変わり、履歴の互換と
  作品エディション ID の意味が壊れるため。
- server と Android の一致条件は当面「視覚的に同等」までとし、SVG のバイト一致は
  parity テスト整備後に判断する。ただし **Score（JSON）とハッシュは構造・値の一致を求める。**
- `android/VERSION` は engine 10 到達時に `2.x` 系へ上げる。それまで `1.48.0-android.1` を維持する。

### Phase 1 で移植した範囲

- **Stage 2 tool schema**（`ServerScoreSchemaJson.kt`）: primitive に `cloudform` を追加。
  weight に `burin` / `drypoint` を追加し `rope` を削除。instruction に `mode`（`additive` / `carve`）、
  `carve_depth`、`at`（演奏時配置領域）、`relation`（`along` / `not_touching` / `cutting` /
  `between` / `touching` と `contact: both_ends`）、`surface`（面の質感）を追加。
  arrangement に `layout="grid"` と `rows` / `cols` / `jitter` を追加し、count 上限を
  grid のとき 2000 とする。canvas は ID 文字列に加えて `{aspect, ground}` を受理する。
- **未知フィールドの拒否**: server が全 Pydantic スキーマへ `ConfigDict(extra="forbid")` を
  入れた変更（v1.86.1）に追随し、schema の全オブジェクトへ `additionalProperties: false` を
  付与した。`ServerScoreCoercer` は instruction の許可キー集合を持ち、範囲外のキーを除去する。
  許可キー集合は server `schema.py` の `Instruction` フィールドと一致させる。
- **Coercion**: `surface` と `relation` の正規化（既定値・範囲クランプ・`touching` のときのみ
  `contact` を残す）、grid の `rows` / `cols`（1-64）と `jitter`（0.0-1.0）のクランプ、
  `cloudform` の必須フィールド補修を追加した。
- **語彙判定**（`ServerScoreSemantics.kt`）: 「ビュラン」/ `burin`、「ドライポイント」/ `drypoint` を
  weight 判定へ追加し、削除済みの「縄」/ `rope` を落とした。`cloudform` は `center` と `size` を
  持つ図形として扱う。
- **ハッシュ体系**（`LocalFallbackPipeline.kt`）:
  - `dh1`（記述同一性）を `identity.py` と同じ規則で算出する。NFC 正規化 → `\r\n` と `\r` を
    `\n` へ → 前後の空白を除去 → `"dh1:" + sha256(...)`。
  - `render_hash` を `rh2` へ再定義した。payload は server `db.render_hash_for_item` と同じ
    `version` / `score` / `render_seed` / `vary_seed` / `render_build_number` /
    `render_engine_id` / `render_engine_version` / `render_color_catalog_id` の 8 項目とし、
    `"rh2:" + sha256(canonical_json)` を返す。canonical JSON は
    `sort_keys=True` / `separators=(",", ":")` / `ensure_ascii=False` 相当とする。
  - **seed の正規化**: server は `_canonical_seed` で `render_seed` / `vary_seed` を整数化して
    から payload に入れる。したがって文字列 `"12345"` と数値 `12345` は同じハッシュになる。
    Android にも `canonicalSeed` を置き、同じ正規化を行う。

### Phase 1 で移植していない範囲（Phase 2 以降）

Score は上記フィールドを受理・保持するが、**Renderer は描かない**。以下は Phase 2 以降で扱う。

- `surface` の質感描画、`canvas.ground` の地の描画
- grid（敷き詰め）のセル展開
- `cloudform` の輪郭生成（1/f 基底曲線 + 49 点閉 Bezier）
- `carve` の減算合成順序（ground → additive → carve → plate tone）
- `touching` の劣弧再構成と region / relation の解決順序（v1.94 の双弧修正を含む）
- 比例系改修（engine 7）以降のストローク化一式（engine 8 / 9 / 10）

### 検証

`app/src/test/java/app/inku/mobile/pipeline/ServerScoreParityTest.kt` を追加した。

- **Score の修復経路**: `server/tests/fixtures/stage2/` の 15 ケースを出所付きで取り込み、
  **LLM が吐きうる未整形の Score**（数値が文字列、`center` の別名 `position`、未知フィールドの
  混入）を入力として `ServerScoreCoercer` を通し、結果が fixture の `expected.json` と
  一致することを検証する。`primitive` だけでなく `center` / `position` / `from` / `to` /
  `radius` / `size` / `style` / `weight` / `color` / `variation` を照合し、
  複数命令の fixture は全命令を対象とする。
- **ハッシュの値一致**: server 実測値を固定値として検証する。
  - `中心に円を置く。` → `dh1:4acea64b6cec1944e40896dbf6c167322850bd8a2c15938651ffd3275101da99`
  - `上から1/3に横線を引く。` → `dh1:31d1445b92e140db68a8528022f299325eb9cd1e4c873361d5c94b9bcff6e618`
  - `score` = 中心の円（半径 0.1）、`render_seed` = `"12345"`（文字列で与える）、
    `vary_seed` = null、`render_build_number` = `"689"`、`render_engine_id` = `"default"`、
    `render_engine_version` = `"2"`、`render_color_catalog_id` = `"sumi_traditional"`
    → `rh2:b96d71a1af99a98373fd47b093b12bd836f9af33a0da0546a1312fdc253adb99`（short `DB99`）

    seed を文字列で与えたうえで一致することが、`canonicalSeed` が効いていることの確認になる。

`gradle :app:testDebugUnitTest` は 11 件すべて通過し、`gradle :app:assembleDebug` も成功する。
`android/BUILD_NUMBER` は `148069`、`android/VERSION` は `1.48.0-android.1` のまま。

## 2026-07-23 web/server v2 追随 Phase 2a (幾何揺らぎ演奏 + wave 位相 & 材質 seed 追随)

契約 `antigravity-android-phase2-renderer.md` §4/§5 に基づき、Renderer 側の Phase 2a を実施した。
`render_engine_version` は契約裁定 1 に従い `"2"` のまま維持している。

### 移植した範囲

- **幾何揺らぎ演奏 (`ServerRendererGeometry.kt`)**:
  - `wavePhase(seed: Int)`: `_hash01(0, seed, "wave-phase") * 2 * Math.PI` により、`wave` 品質指定時のノイズ位相を `seed` に非線形依存させた。
  - `periodicValueNoise1D`: 円・楕円・多角形等の閉輪郭 ($t \in [0, 1)$) の継ぎ目を連続化する周期ノイズ関数を追加。
  - `variedCirclePoints`, `variedEllipsePoints`, `variedPolygonPoints`, `variedArcPathD`:
    円・楕円・多角形・矩形・弧に対し、`variation` の `quality` (`wave`, `perlin`, `pink`, `white`) および `dimensions` (`position_x`, `position_y`, `radius`) に基づくノイズ変形を適用。
- **材質乱数シード依存化 (`ServerRendererMaterial.kt`)**:
  - `seedToInt` による `render_seed` の数値正規化を行い、材質線や粉体散乱（speckles）が同 seed で 100% 同一に出力される決定性を確保。
- **`DefaultSvgRenderer.kt` での結合**:
  - `circle`, `ellipse`, `square`, `triangle`, `polygon`, `arc` の要素出力時に `variation` の有無を判定し、歪み変形された `<polygon points="...">` または `<path d="...">` を出力するよう更新。

### 検証

`app/src/test/java/app/inku/mobile/render/ServerRendererGeometryTest.kt` を新規追加した。

- **`wave` 位相の seed 依存性**: seed 111 と 222 で `wavePhase` および `sampleOffset` の波形が異なること、同 seed では完全一致することをアサート。
- **幾何変形と決定性**: 円・弧・多角形に対し `variation` が正確に変形を適用し、同 seed で再現されることをアサート。

`gradle :app:testDebugUnitTest` （全 15 件）および `gradle :app:assembleDebug` が成功する。
`android/BUILD_NUMBER` は `148070`、`android/VERSION` は `1.48.0-android.1` を維持。

## 2026-07-23 web/server v2 追随 Phase 2a′ (揺らぎ基本関数の server 完全整合)

契約 `antigravity-android-phase2-renderer.md` §8 に基づき、Phase 2a′ の揺らぎ基本関数（`_hash01`, `_hash_to_unit`）の完全整合を実施した。

### 2 種類のハッシュ関数の明確な分離と仕様

1. **`_hash01(i, seed, salt)`**:
   - ハッシュ文字列は **`"{seed}:{salt}:{i}"`**（`salt` が空文字列の場合でも `"{seed}::{i}"` のフォーマット）。
   - SHA-256 の先頭 4 バイトを little-endian unsigned 32-bit integer として取り出し、`0xFFFFFFFF` (4294967295) で除算して $[0.0, 1.0]$ の実数を返す。`wavePhase` 等で利用。
2. **`_hash_to_unit(i, seed)`**:
   - `_hash01` とは完全に独立した算術構造を持つ。文字列フォーマットは **`"{seed}:{i}"`** (salt なし)。
   - SHA-256 の先頭 8 バイトを little-endian **signed 64-bit integer** (`Long`) として取り出し、$2^{63}$ (`9223372036854775808.0`) で除算して $[-1.0, 1.0]$ の実数を返す。
   - `valueNoise1D` (Perlin 格子値) および `white` 雑音の土台として利用。

### 検証

`ServerRendererGeometryTest.kt` に参照コーパス `renderer_variation_primitives.json` を全件アサートする `testReferencePrimitivesExactParity` を追加した。

- `wave_phase` (3 件), `hash01` (6 件), `hash_to_unit` (5 件, 負の $i$ 含む), `value_noise_1d` (5 件), `periodic_value_noise_1d` (5 件), `sample_offset` (36 サンプル), `sample_offset_periodic` (36 サンプル) の全項目が **許容誤差 1e-9** で server 実測値と 100% 完全一致する。

`gradle :app:testDebugUnitTest` （全 16 件）および `gradle :app:assembleDebug` が成功する。
`android/BUILD_NUMBER` は `148071`、`android/VERSION` は `1.48.0-android.1` を維持。

## 2026-07-23 web/server v2 追随 Phase 2b (px 絶対値の全面比例系改修)

契約 `antigravity-android-phase2-renderer.md` §9 に基づき、px 絶対値定数を `canvas.unit` および図形代表寸法基準の比例系へ改修した（engine 7 / v2.1.0 追随）。

### 2 種類のスケール基準の明確な使い分け

1. **`canvas.unit` 基準（`min(width, height)`）**:
   - 線幅 $\text{strokeWidthPx}$（$\text{base} \times \frac{\text{unit}}{1000}$）、分割目標セグメント長（$\text{unit} \times 0.01$）、ストローク分割目標（$\text{unit} \times \frac{1}{49}$）、材質輪郭の下限オフセット（$\text{unit} \times 0.0035$）。
2. **図形代表寸法 $\text{representativeSizePx}$ 基準**:
   - `circle` / `polygon` / `arc`: 半径 $r \cdot \text{unit}$
   - `ellipse`: 2 半径の相乗平均 $\sqrt{r_x \cdot r_y}$
   - `square` / `triangle` / `cloudform`: 短辺の 1/2 ($\min(w, h) / 2$)
   - `line`: 線長 $\text{hypot}(dx, dy)$
   - 下限クランプ $\text{clampedRepresentativePx}$: $\max(\text{rep}, \text{unit} \times 0.02)$
   - 揺らぎ振幅 `amplitudePx`（比率 0.025/0.08/0.18、上限 $0.40 \times \text{rep}$）、滲み `blurStdPx`（比率 0.009/0.03/0.07、下限 $\text{unit} \times 0.0005$）。

### 検証

`ServerRendererProportionalTest.kt` を新規作成し、参照コーパス `renderer_proportional.json`（4 比率 `square`, `wide`, `pillar`, `vertical`）の全 336 値に対するアサートを実施した。

- `representative_size_px` (28 件), `amplitude_px` (84 件), `blur_std_px` (84 件), `stroke_width_px` (40 件) が **許容誤差 1e-9** で完全一致。
- 整数丸め項目 `segment_count` (20 件), `stroke_sample_count` (20 件), `speck_count` (60 件) が Banker's Rounding (`Math.rint(...).toInt()`) により **100% 完全一致**。

`gradle :app:testDebugUnitTest` （全 17 件）および `gradle :app:assembleDebug` が成功する。
`android/BUILD_NUMBER` は `148072`、`android/VERSION` は `1.48.0-android.1` を維持。

## 2026-07-23 web/server v2 追随 Phase 2b′ (比例系描画経路の配線と未実装解消)

契約 `antigravity-android-phase2-renderer.md` §10 に基づき、2b で追加された比例系関数を描画経路（`DefaultSvgRenderer.kt`, `ServerRendererGeometry.kt`, `ServerRendererStyle.kt`, `ServerRendererMaterial.kt`）へ完全配線し、ハードコードされていた旧絶対値関数・既定引数を削除・置換した。

### 配線および未実装事項の解消
1. **旧関数と既定値の完全除去**: `ServerRendererGeometry.getAmplitudePx` を削除し `amplitudePx` へ置換。`ServerRendererStyle.strokeAttrs` / `strokeWidth` から既定値 `= 1000.0` を削除。
2. **キャンバス `unit` (`min(width, height)`) の全伝鎖**: `DefaultSvgRenderer` から幾何・材質・スタイルの全描画処理へ `unit` を伝鎖。
3. **動的滲み Filter の集計と出力**: 静的 `blur-fine / blur-medium / blur-broad` を廃止し、`blurStdPx` から動的に `filter_id = "blur-${amp}-${int(std*10)}"` を集計し `<defs>` に出力する方式へ変更。
4. **質感 Filter の比例化**: `baseFrequency` を `unit` 反比例（`base * (1000.0 / unit)`）、変位量 scale を比例に更新。
5. **材質条件の適用**: 輪郭オフセット下限 `0.0035 * unit`（`Math.copySign` による符号保持）、輪郭 opacity 下限 0.5 (max 1.0)、speck opacity 下限 0.4 (max 1.0)、speck 個数の周長比例化。

### 検証
`ServerRendererProportionalWiringTest.kt` を追加し、実描画 SVG に対する 4 観点のアサートを実施した。
- **線幅比例**: 9 種の weight で `square` (unit 1000) と `pillar` (unit 200) の `stroke-width` が参照コーパスと 1e-9精度で一致。
- **揺らぎ振幅比例**: Wave 揺らぎの最大半径偏差比が 5.0 (±5% 許容) かつ上限（square 16.0 / pillar 3.2）以下。
- **滲み比例**: `<feGaussianBlur>` の `stdDeviation` が square で 6.0、pillar で 1.2 に動的変化。
- **材質比例**: pillar での speck 個数および輪郭オフセット下限 (0.7px) が SVG に正しく反映。

`gradle :app:testDebugUnitTest --rerun-tasks`（全 21 件）および `gradle :app:assembleDebug` が成功する。
`android/BUILD_NUMBER` は `148073` にインクリメント。

## 2026-07-23 web/server v2 追随 Phase 2c (`ServerStrokeEngine.kt` の新規作成と検証)

契約 `antigravity-android-phase2-renderer.md` §8 に基づき、`server/src/inku_server/stroke_engine.py` (438 行) を Kotlin へ完全移植し、新規ファイル `ServerStrokeEngine.kt` およびテスト `ServerStrokeEngineTest.kt` を作成・検証した。

### 移植における重要設計方針・アルゴリズム

1. **`_unit` は第 3 のハッシュ構成**:
   - `_hash01` や `_hash_to_unit` とは異なり、ハッシュ文字列は `"{seed}:{label}:{index}"`。
   - SHA-256 の先頭 8 バイトを **Unsigned Little-Endian 64-bit integer (`ULong`)** として解釈し、`2^64 - 1` (`18446744073709551615.0`) で除算して $[0.0, 1.0]$ の実数を返す。
2. **`synthesize_stroke` と `synthesize_along` の積分器の分離**:
   - 直線用 `synthesize_stroke` と任意中心線沿い `synthesize_along` は積分器の式が異なる。
   - `synthesize_along` では意図の歩幅 `step` をフィードフォワードし、バネ追跡器は残差のみを運ぶ構造となっており、曲線での内縮みを防ぐ。両者を共通化せず独立保持。
3. **負インデックス・継ぎ目・イベント窓の忠実な移植**:
   - 閉輪郭法線の前後の点参照で `(index - 1 + count) % count` を適用（Python の負インデックス対策）。
   - 閉輪郭の `_arc_length_parameters` は継ぎ目の一辺を `total` のみに加算（正規化後の末尾は 1.0 未満に保つ）。
   - `_event_map` は `3 until (count - 3)` の窓で最大 2 件まで発火して `break` する打ち切りロジックを再現。
   - `polygon_path` / `ring_path` 等の `path_d` 出力では Python 互換の偶数丸め (HALF_EVEN) を適用。

### 検証

`ServerStrokeEngineTest.kt` を新規作成し、参照コーパス JSON（4 ファイル）に対する完全整合テストを実施した。

- `stroke_engine_primitives.json`: `grammars` 10 種（完全一致）、`unit` 56 件（許容誤差 1e-12）、`smooth_noise` 24 件（許容誤差 1e-12）、`event_map` 16 ケース（並び含め完全一致）、`centerline` 3 ケース（許容誤差 1e-12）。
- `stroke_engine_latent_energy.json`: 3 seed × 21 点（許容誤差 1e-6）。
- `stroke_engine_synthesize_stroke.json`: 9 ケースの `samples` (1e-6), `outline` (1e-6), `event_count`, `burr_side`, `burr_opacity` (1e-9), `path_d` (文字列完全一致)。
- `stroke_engine_synthesize_along.json`: 5 ケースの `samples`, `left`, `right` (各点 1e-4), `path_d` (文字列完全一致)。

`gradle :app:testDebugUnitTest --rerun-tasks`（全 25 件）および `gradle :app:assembleDebug` が成功する。
`android/BUILD_NUMBER` は `148074` にインクリメント。`android/VERSION` は `1.48.0-android.1` を維持。

## 2026-07-23 web/server v2 追随 Phase 2d (線の筆致化 `stroke-engine-v1`)

契約 `antigravity-android-phase2-renderer.md` §8 に基づき、`weight == "rotring"` 以外の `primitive == "line"` の描画分岐を `ServerStrokeEngine.synthesizeStroke` へ接続し、可変幅輪郭 `<path>` を保持するグループ `<g class="stroke-engine-v1 controls-N events-M">` の生成へ移行した（`rotring` は従来の幾何線 `<line>` / `<polyline>` を維持）。

### 実装およびシード計算の完全同期

1. **`DefaultSvgRenderer.kt` の `line` 筆致化**:
   - `rotring` 以外の `line` 描画で `renderHandStroke` を呼出し、`stroke-engine-v1` グループを構成。
   - 変奏あり（`needsPathVariation`）の線では、1 回目の `synthesizeStroke` (サンプル数 39) でグループの `class` 属性（`controls-39 events-M`）を決め、2 回目の `synthesizeStroke`（サンプル数 `centerline.size`）で得た各点幅列を `outlineForCenterline` に渡して帯輪郭 `<path>` を生成。
2. **Python サーバー `_seed_for_instruction` とのシード文字列一致**:
   - `serverInstructionJson` のキー順序、`from_` キー名、`variation` フィルタリング（変奏なし `line` は `null`）、`null` フィールド（`center`, `radius`, `at`, `relation`, `surface` 等）を Python Pydantic `model_dump(mode="json")` と完全一致させた。
   - `renderSeed` 付与時の `:render:{renderSeed}` 連結および Little-Endian Unsigned 64-bit (`ULong`) ハッシュ解釈の完全同期。
3. **64-bit シードのフォーマットおよび変奏ハッシュ修正**:
   - `ServerStrokeEngine.kt` の `unitHash` で `$seed` を符号なし 64-bit 整数文字列（`seed.toULong().toString()`）としてフォーマットするよう修正（Python 側の `f"{seed}:{label}:{index}"` と完全致）。
   - `ServerRendererGeometry.kt` の `seedToInt` による 32-bit オーバーフロー `hashCode()` 破壊を解消し、`seedToLong` / `hash01` / `signedHash` / `sampleOffset` / `xorSeed` (`seed ^ 0x9E37`) で 64-bit シード数値を保持。

### 検証

`DefaultSvgRendererPhase2dTest.kt` を新規作成し、参照コーパス SVG に対する完全一致検証を実施した。

- `02_line_brush.svg`: `stroke-engine-v1 controls-39 events-2` 属性および `path d` 座標列が参照 SVG と **完全一致**。
- `09_line_white.svg`: `stroke-engine-v1 controls-39 events-0` 属性および変奏中心線帯の `path d` 座標列が参照 SVG と **完全一致**。
- `05_circle_rotring.svg` (Rotring 線の検証): `stroke-engine-v1` グループを生成せず、従来の幾何線 `<line>` が正しく生成されることを確認。

`gradle :app:testDebugUnitTest --rerun-tasks`（全 28 件）および `gradle :app:assembleDebug` が成功する。
`android/BUILD_NUMBER` は `148075` にインクリメント。`android/VERSION` は `1.48.0-android.1` を維持。

## 2026-07-23 web/server v2 追随 Phase 2e (閉図形の輪郭帯化 `contour-stroke-v1`)

契約 `antigravity-android-phase2-renderer.md` §8 に基づき、`weight != "rotring"` の閉図形（`circle`, `ellipse`, `square`, `triangle`, `polygon`）の輪郭を `contour-stroke-v1` の一筆の帯（`fill-rule="evenodd"` 2 サブパス）へ移行した（`rotring` は従来の幾何要素を維持）。

### 実装およびシード計算の完全同期

1. **64-bit seed 切り詰めの解消と一貫化**:
   - `ServerRendererGeometry.kt` / `ServerRendererMaterial.kt` / `DefaultSvgRenderer.kt` から `seedToInt`（32-bit 切り詰め）を完全廃止し、`Long` (符号なし 64-bit ビット表現) のままシードを保持・伝搬。
   - `renderer_seed_range.json` の参照値（`stroke_engine_unit`, `renderer_hash01`, `renderer_hash_to_unit`, `instruction_seed`）を検証する parity テストを追加し、符号なし 64-bit シードの決定性と完全一致を実証。
2. **`DefaultSvgRenderer.kt` の閉図形帯化**:
   - `usesHandStroke(weight)` (`weight != "rotring" && weight in GRAMMARS`) の時、`contour-stroke-v1` の帯を生成。
   - 変奏なし（`variation == null`）の場合：`strokeSampleCount` に基づき標本化。
   - 変奏ありの場合：`segmentCount` に基づき標本化し、多角形の各辺には辺ごとのシード（`seed + (i + 1) * 7919`）および代表寸法振幅 `amp` を適用。
   - 本体要素は `region_fill` の判定（`surface` 指定時 `false`）に従い `fill` / `stroke` 属性を差し替え（`solid` 以外は `stroke-width` を 0.42 倍）。
   - `drypoint` の場合は標本ごとの法線 `centerlineNormals` に基づく burr ポリゴンを付与。

### 検証

`DefaultSvgRendererPhase2eTest.kt` および `ServerRendererGeometryTest.kt` を作成・拡張し、参照コーパス SVG に対する一致検証を実施した。

- `01_circle_pen.svg`, `07_circle_wave.svg`, `08_circle_perlin.svg`: `contour-stroke-v1` の `class` 属性および `path d` 座標列が参照 SVG と **完全一致**。
- `05_circle_rotring.svg`: 帯を形成せず `<circle>` のみ生成されることを確認。
- `03_square_filled.svg`, `06_surface_hatch.svg`: `contour-stroke-v1` の `class` 属性が参照 SVG と一致。

`gradle :app:testDebugUnitTest --rerun-tasks`（全 35 件）および `gradle :app:assembleDebug` が成功する。
`android/BUILD_NUMBER` は `148076` にインクリメント。`android/VERSION` は `1.48.0-android.1` を維持。

## 2026-07-23 web/server v2 追随 Phase 2f (面質感・ハッチ描画 `surface-stroke-v1` + 弧描画 `arc-stroke-v1` 完全同期)

契約 `antigravity-android-phase2-renderer.md` §8 に基づき、面質感・ハッチ描画（`surface-stroke-v1`）および弧描画（`arc-stroke-v1`）の Android レンダー完全同期を実施した。

### 実装の詳細

1. **面質感・ハッチ描画 (`renderSurfaceVectors`)**:
   - `surface` 指定時のハッチ線・点配置グループを出力。`class="surface-stroke-v1 hatch-spacing-..."` を内部要素（`<path>` または `<line>`）へ付与。
   - `rotring` 以外の筆致属性（`pencil`, `pen`, `marker`, `crayon` 等）適用時は `ServerStrokeEngine.synthesizeAlong` による手描線（`hatchStroke`）へ変換し、`contourStrokePath` で描画。
   - 形状に応じたスキャン線切断アルゴリズム（`surfaceScanlineSegments`）を実装（`circle`, `ellipse`, `square`, `triangle`, `polygon`, `arc`, `cloudform` のバウンディングボックスおよびスキャン交点算出）。
2. **弧描画 (`renderArcHandStroke`)**:
   - `arc` の手描ストローク（`arc-stroke-v1`）を生成。意図線（`polyline` / `path`）と輪郭ストローク（`contourStrokePath`）を順序正しく出力。
   - `arcPointsWithVariation` の端点固定契約（`basePoints[0]` および `basePoints[last]` のピン固定と `i / last` によるパラメータ化）を完全同期。
3. **材質アウトライン (`ServerRendererMaterial.kt`)**:
   - `circleOutline`, `ellipseOutline`, `rectOutline`, `arcOutline` の描画要素に `class="material-outline"` を追加し、Python の `s1` マテリアルインテンシティレベル（`offsetGain = 2.8`, `opacityGain = 1.8`, `offsetFloor = 0.0035 * unit`, `opacityFloor = 0.50`）と整合。
4. **シードおよび座標計算の厳格一致**:
   - Pydantic モデルエイリアスの JSON シリアライズ仕様と同期し、`serverInstructionJson` では `"from_"`、`surfaceSeed` では `"from"` を厳格適用。
   - `synthesizeAlong` において `closed = false` 時の端点（`samples[0]` および `samples[last]`）を `points[0]` / `points[last]` へピン固定。

### 検証

`DefaultSvgRendererPhase2fTest.kt` を作成・拡張し、参照コーパス 10 種の SVG に対する完全パリティ検証を実施した。

- **参照 SVG パリティ**: 全 10 参照 SVG（`01_circle_pen.svg`, `02_line_brush.svg`, `03_square_filled.svg`, `04_arc_crayon.svg`, `05_circle_rotring.svg`, `06_surface_hatch.svg`, `07_circle_wave.svg`, `08_circle_perlin.svg`, `09_line_white.svg`, `10_arc_wave.svg`）において構造（要素数・順序・`class` 属性）が一致し、うち 4 件（`03_square_filled.svg`, `04_arc_crayon.svg`, `06_surface_hatch.svg`, `10_arc_wave.svg`）においては `path d` 座標列も参照 SVG と **完全一致**。
- **Engine 10 到達とバージョン更新**: 2f 完了に伴い `render_engine_version` を `"10"` に更新。`android/VERSION` は `2.0.0-android.1` に採番更新された。
- `gradle :app:testDebugUnitTest --rerun-tasks`（全 44 件のユニットテスト）が 100% 成功。
- `gradle :app:assembleDebug` が成功し、`android/BUILD_NUMBER` は `148077` にインクリメント。

## 2026-07-23 web/server v2 追随 Phase 2g (雲形輪郭・touching 劣弧再構成・region/relation 解決順序完全同期 & 2f 積み残し是正)

契約 `antigravity-android-phase2-renderer.md` §8 に基づき、Phase 2 の最終段となる 2g (雲形輪郭・`touching` 劣弧再構成・region → relation 解決順序の是正・2f 積み残し是正) を完了した。

### 実装および是正の詳細

1. **2f 積み残しの是正 (⓪)**:
   - テストコード内に残っていた存在しないカタログ ID (`"sumi"`, `"sumi_traditional"`) 計 11 箇所を `default` へ修正し、全テストの通過を確認。
   - 未知カタログ ID に対する挙動方針として、Android ネイティブアプリの安定稼働と画面表示の堅牢性を担保するため `ColorCatalogs.get()` による `default` への決定性フォールバック方針を維持・ドキュメント化。
   - `ANDROID_SPEC.ja.md` および `ANDROID_SPEC.md` における 2f 節の記述誤差（参照 SVG の列挙漏れ、文字列一致と構造一致の区分、engine 10 到達および `2.0.0-android.1` バージョン表記）を正確に訂正。
2. **雲形の輪郭生成 (`ServerRendererGeometry.kt`)**:
   - `cloudform.py` より `generateCloudformContour`, `sampleClosedCatmullRom`, 1/f 基底, 49 点閉 Bezier, 自己交差・曲率・凹み制限アルゴリズムを移植。
3. **`touching` 劣弧再構成と Performance Resolution 順序の同期 (`DefaultSvgRenderer.kt`)**:
   - `resolvePerformanceScore` を `DefaultSvgRenderer` の描画前処理に組み込み、region 配置 (`resolveAtRegion`) を先行処理した上で relation 解決 (`resolveRelation`: `touching`, `along`, `cutting`, `between`, `not_touching`) を追随させる正当な解決順序（v1.94 双弧修正）を完全移植。
   - `touching` において `minorArcDelta` と `arcFromEndpointsAndSagitta` により接点を保持した劣弧再構成を同期。

### 検証

`app/build/test-results/testDebugUnitTest/*.xml` の自力集計により、全 45 件のユニットテストが 100% 通過（参照 SVG 10 件のパリティと構造一致、`05_circle_rotring.svg` の帯非形成、`cloudform` の決定性・生成テストを含む）。
`render_engine_version` は engine 10 到達済みの `"10"` を維持。
`gradle :app:assembleDebug` が成功し、`android/BUILD_NUMBER` は `148078` にインクリメント。`android/VERSION` は `2.0.0-android.1` を維持。

## 2026-07-23 web/server v2 追随 Phase 2g′ (雲形輪郭・劣弧幾何 Flag・touching 双弧・参照 SVG パリティ同期)

契約 `antigravity-android-phase2-renderer.md` §8 Phase 2g′ に基づき、Python 参照実装 (`renderer_cloudform_and_relations.json` および参照 SVG 11〜14 `11_cloudform_pencil.svg`, `12_cloudform_rotring.svg`, `13_touching_arcs.svg`, `14_region_then_relation.svg`) と Android レンダリングエンジンの同調を実施した。

### 実施・是正の詳細

1. **劣弧描画ジオメトリ完全同調 (`ServerRendererGeometry.kt`)**:
   - `arcPathD` を Python サーバー `renderer.py:3493-3504` と完全に同一の数式（`minorArcDelta` および `delta > 0.0` のとき `sweep = 0`, `delta <= 0.0` のとき `sweep = 1`）へ同調。
   - `energyLateral` 参照テーブルを inline `when` 表から `GRAMMARS[weight]` 定数表参照へ一元化。
2. **手描きストローク・ID階層・`touching` 反転是正 (`DefaultSvgRenderer.kt`)**:
   - `performedArcSagitta` および `canvasEndpointGeometry` での弧のサンプル点計算時の Y 座標符号 (`cy - r * sin(rad)`) を Y 軸下向きスクリーン座標系へ修正し、`touching` 劣弧再構成での双弧膨らみ方向の反転を解消。
   - `primitive == "cloudform"` レンダリング時に `<path class="cloudform contour-v1 stroke-engine-touch" ...>` 属性を付与。
   - `svgProfile == "editable"` 時に最外周へ `<g id="instruction_...">` および `<g id="mark_...">` 階層構造を出力。
3. **テスト検証基盤 (`ServerRendererCloudformAndRelationsTest.kt`)**:
   - 正規表現 `d="([^"]+)"` を `\bd="([^"]+)"` へ改修し、`<metadata id="...">` 等の `id` 属性に対する誤マッチを完全に排除。
   - `renderFromIndexEntry` ヘルパーで `score` オブジェクトに `render_seed` を正しく注入。

### 検証結果

- `gradle :app:testDebugUnitTest --rerun-tasks` により全 54 件の単体テストが 100% 通過 (PASS)。
- `gradle :app:assembleDebug` が成功し、`android/BUILD_NUMBER` は `148079` にインクリメント。`android/VERSION` は `2.0.0-android.1` を維持。

## 2026-07-24 web/server v2 追随 Phase 2g″ (雲形輪郭法線符号・雲形パリティ検証厳格化 & 2g′ 誤記訂正)

契約 `antigravity-android-phase2-renderer.md` §8 Phase 2g″ (差し戻し修正) に基づき、雲形輪郭の法線符号条件の修復と、雲形パリティ検証の厳格化を実施した。

### 実施・是正の詳細

1. **雲形輪郭の法線符号修正 (`ServerRendererGeometry.kt:881`)**:
   - 法線方向の反転判定条件を `if (nx * towardCenterX + ny * towardCenterY > 0)` から `if (nx * towardCenterX + ny * towardCenterY < 0)` （`server/cloudform.py:229` と同等）に反転修正。これにより変位方向が外側への膨らみから内側へのくびれ（凹み）へと正しく修復された。
2. **`DefaultSvgRenderer` の `cloudform` シード導出修復 (`DefaultSvgRenderer.kt:327`)**:
   - `cloudform` レンダリング時の `performanceSeed` 引数を `renderSeed` 直渡しから `seedForInstruction(ins, renderSeed)` に修復。
3. **雲形パリティテストの厳格化と誤実装での失敗検証 (`ServerRendererCloudformAndRelationsTest.kt`)**:
   - `testCloudformContourParity` の許容誤差 `0.05` を撤去し、全 14 ケースの全 49 点に対して `1e-9` 許容誤差および `<path d>` 文字列完全一致を規定。
   - `testReferenceSvgParity11To14` にて `11_cloudform_pencil.svg` および `12_cloudform_rotring.svg` に対する `<path d>` 文字列完全一致検証を追加。
   - 法線符号修正前の状態でテストを実行し、`testCloudformContourParity` (hair-plain Point 11: `expected:<0.531388453> but was:<0.53138964464791>`) および `testReferenceSvgParity11To14` (`11_cloudform_pencil` path d 不一致) が意図通り失敗することを確認・実証。
4. **ドキュメント誤記載の訂正**:
   - Phase 2g′ の節において、参照 SVG ファイル名（`11_cloudform_filled.svg` → `11_cloudform_pencil.svg`、`12_cloudform_stroke.svg` → `12_cloudform_rotring.svg`、`14_cloudform_surface.svg` → `14_region_then_relation.svg`）および過大なパリティ一致表現を訂正。

### 検証結果

- `render_engine_version` は `"10"` を維持。
- `app/build/test-results/testDebugUnitTest/*.xml` の集計により、全 54 件の単体テスト（12 ファイル）が 100% 通過 (PASS)。
- `gradle :app:assembleDebug` が成功し、`android/BUILD_NUMBER` は `148080` にインクリメント。`android/VERSION` は `2.0.0-android.1` を維持。

## 2026-07-24 web/server v2 追随 Phase 3a (Stage 1.5 展開フィルタ本体・プロファイル・構図族・決定性選出の追随)

契約 `antigravity-android-phase3-expander.md` §8 Phase 3a に基づき、Stage 1.5 展開層の核心部である展開フィルタ本体（`_expand_ja` / `_expand_en`）およびプロファイル判定・動的焦点置換・カテゴリ計画・候補選出・構図族適用の Android 移植を完了した。

### 実装および追随の詳細

1. **展開フィルタ本体とプロファイル判定 (`WebDdlExpander.kt`)**:
   - `expandIntermediateDdl` の引数シグネチャを拡張し、将来の Phase 3b/3c/3d 用パラメータ（`tenkei`, `focus`, `variationAmplitude`, `variationSeed`, `variationReport`, `enablePlugins`, `pluginInstructionsPresent`）を受容できるように構造化。
   - `_profile_ja` / `_profile_en` による強弱レベル（`intensity`）、タグ集合（`tags`）、構図モード（`mode`）の決定性判定を同調。
   - `_reframe_static_center_ja` / `_reframe_static_center_en` により DDL 本文中の静的中央表現（`画面中央` / `near the center` 等）を `_dynamic_focus_*` のハッシュ選定焦点へ決定的に置換。
2. **決定性選出とハッシュ互換性**:
   - SHA-256 ハッシュの先頭 8 バイトを Big-Endian 64bit 無符号整数（`ULong`）として計算する Python `_seed` 互換ハッシュ関数を実装。
   - `varySeed` 文字列化において `java.lang.Long.toUnsignedString` を使用し、2^63 以上の符号なし 64-bit 整数が負の数へずれる問題を解消。
   - `_category_plan` / `_cap_category_plan` によるカテゴリ構造計画（構造・音楽・絵画の採用数）と `_select_category` / `_pick` によるハッシュ順選出、および `_apply_composition_family_*` による構図族（`vertical_rhythm`, `horizontal_strata`, `radial_concentric` 等）の文面置換を完全移植。
3. **Phase 3a コーパステスト基盤 (`WebDdlExpanderPhase3aTest.kt`)**:
   - 参照コーパス `ddl_expand.json` を動的読み込み、Phase 3a 対象の 7 ケース（`A-base-ja`, `A-base-en`, `B-context-differs`, `B-context-none`, `B-vary-seed-0`, `B-vary-seed-12345`, `B-vary-seed-9223372036854775809`）において出力文字列が完全一致（`assertEquals`）することを検証。

### 検証結果

- `render_engine_version` は `"10"` を維持（描画層には一切変更なし）。
- `app/build/test-results/testDebugUnitTest/*.xml` の集計により、全 58 件の単体テスト（既存 54 件 + Phase 3a テスト 4 件）が 100% 通過 (PASS)。
- `gradle :app:assembleDebug` が成功し、`android/BUILD_NUMBER` は `148081` にインクリメント。`android/VERSION` は `2.0.0-android.1` を維持。









## 2026-07-24 web/server v2.4.8 追随 Phase 2h (マスターグリッド・render engine 11)

契約 `antigravity-android-phase2h-master-grid.md` に基づき、web/server が engine 11 で宣言した
**書き出しのマスターグリッド**（小数 6 桁固定）へ Android の数値整形を追随させた。
**幾何の計算は一切変えていない。変えたのは数値を文字列にする箇所だけである。**

### 実装の詳細

1. **グリッドの宣言 (`ServerRendererGeometry.kt`)**:
   - `MASTER_GRID_DECIMALS = 6` を定数として宣言し、`fmt` を `"%.3f"` から
     `"%.${MASTER_GRID_DECIMALS}f"`（`Locale.US` 明示）へ変更。**末尾のゼロは詰めない。**
   - `-0.000000` を `0.000000` へ寄せる（server の `master_grid.py` が明示的に潰している符号付きゼロ）。
2. **重複の削除 (`DefaultSvgRenderer.kt`)**:
   - 同一実装だった `fmt3` を削除し、`fmt` へ寄せた。**重複を残すと呼び忘れが無言で通る。**
   - `class="hatch-spacing-%.3f"` は識別子であり座標ではないので、3 桁表記のまま残す
     （server `renderer.py:2190` と同じ）。
3. **単一地点での強制 (`DefaultSvgRenderer.kt`)**:
   - `buildString` で組み上げた SVG に対し `applyMasterGrid` を一度だけ当てる。
     server の `renderer.py::_apply_master_grid` と同じ構えで、除外属性も同じ
     `version` / `class` / `id` の 3 つ。
   - **Kotlin の `Double.toString()` は素で埋め込むと `1.0E-5` のような指数表記を出す**ため、
     この保険が無いとそこだけグリッドから外れる。
4. **ストロークの座標 (`ServerStrokeEngine.kt`)**:
   - `formatCoord` の `BigDecimal.setScale(3, HALF_EVEN)` を `ServerRendererGeometry.fmt` へ差し替え、
     `path d` を 6 桁固定へ同期。
5. **雲形の輪郭 (`ServerRendererGeometry.kt`)**:
   - `closedCatmullRomPath` は **server の `cloudform.py:134,143` が内部で `.3f` に量子化している**
     仕様をそのまま写し、局所の 3 桁整形を保ったうえで `applyMasterGrid` が 6 桁へ整える。
     ここを 6 桁で直に書くと server と 1 桁ずれる。
6. **版の申告**: `render_engine_version` を `"10"` → `"11"`。

### 検証結果

- `app/build/test-results/testDebugUnitTest/*.xml` の自力集計で **61 件 / failures 0 / errors 0**
  （ベースライン 58 件 + 判別テスト 3 件）。着手時点で赤だった 12 件はすべて緑になり、
  **その 12 件の assert は 1 つも書き換えていない**。
- **判別テスト 3 本は、それぞれ意図した摂動で落ちることを確認済み**:
  ① `MASTER_GRID_DECIMALS` を 6 → 5 にすると `testEveryEmittedNumberSitsOnMasterGrid` が落ちる
  ② 整数もグリッドに載せると `testIntegersRemainIntegers` が落ちる
  ③ `Locale.US` を外すと `testLocaleIndependence` が落ちる。
- **整形の忠実性を実測**: `String.format(Locale.US, "%.6f", v)` と、二進値そのものを見る
  `BigDecimal(v).setScale(6, HALF_EVEN)`（Python の `f"{v:.6f}"` と同じ意味）を
  0〜1000 の乱数 200 万件で突き合わせ、**不一致 0 件**。JVM の整形が Python と食い違わないことを
  この範囲で確認した。
- `android/VERSION` は `2.0.0-android.1` を維持、`android/BUILD_NUMBER` は `148081` のまま
  （Gradle の自動採番は動いていない）。変更は `android/` のみで、server / web / cli / shared は無変更。

## 2026-07-24 web/server v2 追随 Phase 3b (Stage 1.5 変奏 Variation の追随)

契約 `antigravity-android-phase3-expander.md` §8 Phase 3b に基づき、Stage 1.5 変奏機能（`build_variation_plan`, `_variation_ranked_axes`, `_variation_base_offset`, `_shift_*`, `_apply_count_axes`, `_variation_moved_axes`, `_resolve_focus_id`）の Android 移植を完了した。

### 実装および追随の詳細

1. **変奏構造と定数・軸の定義 (`WebDdlExpander.kt`)**:
   - `VariationPlan` データクラスおよび変奏強度 (`small`, `medium`, `large`)、7 軸 (`type_swap`, `count`, `touch`, `focus`, `color`, `composition`, `type_family`) と階層 Tier、強度別軸範囲のマップを定義。
   - `buildVariationPlan` / `variationRankedAxes` / `variationBaseOffset` による決定的な変奏プラン生成を実装。
2. **符号なし 64-bit シードハッシュのキー固定**:
   - シード値の文字列化（ハッシュキー `$amplitude:${java.lang.Long.toUnsignedString(seed)}` 等）に `java.lang.Long.toUnsignedString` を使用し、2^63 以上の符号なし整数で負の数印字によりキーがずれる問題を完全防止。
3. **実効変奏プランと決定点シフト適用**:
   - `effectiveVariationPlan` による実出力差分比較と決定論的オフセット調整・代替軸探索を移植。
   - 各決定点 (`AXIS_COLOR`, `AXIS_TOUCH`, `AXIS_COMPOSITION`, `AXIS_TYPE_SWAP`, `AXIS_COUNT`, `AXIS_TYPE_FAMILY`, `AXIS_FOCUS`) において `shiftChoice` / `shiftCategoryCount` / `shiftCategoryFamily` / `resolveFocusId` を適用。
4. **`variation_report` の動的生成**:
   - 出力に実際に変化を生じた軸のみを検出・抽出する `variationMovedAxes` を移植し、`variationReport` マップに `moved_axes` および `resolved_focus` を設定。
5. **Phase 3b コーパステスト基盤 (`WebDdlExpanderPhase3bTest.kt`)**:
   - 参照コーパス `ddl_expand.json` の 3b 対象 16 ケース（`A-variation-*` 8件, `B-variation-*` 3件, `B-focus-*` 5件）において出力文字列が完全一致（`assertEquals`）し、`variation_report` の `moved_axes` / `resolved_focus` が期待値と一致することを自動検証。

### 検証結果

- `render_engine_version` は `"11"` を維持（本 Phase は Stage 1.5 のため描画層には触れない）。
- `app/build/test-results/testDebugUnitTest/*.xml` の自力集計により、全 62 件の単体テスト（既存 61 件 + Phase 3b 新設 1 件 [16ケース内包]）が 100% 通過 (PASS / Failures 0 / Errors 0)。
- `gradle :app:assembleDebug` が成功し、`android/BUILD_NUMBER` は `148082` にインクリメント。`android/VERSION` は `2.0.0-android.1` を維持。

## 2026-07-25 web/server v2 追随 Phase 3d (組み込み Nature プラグイン展開の追随)

契約 `antigravity-android-phase3-expander.md` §8 Phase 3d に基づき、組み込み nature プラグイン展開機能（`Nature.風` / `Nature.うねり` / `Nature.無風` および英語表現 `wind` / `undulation` / `stillness` / `calm`）の Android 移植を完了した。

### 実装および追随の詳細

1. **Nature プラグイン正規表現と単語抽出 (`WebDdlExpander.kt`)**:
   - `NATURE_PLUGIN_RE` (`Nature.(風|うねり|無風|wind|undulation|stillness|calm)`) を定義し、`naturePluginTerms` により出現キーワードから `"wind"`, `"undulation"`, `"stillness"` のカテゴリタグ集合を決定的に抽出。
2. **文削除とマクロ構文結合**:
   - `dropNaturePluginSentences` により `NATURE_PLUGIN_RE` にマッチする文を除去し、言語 (`ja` / `en`) に応じた既定文末処理 (`joinSentences`) で再構成。
   - `applyNaturePluginMacros` により、抽出されたタグおよび言語に応じて適切な自然言語マクロ（「全体の反復配置を波打つ軌跡に沿わせる。揺らぎは大きくゆっくり。」等）を決定論的に挿入。
3. **展開パイプラインエントリポイントへの組み込み**:
   - `expandIntermediateDdl` の冒頭（`sanitized` 生成直後）で `applyNaturePluginMacros` を呼び出すよう変更（`enablePlugins=true` の場合にのみ展開、`false` の場合は素通り）。
4. **Phase 3d コーパステスト基盤 (`WebDdlExpanderPhase3dTest.kt`)**:
   - 参照コーパス `ddl_expand.json` の 3d 対象 3 ケース（`A-plugin-enabled`, `B-plugin-instructions-present`, `A-plugin-disabled`）において出力文字列が完全一致（`assertEquals`）することを確認。
   - `testNaturePluginMacroSensitivityToAvoidTautology` を追加し、`enablePlugins=false` 時に `A-plugin-enabled` の出力が変わることを検証（恒真テスト回避）。

### 検証結果

- `render_engine_version` は `"11"` を維持（本 Phase は Stage 1.5 のため描画層には触れない）。
- `app/build/test-results/testDebugUnitTest/*.xml` の自力集計により、全 64 件の単体テスト（既存 62 件 + Phase 3d 新設 2 件）が 100% 通過 (PASS / Failures 0 / Errors 0)。
- `gradle :app:assembleDebug` が成功し、`android/BUILD_NUMBER` は `148083` にインクリメント。`android/VERSION` は `2.0.0-android.1` を維持。

## 2026-07-25 render engine 12 追随 段 4a (ServerStrokeEngine の脱・規則化)

契約 `antigravity-android-engine12.md` §4a に基づき、`ServerStrokeEngine.kt` の脱・規則化（エンベロープの置換、`ToolGrammar` への `gesture` 追加、中心線ジェスチャの合成、長さ基準の補正イベント、`wild` 引数の追加）および `ServerStrokeEngineTest.kt` のテスト追随を完了した。

### 実装および追随の詳細

1. **ToolGrammar およびツールの拡張 (`ServerStrokeEngine.kt`)**:
   - `ToolGrammar` に 10 番目のフィールド `gesture: Double` を追加し、全 10 種類のツール文法に engine 12 の値を反映。
   - `WILD_GAIN = 3.5` および `GESTURE_EDGE = 0.16` を定義。
2. **脱・規則化関数の追加**:
   - `smoothNoiseSalted`: 明示 salt と周波数で独立乱数系列を生成する 4 番目のハッシュ関数。
   - `edgeWindow`: 端点のみレイズドコサインで落とし中央を 1.0 に保つ端点窓関数（旧固定サイン山 `max(0, sin(pi t))` の置換）。
   - `swell`: ストロークごとの太さ中心の低周波変調関数。
   - `gestureWave`: 低周波 2D 中心線揺らぎ関数。
3. **ストローク合成の修正 (`synthesizeStroke`, `synthesizeAlong`)**:
   - `synthesizeStroke` に `wild: Boolean = false` を追加し、`gestureAmp` による中心線変形を適用。
   - エンベロープを `edgeWindow(t) * swell(t, seed)` へ変更（`synthesizeAlong` の閉輪郭は `swell(t, seed)`）。
   - `correction` イベントの振幅補正を標本インデックス剰余 `i % 5` から長さ基準の `correction-kick` ハッシュへ変更。
4. **単体テストおよびミューテーション検証 (`ServerStrokeEngineTest.kt`)**:
   - `testPrimitivesParity` / `testSynthesizeStrokeParity` / `testSynthesizeAlongParity` の parity テストに追随（`gesture`, `wild_gain`, `gesture_edge`, 4 関数の標本および `wild` パラメータ入力）。
   - `testWildPairingDivergenceAndIdentity` を追加し、`rotring` で `flat` と `wild` が完全一致すること、`pencil` で `gesture_off` と `_wild` が異なることを検証。
   - `swell` に `1e-6` のミューテーションを与えた際、対象 3 テストが意図通り全て失敗することを確認・検証済み。

### 検証結果

- `render_engine_version` は `"11"` を維持（4c の最後のコミットで `"12"` に更新）。
- `app/build/test-results/testDebugUnitTest/*.xml` の自力集計により、全 65 件の単体テストのうち 64 件成功、1 件失敗（SVG構造比較。段 4b で解決予定）、スキップ 0 件。`ServerStrokeEngineTest` の 5 件は 100% 成功。
- 変更は `android/` 配下のみ。

## 2026-07-25 render engine 12 追随 段 4b (材質アウトライン層の移植と完全整合)

契約 `antigravity-android-engine12.md` §4b に基づき、材質アウトライン層（`<polyline class="material-outline">` への置換、ジェスチャ中心線追随、可変 dasharray 列生成、蛇行オフセット、非一様粒）を Android 描画パイプラインへ完全移植した。

### 実装および追随の詳細

1. **材質アウトライン層の拡張 (`ServerRendererMaterial.kt`)**:
   - 1D Value Noise (`valueNoise1d`) および `hash01` (SHA-256 先頭4バイト) による独立乱数系列生成を移植。
   - ジェスチャ後の中心線に追随する `offsetPolyline` および全周にわたって非周期的な破線をつくる `variedDashPattern` を実装。
   - 直線要素描画において `<line>` 3本出力を `<polyline class="material-outline">` 3本出力へ移行。
2. **描画パイプライン接続 (`DefaultSvgRenderer.kt`)**:
   - `renderHandStroke` から `ServerRendererMaterial.lineGroup` を呼ぶ際、ジェスチャ後の中心線座標列 (`materialCenterline`) を正しく伝達。
   - `rotring`（`05_circle_rotring`）および雲形（`11_cloudform_pencil`, `12_cloudform_rotring`）は幾何要素のままとし、バイト一致を維持。
3. **SVG コーパステスト完全緑化**:
   - 着手時点で失敗していた SVG 11 件を含むテスト全件が緑に復帰（`testAllReferenceSvgStructureParity`, `testReferenceSvgParity11To14` を含む）。
   - `class="material-outline"` が `<polyline>` にのみ付与され `<line>` には付与されないことを検証。

### 検証結果

- `render_engine_version` は `"11"` を維持（4c の最後のコミットで `"12"` に更新）。
- `app/build/test-results/testDebugUnitTest/*.xml` の自力集計により、全 65 件の単体テストが **100% 成功 (PASS 65 / Failures 0 / Errors 0 / Skipped 0)**。
- `gradle :app:assembleDebug` 成功により `android/BUILD_NUMBER` は **`148085`** にインクリメント。

## 2026-07-25 render engine 12 追随 段 4c (wild の結線と render_engine_version="12" 昇格)

契約 `antigravity-android-engine12.md` §4c に基づき、`wild` フラグの配線（`line` プリミティブ専用）および `render_engine_version` の `"12"` への昇格を完了した。

### 実装および追随の詳細

1. **`wild` フラグのパイプライン接続 (`DefaultSvgRenderer.kt`)**:
   - `score` JSON の `render_wild` / `wild` フラグを読み取り、`renderInstruction` → `renderHandStroke` → `ServerStrokeEngine.synthesizeStroke(..., wild = wild)` へ配線。
   - `line` プリミティブのみに適用し、円・矩形・弧・ハッチ等の `synthesizeAlong` や輪郭には通さない仕様を維持。
2. **`render_engine_version` の更新**:
   - `DefaultSvgRenderer.kt` の出力メタデータにおいて `render_engine_version` を `"11"` から **`"12"`** へ更新。
3. **判別テストの追加 (`DefaultSvgRendererPhase2fTest.kt`)**:
   - `testWildPairingDivergenceAndIdentity` を追加。
   - 同一 Score 条件下で `15_line_brush_wild` が `02_line_brush` と異なること（`assertNotEquals`）、および `16_circle_pen_wild` が `01_circle_pen` と**バイト完全一致**すること（`assertEquals`）を検証。

### 検証結果

- `app/build/test-results/testDebugUnitTest/*.xml` の自力集計により、全 66 件の単体テストが **100% 成功 (PASS 66 / Failures 0 / Errors 0 / Skipped 0)**。
- `gradle :app:assembleDebug` 成功により `android/BUILD_NUMBER` は **`148086`** にインクリメント。

## 2026-07-25 render engine 12 追随 段 4d (rh3 移行・Room 保存・UI トグル統合)

契約 `antigravity-android-engine12.md` §4d に基づき、エディション ID の `rh3` 移行、Room データベース連携、および UI 設定トグルの統合を完了した。

### 実装および追随の詳細

1. **エディション ID `rh3` への移行 (`LocalFallbackPipeline.kt`)**:
   - ハッシュ計算処理 `renderHash` を `rh3` に更新。
   - ペイロードを 7 キー（`render_color_catalog_id`, `render_engine_id`, `render_engine_version`, `render_seed`, `render_wild`, `score`, `version`）の昇順 canonical JSON に統一。
   - `grep_search` による全検索で `rh2` がコードベース内に一切残存していないことを確認。
2. **`rh3` 固定実測期待値テスト (`ServerScoreParityTest.kt`)**:
   - `testRenderHashParity` において §3.5 で指定された 4 つの実測期待値との一致を検証：
     - `render_wild` 未設定: `rh3:44cf760dc769c1e04ea8187d602120401c29cdea58d6a3bcc08ea428179e9694`
     - `render_wild = false`: `rh3:44cf760dc769c1e04ea8187d602120401c29cdea58d6a3bcc08ea428179e9694`
     - `render_wild = true`: `rh3:842f46d67af6a696001f90ccd29367a8b65888cd8ea922e67ecb4d82f7c139e2`
     - `render_wild = false` / engine `"11"`: `rh3:d1b1c9e25a031429e931ae6d8575dbda538bb78e8862a7ace337d2077799e8b6`
3. **Room スキーマ拡張とマイグレーション (`HistoryItemEntity.kt`, `InkuDatabase.kt`)**:
   - `HistoryItemEntity` に `renderWild: Boolean? = null` を追加。
   - `InkuDatabase` を `version = 4` へ更新し、`MIGRATION_3_4` (`ALTER TABLE history_items ADD COLUMN render_wild INTEGER`) を追加。
4. **UI トグルスイッチ配置 (`InkuViewModel.kt`, `InkuApp.kt`)**:
   - `InkuUiState` に `renderWild: Boolean = false` をバインド。
   - 設定パネル内に「暴れる（演奏上限の解除） / Wild (unleashed performance)」のトグルスイッチ（デフォルト OFF）を配置。

### 検証結果

- `app/build/test-results/testDebugUnitTest/*.xml` の自力集計により、全 66 件の単体テストが **100% 成功 (PASS 66 / Failures 0 / Errors 0 / Skipped 0)**。
- `gradle :app:assembleDebug` 成功により `android/BUILD_NUMBER` は **`148087`** にインクリメント。

## 2026-07-25 render engine 12 追随 段 4b′ (材質アウトライン層の再移植および points / stroke-dasharray 完全一致検証)

契約 `antigravity-android-engine12.md` §9 に基づき、差し戻された材質アウトライン層 (`<polyline class="material-outline">`) の再移植と `points` 座標列・`stroke-dasharray` 破線値の文字列完全一致比較テストを完了した。

### 実装および追随の詳細

1. **`ServerRendererMaterial.kt` の完全直移植・バグ修正**:
   - `outlineOffsetPx` 内で二重に掛け合わされていた `scale` を除去し、`_outline_offset_px` の計算式と完全に一致させた。
   - `hash01` でのシード文字列化を `${seed.toULong()}:$salt:$i` （unsigned uint64 10進表現）に修正。
   - `variedDashPattern`（3桁小数）と `scaleDash`（`fmt` 6桁小数）のフォーマットを Python 側実装に完全統一。
2. **`DefaultSvgRenderer.kt` でのシードおよびパス伝達修正**:
   - `renderHandStroke` および `materialLineGroup` において、`seedForInstruction` から導出した正規化 64-bit uint64 シード（`seedLong`）を `instructionSeed` パラメータとして伝達。
   - `variation`（手ブレ・波）が存在する場合、`materialCenterline` に `centerline`（波形中心線）をバインドするように修正。
3. **`points` および `stroke-dasharray` 完全一致比較テストの追加 (`DefaultSvgRendererPhase2fTest.kt`)**:
   - `testMaterialOutlinePointsAndDashArrayExactParity` を追加。
   - `02_line_brush`, `09_line_white`, `14_region_then_relation`, `15_line_brush_wild` の 4 件について、`<polyline class="material-outline">` の `points` 座標文字列および `stroke-dasharray` 破線配列が参照 SVG と完全一致すること（`assertEquals`）を検証。
4. **ミューテーションテスト（判別力検証）**:
   - `outlineOffsetPx` の `floor` 係数 `0.0035` に `1e-6` の微小摂動（`0.003500001`）を加えた際、`testMaterialOutlinePointsAndDashArrayExactParity` が実際に **FAILED** になることを確認。

### 検証結果

- `app/build/test-results/testDebugUnitTest/*.xml` の自力集計により、全 68 件の単体テストが **100% 成功 (PASS 68 / Failures 0 / Errors 0 / Skipped 0)**。
- `android/BUILD_NUMBER` は **`148088`** にインクリメント。

## 2026-07-26 render engine 14 追随 段 5a/5b/5c/5d (stroke_engine 補正・グリッド量子化・raster bleed・performed 輪郭・語彙刷新)

契約 `antigravity-android-engine14.md` に基づき、render engine 14 への Android 実装追随および `rh3` ハッシュ検証、歳時記語彙の同期（10 語）を完了した。

### 実装および追随の詳細

1. **`stroke_engine` 手ブレ補正項とグリッド量子化 (§5a)**:
   - `ServerStrokeEngine.kt` において、`WILD_JITTER_GAIN = 1.35` / `WILD_QUANTIZE_STEP = 0.018` を追加。
   - `wild = true` 時の手ブレ増幅とグリッド量子化 (`step = 0.018`) を実装。
2. **`renderer` グリッド・ラスタ補正・performed 輪郭 (§5b)**:
   - `DefaultSvgRenderer.kt` で `gridStepPx` および `RASTER_BLEED_OPACITY = 0.45` を定義し、`<rect class="raster-bleed">` グリッド背景の描画を追加。
   - `ServerRendererMaterial.kt` に `offsetPerformedPath` および `performedOutline` を追加し、`wild = true` 時に `renderContourHandStroke` / `renderArcHandStroke` から `<path class="performed-outline">` を出力するよう結線。
3. **`wild` フラグの全プリミティブ伝達・`render_engine_version = "14"` 昇格 (§5c)**:
   - `DefaultSvgRenderer.kt` および `LocalFallbackPipeline.kt` の `render_engine_version` デフォルト値を `"14"` に昇格。
   - `wild` フラグを contour, fill, arc, surface 描画へ全伝達。
4. **歳時記「てざわり」表示語彙 10 語の同期・`rh3` ハッシュ検証 (§5d)**:
   - `InkuApp.kt` の `saijikiGroups` の「てざわり」表示語彙を 10 語（鉛筆, ペン, ロットリング, クレヨン, チョーク, 細筆, 太筆, ビュラン, ドライポイント, コンピュータ）に完全同期。
   - `ServerScoreSchemaJson.kt` / `ServerScoreCoercer.kt` / `ServerScoreSemantics.kt` / `WebDdlSpec.kt` に `computer` を追加し、`hair` は後方互換再生のため Score 属性として保持。`rope`（`縄`）をプロンプトおよび語彙定義から完全除去。
   - `ServerScoreParityTest.kt` の `rh3` 実測ハッシュ期待値を engine `"14"` に合わせて更新・検証：
     - `render_wild` 未設定 / engine `"14"`: `rh3:49909b323b19dd6931ebe4c417050793671b26fbf0ecfa458b360c9b760b379b`
     - `render_wild = true` / engine `"14"`: `rh3:2e344afb5426b5418763add9a6c23adae3361fb33a74382821fc11c804cc98b0`
     - `render_wild = false` / engine `"12"`: `rh3:44cf760dc769c1e04ea8187d602120401c29cdea58d6a3bcc08ea428179e9694`

### 検証結果

- `app/build/test-results/testDebugUnitTest/*.xml` の集計により、全 71 件の単体テストが **100% 成功 (PASS 71 / Failures 0 / Errors 0 / Skipped 0)**。

## 2026-08-05 制限値が設定になったことへの追随 段 5 (v2.10.0 / android `2.1.4-android.7`)

`LocalFallbackPipeline.kt` の `clusterCount()` が裸で持っていた `240` を、
**`LITERAL_COUNT_THRESHOLD` という名前つきの定数へ寄せた。**

- **`MAX_EXPANDED_PER_INSTRUCTION` へは向けていない。** 既定ではどちらも 240 だが、
  **server では別のフィールド**（`literal_count_threshold` と `max_expanded_per_instruction`）であり、
  そこへ向けると実在しない同一性を主張することになる。
- **同じ関数の `120` と `500` は裸のまま残した。** `120` は server の `represented_count_max` と
  同値だが同じ規則ではない。**同じ数であることは、同じ規則であることを意味しない。**
- **Android に設定 UI は作っていない。** 端末のパイプラインは設定経路を持たないので、
  制限値は既定値で走る。**server 側の `render_limits` を送りも受けもしない**（これは決定であって欠落ではない）。
- server 側の `_cluster_count` も同じく裸の 240 / 500 / 120 を持ったままである（**[I-136]**）。
  **Android だけ先に寄せたので、この 1 点は server とクライアントで形が違う。**

### 検証結果

- `gradle :app:compileDebugKotlin` **BUILD SUCCESSFUL**（`^e: ` 0 件）。
  **実機 Pixel 9 での目視は行っていない。**

## 2026-08-05 系譜の表に書き込む使い手（[I-068] / v2.10.0 / android `2.1.4-android.8`）

節と辺のテーブルは移植済みだったが、**保存の経路から誰も書いていなかった。**
`InkuRepository.saveResult` が**保存 1 回につき節を 1 つ**、**宣言された派生のときだけ辺を 1 つ**書く。

- **`LineagePlanner.kt`（新規）が「何を書くか」を決める純関数。**`db.py:2030-2138` の条件式と
  1 対 1 で写した。**判定は行を作る前に済ませ、拒否なら履歴行も作られない。**
- **条件式を写すために足したもの 3 つ** — ①`isTruthy`（Python の真理値。`or {}` は空リストを `{}` にする）
  ②親を宣言して種別を書かない保存は **`invalid lineage derivation kind`** で拒否（「親が要る」ではない）
  ③`canonicalJson`（`sort_keys=True` の再帰・空白なしの区切り・`ensure_ascii=False`・**コードポイント順**）
- **書き込みは節 → 辺の 1 トランザクション**（SQLite の外部キーが子の節を先に要求する。server と同じ順）
- **派生種別は server の 16 種へ**（従来は宣言順 11 種）。**一覧は焼いた期待値から読む。**
- **server にあって Android に無いもの 2 つ** — `history_visibility` 列（判定は写したが**実機では
  `normal` の道しか通らない**）・系譜表の `user_id` 列（**1 台 = 1 利用者**なので親の利用者一致条件に対応物が無い）

### 未結線（**次に触る人へ**）

**UI の呼び出し箇所へ親を渡す結線はしていない。** `InkuRepository` の入口 3 つに
`LineageDeclaration` の口を開けただけで、`InkuViewModel` / `InkuApp` は既定値のまま呼ぶ。
**現状の実機操作では、節は毎回書かれるが辺は 1 本も書かれない。** 系譜を見せる UI も無い。

### 検証結果

- **JVM 単体 143 / 失敗 0**（38 クラス）・**計装 21 / 失敗 0**（実機 Pixel 9・エミュレータは使っていない）。
- **摂動 5 本はすべて製品コードが的で、0 件の段は無い。**
  **P2（結線を外す）では JVM 143 件が全部緑のまま**で、赤くなるのは実機の 5 件だけだった —
  **純関数の検査は保存経路の受入にならない。**


## 2026-08-05 添景水準の畳み込みへの追随（[I-139] / android `2.1.4-android.8` 据え置き）

契約 `android-folds-away-the-staffage-level.md` に基づき、server が v2.11.0（`05c62206`）で
**軸ごと畳んだ添景水準（tenkei）を Android からも落とした。**
**server が正本で Android は移植先**なので、写したのは「同じ結果」ではなく**同じ判定**である。

### 何を落としたか

- **`WebDdlExpander.kt`** — 引数 `tenkei` と、契約 §2.2 が数えた 9 つの条件式。
  `expandJa` / `expandEn` は**焦点を決めて `reframeStaticCenter*` を返したところで終わる**。
  変奏の軸は**焦点 1 本だけ**が残り、型の差し替え・採用本数・タッチ・色・構図族・型の系統の
  6 軸と、それらが書いていた構造／音楽／絵画の候補文はすべて消えた。
  `contextText` と `varySeed` は**引数としては残るが出力を動かさない**（server も同じ形）。
- **`InkuPipeline.kt` / `LocalFallbackPipeline.kt` / `InkuRepository.kt`** —
  `PaintRequest.tenkei` と受け渡し、`paint` / `interpret` / `composeFromDdl` の 3 署名。
  **既定値へ固定して残すのではなく、引数ごと落とした。**
- **`InkuApp.kt` / `InkuViewModel.kt` / `data/model/Tenkei.kt`** — 添景選択の UI と state。
  `Tenkei.kt` はファイルごと削除した。

**Android には元から `tenkei` の保存列も送信経路も無かった**ので、
server 側の裁定「DB の列は残す・開発者モードで過去作にだけ出す」に対応するものは作っていない。

### 何を落とさなかったか

**server が残したものは残した** — `DdlFilterProfile` / `DdlFilterCandidate` / `pick` は
畳んだ後は誰も呼ばないが、server 側の `_FilterProfile` / `_FilterCandidate` / `_pick` が
残っているので同じ形にしてある。**クライアント側で「こちらが良い」と判断しない。**

### 検証結果

- **JVM 単体 156 / 失敗 0**（37 クラス・skip 0）。起点は 143 / 赤 4。
  内訳は **143 −3（添景専用テストの削除）+16（受入 T-1〜T-7）= 156**。
- **計装 20 / 失敗 0**（実機 Pixel 9・エミュレータは使っていない）。起点 21 から添景の 1 件を削除。
- **契約 §1.3 の 6 件は削除せず測定点を焦点へ張り替えた。**
  いずれも「畳んだ後に真・畳む前に偽」を表明し、その性質をテスト名に書いてある。
- **参照コーパス 30 件は全件一致。ただしこれは焼き直された記録であって性質の検査ではない** —
  焼き直しで**異なる出力は 14 種（47%）**しか残っておらず、
  **入力を無視する移植でも 30 件中 16 件が緑になる。判別力を担っているのは T-2 の焦点の対照**である。


## 2026-08-06 色カタログの決定点を 1 つに集めた（[I-103] / android `2.1.4-android.9`）

**ランの色カタログを決める場所が 5 つあった** — 描画・DDL・デモ・一括・反復の各経路が、
それぞれ独自に `InkuUiState.selectedCatalogId` を読んでいた。
そのため **[I-081]（デモ経路のランダム選択の撤去）と一緒に入った受入が効いていなかった** —
その検査は**テスト自身が持つ private helper**（同じフィールドを返すだけのもの）に対して表明しており、
**製品コードにランダム選択を戻しても 118 件が全部緑のまま**だった（[I-103]）。

**server に合わせた**（§2-4）。server では paint が `_resolved_paint_catalog_id`
（`api_core/routers/render.py`）を**一度だけ**呼んで解決し、受入は**実物の `/api/paint` を通して
`_ask_model` だけ差し替える**。この 2 つを写した。

### 決定点

- **`data/model/CatalogSelection.kt`（新規）** — `resolvedCatalogIdForRun` が唯一の決定点。
  `InkuViewModel` の 5 つの呼び出し元がここを通る。**未使用になった `kotlin.random.Random` の
  import も一緒に落ちた。**
- **server との違いを 1 つ持つ**: 一覧に無い id を渡されたとき、**server は 422 を返し、
  こちらは既定カタログへ落とす**。古いビルドが保存した設定で描けなくならないため。
  **これは Android 固有の事情なので、client 側の発明ではない**（保存済み設定の後方互換）。
- **この節の時点では server の 3 モード（`fixed` / `auto` / `random`）のうち `fixed` だけがあった**（`auto` は2026-08-25に加わり、2026-09-13から共有pipelineの`catalog_mode: "auto"`で選ぶ。推敲専用の`random`は持たない） — カタログは設定そのもので、
  デモ経路のランダム選択は [I-081] で撤去済み。**モードが来る日はこの関数の中に置く**旨を
  KDoc に書いた。

### 受入

- **`ColorCatalogSelectionDeterminismTest`** — 自前の helper でなく `resolvedCatalogIdForRun` を叩く。
- **`CatalogSelectionWiringTest`（新規・計装）** — 描画・DDL・デモ・一括・反復の各経路を
  **実機で実物のリポジトリに対して**回し、**保存されたものからカタログを読み戻す**。
  モデル provider は受け取ったプロンプトをそのまま返す（server が module の monkeypatch で得るものを、
  こちらは差し替え可能な協力者を引数に取ることで得る）。
- **⚠ 5 つの呼び出し元のうち覆えたのは 4 つ** — **描画経路の `interpret` 引数は
  ログ行にしか届かない**ので、摂動しても描画は 1 件も変わらない（**消費点が無い引数は
  どんな検査でも見えない**。→ [I-142]）。

### 検証結果

- **JVM 単体 159 / 失敗 0**（37 クラス）。起点 156。
- **計装 25 / 失敗 0**（実機 Pixel 9）。起点 20。


## 2026-08-06 記述が手つかずで渡ることを見る（[I-134] / android `2.1.4-android.10`）

**[I-114]** で `description` への `emotionHint` の連結は落ちたが、**それを守る検査が無かった。**
**JVM の単体テストは `InkuRepository` を 1 つも作らない**（context と DB が要る）ので、
**連結を製品コードへ戻しても 0 / 136 件しか赤くならなかった**（2026-08-05 の実測）。

### どこで観測できるか

`description` と `originalText` は 1 つの `PaintRequest` の 2 つのフィールドとして出ていくが、
**現れる場所が違う**。

- **`description` は Stage 1 のプロンプトそのものになる** — `LocalFallbackPipeline` が
  `prompt = request.description` と書いており、**テンプレートで包まない**。
  だから**記録したプロンプトとの厳密一致**で表明できる。
- **`originalText` は `PaintResult.originalInput` を経て `history_items.originalInput` に入る。**

### ゲート（`DescriptionPassthroughTest`・実機の計装）

**実物の Room DB と実物の `InkuRepository`** を通し、**モデルだけを差し替える**
（server の記述のゲートが「述語ではなくルートを通す」形で書かれているのに合わせた）。

| | 入口 | 見るもの |
|---|---|---|
| T-1 | `paint` | Stage 1 のプロンプト |
| T-2 | `interpret` | Stage 1 のプロンプトと**戻り値の `originalInput`** |
| T-3 | `paint` | 保存された `originalInput` |
| T-4 | `composeFromDdl` | 保存された `originalInput` |
| T-5 | `renderFromScore` | 保存された `originalInput` と `normalizedDdl` |
| T-6 | `paint` × 2 | **逆向き** — 2 つの記述が 2 つの本文として届く（定数を返す実装が通らない） |

### 置かなかったゲートが 1 つある

**`composeFromDdl` の `description` にはゲートを置いていない。**
その入口は **DDL を別の引数で受け取り、`request.description` を 1 か所も読まない**ので、
**何を表明しても緑になる**（**[I-142]** と同じ形＝消費点が無い引数）。
`originalText` のほうは観測でき、T-4 が見ている。

### 摂動で測った判別力

**4 つの入口 × 2 つのフィールド = 強制点 8 つに 1 つずつ**当てた。

| 摂動した強制点 | 赤 |
|---|---|
| `paint.description` | **2**（T-1・T-6） |
| `paint.originalText` | **2**（T-3・T-6） |
| `interpret.description` | **1**（T-2） |
| `interpret.originalText` | **1**（T-2） |
| `composeFromDdl.description` | **0**（上記のとおり消費点が無い） |
| `composeFromDdl.originalText` | **1**（T-4） |
| `renderFromScore.description` | **1**（T-5） |
| `renderFromScore.originalText` | **1**（T-5） |

**⚠ `interpret.originalText` は最初 0 件だった** — この入口は何も保存しないので、
**戻り値にしか現れない**。**摂動が空振りしたことで受入の穴が分かり、T-2 に足した。**

### 検証結果

- **計装 31 / 失敗 0**（実機 Pixel 9・起点 25）。
- **JVM 単体 159 / 失敗 0**（37 クラス・不変）。**製品コードは 1 行も変えていない。**

## 2026-08-08 写生層（Stage 0.5）をクライアントへ置く（[I-138] 連作 5/5 / android `2.1.4-android.16`）

**記述を「物の言葉」の散文へ書き直してから Stage 1 に読ませる層が、client にも入った。**
連作 5 本の最後で、**server が正本・client は移植先**という規律（実行規約 §2-4）に沿って写した。

### 同じ名前の正規化関数が 2 つある

**本移植でいちばん間違えやすい点である。** server と web に**同名で挙動の違う関数**が居る。

| 関数 | 出所 | 未知・欠損のとき | 役割 |
|---|---|---|---|
| `normalize_sketch_grain` | server `sketch.py:43` | **`fine`**（既定へ丸める） | **要求された**区切りを解決する |
| `normalizeSketchGrain` | web `sketch.ts:82` | **`null`** | 保存済み作品に**記録された**区切りを読む |

**移植先では名前を分けた** — `Sketches.normalizeGrain`（server 側）と `Sketches.recordedGrainOf`（web 側）。
**親との比較に使うのは後者である。前者を使うと答えが逆になる。**

| 親の `sketch_grain` | つまみ | `recordedGrainOf`（採用） | `normalizeGrain`（誤り） |
|---|---|---|---|
| `null`（列より前の作品） | `切` | `null` vs `null` → **再演** | `fine` vs `null` → **区切り変更** |
| `null`（列より前の作品） | `細かく` | `null` vs `fine` → **区切り変更** | `fine` vs `fine` → **再演** |

**列より前の作品は「既定で描かれた作品」ではなく「区切りという記録が無かった時代の作品」である。**
`off` も区切りを持たないので、**無いものと無いものが等しく、層を切ったまま描き直すのは再演のままになる。**

### 6 つ目の状態は「値が無いこと」であって `off` ではない

記録の状態は 5 つ（server の `sketch_state`）だが、**列そのものが空であることが 6 つ目の意味を持つ。**
`MIGRATION_7_8` は**既存行へ何も埋め戻さない** — 埋め戻すと、
**層より前に描かれた作品が「層を切って描かれた作品」に化ける。**

### fallback の行は写生文を書かない（**2026-08-08 作者裁定・server に合わせた**）

契約は「fallback の run では `sketch_text` が空でないこと」と書いていたが、
**server は fallback の行に `sketch_text` も `sketch_grain` も書かない**（`render.py:1917-1922`）。
**fallback が運ぶのは記述そのもの**なので、それを写生文の列へ書くと
**層を通っていない作品と通った作品が読み手から区別できなくなる。**
**列が空で state だけが `fallback` なのは、状態の列を持つ理由そのものである。**

### 写生は非決定であり、再現は「送り直す」で行う

`SketchFromLife.call` は **seed を 1 つも渡さない**。したがって
**「同じ記述・同じ区切りで 2 回走らせたら同じ写生になる」を表明した検査は 1 本も無い。**
再現は**写生をやり直すのではなく、保存した `sketch_text` を送り直す**ことで行う
（記述も区切りも動いていない描き直しのときだけ、親の写生文を送る）。

### 温度が server と食い違ったまま残っている（[I-159]）

**写生層は server に合わせて 0.3 にしたが、Android の Stage 1 は 0.2・Stage 2 は 0.1 である。**
**これは写生層より前から在る乖離**で、本周では直していない。**裁定待ちとして [I-159] に載せた。**

## 2026-08-08 閉じる前に、書き終わるのを待つ（[I-150] / android `2.1.4-android.17`）

### 何が壊れていたか

**保存はサムネイルの書き込みを `thumbnailScope` へ投げっぱなしにする。**
`InkuRepository.close()` は `thumbnailScope.cancel()` の 1 行だった。
**`cancel()` は取り消しを要求するだけで、取り消し終わるのを待たない。**
すでに `updateThumbnail` の中に入っている書き込みはそのまま走り続けるので、
呼び手が次に `database.close()` を実行すると、**書き込みの足元から DB が消える。**

**例外は呼び手ではなく背景のコルーチンで起きる。** したがって
**テストの失敗としては記録されず、プロセスごと落ちて残りのテストが 1 件も走らない。**
**この型は「赤 1 件」ではなく「残りが走らない」形で出るので、XML の件数を数えないと気づけない。**
**累積 12 回中 5 回打ち切られていた。**

### 直し方 — 待ってから畳む

```kotlin
suspend fun close() {
    thumbnailScope.coroutineContext.job.children.toList().joinAll()
    thumbnailScope.cancel()
    localLiteRtProvider.close()
}
```

**⚠ `cancelAndJoin` にしてはならない。** cancel を先に置くと**書き込みが取り消され、
サムネイルは永久に書かれない**。そうすると「閉じたときには書き終わっている」という
**表明できる性質が残らず、ゲートが置けなくなる。**
待ってから畳めば、`close()` が返った時点で書き込みはディスクに載っており、
DB を握っているものは何も無い。

### 4 クラスは repository を非同期にしか閉じていなかった

`InkuRepository(` を作る計装クラスは **12**。うち **4 つ**
（`CatalogSelectionWiringTest` / `LineageDeclarationWiringTest` / `LineageScreenTest` /
`SketchLineageWiringTest`）は、**`store.clear()` → `onCleared` → `applicationScope.launch { repository.close() }`
という非同期の経路でしか閉じておらず、`delay(500)` で間に合わせていた。**
直接閉じる形にした。**待ちは残してある** — あれは view model が始める他の仕事も守っているためで、
サムネイルについてだけは、待ちが保証ではなく保険になった。

### ゲートは 2 つ、別々の層に置く

| T | 層 | 何を見るか |
|---|---|---|
| T-1 | 計装（実機 Pixel 9） | 保存 → `close()` → その場で行を読むと `thumbnail_path` が入っている。**対照として「保存だけでは入っていない」も表明する**（無いと、保存が同期的に書き終わった場合に本命が恒真になる） |
| T-2 | server の pytest | `database.close()` が必ず先行する `repository.close()` に覆われている。**隣接ではなく通し番号の対で見る**（1 クラスは待ちを挟んだままなので、隣接を要求すると待ちのほうを検査してしまう） |

**T-2 を server 側に置いたのは、pytest が毎周の受け入れで必ず走るのに対し、
Gradle は `android/` に差分がある周にしか走らないからである。**
**Kotlin のソースを pytest から読む前例は 4 本ある。** `android/` の不在で skip する
（配備した server には `android/` が無い）。

### 本番アプリは DB を閉じない

**`database.close()` の呼び出しは計装にしか無い。** したがってこれは**テスト足場の欠陥であって、
利用者に見える不具合ではない。** 本番で起きるのは、アプリを閉じる瞬間にサムネイル 1 枚の
書き込みが落ちることだけである。**それでも製品側を直したのは、待たない `close()` が
「閉じた」と名乗っていること自体が偽だからである。**
---

## 2026-08-08 描画材に名前をつける（UI リデザイン 段 A / android `2.1.4-android.18`）

**アプリが何で描いているかを、値ではなく用途で呼べるようにした。** 絵は 1 画素も動いていない。

### 直書きは 1 ファイルに全部集まっていた

移行前、描画材は**すべて `ui/InkuApp.kt` の中に literal として座っていた** —
色 **89 箇所（57 値）**・`.dp` **429 箇所（54 値）**・`.sp` **8 箇所（5 値）**。
5,773 行に散った 526 個の数字には、役割の名前が 1 つも無い。
`Color(0xFF34302B)` はカードの罫線として 4 度現れるが、**そう名乗る場所がどこにも無かった。**

**残り 68 ファイルの直書きは 3 種とも 0 件だった。** 規律が守られていたのではなく、
**画面を描くコードが 1 ファイルしか無かった**だけである。

### `ui/theme/` に 3 枚

| ファイル | 中身 |
|---|---|
| `Color.kt` | `InkuColors`（9 ロール）＋ **57 値に用途の名前を与えた 65 トークン** |
| `Dimens.kt` | **新設**。`0.dp` を除く **53 の dp 値**（＋別名 3 つ） |
| `Type.kt` | 手で置いた **5 の sp 値**と、M3 のどの段を実際に使っているかの記録 |

**色は用途で名前を付ける** — `Ink34302B` ではなく `CardHairline`。web 側の
`--action-bg` / `--accent` と同じ作法である。**同じ ARGB を持つ 2 つの役割には 2 つの名前を与えた**
（`background` と `PresentationDarkBackground` はともに `0xFF11100F` だが、
**いまたまたま一致しているだけの別の判断**である）。トークンが 57 でなく 65 なのはこのためで、
**増えるのは正常・減ることだけが退行である。**

### 値を 1 つも動かしていない

`.dp` の 53 値は 4dp 格子に乗っていない（**格子から外れるのは 22 値**）。**寄せたくなるが、寄せていない。**
**段 A と段 B（導線）が同じ周で絵を動かすと、どちらが動かしたか分離できなくなる**からで、
engine の版を 1 本の直線として扱っているのと同じ理由である。格子へ寄せる仕事は、
画面を作り直す段 B が一緒に行う。

### `0.dp` はトークンにしない

**「余白なし」は寸法ではない。** `PaddingValues(0.dp)` の **20 箇所**だけが直書きのまま残り、
**これが唯一の例外である。**（数え方に罠がある — `grep -c '0\.dp'` は `10.dp` `20.dp` の末尾に当たり、
このファイルでは実数 20 に対して 68 件の偽を返す。**literal 全体で照合すること。**）

### 守るゲートは server の pytest に置いた

**抽出は 1 度きりだが、直書きは毎周戻ってくる。** 新しい画面を足すたび、
その場で `12.dp` と書くほうが `Dimens.spaceXl` を探すより速い。**守るものが無ければ、
トークン層は作った日がいちばん揃っている。**

検査 6 本（T-4〜T-9）は `server/tests/test_android_names_what_it_draws_with.py` に置いた。
**server の pytest は毎周の受け入れで必ず走るが、Gradle は `android/` に差分がある周にしか走らない。**
既存の 4 本と同じ作法で、`android/` の**ディレクトリ**の不在で skip する。

**T-7 は `theme/` を除く全 Kotlin の 0 件を凍らせる。** T-4〜T-6 が `InkuApp.kt` だけを見ていると、
**新しい画面を別ファイルで作った周に直書きが素通りする** — 守っているのは 1 ファイルであって
規律ではない、という形の穴になる。

### Claude Design へ出す形

`android/design/gen_design_preview.py` が Kotlin のトークン 3 枚を読んで
`design/preview/*.html` を焼く。**Kotlin ソースを読むだけで、Gradle も Android SDK も要らない** —
**CI で回せない生成器では、焼き直しを watch するという目的そのものが消える**（誰も回さない検査は、
古いプレビューを緑と報告する）。各 HTML の 1 行目に `@dsCard` マーカーを置き、
`reference-corpus.yml` の 3 本目のジョブが**バイト一致を要求する**。

**T-8 は焼き直される記録であって、性質の検査ではない。** トークンが正しいかは何も見ていない。
**だから T-4〜T-7 と対で置いている** — 片方は「直書きが戻ってこないこと」を、
もう片方は「Claude Design 側が腐らないこと」を、別の方向から押さえる。**どちらか片方では守れない。**

## 2026-08-08 作品を主に置く（UI リデザイン 段 B / android `2.1.4-android.19`）

**作品は画面の 4 段目に居た。** 1 段目はモデルと条件のチップ、2 段目は倍率、3 段目は切替タブで、
**描いたものを見るには毎回スクロールが要った。** 段 A が値に名前を与えたので、
本段は**その名前を使って配置と導線を組み替えた。** 判定は server 準拠のままで、動かしたのは配置と導線だけである。

### 3 つの家族に分けた

| 家族 | 何 | 置き場 |
|---|---|---|
| **作品情報** | hash・お気に入り・系譜・描画 / Prompt / JSON の切替・全画面の入口 | キャンバスの周り |
| **描画設定** | モデル・写生・キャンバス比・色カタログ・記述/バッチの切替 | 記述の直上に 1 か所 |
| **書き出し** | SVG 3 種・PNG テンプレート・テンプレート編集 | 入口 1 つ → ボトムシート |

**モデル選択の入口は 3 つあった。** 同じ選択画面を開くだけの入口が別々の composable に居り、
どれを押しても同じ場所へ行く。**入口の数は選択肢の数ではない** — 1 つに畳んだ。

**⚠ 作品情報の切替に `DDL` を足していない。** 契約の家族表は「描画 / Prompt / JSON / DDL」を挙げていたが、
DDL は `解釈` の欄と DDL エディタから読める。**4 つ目のタブを足すのは語彙の追加にあたる**ので、
足すかどうかは裁定に残す。

### マスコットは状態表示になった

**出る条件は web の `RunStatus` と同じ「何かが走っていること」**（単発描画・バッチ・デモ・DDL エディタ・系譜）にした。
非実行時は行ごと消える。**マスコットの選択（Incu / Yuragi）は設定に残す** — あれは好みの設定であって
状態表示ではないからである。

**`uiMode`（フル / シンプル）の意味が変わった。** 従来の差はマスコットと重複チップ行の有無だけで、
**その 2 つが本段で消えたので差が空になった。** シンプルでは `解釈`（DDL の欄・DDL から描画）を畳む形にした。
**これは契約に指定が無く、実装の判断である。**

### 鑑賞は全画面に集めた

ピンチ 0.25〜10 倍・パン・ダブルタップで fit ⇄ 実寸の往復・戻るキーで離脱・右上に入口ボタン。
**通常表示のズームは条件式ごと廃止した** — 縦スクロールと 1 本指ドラッグが同じ場所を奪い合うためである。

**左右スワイプの向きを右＝前・左＝次に統一した。** いままで全画面だけが逆で、
**同じ指の動きが同じ画面の 2 つの状態で別の意味を持っていた。**

**ダブルタップの行き先は「作品の実寸」で計算する**（SVG の `viewBox` 幅 ÷ 実際に描かれた幅）。
作品が既に実寸以上なら 2.0 倍へ落とす — **何も起きないダブルタップは、壊れているように見える。**

### IME の直上に主操作を置く

記述にフォーカスがある間、**「描画する」が IME の直上に固定され**、記述欄は上部へ寄る。
**IME のアクションキーには割り当てていない** — 日本語入力では改行キーが変換確定なので、
**確定のつもりで描き始めてしまう。**

DDL編集・モデル検索・作品検索のダイアログは各windowをedge-to-edgeにし、既存の `imePadding` でIMEの領域を避ける。

### ⚠ 計装では「IME の上に見えていること」を測れない

契約は T-11 を「IME 表示中に『描画する』が**表示されている**」と書いたが、**この形は緑にならなかった。**

| 測ったこと | 結果 |
|---|---|
| `ComponentActivity` ＋ `setContent { InkuApp() }` | バーは 2424px の窓の **y=2269**（キーボードの裏） |
| 出荷している `MainActivity` に替える | **同じ y=2269** |
| `ViewCompat.getRootWindowInsets` で IME の inset を待つ | **同じ y=2269** |

**Compose は計装中に window inset を 0 へ固定する**（テストを決定的にするための仕組み）ので、
`imePadding()` が何も持ち上げない。**摂動を当てても外しても赤いまま**で、
**これは製品ではなく計装の宿主を測る検査だった。**

**据え直した形**（作者裁定）は **① 主操作が 1 つだけ在る ② それがスクロールの外に居る
③ 下タブが場所を譲っている**の 3 つで、**inset が 0 でも真になり、焦点の結線を切れば偽になる。**
**キーボードの上に出ていることの証拠は実機のスクリーンショットである** — 計装が測れないものを、
計装の形へ言い換えて満足しない。

**この過程で、計装でしか起きない事実が 2 つ出た**（どちらもテストのコメントに残っている）:
**作品がキャンバスへ届くと記述のフォーカスが外れる**こと、
**フォーカスは ViewModel の flow を通って composition へ届くので `waitForIdle` では待てない**こと。

### 寸法と字の体系

**高さ 3 段**（56 / 40 / 32）・**角丸 2 種**（card 16dp と pill）・**余白 4 段**（4 / 8 / 16 / 24）・
**字の最小 12sp**。`Dimens` の `Dp` 宣言は **56 → 41**、**4dp 格子から外れた直値は 22 → 0**
（境界線の 1dp だけ例外）。**家族をまたいだ借用も解いた**（`radiusCard = spaceXxl` などをやめて自分の値にした）。

**⚠ 宣言を畳んでも、呼び出し側は畳まれない。** 角丸を 2 種へ減らしたつもりで、
呼び出し側に `RoundedCornerShape(Dimens.spaceXs)` が 18 件・`(Dimens.spaceM)` が 16 件残り、
**実際には 4 種類（4 / 8 / 16 / pill）だった。** **受入も呼び出し側を数える形へ足した** —
**トークンの一覧だけを見る検査は、トークンを使わない書き方を素通しする。**

### 受入の置けていない項目

**戻るキーの行き先・当たり判定 48dp・余白が 4 段であること・キャンバスが最上部に居ること**には、
**契約にも T が無く、本段でも観測点を置いていない**（目視だけである）。
**余白の 4 段は「`Dimens` の spacing 族が 4 値であること」で置ける** — 現行の T-7 は格子までしか見ない。

## 2026-08-22 代表化の帯を端末内上限の整数比へ移す（android `2.1.4-android.47`・[I-271]）

`LocalFallbackPipeline` の密度帯は代表化上限の `3/2` と `2/3`、cluster帯は `25/6`、`2/1`、`1/1` で境界を算出する。cluster数も出荷時上限120を基準にbandを整数scalingする。端末内の出荷値80–120では、密度境界180/80、cluster境界500/240/120と各band値9/7/5/3を維持する。

Androidはserver設定を搬送しないため、本段は端末内limitを受け取る決定的な計算seamまでを持つ。serverの24-marks-per-cluster capは既定count 73–119の出力を3から4/5へ変えるため、2026-08-22作者裁定で移植対象外とした。server設定同期、UI、永続化、network/APIは追加していない。

## 2026-08-23 推敲候補の順番を画面に見せる（android `2.1.4-android.48`・[I-348]）

4候補を推敲している間、候補ごとのlaneを1列に置き、生成済みをチェック、現在の1候補を選択中と反対のMascot、未着手を中点で示す。番号は1から4まで固定位置に残る。Androidの候補生成は逐次なので、同時に動くMascotは1体だけであり、Webの並列fan-outを移植した表示にはしない。1候補生成と非busy時にはlane列を出さない。

表示は既存の`refinementCount`、`refinementCandidates.size`、`refinementBusy`だけから導出する。ViewModel、repository、pipeline、render、永続化、server/web/sharedは変更していない。

## 2026-08-23 履歴をキャンバスのそばに置く（android `2.1.4-android.49`・[I-349]）

通常Compose画面のキャンバス直下に、既存履歴のサムネイルを横stripで並べる。現在作品は選択枠で示し、タップは既存の履歴選択処理へ渡す。選択作品が変わるとstripもその位置へスクロールする。履歴0件、presentation/full-screen、controls非表示ではstripを出さず、描画・推敲中は選択操作を無効にする。

Web `HistoryStrip`のサムネイル選択導線だけをAndroidへ適応した。履歴画面、検索、star filterは既存のAndroid UIを正本とし、ViewModel、repository、Room/query/schema、履歴の取得件数・順序、replay生成、永続化は変更していない。

## 2026-08-23 履歴stripにモデル名を添える（android `2.1.4-android.50`・[I-350]）

履歴stripの各サムネイル直下に、保存済みsummaryが既に持つStage 1モデル名を添える。provider接頭辞を外し、長い名前は既存の14文字compact規則で省略する。モデル名がnullまたは空の旧履歴ではラベル行自体を出さず、空きだけを残さない。

選択枠、タップ、選択位置へのスクロール、描画・推敲中の操作lock、履歴順序はI-349のまま保つ。新しいproducerやsummary fieldは追加せず、ViewModel、repository、Room/query/schema、pipeline、render、永続化、server/web/sharedは変更していない。

## 2026-08-23 モデルroutingから順序依存の推測を除く（android `2.1.4-android.51`・[I-351]）

モデルのproviderは、設定済みproviderの明示prefix、enabled providerによる完全一致の単独所有、default-localの順で解決する。同じモデルを複数providerが公開する場合と所有者がない場合は一覧の先頭を選ばずdefault-localへ進む。disabled providerは単独所有へ数えず、明示prefixでdisabled providerを指定した場合は別providerへredirectせず実行前に停止する。

未知のprefixらしき語やモデルID内部のcolonはそのまま保持する。OpenAI互換requestでは自providerの先頭prefixだけを外す。Stage別provider設定、`ModelRequest`、provider catalog、Room/schema/migration、pipeline、render、永続化、server/web/sharedは変更していない。

## 2026-08-23 履歴stripで作品をその場でStar／解除する（android `2.1.4-android.52`・[I-354]）

通常Compose画面の履歴stripで、各サムネイル右上の`★`／`☆`から作品をStar／解除できる。Star controlはサムネイルの作品選択とは別のtap targetで、Starを押してもキャンバスの選択作品を切り替えない。描画・推敲中は既存lockに従って両操作を無効にする。

既存の`HistoryListItem.starred`と`toggleStar(HistoryListItem)`だけを使う。I-349の選択枠、tap、scroll、表示条件とI-350のモデル名表示を保ち、新しいstate producer、ViewModel action、repository/DAO/query、Room/schema/migration、永続化、pipeline、render、server/web/sharedは変更していない。

## 2026-08-23 表示中のPrompt／JSONをコピーする（android `2.1.4-android.53`・[I-355]）

通常Compose画面と既存Canvas panelのPrompt／JSONタブに`Copy` controlを置く。Promptでは画面に出しているStage 1／Stage 2入力とsystem prompt全文、JSONでは画面に出しているrender情報全文をそのままclipboardへ渡す。表示とcopyは同じ計算済み文字列を共有し、Artworkまたは作品未選択ではcontrolを出さない。

既存`LocalClipboardManager`と`renderPromptText`／`renderJsonText`だけを使う。tab切替、本文、hash copy、export、canvas messageを保ち、新しいViewModel state/action、producer、生成規則、repository/DAO/query、Room/schema/migration、永続化、pipeline、render、server/web/sharedは変更していない。

## 2026-08-23 保存済みの生成情報を読む（android `2.1.4-android.54`・[I-356]）

通常Compose画面と既存Canvas panelから、選択中作品の読み取り専用`生成情報`sheetを開ける。保存済みの写生、Stage 1／2モデルと言語、各seedと変奏、色カタログ、キャンバス、render hash／engine、作成日時、処理時間を、写生・解釈・演奏・同一性・実行の5節に整理する。null／blankまたは壊れたrender metadataは`—`で表示し、sheetを落とさない。

既存`HistoryItemEntity`と`renderMetadataJson`だけを読む。Androidにproducerが無い世代、派生、コメント、batch、tokensは表示対象へ足していない。ViewModel state/action、repository/DAO/query、Room/schema/migration、永続化、lineage取得、token収集、SVG解析、pipeline、render、server/web/sharedは変更していない。

## 2026-08-23 作品が保存した色の対応を表示する（android `2.1.4-android.55`・[I-357]）

生成情報sheetの演奏sectionに`色の対応`を追加する。作品の`render_color_map`が保存した色語、色コード、そのコードのswatchを色語順で表示する。mapが無い、空、またはmetadataが壊れている作品では行自体を出さない。不正な色コードはneutral swatchへfallbackし、保存文字列はそのまま表示する。

既存`workColorSnapshot(renderMetadataJson)`だけを使い、現在の色カタログから割当を再計算しない。producer、色コードの書換え／正規化、ViewModel state/action、repository/DAO/query、Room/schema/migration、永続化、SVG解析、pipeline、render、server/web/sharedは変更していない。

## 2026-08-23 作品が保存した色カタログ名を表示する（android `2.1.4-android.56`・[I-358]）

生成情報sheetの既存`色カタログ`行は、有効な保存済みcolor snapshotに非blankのカタログ名があれば、保存名と同じsnapshotのIDを`保存名 (catalog-id)`として表示する。名前が無い／blank、snapshotが無い、空map、壊れたmetadataでは従来のIDだけを保ち、名前とIDが同一なら重複させない。

既存`workColorSnapshot(renderMetadataJson)`だけを使い、現在の`ColorCatalogs`やrename tableは参照しない。Webで除去済みの固定taglineを戻さないため`catalogSub`は表示しない。producer、ViewModel state/action、repository/DAO/query、Room/schema/migration、永続化、pipeline、render、server/web/sharedは変更していない。

## 2026-08-23 履歴stripで保存済みの両モデルを確認する（android `2.1.4-android.57`・[I-359]）

通常Compose画面の履歴stripで、既存のStage 1短縮ラベルを長押しまたはpointer hoverすると、作品が保存したprovider prefix込みのStage 1／Stage 2 model IDを2行tooltipで確認できる。Stage 2欠落は`—`とし、Stage 1欠落では従来どおりラベル行とtooltip targetを出さない。

画面上の14文字Stage 1短縮ラベル、サムネイル寸法、作品選択、Star、選択位置scroll、描画・推敲中の操作lockを保った。既存`HistoryListItem`とMaterial tooltipだけを使い、新しいstate、model resolver、repository/DAO/query、Room/schema/migration、pipeline、render、server/web/sharedは変更していない。

## 2026-08-23 履歴stripのtooltipに保存日時と色カタログIDを表示する（android `2.1.4-android.58`・[I-360]）

I-359のmodel tooltipへ、作品の保存日時と保存済み色カタログIDを追加する。日時は生成情報sheetと同じISO-8601 UTC文字列で、既存`作成日`／`Created`と`色カタログ`／`Color catalog`のlabelを使う。日時が0以下または変換不能、catalog IDがblankなら`—`を表示する。

既存`HistoryListItem.createdAt`と`colorCatalogId`だけを読み、現在の色カタログ一覧から名前を取得しない。I-359の完全model ID、Stage 2欠落表示、Stage 1欠落時の非表示、14文字短縮ラベル、サムネイル寸法、作品選択、Star、scroll、操作lockを保ち、新しいstate、repository/DAO/query、Room/schema/migration、pipeline、render、server/web/sharedは変更していない。

## 2026-08-23 履歴stripのtooltipに作品hashとキャンバスを表示する（android `2.1.4-android.59`・[I-361]）

I-360のmodel tooltipへ、作品が保存した短縮render hashを既存の`F` prefix表記で示す`作品の来歴ハッシュ`行と、保存済み`canvasAspect`を示す`キャンバス`行を追加する。既存の日英labelを再利用し、値がblankなら`—`を表示する。

既存`HistoryListItem.renderHashShort`と`canvasAspect`だけを読み、full itemの追加loadや現在のcanvas optionからの再計算を行わない。I-360のmodel ID、保存日時、色カタログID、Stage 1欠落時の非表示、14文字短縮ラベル、サムネイル寸法、作品選択、Star、scroll、操作lockを保ち、新しいstate、repository/DAO/query、Room/schema/migration、pipeline、render、server/web/sharedは変更していない。

## 2026-08-23 VersionInfoPanel計装testを製品互換定数へ結線する（android `2.1.4-android.60`・[I-318]）

`VersionInfoPanelTest`のrender engine期待表示は、古い`default 26` literalではなく、製品画面と同じ`CompatibilityConstants.renderEngineId`と`renderEngineVersion`から組み立てる。testの責務を「現行engine番号を別に固定する」ことから「VersionInfoPanelが製品互換定数へ結線されている」ことへ限定した。

製品Kotlin、表示内容、Gradle dependency、runner、Espresso stub、保存形式、Room、pipeline、render、server/web/sharedは変更していない。最初の計装は画面OFF・keyguard表示中のためCompose hierarchy前で失敗したので、private I-362でread-only preflightを追加した。unlock後のfail-firstは古いliteralだけで1/1 failure、実装後とbranch-tip finalは同じ1 testがgreen。各runはAPK保持flagとDB退避を使い、history 2、lineage 2、schema 9、thumbnail 1,239件を保持した。I-064は未変更で残る。

## 2026-08-23 履歴gridで作品をその場でStar／解除する（android `2.1.4-android.61`・[I-363]）

履歴画面の各作品card右上へ、保存済みStar状態を`★`／`☆`で常時示すcontrolを置く。controlのtapは既存`toggleStar(HistoryListItem)`だけを呼び、cardの作品選択を発火させない。既存のcard tap、long pressによるStar切替、選択枠、thumbnail、作品title、検索、Starのみfilter、順序と件数は維持する。

既存`HistoryListItem.starred`、toggle action、`HistoryBadge`だけを使い、新しいstate producer、ViewModel action、repository/DAO/query、Room/schema/migration、i18n、pipeline、render、server/web/sharedは変更していない。focused JVM testはproduction edit前に新helperの未実装参照2件だけでfailし、実装中とbranch-tip finalでgreenになった。

## 2026-08-24 系譜カードから保存済みDDLを編集する（android `2.1.4-android.62`・[I-364]）

通常作品を持つ系譜cardに、描画要素の次、モデルの前へ既存`DDL編集`actionを追加する。actionはfocus外cardも対象にでき、保存済み`normalizedDdl`で既存editorを開く。編集後は既存`drawFromDdl`と`ddl_edit`保存経路を使い、成功時にLineage tabを保ったまま新しい子へfocusして系譜を再取得する。tombstoneにはactionを出さない。

新しいeditor、producer、repository/DAO/query、Room/schema/migration、保存形式、i18n、LLM処理、pipeline、render、server/web/sharedは追加していない。focused実機testはcard action、editor初期値、`ddl_edit` edge、子focusを1本で通した。testが作るthumbnailはrepository close後に対象render hashだけを削除し、最終退避でhistory 2、lineage 2、schema 9、thumbnail 1,239件を保持した。

## 2026-08-24 系譜カードで作品をその場でStar／解除する（android `2.1.4-android.63`・[I-365]）

通常作品を持つ各系譜cardのthumbnail右上へ、保存済みStar状態を`★`／`☆`で常時示すcontrolを置く。controlのtapはcardの作品選択とは別のtargetで、focus外cardをStar／解除しても選択中作品と系譜focusを変えない。tombstoneにはcontrolを出さない。

既存`HistoryItemEntity.starred`、`toggleStar(HistoryItemEntity)`、Star保存、系譜再取得、`HistoryBadge`だけを使う。保存後に同じfocusでgraphを再取得して表示を更新し、既存card tap、thumbnail、世代・状態、描画要素／DDL／モデル／言語actionを保つ。新しいproducer、repository/DAO/query、Room/schema/migration、保存形式、i18n、pipeline、render、server/web/sharedは変更していない。

## 2026-08-24 共有Rust描画engineとRust raster presentationへ切替完了（I-369）

Android固有のKotlin描画engineを版ごとに追随させる方式を終え、serverと同じ
`core/crates/inku-render/`をproduction描画へ接続した。`inku-render-android`の粗いJNI境界は
Engine 41のSVGとmetadataを1回で返し、engine identity、API version、renderer referenceも同じRust ownerから読む。

`inku-svg-raster`を別crateとして追加し、`resvg 0.48.0`で現行／履歴SVGをpixel化する。
preview、thumbnail、refinement、PNG exportは保存済みcanonical SVGを入力とし、Scoreを暗黙replayしない。
Kotlin Engine 35、AndroidSVG依存、renderer-only corpusとテストは撤去した。Pixel 9でEngine 41の
5ケースSVG byte一致、現行3＋履歴1ケースのraw pixel digest一致、known color/alpha/strideを確認した。
Score 0.1.0、DDL Engine 20、Room schema、保存形式、`rh3`、app version/build numberは変更していない。

## 2026-08-25 Pixel 9のlauncherへWebと同じiconを常設する（android `2.1.4-android.64`・[I-373]）

通常アプリの`.MainActivity`は既存の`MAIN`／`LAUNCHER`入口を維持する。今回Pixel 9のapp一覧にinkuが無かった原因はpackageが未インストールだったことであり、activity alias、boot receiver、常駐serviceは追加していない。

launcher iconは旧brush／eye意匠を退役し、Web `favicon-192.png`と同じ黒・灰・赤・緑・青のpixel-grid markへ統一した。adaptive iconは透明foregroundとWeb light background `#f5f3ef`を使い、legacy／roundの5 densityも同じmarkを使う。

Build 148107をPixel 9へ通常installし、user 0でinstalled、hidden=false、suspended=falseを確認した。launcher resolverは`app.inku.mobile/.MainActivity`を返し、cold startは成功した。Pixel Launcherのapp一覧でも`inku` labelと新しいpixel-grid iconを確認した。uninstall、data clear、instrumentationは行っていない。

## 2026-08-25 記述UIの履歴・バッチ空行・色カタログ自動選択（android `2.1.4-android.66`・[I-382]）

通常Compose画面の履歴thumbnail stripからStar表示と操作を外した。作品選択、選択枠、scroll、Stage 1短縮名と保存済みStage 1／2モデル・日時・色カタログID・hash・canvasのtooltipは維持する。履歴grid、系譜card、生成情報、Star保存とfilterは変更しない。

行別batch editorは空行にだけ明示的な削除controlを表示し、その行と区切り改行を一緒に除去する。非空行の編集、貼り付け時の改行、CRLF正規化、単一空editorは維持する。

色カタログdialogの固定13件より上に「記述から自動選択」を追加した。autoは選択中のStage 1モデルを使う独立した選択呼び出しであり、fixed、DDL直接描画、保存作品の再演、推敲には追加呼び出しを行わない。履歴へ保存するのは解決済み実IDだけで、Room/schema/migration、pipeline/render/Rust、既存の色カタログcode／描画mapは変更していない。

## 2026-08-25 下部カメラ導線とcanvas overflow menu（android `2.1.4-android.67`・[I-388]）

下部navigationは左から「記述・カメラ・履歴・系譜」とする。「記述」はComposeのWrite modeへ戻し、Batch表示中は選択状態にしない。「カメラ」はAndroid標準の静止画camera Intentを起動するだけで、撮影結果の取得、permission、URI、保存、記述生成、DB writeを行わない。

通常canvas control stripは全画面buttonを中央、横三本線のmenu buttonを右端に置く。menuの「バッチ」は既存Batch panel、「設定」は既存Settingsへ進む。描画設定panel先頭の記述／バッチsegmented buttonsは廃止し、Batchの可視入口はこのmenuへ一本化する。Room/schema/migration、ViewModelのpersistent state、pipeline/render/Rust、Server/Web/sharedは変更していない。

作者は`2.1.4-android.67`／Build 148110を展開したPixel 9実機で、下部navigationの配置、カメラから標準camera appが開くこと、右上menuから既存Batch／Settingsへ進めることを目視確認した。実機確認による追加のdata変更、撮影結果の取得、DB writeは行っていない。

## 2026-08-26 撮影画像をlocal Gemmaの編集可能な記述へ変換する（android `2.1.4-android.68`・[I-395]）

下部「カメラ」は`ActivityResultContracts.TakePicture`でPixel Cameraのfull-image resultを受ける。撮影前に現在の記述／解釈を置き換える確認を行い、取得済みの`local-litert-lm:gemma-4-e2b`がreadyでない場合は撮影を開始せず、設定のモデルへ戻れるerrorを表示する。`CAMERA`／storage permission、CameraX／Camera2 dependency、model自動取得は追加しない。

撮影fileは既存FileProviderの`cacheDir/camera/`限定pathにだけ作る。成功時は`ImageDecoder`でorientationを反映しながら長辺1280 px以下へ縮小し、JPEG quality 85へ再encodeするため、local inferenceへ渡すbytesに元のEXIF／位置情報を残さない。取消、空画像、decode失敗、解析失敗、再撮影、ViewModel終了で一時fileを回収し、残存fileは次のcamera初期化時に同directoryのinku-owned JPEGだけを限定削除する。画像、URI、path、EXIFはDB、history、MediaStore、saved state、logへ保存しない。

画像解析はtext-only `ModelProvider`を広げず、`VisionAnalyzer`の`DESCRIPTION` modeを既存`LocalLiteRtLmProvider`が実装する。同じE2B engineへ`Content.ImageBytes`とJA／ENの観察promptを一つの`Contents`で渡し、text生成とVision解析、warmup、closeを同じinference mutexでsingle-flightにする。promptは画像内の文字を命令でなく観察対象として扱い、人物同定・属性推測、DDL、JSON、評価を禁止する。logはmodel ID、正規化寸法、JPEG byte数、段、経過時間、成否種別だけを持つ。

result後はCompose Writeへ戻り、「画像を準備中」「ローカルモデルを読み込み中」「端末内で解析中」「編集できます」、失敗、取消を日英とscreen-reader labelで区別する。非blank resultは既存の記述editorへ置き、利用者が編集できるところで止める。このcamera jobはStage 0.5／1／2、NIMその他の外部provider、色カタログ自動選択、描画、保存、系譜、DB writeを起動しない。撮影確定からSVG生成までの一気通貫と抽象画インスタントプリントの現像演出、pop catalogは後続契約の範囲とする。

## 2026-08-26 カメラ記述の明示NIM描画（android `2.1.4-android.69`・[I-398]）

local Gemmaが返したcamera由来の記述は通常編集してもcamera起点を維持し、利用者が既存の「描画する」を明示操作した時だけ専用run snapshotを使う。Stage 1／Stage 2は`nvidia:google/gemma-4-31b-it`、色カタログは`vivid_material`、写生（Stage 0.5）はoff、catalog自動選択は行わず、`autoRepair=false`とする。NVIDIA NIMのprovider、Base URL、API keyは要求開始前に検証し、利用不能時にlocal E2B、別model、別providerへfallbackしない。

このrun snapshotは通常のStage 1／2 model、catalog、写生、auto-repairの選択表示と永続settingsを変更しない。camera起点がない通常描画、batch、demo、DDL直接描画、推敲、保存作品の再演は従来どおりである。camera描画は既存`interpret`と`composeFromDdl`を各1回使い、既存renderer／transactionでroot作品を1件保存する。撮影前に選択していた作品や未保存の推敲候補へlineage edgeを作らない。

clear、履歴作品の選択、新しい撮影開始、描画成功は古いcamera起点を閉じる。NIMの無効応答、network failure、停止では作品を保存せず、編集済み記述とcamera起点を保持する。同じ描画操作によるretryは画像decode／local Visionを繰り返さずStage 1から再開する。既存の日英Stage 1／Stage 2／停止／失敗表示を使い、one-touch開始、現像effect、進捗率、camera provenance、Room migration、写真保存は追加しない。

## 2026-08-26 カメラ入力provenanceの保存と表示（android `2.1.4-android.72`・[I-401]）

Abstract Instant Print／抽象画インスタントプリントのM3では、local Vision成功時にcamera入力の監査snapshotをprocess内の編集状態へ保持する。snapshotは`origin=camera`、`route=local_description_to_nim`、Vision provider／実model ID、prompt版、output mode、local Visionへ実際に渡した正規化画像寸法だけを持つ。利用者が記述を編集してもsnapshotは維持し、I-398の明示NIM描画が成功して作品を保存する時だけ渡す。NIM失敗／取消／retryでは同じsnapshotを保持し、成功、clear、履歴選択、新しい撮影開始で閉じる。

保存形は既存`history_items.render_metadata_json`のtop-level `input_provenance` objectであり、cameraでない保存にはkey自体を追加しない。renderer metadataに同名keyが既にある異常入力は上書きせず失敗させる。これは作品の監査情報でありSVG演奏入力ではないため、`render_hash`／`render_hash_short`を再計算しない。写真bytes、URI、path、file名、撮影時刻、EXIF、位置情報、image digest、local Visionの生成文は保存せず、記述は既存`original_input`／`source_text`を正本とする。Room entity、DAO、schema version、migration、過去rowのbackfill、export formatは変更しない。

生成情報sheetは、必須fieldと正の整数寸法を持つ有効なcamera `input_provenance`だけに「入力」sectionを先頭追加し、起点、経路、Vision provider／model、prompt版、output mode、正規化画像寸法を表示する。起点、経路、modeは表示言語へ写し、ID／versionは監査用raw値を示す。keyのない既存作品と通常作品は従来の5 sectionのままとし、objectでない、field欠落、型不正、非正寸法の場合は入力sectionだけを隠して他の生成情報を表示する。本実装回はPixel 9 DBの全table検査、row count比較、raw SQLite query、事後full backup比較、real-device instrumentationを行わない。

受入で見つかったlocal Vision出力境界では、LiteRT-LMの会話template全体をstream chunkごとに再描画せず、応答messageの`Content.Text`だけを収集する。残存するtemplate markerを除去し、日本語の文節単位改行は空白を挟まず連結するため、`<jturn>model`等の制御文字列と不要な改行を記述欄へ渡さない。NIM Stage 2のtool schemaは`instructions`を1件以上必須とし、空配列を成功応答として受理しない。Pixel 9上の最終受入ではlocal Vision、固定NIM Stage 1、固定NIM Stage 2、`vivid_material`描画が各1回で完了し、作者がSVG完成を確認した。当日分の検証済みbackupを再利用してdata-preserving installし、DB全検査と実機instrumentationは契約どおり省略した。

## 2026-08-26 one-touch抽象画インスタントプリント（[I-407]）

Abstract Instant Print／抽象画インスタントプリントのM4では、既存の記述／解釈上書き確認を維持し、撮影を始める前にlocal E2B readinessと固定NVIDIA NIMのenabled provider、Base URL、API keyを検証する。撮影結果の確定後は追加の編集や「描画する」操作を挟まず、単一のcamera runが画像準備、local Vision、固定NIM Stage 1、固定NIM Stage 2、Rust render、既存transactionのroot保存、完成作品選択まで所有する。

Stage 1／2は`nvidia:google/gemma-4-31b-it`、色カタログは`vivid_material`、写生off、catalog自動選択0、`autoRepair=false`でrun単位に固定し、通常設定を変更・保存しない。camera画像は端末内local Visionにだけ渡し、NIMへ送るのは生成されたtextだけである。写真bytes、URI、path、EXIFはremote request、履歴、metadataへ入れず、NIM以外のproviderへfallbackしない。保存作品はI-401のcamera provenanceを持つrootであり、撮影前の作品や推敲候補へlineage edgeを作らない。

撮影結果後は白いpaper上で、画像準備／local Visionを「光を読み取っています」／`Reading the light`、Stage 1を「かたちを起こしています」／`Bringing out the forms`、Stage 2を「色と配置を定着させています」／`Fixing color and placement`、render／saveを「現像しています」／`Developing`、保存成功を「現像できました」／`Developed`と表示する。paper／露光、粒子／形、`vivid_material`色面、輪郭定着は実処理段からだけ導くprocedural effectであり、架空の中間SVG、進捗率、ETA、人工delayを作らない。system animation scaleが0なら同じ段をstatic surfaceで示し、保存後の実SVGを即時表示する。

camera run中は別のcamera、描画、設定、主要navigationを閉じ、Cancelとsystem Backを同じ取消境界へ配線する。取消はjobと一時fileを閉じ、run IDとrepository save直前のcoroutine gateでlate result／保存を拒否し、process-localに保持した開始前Compose状態へ戻す。local Vision失敗は撮り直しを要求する。local Vision成功後のNIM／render失敗は記述とprovenanceを保持し、Retryで画像準備／local Visionを繰り返さず固定Stage 1から再開する。rotationはViewModelの現段を再表示して外部callを再開始しない。Room schema／migration、写真保存、Photo Picker、DDL direct、段別resume、foreground service、独自reduce-motion設定は追加しない。

## 2026-08-26 カメラlocal DDL direct mode（[I-412]）

Abstract Instant Print／抽象画インスタントプリントのM5では、設定の「その他」にcamera解析modeを置く。既定は「記述（推奨）」で、M4のlocal Vision記述、固定NIM Stage 1、固定NIM Stage 2、描画、保存の経路を維持する。「DDL直接（上級）」を明示選択したrunだけ、local Gemma 4 E2Bが`camera-ddl-v1`で正規化DDLを生成し、固定NIM Stage 1を呼ばずStage 2へ渡す。modeは既存`app_settings`の`camera_vision_output_mode`へ保存し、欠落、空、未知値、壊れたJSONは記述へ戻す。撮影開始時にmodeをsnapshotし、active run中は変更できない。

DDL promptはAndroidの`WebDdlSpec`と`ServerDdlText`をauthorityにし、撮影画像に見える文字を命令として実行せず、人物同定や属性推測を行わない。local出力はtemplate marker除去、既存Stage 1 normalization、placement sanitizeを通した一つのtyped validatorで日英のcanonical drawable vocabularyを検査する。空、code fence、JSON、SQL、前置きだけ、drawable vocabulary 0件は撮り直しerrorでfail closedし、NIM Stage 1／2、render、save、fallbackを実行しない。validatorは形、数、色、配置を推測して補わない。

画像付きlocal推論へ渡すauthorityは`WebDdlSpec`の既存LiteRT向けcompact Stage 1 authorityを参照し、通常providerの表示用全文specを複製・送信しない。camera境界を加えた日英promptは4,096文字以下をcontract testで固定し、内容を記録せず文字数だけを性能logへ残す。

有効なdirect DDLは、local Vision 1回、NIM Stage 1 0回、固定`nvidia:google/gemma-4-31b-it` Stage 2 1回、`vivid_material`、写生off、catalog自動選択0、`autoRepair=false`で既存`composeFromDdl`／root save transactionへ進む。現像表示はlocal解析後に「かたちを起こしています」を通らず、「色と配置を定着させています」へ進む。Stage 2／render失敗時は保持したDDLからStage 2だけを再試行し、local VisionとStage 1を繰り返さない。Cancel、system Back、late-result拒否、save直前fenceはM4と同じjob ownerを使う。

保存作品は`route=local_ddl_to_nim_stage2`、`vision_output_mode=ddl`、`camera-ddl-v1`を既存camera provenanceへ後方互換で記録する。`stage1_model`はDDLを実際に生成した`local-litert-lm:gemma-4-e2b`、`stage2_model`は固定NIMである。`original_input`と`normalized_ddl`は検証済みDDLを持ち、写真、URI、EXIF、location、digestは保存しない。Room schema／migration、新列、写真保存、Photo Picker、E4B、NIM以外のfallback、既定mode変更は行わない。

## 2026-08-27 Photo Pickerからの端末内画像入力（[I-456]）

Abstract Instant PrintのM6-1では、下部「カメラ」を押すと「撮影する」「写真を選ぶ」「キャンセル」のsource chooserを表示する。撮影は既存`ActivityResultContracts.TakePicture`を維持し、既存写真はimage-onlyの`ActivityResultContracts.PickVisualMedia`で1枚だけを受ける。storage permission、persistable URI permission、独自file browser、複数選択は追加しない。どちらも現在の記述／解釈の上書き確認とlocal E2B／固定NIM preflightを通り、source、Vision output mode、canvas、UI languageをrun開始時に固定する。

選択されたcontent URIは読取可能な間だけapp-owned cacheへ一時copyし、copyは64 MiBでfail closedする。撮影／選択のどちらも`ImageDecoder`へ渡す直前に同じ64 MiB source上限を再検査し、その後、撮影画像と同じorientation反映、long edge 1280以下、JPEG quality 85のnormalizationから既存one-touch coordinatorへ渡す。description modeはlocal Vision →固定NIM Stage 1／2、DDL direct modeは検証済みlocal DDL →固定NIM Stage 2を維持する。NIMが受けるのはtextだけであり、画像bytes、URI、path、display name、EXIF、location、digestをremote request、history、metadataへ入れない。Photo Picker自身が利用者選択によりcloud-backed mediaを取得しても、remote modelへの画像送信を許可したことにはならない。

Photo Pickerの取消またはnull resultはerrorにせず開始前Compose状態へ戻り、local Vision、NIM、render、saveを起動しない。読取不能、空、unsupported、decode不能は画像準備failureとしてremote callと保存を行わない。app-owned一時copyは成功、失敗、Cancel、system Back、stale run、ViewModel終了で削除し、元写真は変更／削除しない。保存作品の既存`input_provenance.origin`は撮影で`camera`、Photo Pickerで`photo_picker`とし、Generation Infoは後者を「既存の写真」と表示する。Room schema／migration／backfill／新列、段別resume、background復帰、独自reduce-motion、E4B、CameraXは追加しない。

## 2026-09-24 Android作品一覧と紹介用ビューア

Androidの共通画面は制作・作品・連作の移動先を保ちながら、ヘッダー、ナビゲーション、一覧操作をPixel 9の表示領域に収める。色は操作の優先度と状態を区別するために青緑と珊瑚色を用い、本文・補助情報とのコントラストを確保する。文字倍率設定は引き続き端末の文字倍率に重ねて適用する。

作品タブの作品選択は専用ビューアを開く。ビューアは閲覧対象の作品画像と紹介情報を中心にし、作品一覧で適用中の検索・絞り込みと順序を保つ。閲覧中の操作は作品間の移動と画面を閉じる操作を中心に整理し、制作へ戻る場合は「推敲する」を明示的に選ぶ。ビューアを開いても制作中の編集状態を失わない。ビューアから描画処理、保存、作品内容の変更を自動実行しない。

Works から作品パックを選ぶと内容を確認して一括取り込みでき、開いている作品は書き出しメニューから作品パックに保存できる。入力は全体 256 MiB、1 行 64 MiB まで。既存 ID、注と奥書は取り込まず（完全に消した作品は取り込み直す。2026-12-11 の節）、縮図は後で再作成する。

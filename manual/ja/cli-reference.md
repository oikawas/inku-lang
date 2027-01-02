# inku-cli リファレンス

inku-cliはWeb UIと同じ公開HTTP APIを操作するクライアントです。保存済みセッションを使い、`users`・`leaders`・`admins`のどの権限グループに属するかによる権限判定はサーバーが行います。

対象はinku v2.15.758（Web Build 1851）です。

## 言葉で位置を書く

`inku-cli paint "TEXT" --route read_and_draw --placement words` は書く回と見比べで「言葉」と位置や向きの数字を一緒に書きます。`--placement words` は `--route read_and_draw` が要り、`--route stages`（既定）では Server が断るので CLI も送る前に断ります。DDL 入力（`--input-mode ddl`）では `--placement` は効かず、警告して送ります。`--route read_and_draw` で `--placement` を省くと、`--defaults none`（既定）では設定にかかわらず `words` になります（`--defaults web` では Web の既定を使います）。`--placement numbers` で数だけを書きます（`stages` でも通ります）。引用の言葉を直して描くと、その句の位置や向きを読み直します。

`inku-cli reposition WORK_ID --index 0 --index 2` は先頭と三番目の句の数字を伏せて置き直し、子の作品を保存します。句の番号は 0 から始まります。`--index` を省くと全ての対象を置き直します。`--model` で置き手を指定できます。送信失敗か全て不採用なら子を作りません。

## 音譜の取得

`inku-cli onpu --work <作品ID> --out onpu.json` は、保存作品の音譜 JSON を Server の応答のまま保存します。404 は作品を読めない場合、422 は音譜を作れない場合、429 は Server が混雑している場合です。429 では `Retry-After` を示して終了します。

## 基本操作

    cd cli
    uv run inku-cli --help
    uv run inku-cli login --base-url http://127.0.0.1:8100 -u USERNAME
    uv run inku-cli me
    uv run inku-cli version

各コマンドの完全な引数一覧は inku-cli COMMAND --help で表示できます。本書はコマンドの用途と、Web UIとの対応が分かりにくい旗だけを述べます。

| コマンド | 用途 |
|---|---|
| login / logout / me | セッションの開始、破棄、本人確認 |
| activity | 実行中の描画と登録されたバッチを確認。管理者は `--all` で全利用者と描画枠も表示 |
| models | CLI既定の描画モデル（指示書を書く工程と補完に共通）・Visionモデルと色カタログの設定。`--list` でServerが今あなたに出しているモデルを表示 |
| paint / batch | 記述または指示書から単体・一括描画 |
| reposition | 保存作品の指定した句の位置・向きを読み直して子として保存 |
| refine | 既存作品から要素（構図・色・色の取り合わせ・地・道具・はめ込み）を推敲し派生を生成・保存 |
| execution | 承認待ち・作者編集待ち（`paint`／`batch` の409）で止まった実行の続き（show・approve・decline・edit・perform・cancel） |
| lineage | 作品の系譜（親・子・兄弟）ツリーの探索表示 |
| colophon | 起点から対象作品までの一本の枝を、追記専用の読みとして朗読 |
| inspect | 同一記述に対する複数モデルの解釈・描画を順に実行して比較 |
| review | 未読語フィードバックの登録（`review unread`） |
| render-score | モデルを通さずScore JSONを描画 |
| replay | 保存済み作品を現行engineで描き直して保存済みSVGと比較し、必要なら子として保存（Webの`再演`） |
| render-local | 指定checkoutのcoreでScoreをoffline描画・比較。サーバー接続・DB保存なし |
| demo-instruction | デモ用記述の生成 |
| history / history-export | 履歴一覧とhash指定の書き出し。`history show` / `history png` はUUID（先頭数文字でも可）で1作品を読み出す。`history mark`（星・コメント・題・推敲・共有の印）と `history trash` / `history restore`（ごみ箱）で印を付ける |
| workpack | 作品パックの書き出し（export）、確認（plan）、取り込み（import） |
| unread-words | 本人の未読語台帳。管理者は --all で全体集計 |
| contact-sheet / analyze / ddl-compare | ローカル成果物の比較・解析（`analyze --replay` と `analyze --census --history` はサーバーのAPIを呼ぶ） |
| rasterize | SVGのフォルダ（`--in DIR`）をPNGのフォルダ（`--out DIR`）へ焼く。`--width PX` で幅を決め（省くと各SVGの宣言の幅）、1ファイル1子プロセスで、`--workers` で同時に走らせる本数を決める |
| measure-raster | PNGのフォルダの判定量（画素数・地の色・薄い痕と濃い痕の割合・地からの平均距離・彩度のある痕）を数える。**渡された画像をその幅のまま数え、幅や尺度の旗を持たない。**別の幅で読み直したいときは`rasterize --width`でその幅に焼いてから数える。`--in DIR` が必須で、`--out PATH` を省くと INPUT_DIR/raster-metrics.json へ書く。サーバーには繋がない |
| plugin | 宣言的DDLプラグインの一覧、検証、導入せずに描いて確かめる（preview） |
| reference | 実装内の語彙・定数テーブルの読み取り専用ダンプ |
| user / group | ユーザーアカウントとグループの管理 |
| single-user | 単独利用モードでサーバーが開くアカウントの表示と変更 |
| config | サーバーのシステム設定の表示と更新 |
| api | 任意の公開APIをHTTP method指定で操作 |
| ddl-export / export-card | 保存済み作品のDDLの書き出し、共有用カード（PNG）の書き出し |
| export-animation | 1 作品を行ごとに描く様子や、複数の作品をつないだアニメーションを書き出します |
| watermark-inspect | SVG／PNG ファイル（64 MiB まで）の電子透かしをローカルの core で読み取り・検証（coreのwheel `inku_render` が要る） |
| onpu | 保存作品の音譜 JSON を Server から取得して保存 |
| version | CLIと接続先serverのversion/build表示 |

サーバーへ接続するコマンドは共通に `--base-url`（既定は保存した接続先、無ければ http://127.0.0.1:8100）と `--timeout-seconds`（HTTP のタイムアウト秒。既定は保存した値、無ければ 600）を受け付けます。

設定は`~/.config/inku-cli/config.json`（`INKU_CLI_CONFIG`で別のパス、`XDG_CONFIG_HOME`で場所を変更）に、接続先、ログインのtoken、既定のモデル・色カタログ、タイムアウト、TLS 検証用の CA ファイル（`ca_file`）を保存します。ファイルが無い時は`INKU_BASE_URL`・`INKU_CLI_TIMEOUT_SECONDS`・`INKU_COLOR_CATALOG`を読みます（設定値が無い場合は`INKU_BASE_URL`と`INKU_CA_FILE`にフォールバックします）。接続先のServerごとに設定を分けたい時は`INKU_CLI_CONFIG`を変えてください（tokenは接続先の`--base-url`に関わらず設定ファイルのものが送られます）。`login` は、その時点で効いている接続先・タイムアウト・色カタログと、指定があれば CA ファイルも保存するので、後から環境変数を変えても、設定ファイルを消すまで効きません（CA ファイルを保存していなければ、`INKU_CA_FILE` は後からでも効きます）。なお `logout` はセッション破棄時に設定ファイル自体を削除するため、保存した接続先や既定モデル等も消去されます。同じ設定ファイルのtokenで動いている`paint`などの描画も、Serverで止まります。終了コードは成功が `0`、引数エラー・API/実行エラーが `2`、`batch`・`rasterize`・`measure-raster`・`plugin preview` の一部失敗が `1` です。

`inku-cli activity` は実行状態をJSONで返します。バッチには予定数・完了数・状態・最後の生存通知を示します。実行権の期限切れはクライアントが停止した証明ではありません。描画の一覧は応答したServer process内に限り、未登録の古いバッチや他processの描画は分かりません。

### login と models の旗

| 旗 | 内容 |
|---|---|
| `login --username` / `-u` | ログインするユーザー名。必須 |
| `login --password` / `-p` | パスワード。省略すると対話で入力を求めます |
| `models --stage1-model` | 既定の描画モデルを保存します。**効くのはpaintとbatchです**（`inspect` は `--models` で名指しし、ほかのコマンドは旗かServerの既定に従います）。保存の前にServerに確かめます。`POST /api/model-references` で読めない参照（形が壊れている）と、Serverが知らないproviderの名前（`nosuchprovider:xyz` など。開発者専用・追加されたproviderは知っている側）を保存せず断ります（名前に `:` を含むだけで一覧に載るモデル名、たとえば `llama3.2:3b` は断りません）。Serverの一覧（`GET /api/models`）に出ていないモデルや今は使えないモデルは、**警告を標準エラーに出して保存します**（一覧は開発者モードなどで絞られ、描く時の門は絞らないので、描けるモデルを断らないため。描く時にServerが断ることがあります）。確かめの口が無い古いServerでは今までどおり保存します |
| `models --vision-model` | 画像を読むときに使う既定のVisionモデルを保存します（`paint --image` と `colophon` に効きます。`--stage1-model` と同じく保存の前にServerに確かめ、読めない参照とServerが知らないproviderだけを断り、一覧に無いモデルは警告して保存します） |
| `models --list [--purpose {drawing,vision}]` | Serverが今あなたに出しているモデルを `provider:model` と、今使えるか（`available`、使えない理由は `reason`）で、要約の `offered_models` に表示します。`--purpose` で描画（drawing）かVisionだけに絞ります。`--stage1-model` にはここに出た `provider:model` を書きます |
| `models --color-catalog` | 既定のサーバー色カタログを保存します（`paint`・`batch`・`--from-work` なしの `render-score`・`analyze --replay`・描画旗付きの `inspect` で使います） |

## paint と batch の旗

paintとbatchの旗は、ほとんど同じです。画像から描く旗、子を描く旗（`--parent`・`--derivation-kind`）、構図を名指す旗（`--composition-form`・`--main-law`・`--thesis`）、`--full-json` はpaintだけにあります。batchは記述を引数で受け取らず、`--file` が必須です。batchだけが `--continue-on-error`、`--summary-json PATH`（既定は `--out-dir` を指定したときだけ OUT_DIR/analysis-summary.json。指定しなければファイルは書かれず、JSONは標準出力に出ます）、`--composition-count N` を持ちます。**旗を書かなければサーバーの既定が使われ、サーバーの既定はWeb UIの既定と同じとは限りません。**Web UIと同じ絵にしたいときは `--defaults web`（下記）を使います。

### Webの既定と記録された選択を使う

| 旗 | 内容 |
|---|---|
| `--defaults {none,web}` | `none`（既定）は書いた旗だけを送ります。`web` は設定の「描画デフォルト」（入力タブごと。paintは `describe`、batchは `batch_text`、`--image` は `image`）を `GET /api/auth/me` で読み、**書かなかった旗だけ**を埋めます。埋めるのは `route`・`composition`・`sketch`・`kotei`・`placement`・`wild`・色カタログ（idとmode）・`canvas_aspect`・モデル（保存したCLIのモデルより優先）です。書いた旗は常に勝ちます。`--route stages` なら `--placement`・`--composition`・`--kotei` は埋めず、親（`--parent`）があれば `--kotei` を埋めません。`draw_defaults` を返さない旧Serverは、黙って `none` にせず断って止めます。`--input-mode ddl` とは併用できません |
| `--like WORK_ID` | `--defaults` と同じ埋め方で、保存済み作品に記録された選択を使います（Webで作品を開くときと同じ）。`POST /api/auth/me/draw-options/for-tab` が返す値に従い、`wild` と `kotei` は作品の記録でなくタブの既定になります。`--defaults web` とは併用できません。記録は `history show WORK_ID --part draw-options` で読めます |

### 入力と出力

JSON成果物は、その絵を描いたDDL層の版を `ddl_version` と `ddl_engine_version` に記録します。
制限値については、使われた値を `render_limits`、その出どころを `render_limits_source`（`work`＝作品の行、`settings`＝今日の設定、`request`＝今回の要求、`work_unrecorded`＝行はあるが制限値が記録されていない）に記録します。`render_limit_notes` は互換のために残した欄で、Serverは何も書きません。

| 旗 | 内容 |
|---|---|
| `--file FILE` / `-f` | 記述またはDDLをUTF-8ファイルから読む。`-` で標準入力を読みます（paintとbatchの両方）。batchは空行以外の1行が1作品。`--input-mode ddl`のbatchは、題の行（「」、`"…"`、`“…”`のどれか一つの名前だけの行。例 `「灯台」`）を作品にしない |
| `--out-dir DIR` / `-o` | JSON / SVG / PNGの出力先 |
| `--prefix P` | 出力ファイル名の接頭辞 |
| `--png` | `--out-dir` を指定したとき、PNGも書き出す |
| `--svg-profile {display,editable,compat,live}` | 保存するSVGのプロファイル |
| `--input-mode {paint,ddl}` | `paint` は記述から指示書を書く工程へ、`ddl` は可視DDLからcompile・必要な補完と演奏へ進む。各工程の意味はSPEC §12を参照。`ddl` で `--save-history` を付けた作品と、`refine` の子は、variation に結び付かない形で保存される（Web の「DDLから描画」は variation に結び付く。SPEC §23） |
| `--ddl-text DDL` | **`render-score` 専用。**指示書をprovenance・hash metadataとして送る。DDLに基づく本数・関係の自動補修は行わない |
| `--ddl-file PATH` | **`render-score` 専用。**指示書をファイルから読む。`-` は標準入力。`--ddl-text` とは併用できない |
| `--save-history` | 描いた絵を作品としてサーバーの履歴のDBへ追加する。付けなければ作品は保存されず、ただし描画は生成回数に数えられます（`--image` も同じ）。 |
| `--history-input TEXT` | 履歴に作品の入力として表示する記述。モデルには送らず、省略すると記述そのものが記録される |
| `--save-artifacts` / `--no-save-artifacts` | 作品を保存するとき、成果物（SVG・JSON・PNG）をサーバーへ書くかどうか。`--save-history` を付けなければ何も保存されません。省略するとサーバーの既定に従います |
| `--full-json` | 応答全体を印字する |
| `--no-progress` | 経過時間のアニメーションを止める |

### 画像から描く（paintのみ）

| 旗 | 内容 |
|---|---|
| `--image PATH` | 記述の代わりにこの画像から描く。Web の画像タブと同じく、Visionモデルが `--instruction-lang`（既定 `auto` はUI言語、未指定なら日本語）でDDLを書き、紙は `--canvas-aspect` を指定しなければ画像の比に近い紙になる。サーバーは画像を実行中のメモリにだけ置き、保存しない |
| `--provenance TEXT` | 画像の来歴。記述とは別の欄に作品と一緒に保存され、モデルには送らない |
| `--provenance-file PATH` | 来歴をUTF-8ファイルから読む。`-` は標準入力 |
| `--vision-model MODEL` | DDLを書くVisionモデル。省略すると `models --vision-model` で保存したモデル。それも無ければモデルを送らず、**Serverがあなたの Web のVision設定（`vision_model`）を使います** |

**Visionモデルが無いときの動き：**CLIは断らず、モデルの指定を付けずに送ります。Serverは利用者のVisionモデルを使い、それも無いときだけ `image_model_not_vision` で断ります（メッセージはServerの言うままに出ます）。標準エラーとJSONの `vision_model` は `server default`／`null` と出ます。

`--image` と、記述・`--input-mode`・写生の旗・`--route`・`--composition`・`--placement`・`--kotei`・`--wild`・`--stage1-model`・`--parent`・`--derivation-kind`・`--auto-title`・`--no-count-generation`・`--display-label`・`--composition-form`・`--main-law`・`--thesis` は併用できない。`--defaults web` は `image` タブの色カタログ・用紙・Visionモデルを、`--like` は同じ項目を作品の記録から埋める。色カタログ・seed・`--limits`・`--out-dir`・`--png`・`--save-history`・`--note` は記述からの描画と同じく使える（`--note` は `--save-history` が要る）。

```sh
uv run inku-cli paint --image photo.jpg --provenance "2026年10月 京都・鴨川で撮影" --vision-model chatgpt:gpt-6.2-sol --save-history -o ./out --png
```

### 保存する作品の印と、子として描く

| 旗 | 内容 |
|---|---|
| `--auto-title` | 親のない新しい保存作品に、記述から書いた題を付けます（設定の `auto_title` と同じ）。`--save-history` を付けないとき、また `--parent` と併せたとき（子は親の題を引き継ぐ）は効かず、警告して送ります。書かなければ送りません |
| `--no-count-generation` | この描画を生成回数に数えません。書かなければ送らず、Serverは数えます |
| `--display-label TEXT` | 履歴に出す表示ラベル（バッチ番号・demoなど）。書かなければ送りません |
| `--note TEXT` | 保存の後に、その作品へコメントを書きます（`--save-history` が要る）。星はそのままです。AIが最初から最後まで自動で動かす作品に付ける旗で、`test data` の印はこれで付けます |
| `--parent WORK_ID`（paintのみ） | 保存済み作品の子として描きます（`--save-history` が要る）。親の系譜ノードを `lineage_parent_node_id` に送り、親があると `--defaults web` / `--like` は `kotei` を埋めません（`--kotei` を書けば送ります）。親の記述をDDLが握っている作品には409 `description_locked` で断られ、メッセージはServerの言うままに出ます |
| `--derivation-kind {description_edit,model_comparison,language_comparison,canvas_aspect_change}`（paintのみ） | `--parent` と使い、子が親からどう派生したかを記録します。書かなければServerが `description_edit` を記録します |

`--image` はこれらのうち `--note` だけを受け取ります。DDL入力（`--input-mode ddl`）では `--defaults`・`--like`・`--parent`・`--derivation-kind` を断り、`--auto-title`・`--no-count-generation`・`--display-label` は警告して送りません。

### 構図を指定する（paintのみ）

Webの「構図と法則を変える」と同じ指定です。`/api/paint` には鍵が無いので、書いたときだけ、記述を pipeline の実行（`POST /api/pipeline/variations`）として送り、演奏まで進めて、`/api/paint` と同じ形の結果を出します。旗を一つも書かない `paint` は今までの `/api/paint` のままです。

| 旗 | 内容 |
|---|---|
| `--composition-form {one_corner,all_over,bands,dividing_line,grid,flock_and_stray,unequal_triangle}` | 構図の型 |
| `--main-law {B1…B10,B12,B15,C1…C6}` | 主法則。`--composition-form` と併せられます |
| `--thesis TEXT` | 作者が書く命題（1〜400字）。`--composition-form`・`--main-law` とは併用できません |

三つとも `--route read_and_draw` と `--composition on` が要ります（`--defaults web` で埋まっていてもよい）。足りなければ送る前に断ります（Serverも `invalid_authoring_options` で断ります）。DDL入力（`--input-mode ddl`）・`--image`・`--parent` では使えません（構図の旗は親なしで描く時のものです。親の子として描くには、旗なしの `paint --parent`。pipeline の口には、親の記述をDDLが握っている作品を断る `description_locked` の門が無いためです）。承認待ち・作者編集待ちで止まったときは、メッセージの `inku-cli execution show VARIATION_ID` から続けます。命題の提案（`proposed_theses`）はWebの画面の仕事で、CLIには入れていません。

### 写生

| 旗 | 内容 |
|---|---|
| `--sketch` | 写生を有効にし、元の記述を残して場所と光を補って解釈へ渡す。Server の既定はなし（off）。Web UI は設定の既定で、新規の利用者は on。同じ絵にするなら `--defaults web`（または旗を書く）。値は取らない |
| `--sketch-text TEXT` | 写生を頼まず、この写生文を使う（保存済みまたは手で直した写生の再演） |
| `--route {stages,read_and_draw}` | 描き方。`stages`（Web の「型で描く」。Server の既定）か `read_and_draw`（Web の「言葉で描く」。Web の新規の利用者の既定。`--defaults web` で埋まる。記述を語り手の目から読み、DDL に書き、描いた画を見て一度直す）。`read_and_draw` では `--sketch` が読みを通し、`--sketch-text` は直した読みになる |
| `--composition {off,on}` | `--route read_and_draw` のときだけ。`on` は記述（と読み）から先に構図と法則を決め、それに向けて指示書を書き、測って合わせ、直し、確定の前に配色を選ぶ。`off`（Server の既定。Web の新規の利用者の既定は `on`で、`--defaults web` で埋まる）は構図と法則を通さずに書く。`--route read_and_draw` でないときに `on` を書くと、Server は無視するので CLI は警告して送る |
| `--placement {numbers,words}` | `--route read_and_draw` のとき、位置を言葉と座標で書く（`words`。省くとこちら）か数だけで書く（`numbers`）。`words` は `--route stages` では Server が断り、CLI も送る前に断る。DDL 入力では効かない（警告して送る） |
| `--kotei {off,on}` | `--route read_and_draw` のときだけ。`on` は書き手に、ものの作り方の三つの言葉（削り跡・塗り残し・重ね描き）と使う場面を渡す。`off`（Server の既定。Web の新規の利用者の既定も `off`）は渡さない。`--route read_and_draw` でないときに `on` を書くと、Server は無視するので CLI は警告して送る |

変奏は廃止しました。変奏の旧い強度・seedの旗は受け付けません（`--render-seed` と `--composition-seed` は別の旗で、今も使えます）。保存済みの変奏情報はDBに保持し、新しい描画要求へ渡しません。

### 演奏と色

| 旗 | 内容 |
|---|---|
| `--wild` | 筆致の振幅の天井を外す。`paint`／`batch`のDDL入力でも有効。`render-score` にもあり、書いたときだけ送ります（Serverの既定はoff）。`--from-work` でも同じで、書かなければ、wild で描かれた作品も天井を残して描きます |
| `--color-catalog ID` | サーバーの色カタログID |
| `--catalog-id ID` | `--color-catalog` の旧名 |
| `--catalog-mode {fixed,auto,random}` | `fixed` は `--color-catalog` を使う、`auto` はサーバーが記述を読んで選ぶ、`random` は `--color-catalog` 以外から引く（推敲向きで、通常の paint では使わない） |
| `--from-work WORK_ID` | `render-score` 専用。**その作品が描かれた当時の色と制限値で描く**（カタログの今日の定義でも今日の設定でもなく、作品の行に記録された値を使う）。**改名・引退したカタログの作品も描ける。**`--limits` を一つでも書くと作品の制限値は使わず、書かなかった項目は既定値（今日の設定が上限）になる。`--color-catalog` / `--catalog-id` とは併用できない |
| `--canvas-aspect ID` | キャンバスの比率。`paint`・`batch` は旗の側で候補を固定せず、`GET /api/pipeline/canvas-formats` が返すid（今は `square`・`golden`・`a4`・`b4`・`pillar`・`oban`・`wide`・`byobu`・`vertical`・`sd_monitor`・`hd_monitor`）を書き、知らないidはServerが `unknown_canvas_format` で断ります。`render-score` で省くと Score の紙（`--from-work` なら作品が描かれた紙）。 |

`paint`・`batch` の出力（標準出力のJSON）の `requested_color_catalog` は送った色カタログです。`resolved_color_catalog`・`color_catalog_name`・`color_map` と `color_trace` の `resolved_color_catalog`・`resolved_palette` は、サーバーが描いたと返した色カタログ（`render_color_catalog_id`）のものです。`--catalog-mode auto` は記述から選び、選べなければ `default` で描くので、`--color-catalog` と違うことがあります（`random` も違うカタログを引きます）。描いた色カタログを返さない古いサーバーでは送った色カタログを出し、そのとき `render_color_catalog_id` は `null` です。batchの集計の欄は送った色カタログのままです（各作品の欄は描いた色カタログです）。標準エラーには、送る前に `Requested color catalog:` を、paintでは描いた色カタログが送った物と違えば描いた後に `Drawn in color catalog:` を出します。`--catalog-mode auto` と `--color-catalog` を一緒に指定すると、`--color-catalog` を使わないことを標準エラーに出します（送りは止めません）。

### seed と再現

| 旗 | 内容 |
|---|---|
| `--render-seed SEED` | 演奏のseed。同じseedと同じScoreなら同じ絵になる |
| `--composition-seed SEED` | 墨を置く位置のseed。省略すると配置は`--render-seed`に従う（render engine 23〜） |
| `--limits KEY=VALUE ...` | `paint`／`batch`（`--input-mode ddl`を含む）と`render-score`で、その描画の上限を指定する。要素ごとにサーバーの現行設定と小さいほうを採り、管理者の上限を越えない。省略すれば要求に送らない。通常pipelineで効く四つの値と旧互換値の区別は[サーバー設定§5.1](server-configuration.md#51-制限値)を参照 |

### モデルと言語

| 旗 | 内容 |
|---|---|
| `--stage1-model` | `provider:model` の形で指定する描画モデル（例 `chatgpt:gpt-6.2-sol`）。両段に使います。要約の `stage1_provider` は `provider:model` から切り出して表示します。古い設定ファイルの `stage1_provider`・`vision_provider` は読んでも使わず、書き戻しません |
| `--instruction-lang {auto,ja,en}` | 記述から書く指示書（DDL）の言語。`auto` は記述の言語に従います |
| `--ui-lang LANG` | 作品に記録するUI言語。`--instruction-lang auto` で記述から言語を決められないときの言語にもなる（無ければ `ja`） |

batchはさらに `--continue-on-error`、`--summary-json PATH`、`--composition-count N` を持ちます。

DDL入力へ筆致と今回の上限を指定する例です。

```sh
uv run inku-cli paint --input-mode ddl --file work.ddl --stage1-model chatgpt:gpt-6.2-sol --wild --limits max_expanded_primitives=200
```

### batch の旗

| 旗 | 内容 |
|---|---|
| `--continue-on-error` | 失敗した行があっても続け、失敗は要約に並べます。付けなければ最初の失敗で止まります。失敗が一つでもあれば終了コードは1です |
| `--composition-count N` | 記述1行をN通りの配置で描きます。Nが2以上のとき、配置のseedは0からN-1になり、`--composition-seed` は使われず、出力のファイル名に `-vSEED` が付きます。Nが1（既定）のときは `--composition-seed` が通常どおり効きます |
| `--summary-json PATH` | batchの集計（件数、各作品の結果、失敗）をこのパスへJSONで書きます。標準出力にも同じJSONを出します。省略し `--out-dir` があれば、OUT_DIR/analysis-summary.json へ書きます |

## サーバーなしで描画する（render-local）

サーバーへ接続せず、指定した製品checkout（または必要なsourceを含むgit-archive）のcoreでSVGと任意のPNGを作ります。`core/rust-toolchain.toml`の固定Rust toolchainとCargo依存を事前に用意してください。毎回offlineの差分buildでsourceとの鮮度を確認し、不足時には依存を自動取得せず止まります。buildの生成物は、選んだcheckoutの`core/target`に置きます。sourceは変えません。

```sh
# (a) history-exportの個別作品JSONから保存条件を継承
uv run inku-cli render-local --core-root /path/to/inku-lang \
  --from-work-file exported-work.json -o replay.svg --png replay.png
# (b) Score単体。保存時の色・seed等は必要に応じて明示
uv run inku-cli render-local --core-root /path/to/inku-lang \
  --file score.json -o rendered.svg --color-map colors.json --render-seed 123
```

| 旗 | 内容 |
|---|---|
| `--render-seed SEED` | 演奏のseed。省略時、`--from-work-file` なら作品の記録を使います |
| `--canvas-aspect ID` | キャンバスの比率のid。省略時は、`--from-work-file` なら作品の比率、それ以外は `square` |
| `--color-map FILE` / `--catalog-id ID` | 色名と16進値のJSON（省略時は作品の色map、無ければcoreの既定の色）／描画の条件に記録するだけのカタログid（カタログは取得しません） |
| `--canvas-height PX` | キャンバスの高さ（ピクセル）。幅は選んだ比率から決まります。省略時は、`--from-work-file` で `--canvas-aspect` を指定しなければ保存SVGの大きさ、それ以外は選んだcheckoutの基準高さ（現行は1000）を使います。`--canvas-aspect` を指定すると保存SVGの大きさは引き継ぎません |
| `--svg-profile {display,editable,compat,live}` | 保存するSVGのプロファイル。作品のプロファイルを引き継ぎ、なければ `display` |
| `--composition-seed SEED` | 墨を置く位置のseed。省略時は、`--from-work-file` なら作品の記録、それ以外は `--render-seed` に従います |
| `--wild` / `--no-wild` | 筆致の振幅の天井を外す／外さない。省略時は、`--from-work-file` なら作品の記録、`--file` なら外さない |

どちらの入力も、`resource_policy.hard_policy`と`resource_policy.operational_budget`を持つ現行のcompile済みScoreが必要です。旧Score一般を自動移行するコマンドではありません。(a)は作品の色map・seed・canvas・profile・wild・制限値を継承し、保存SVGがあればbyte比較します。(b)は指定しなかった条件にcoreの既定を使います。`--limits`は四つのreplay上限だけを受け、Scoreの保存hard policyを越える指定は拒否します。`--compare-svg FILE`で別のSVGとも比較できます。標準出力のJSONにhash、時間、採用条件、checkoutのHEAD／dirty状態等を記録します。DBへは保存しません。異なるsource／条件での一致は保証しません。

## 保存済み作品を再演する（replay）

Webの`再演`と同じく、保存済み作品の保存済みScoreと記録された条件（render seed、配置seed、色、キャンバス、wild、制限値）を、サーバーの現行engineで描き直します。CLI側のseed・色・キャンバスは送りません。render seedの記録が無い古い作品は仮seed 0で描き、出力の`provisional_render_seed`が`true`になります。

```sh
# 比較だけ（保存しない）。保存済みSVGと描き直しを書き出す
uv run inku-cli replay WORK_ID --out-dir replay-out --png
# 描き直しを元作品の子として保存する（Webの「描き直しを子として保存」と同じ。生成回数は増えない）
uv run inku-cli replay WORK_ID --save-child
```

SVGとScoreは `--full-json` を付けたときだけ出力に入ります。標準出力のJSONに、保存時と現行のengineの版（`recorded_render_engine_version`・`render_engine_version`・`version_changed`）、`render_hash`、描き直しと保存済みSVGのSHA-256と、両者がbyte一致したか（`svg_equal`）を記録します。`--save-child`では、サーバーが元作品からもう一度描き、表示した描き直しと一致したときだけ子として保存し、子の`child_id`を返します。一致しなければ409で保存しません。

## 成果物の解析と比較（analyze・contact-sheet）

| 旗 | 内容 |
|---|---|
| `analyze --diversity` | 多様性の指標を計算し、INPUT_DIR/diversity-summary.json へ書きます。`-o` で出力先を変えられます。`--census` も書くと、censusだけが動きます |
| `analyze --census` | 頻出する機械的な動機の署名を、サムネイルの例つきで報告します。INPUT_DIR/motif-census.json へ書きます（`-o` で変更） |
| `analyze --census --history` | INPUT_DIR の代わりに、ログイン中の利用者の履歴を対象にします。INPUT_DIR とは併用できません。`--history` は `--census` と併用します。JSON は `-o` を付けたときだけ書きます |
| `analyze --replay N` | `--diversity` と併用します。Nが2以上のとき、対象のScoreを1件あたり2N回描き直します。composition seed を1からN（render seed は1に固定）と、render seed を1からN（composition seed は1に固定）で描きます。描き直しの紙は `--canvas-aspect` で選び（既定は square）、サーバーのAPIを呼びます。Pillowとcoreのwheel（`inku_render`）が要ります。Nが1以下なら描き直しません |
| `analyze --canvas-aspect ID` | `--replay` で描き直す紙の比（既定 `square`） |
| `analyze --replay-limit M` | 描き直すScoreの数の上限（既定5、最小1）。読み込んだ作品の先頭から選びます |
| `contact-sheet --order {name,similarity}` | 並べる順序。`name`（既定）はファイル名順です。`similarity` は、名前順の最初の画から始め、残りから直前の画に配置が最も近いものを順に選びます。フォルダ内のScore JSONを読みます |
| `contact-sheet -o PATH` | 出力するPNGのパス。既定は INPUT_DIR/contact-sheet.png です |
| `contact-sheet --columns N` | 1行に並べるサムネイルの数。1以上、既定は5です |
| `contact-sheet --thumb-size PX` | サムネイル枠の一辺（ピクセル）。64以上、既定は220です |

## 履歴とフィードバック

| コマンド | 主な旗 |
|---|---|
| `history` | `--limit`（既定20、1〜100）/ `--offset`（既定0）/ `--query`（`-q`） / `--starred` / `--for-revision` / `--for-share` / `--no-svg`（作品の絵を一覧に含めません。`svg`は空文字で返ります）/ `--batch-run-id ID`（自分のその batch の作品だけ。`batch` の要約JSONの `batch_run_id`）/ `--trashed`（ごみ箱の作品を出します）/ `--model MODEL`（指示書を書く工程か描く工程でそのモデルを使った作品だけ。作品に記録された `provider:model` の綴りで書き、繰り返すと「どれかを使った作品」） |
| `history-export` | hashを位置引数で指定 / `--from` / `--to`（hash下位桁の範囲。二つを一緒に書く）/ `--query`（`-q`） / `--out-dir`（`contact-sheet.png`・`summary.json` と、`items/` に作品ごとのJSON・SVG・PNGを書く。**`items/` に前からあるJSON・SVG・PNGは先に消す**） / `--columns` / `--thumb-size` / `--starred` / `--for-revision` / `--for-share`。hashか `--from` / `--to` が必須。coreのwheel（`inku_render`）が無ければ、何も書かずに止まる |
| `unread-words` | `--all`（管理者のみの全体集計）/ `--limit`（既定100、1〜500。`--all` を付けると2000まで）/ `--all-pages`（本人の未読語を全ページ取得。対応するサーバーが必要。`--all` とは併用できない） |
| `history share` | `--to-user` / `--to-group`（どちらか一方）/ `--permission {read,write}` |
| `history unshare` | `--to-user` / `--to-group`（どちらか一方） |
| `history acl` | （引数は作品IDのみ）いま誰がその作品を見られる／変えられるかを表示します |
| `history peers` | （旗なし）自分と同じ組織グループの利用者をIDつきで一覧します |
| `history state` | `--bytes`（応答が届いた実バイト数を添えます）。作品の総数と、最新の作品の時刻とIDだけを返します。**作品の絵は1バイトも読みません**ので、一覧を取り直す前に「変わったかどうか」だけを安く確かめられます |
| `history show WORK_ID` | `--part {all,description,ddl,score,draw-options,caption}`。作品の記述（作者が書いた文）・DDL・JSON Score・記録された描画の選択を表示します。既定の `all` は `id`・`at`・`description`・`ddl`・`score`・`draw_options` を1つのJSONで、`description`・`ddl` はその文だけを、`score` はJSON Scoreだけを、`draw-options` は作品に記録された選択（route・placement・sketch・composition・kotei・wild・catalog・canvas_aspect・models。記録の無い項目は null）だけを出します |
| `history mark WORK_ID` | `--star` / `--no-star`・`--note TEXT`（240字まで。超えた分は切り捨てる。空文字で消す）・`--for-revision` / `--no-for-revision`・`--title TEXT`（空文字で消す）・`--for-share` / `--no-for-share`（`--share-group-id ID`）。**`--note` だけを書いたときは今の星を読み直して一緒に送ります**（Serverの `/star` は `starred` の既定が false で、コメントだけ送ると星が外れるため）。一つも書かなければ断ります |
| `history trash WORK_ID...` / `history restore WORK_ID...` | ごみ箱へ移す／戻す。**UUIDの全文**で指定します（ごみ箱の作品は一覧に出ないので先頭数文字は使えません）。見つからないIDは数えず飛ばされます。永久削除は専用コマンドにせず `api` のままです |
| `history png WORK_ID` | `--out` / `-o`（必須。末尾が `/` のパスか既存のディレクトリなら、その中に `<UUID>.png`）/ `--size`（長い辺の画素数、64以上、既定1024）。保存された表示用のSVGを、画だけのPNGに焼きます。AIに作品を見せる時に使います。coreのwheel（`inku_render`）が要ります |

`WORK_ID` は作品のUUIDです。WebのキャンバスやライブラリーのUUIDのコピーボタン（`#`）でコピーでき、履歴のプレビューには先頭8文字が出ます。先頭の数文字だけでも指定できますが、2つ以上の作品に当てはまる時は候補を示して止まります。hashと違い、別の作品が同じUUIDになることはなく、保存の後に変わることもありません。

`--for-revision` は推敲マークの付いた作品だけに絞ります。スターとは別の印です。
`--for-share` は、所有者が組織グループへ開いた作品だけに絞ります。これも別の印で、3つは併用できます。

`history-export` は、hashを位置引数に並べて指定できます（描画のhashの末尾の文字）。`--query` などの絞り込みはhashを解決する前に掛かります。出力先には接触シートのPNGとJSONが書かれ、PNGには共有 core の wheel（`inku_render`）が要ります。

    uv run inku-cli history share WORK_ID --to-user USER_ID --permission read
    uv run inku-cli history share WORK_ID --to-group GROUP_ID --permission write
    uv run inku-cli history unshare WORK_ID --to-user USER_ID
    uv run inku-cli history acl WORK_ID
    uv run inku-cli history peers

共有できるのは**作品の持ち主と`admins`だけ**です。**読めることは渡せることではありません。**
宛先はIDで指定します。IDは `history peers` で調べられます。`--permission` の既定は `read` で、
`write` を渡すと、その作品の星・コメント・題・推敲したい印・ごみ箱への移動・削除もできるようになります。
共有された作品は自分の履歴一覧に現れ、他人のものだと分かる印が付きます。

### 作品の書き出し（ddl-export・export-card・workpack）

| 旗 | 内容 |
|---|---|
| `ddl-export WORK_ID --output` / `-o` | 書き出し先。省略すると標準出力へ出ます。`-o` を付けると、標準出力には書いたパス（`path`）と定義の数（`plugins`）だけを出します。出力は `inku.ddl-export.v2` で、作品の DDL と保存した lock が選ぶ定義・note を含みます |
| `export-card HASH_OR_UUID --out` / `-o` | 保存先のPNGパス。末尾が `/` のパス、または既存のディレクトリを指定すると、その中に `inku-card-<作品の短いhash>.png` の名前で書きます。それ以外のパスは、そのままPNGファイルとして書きます。必須です。紙は幅1080で、高さは絵の形と詞書で決まります |
| `export-card --no-seal` | 紙に小さく入る `inku` の印を入れません。省略時は入ります |
| `export-card --include-title` / `--include-date` / `--include-model` | 題（詞書の上）、日付、モデル名（紙の下の欄）を入れます。どれも省略時は入りません |
| `export-card` と `history png` の透かしの旗 | `--no-watermark`（電子透かしのメタデータを付けない）、`--watermark-visible`（画の隅に控えめな署名も描く）、`--watermark-author NAME`（署名に入れる作者名）、`--watermark-include-work-id`・`--watermark-include-created-at`・`--watermark-include-export-kind`（作品ID・保存日時・書き出しの種類を透かしに入れる。どれも省略時は入りません）。描画のhashは既定で透かしに入ります |
| `workpack export WORK_ID [WORK_ID ...] -o PATH` | ID または一意な ID の頭で選んだ作品を、指定したファイルまたはディレクトリへ作品パックとして書き出す |
| `workpack plan FILE` | パックの取り込み件数や題を表示する。作品は保存しない |
| `workpack import FILE` | パックの作品を取り込む。確認画面は出さない |

`HASH_OR_UUID` は、履歴のhashの下位4文字以上か、作品のUUIDの全体です。UUIDの先頭だけでは指定できません。

    uv run inku-cli ddl-export WORK_ID -o work.ddl.json
    uv run inku-cli paint --input-mode ddl --file work.ddl.json
    uv run inku-cli export-card HASH_OR_UUID -o ./cards/
    uv run inku-cli workpack export WORK_ID -o ./packs/
    uv run inku-cli workpack plan work.inkupack
    uv run inku-cli workpack import work.inkupack

`workpack import` の前に `workpack plan` で内容を確認できます。パックの上限は 256 MiB です。書き出し先がディレクトリなら、1 作品は `inku-<IDの先頭12文字>-<保存日時>.inkupack`、複数作品は `inku-works-<現在日時>.inkupack` の名になります。

### README のサンプルを作る

`export-animation WORK_ID [WORK_ID ...] -o PATH` には作品の UUID か、一意に決まる先頭の文字を再生順に並べます。同じ作品を二度は指定できません。`--format {gif,apng}` を省くと、拡張子が `.gif` なら GIF、`.png`・`.apng` なら APNG になります。ほかの拡張子では形式を指定してください。`--height PX` は高さ、`--hold SECONDS` は各コマを見せる秒数です。

- 1 作品では行ごとに描きます。`--no-ddl` で指示書を隠し、`--replay {restart,reverse,once}` で再生方法を選べます。
- 複数の作品では `--pattern {cut,crossfade,fade_white,slide}` で切り替え方を選べます。

出力 JSON には作品 ID の全文の並び、パス、バイト数、形式が入ります。1 作品では保存済み SVG との一致と指示書の読み取り結果も入ります。`history show --part caption` は題、記述、モデル、色カタログ、乱数の種（文字列）、版、ビルド番号、画面の形を作品 ID とともに返します。記録のない値は `null` です。

次の例は元の作品と画材を替えた子をつなぎます。`refine perform` は子を履歴に保存します。`CHILD_ID` には `Saved:` の次に出る `history_id` を使います。系譜では節の ID の隣に、見える作品だけ `work=` と作品 ID の先頭 8 字が出ます。

    uv run inku-cli history png WORK_ID --size 1000 -o sample.png
    uv run inku-cli history show WORK_ID --part caption
    uv run inku-cli export-animation WORK_ID --height 480 --no-ddl -o lines.gif
    uv run inku-cli refine perform WORK_ID --kind tool --all-tools etching -o ./samples
    uv run inku-cli lineage show WORK_ID
    uv run inku-cli export-animation WORK_ID CHILD_ID --hold 1 --pattern crossfade -o pair.apng

`--all-tools WORD` は画材のキーか日本語・英語の名で指定します。`--tool`・`--index`・`--mode per_sentence`・`--list` とは併用できません。

### 描画の枠が空くのを待つ

`export-animation`、`refine perform` の `--kind tool`・`ground`・`arrangement`・`fit`、`replay` は、Server の描画の枠が埋まっている（503 `render capacity is full`）と、`Retry-After` に従って待ってから送り直します。待つのは最初の 503 から 60 秒までで、待つ事は標準エラーに 1 行出ます。60 秒で空かなければ 503 を表示して終わります。`paint`、`batch`、作品の保存は送り直しません。

## プラグインと参照

| コマンド | 内容 |
|---|---|
| `plugin list` | ロード済み／拒否された v2 パッケージ、namespace、version、拒否理由を JSON で取得する |
| `plugin validate FILE` | ローカルの v2 JSON または zip を管理 API の三段階の検査へ送る。JSONは1,000,000字まで、zipは16 MiBまで |
| `plugin preview FILE` | ローカルのプラグインのファイルを導入せずに描き、SVG と並べて見る `index.html` を書く（下） |
| `reference [--md \| --json] [-o FILE]` | 実装内の語彙・定数テーブルの機械生成ダンプ。既定はMarkdown |

`plugin validate` は管理者セッション、`plugin list`・`plugin preview`・`reference` はログイン済みセッションを必要とします。

`plugin preview` は、作者が見た目を確かめるための試し描きです（[PLUGIN §3.10](../../PLUGIN.ja.md)）。FILE は v2 のパッケージ（`package.json` か zip）、v2 の定義一つ、v2 の書き出しファイルのどれでもよく、その定義を書き出しファイルを読み込んだときと同じく、その描画だけに渡して `/api/compose` で描きます。Server には導入しません。

| 旗 | 内容 |
|---|---|
| `--ddl TEXT` / `--ddl-file FILE` | 描く DDL。無ければ各語の例文（`--lang` の言語）を描く。例の無い語は主名だけで描き（ja は `｛名｝。`、en は `{name}.`）、物は置いて描きます（`｛名｝を置く。`／`Place {name}.`）。`--lang` の名が無い語があると止まります。書き出しファイルはそれ自身の DDL |
| `--before TEXT` | 各 DDL の前に置く DDL。地を決めるときに使う（例：`和紙。`） |
| `--lang {ja,en}` | 例文と note の言語。既定は `ja` |
| `--seed SEED` | 構図の種。繰り返して複数。既定は 1 2 3 4 |
| `--out-dir DIR` | SVG と `index.html` の置き場。既定は `plugin-preview` |
| `--png` | PNG も書く。共有 core の wheel が要る |
| `--canvas-aspect ID` / `--color-catalog ID` | 紙の比と色カタログ |
| `--strict` | どれかの描画に診断があれば終了コード 1 |

描画ごとに、語、種、結果（`ok`・`diagnostics`・`failed`）、図形の指示の数（物の中身の数も）、診断の理由を一行ずつ出します。描けなかった描画があれば終了コード 1 です。

    uv run inku-cli plugin preview docs/plugins/akikusa-nihonga.zip --before 和紙。
    uv run inku-cli plugin preview my-word.json --ddl '「右端」（横2/3〜1、縦1/3〜2/3）に、一辺0.3の｛石｝を置く。' --seed 1 --seed 2 --png

## 奥書

    uv run inku-cli colophon ITEM_ID --language ja --dry-run

起点から対象作品までの一本の枝を、vision対応モデルが世代順に一人称で読みます。通常は署名付きの奥書を追記保存し、`--dry-run` は保存せず標準出力だけを行います。`--vision-model` で読み手を選べます（`--model` は旧名）。`--json` を付けると応答全体を印字し、`--output FILE` を付けると朗読の本文をUTF-8のファイルにも書きます。`--language` の既定は `ja` です。

奥書は評価・選別のコマンドではありません。生成、推敲、枝の選択へ接続してはいけません。

## 管理

| コマンド | 内容 |
|---|---|
| `user list / create / update / delete` | ユーザーアカウントの管理 |
| `group list / create / update / delete` | ユーザーグループの管理 |
| `config show` | サーバーのシステム設定を表示する |
| `config update` | サーバーのシステム設定を更新する |
| `single-user show` | 単独利用モードのサーバーがどのアカウントで開くか、ほかに誰を選べるかを表示する |
| `single-user set USER_ID` | 開くアカウントを移す（移す先は `admins` に属している必要があります） |

`user` は`admins`または`leaders`のセッションを必要とします。`admins` でない `leaders` は、自分のユーザーグループのアカウントだけを見て、作り、変え、消せます。付けられる権限グループは `users` だけです。`group list` は両方から使えますが、`group create / update / delete` は`admins`が必要です。`config` は`admins`のセッションを必要とします。`user create` の権限グループは `--permission-group {users,leaders,admins}` で指定し、複数回渡せます。既存の制限値、ログ保存ポリシー、DBバックアップ設定は `config` の対象です。描画の並列度には専用の旗がないので、`api PUT /api/settings/render-concurrency` で設定し、`api GET /api/settings/status` の `render_concurrency` で読みます（[サーバー設定§2.3](server-configuration.md#23-artifactと同時実行)）。

`single-user` は`admins`のセッションを必要とします。単独利用モードが無効のとき、または移す先のアカウントが無い・`admins`に属さないときは、`single-user set` は400で拒否されます。`group delete` は、グループに所属するアカウントがまだ残っていると409で拒否されます。削除が通ると、そのグループの共有の許可も消えます。

### user の旗

| 旗 | 内容 |
|---|---|
| `user create --group-id ID` | 作成時にユーザーグループへ入れます |
| `user update --username` | ユーザー名を変えます |
| `user update --email` | メールアドレスを変えます |
| `user update --password` | パスワードを変えます。`admins`が自分以外の利用者を再設定するときだけ使えます（それ以外は現在のパスワードが要り、このコマンドにはその旗が無いので、`api PATCH /api/users/ID --data '{"password":…,"current_password":…}'`を使います） |
| `user update --group-id ID` | 所属するユーザーグループを変えます。グループから外すときは、`api PATCH /api/users/ID` で `{"group_id": null}` を送ります |
| `user update --permission-group {users,leaders,admins}` | 権限グループを置き換えます。複数回渡すと複数を与えます |
| `user delete --cascade` | アカウントの生成履歴も一緒に消します。付けないと、履歴のあるアカウントは消えず、サーバーは409を返します。系譜のノードは、付けても付けなくても消えます。別のアカウントの系譜か奥書がこのアカウントの作品につながっているときと、管理者が一人も残らないときも、409で断ります |

### config update の旗

制限値の9項目のうち、4項目（`max_expanded_primitives`・`max_expanded_per_instruction`・`max_instructions`・`schema_count_max`）は作品の上限として効きます。残りの5項目（`literal_count_threshold`・`represented_count_min`・`represented_count_max`・`ddl_count_max`・`ddl_count_max_grid`）は保存済みの作品のために残す旧互換の値で、数を書き換えません。

| 旗 | 内容 |
|---|---|
| `--local-auth true\|false` | ローカル認証は無効にできないため、指定できるのは `true` だけです。`false` は409で拒否されます。省略すると変えません |
| `--backup-interval N` | 自動DBバックアップの間隔（日）（1〜365）。省略すると変えません。[サーバー設定§8](server-configuration.md#8-backupと復旧) |
| `--backup-generations N` | 自動DBバックアップを残す世代数（1〜100）。超えた古い自動バックアップは、新しいものを作るたびに消えます |
| `--log-retention-days N` | ログを残す日数（1〜3650）。[サーバー設定§9](server-configuration.md#9-log) |
| `--log-retention-enabled true\|false` | ログの保存を有効／無効にします |
| `--log-compress true\|false` | ログを圧縮します |
| `--limit-max-expanded-primitives N` | 作品ごとの墨（図形）の数の上限。文の分を足すと超えるときは、単純な図形の繰り返しなら収まる数まで描き、それ以外は描かずに残し、どの文かを作品の診断に出します。DDLの文は変えません |
| `--limit-max-expanded-per-instruction N` | 一つの型（テンプレート）あたりの墨の数の上限。作品全体の上限の内側で効きます |
| `--limit-max-instructions N` | 作品ごとの物体テンプレートの数の上限。コンパイラの資源上限です |
| `--limit-literal-count-threshold N` | 旧互換の値。現行の経路では、数を帯に置き換えません |
| `--limit-represented-count-min N` | 旧互換の値。保存済みの作品のために残しています |
| `--limit-represented-count-max N` | 旧互換の値。literal thresholdに対して正規化されます |
| `--limit-ddl-count-max N` | 旧互換の値。現行の経路では、記述の数を書き換える規則ではありません |
| `--limit-ddl-count-max-grid N` | 旧互換の値。保存済みの作品のために残しています |
| `--limit-max-generated-svg-mib N` | 新しく生成するSVGを保存するときの安全上限（MiB）。1〜32で、範囲外は送る前に断ります（Serverの既定は12）。墨の数の上限ではなく作品にも記録されないので、`paint --limits` には使えません |
| `--limit-schema-count-max N` | 一つの並びで描ける数の上限。超えた数の扱いは上と同じで、DDLの文の数は変えません |
| `--limits-reset` | すべての制限値を既定に戻します。他の `--limit-*` は無視されます |

## 全公開APIの操作

専用コマンドがないAPIは api で呼び出します。pathは /api/... または /health の相対pathだけを受け付け、別hostへの転送は拒否します。

    uv run inku-cli api GET /api/color-catalogs
    uv run inku-cli api GET /api/history --query limit=20 --query starred=true
    # 自分の指定バッチの作品だけを取得する（専用の旗があります）
    uv run inku-cli history --batch-run-id RUN_ID
    uv run inku-cli api PATCH /api/auth/me/settings --data '{"ui_theme":"dark"}'
    uv run inku-cli api POST /api/history/trash --file ids.json
    uv run inku-cli api DELETE /api/history --header X-Inku-Confirm=permanent-delete-trash
    uv run inku-cli api GET /api/history/WORK_ID/svg --query profile=editable --output work.svg

--data と --file は同時指定できません。JSON以外のresponseは --output へ保存できます。認証不要endpointには --no-auth を指定できます。

権限はGUIと同一です。`users`だけを持つ利用者は本人の作品・設定と、**自分に共有された作品**、`leaders`は同一グループの利用者管理と**自分の組織の作品**、`admins`はserver設定、全ユーザー管理、全体未読語集計、**全作品**を操作できます。権限グループの外の呼び出しは403、未ログインは401です。**見えない作品を名指しした書き込みは403ではなく404、または「0件」を返します** —— 403は「その作品は在る」と教えてしまうためです。

保存系APIを再試行する場合は、同じ Idempotency-Key を指定すると作品と系譜の二重保存を防げます。

    uv run inku-cli api POST /api/history --file work.json --header Idempotency-Key=import-20260715-001

### 描画待ちの503から続ける

`paint` が503（`render capacity is full`）で終わり、メッセージに `execution_id` があれば、表示されたIDで `inku-cli execution perform EXECUTION_ID` を実行します。同じ依頼を送り直すと、新しい実行でAIをもう一度使います。この場合、CLIは自動で再送しません。`execution perform` は結果をJSONで出力します。元の依頼に `--save-history` を付けなかった場合は、`result.svg` から絵を取り出します。`batch` の失敗した行には `execution_id` が付かないので、その行を描き直します。

### 409の承認・作者編集待ちから続ける

`paint`／`batch`が`pipeline_patch_approval_required`または`pipeline_author_action_required`で409になったら、同じ生成を再送せず、止まった実行を `execution` で続けます。409のメッセージの末尾に、対象の `variation_id`・`execution_id`・`revision` と `inku-cli execution show VARIATION_ID` の案内が出ます（`detail.current_view` と `pipeline_variation_id`／`pipeline_execution_id` からの写しです）。以下の`VARIATION_ID`／`EXECUTION_ID`と`REVISION`は、それらまたは最新viewの`variation_id`／`execution_id`／`authority.revision`へ置き換えます。revisionは10進文字列のまま使います。`execution` の各コマンドは、Web の同じボタンが送る pipeline の呼び出しを一つずつ送るだけで、CLIは何も足しません。

```sh
uv run inku-cli execution show VARIATION_ID
```

`busy`がfalseになってから操作します（`--wait` を付けると、busy が false になるまで待ってから表示します。`execution` の全コマンドが持ちます）。`phase.tag=awaiting_patch_approval`なら、現在の`document.source`と`phase.candidate.source`／`phase.patch`を読み、採用する場合だけ`phase.proposal_digest`を`DIGEST`へ写して送ります。

```sh
uv run inku-cli execution approve EXECUTION_ID --revision REVISION --digest DIGEST
```

採用せず自分で直す場合は `execution decline EXECUTION_ID --digest DIGEST` を送り、最新viewを読みます。`needs_user_edit`などで編集する場合も、`document`があれば`document.source`を元にDDL全文を直し、なければ作者がDDL全文を書きます。全文をUTF-8のファイル（`-` で標準入力）へ保存して送ります。

```sh
uv run inku-cli execution edit EXECUTION_ID --revision REVISION --file author.ddl
uv run inku-cli execution show VARIATION_ID
```

編集応答が新しいvariation／executionを返した場合は以後そのIDを使います。`show` を間隔を空けて繰り返す（または `--wait`）で、`busy=false`かつ`phase.tag=score_ready`で`delivery`があることを確認して演奏します。承認後にも同じ確認が必要です。

```sh
uv run inku-cli execution perform EXECUTION_ID --wait
```

`busy=false`で`result`が出るまで待ち、完成結果を確認します。再び承認・編集待ちなら該当手順へ戻り、`failed`／`cancelled`なら止めます（途中で止めるときは `execution cancel EXECUTION_ID`）。`authority_conflict`／`stale_result`の409では`execution show`で最新viewを読み直し、古いrevisionやdigestを再送しません。承認・編集・演奏は同じログイン利用者のexecutionに対して行います。


## AI自律および作品品質向上のためのコマンド

AIエージェントによる自動生成、評価、および系譜ツリーを辿った自律的な推敲ループで使用可能な専用コマンドです。実行手順は`inku-cli AI自律運転・テスト用リファレンス`が持ちます。

### 1. 作品系譜 (lineage)
作品の派生ツリーを表示します。

* **系譜ツリーの表示**:
  ```sh
  uv run inku-cli lineage show WORK_ID --depth 3
  ```
  指定した作品IDを中心に、親・子ノードの関係をコンソール上にツリーテキスト表示します。指定できるのは作品の UUID（全文か、一意に決まる先頭の文字）と、系譜の節の ID（全文）です。`--json` を指定すると生JSONで出力します。`--depth` は子孫をたどる世代の数（既定2）、`--limit` は読むノードの数の上限（1〜200、既定200）です。

### 2. 推敲と派生生成 (refine)
既存作品を親ノードとして紐付け、局所的な別案を生成・保存します。

* **推敲候補の自動生成**:
  ```sh
  uv run inku-cli refine perform WORK_ID --kind layout -o ./refinements --png
  ```
  `--kind` に `layout` (構図), `color` (配色カタログ), `arrangement` (色の取り合わせ), `ground` (地), `tool` (道具), `fit` (別の紙へのはめ込み) のいずれかを指定し、別案を生成してサーバーに保存します。`-o` を付けるとローカルファイルとしても書き出し、`--png` を足すとPNGも書きます（`-o` が無ければ `--png` は働きません）。どちらも Web の推敲と同じく、元の作品の保存した指示書（DDL）から描き、記述を読み直しません。`layout` は指示書の範囲を新しい配置の seed で選び直し、`color` は保存した Score を別の色カタログで描きます（どのカタログかはCLIがくじで選びます）。DDLを編集した作品も同じように推敲できます。写生は元の作品の写生文をそのまま引き継ぎ、写生を呼び直しません。`--no-save` を付けると保存しません。残りの4種は、Serverが保存済みの作品から描き直します（plan → render の順）。保存は `POST /api/history` に、Serverが返した `derivation_metadata`（法則の記録を含む）をそのまま載せます（CLIは記録の鍵を自分では書きません）。`derivation_kind` は順に `color_arrangement_change`・`ground_change`・`tool_change`・`canvas_fit` です。`wild` は `--wild` を書いたときだけ送り、Serverの既定（作品が wild でも off）に従います。保存の側も同じです：`arrangement`・`ground`・`tool` の子は保存のときにServerが描き直すので、保存の本文の `render_wild` も `--wild` を書いたときだけ true にします（親が wild でも、書かなければ wild にしません）。`fit` はServerが親の値を使います。

  | `--kind` | 旗 |
  |---|---|
  | `arrangement` | `--index N`（省くとplanの先頭）・`--list`（planを表示して描かない） |
  | `ground` | `--material NAME`（必須）・`--list` |
  | `tool` | `--mode {uniform,per_sentence}`（既定 `uniform`）・`--all-tools WORD`（全文に同じ画材）・`--tool IDX=WORD`（繰り返せる。どちらも省くとplanの変更の `--index` 番目、既定は先頭）・`--list`。**`tool` の `--index` は呼ぶたびに変わります**（Serverが道具のplanを呼ぶたびに新しい seed で作るため、同じ番号でも別の候補になります）。`--list` で見た `tools` を `--tool IDX=WORD` で渡してください。`arrangement` の `--index` は安定です |
  | `fit` | `--canvas-aspect ID`（必須） |

  別の種類の旗を書くと、送る前に断ります。
* **手動候補の系譜保存**:
  ```sh
  uv run inku-cli refine save PARENT_NODE_ID --kind layout --file score.json --input-text "入力記述"
  ```
  `--kind` は `layout` か `color` だけです（CLI がこれら以外を引数エラーで断ります。`arrangement`・`ground`・`tool`・`fit` はServerが描き直すときの派生の記録 `derivation_metadata` が要り、API でも422になるため `refine perform --kind` で保存します）。ローカルで調整したScore JSONを、親ノードに接続した派生（子）としてサーバー履歴へ直接インポートします。`--svg-file` でSVGを添えられます（省略するとSVGは空で保存されます）。

### 3. 多モデル比較 (inspect)
同一の記述に対して、複数のモデルがどのように解釈（DDL）および描画するかを順に実行し、比較します。

今後の実providerテスト・比較はPrimaryをChatGPT でサインイン / GPT-6.2-Sol、SecondaryをGemini API（Cloud）/ Gemma 4 31B ITとし、NVIDIA NIMを対象・対照・fallback・Vision評価へ含めません。[AI向けテスト手順](cli-reference-for-ai.md)に従い、接続失敗時は止めます。

`inspect` は `paint` と同じ旗のうち `--route`・`--composition`・`--placement`・`--sketch`・`--catalog-mode`・`--color-catalog`・`--catalog-id`・`--canvas-aspect`・`--instruction-lang`・`--ui-lang`・`--defaults`・`--render-seed`・`--composition-seed` を受け取ります（旗を一つも書かなければ、記述とモデルだけを送ります）。モデルだけは `--models` で替え、保存・生成回数には数えません。Web の既定と同じ条件で比べるには `--defaults web` を使います。保存した既定モデル（`models --stage1-model`）は `inspect` には効かず、`--models` が必須です。`-o` は必須で、モデルごとの `inspect-<モデル>.json`・`.svg` と `inspection-summary.json` を書きます。失敗したモデルはそこに `"success": false` と残り、終了コードは0のままです。

```sh
uv run inku-cli inspect "青い線を引く" --models "chatgpt:gpt-6.2-sol,gemini:gemma-4-31b-it" -o ./inspection --png
```

### 4. フィードバック (review)
解釈に自信のなかった語彙をサーバーへ通知します。

* **未読語のフィードバック登録**:
  ```sh
  uv run inku-cli review unread "薄墨" --context "薄墨の地に円を描く"
  ```
  AIが正しく変換できなかった語彙と文脈を、サーバーの未読語台帳へ通知・登録します。

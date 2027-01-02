# inku-cli AI自律運転・テスト用リファレンス

本ドキュメントは、AIエージェントが `inku-server` をコマンドラインから操作し、自律的に作品の生成、評価、および「系譜（Lineage）」を駆使した「推敲（Refine/Vary）」の品質向上プロセスをテスト・実行するためのガイドラインです。

対象はinku v2.15.758（Web Build 1851）です。旗の全一覧は`inku-cli リファレンス`が持ちます。

## 言葉で位置を書く

`inku-cli paint "TEXT" --route read_and_draw --placement words` は書く回と見比べで「言葉」と位置や向きの数字を一緒に書きます。`--placement words` は `--route read_and_draw` が要り、`stages`（既定）では Server が断るので CLI も送る前に断ります。DDL 入力では効かず警告して送ります。`--route read_and_draw` で `--placement` を省くと、`--defaults none`（既定）では設定にかかわらず `words` になります（`--defaults web` では Web の既定を使います）。`--placement numbers` で数だけを書きます。引用の言葉を直して描くと、その句の位置や向きを読み直します。

`inku-cli reposition WORK_ID --index 0 --index 2` は先頭と三番目の句の数字を伏せて置き直し、子の作品を保存します。句の番号は 0 から始まります。`--index` を省くと全ての対象を置き直します。`--model` で置き手を指定できます。送信失敗か全て不採用なら子を作りません。

## 音譜の取得

`inku-cli onpu --work <作品ID> --out onpu.json` は Server の音譜 JSON をそのまま保存します。断られたとき（404・422・429）は `HTTP <番号>: <理由>` を出して終了コード 2 で終わり、429 では `Retry-After` も示します。

今後の実providerテスト・比較では、次のモデルを使います（接続はChatGPT でサインインとGemini API（Cloud）の2系統）。NVIDIA NIMは候補・既定・fallback・Vision評価から外します。

| 用途 | 接続とモデル | 明示するモデル参照 |
|---|---|---|
| Primary | ChatGPT でサインイン / GPT-6.2-Sol | `chatgpt:gpt-6.2-sol` |
| Secondary | Gemini API（Cloud）/ Gemma 4 31B IT | `gemini:gemma-4-31b-it` |
| Quick | ChatGPT でサインイン / GPT-6.1-Terra | `chatgpt:gpt-6.1-terra` |
| Vision | ChatGPT でサインイン / GPT-6.1-Sol | `chatgpt:gpt-6.1-sol` |
| Vision | ChatGPT でサインイン / GPT-6-Astra | `chatgpt:gpt-6-astra` |

Visionの2つは、画像を読ませる試験にこの順で使います（出力画像の確認にVisionを併用する場合など）。GPT-6-Luna は作者が名指す時だけ使います。

実行前に本人の接続・公開モデル・利用枠を確認します。ChatGPT でサインインの接続条件は[接続ガイド](../../docs/guide/chatgpt-plan.ja.md)に従います。SecondaryはGemini APIの接続であり、NIMの`google/`付きIDやローカルGemmaへ読み替えません。モデルを明示できない入口や接続失敗では実行を止め、NIMへ切り替えません。比較では同じ記述とseed等の条件を固定し、実際のprovider・モデル・結果を記録します。

---

## AI自律・品質向上ワークフロー（テスト手順）

AIエージェントが作品を漸近的に改善していくための標準的な実行手順です。

### ステップ 1: セッションの確立と接続確認
API接続が正常に行えるか、現在ログインしているユーザーの権限グループを確認します。

独自の CA を使う HTTPS 接続では、設定ファイルの `ca_file` または環境変数 `INKU_CA_FILE` に CA の PEM ファイルを指定します。接続先ごとの設定は [inku-cli リファレンス](cli-reference.md)を参照してください。

```sh
uv run inku-cli me
```
* **期待される出力 (JSON)**: `permission_groups` が `["admins"]` や `["users"]` のような文字列の配列であるオブジェクト。
* **AIの判断ロジック**: 応答に `id` と `username` が含まれていれば接続成功。

### ステップ 2: 新規作品の作成（起点 / Root）
指示文（詞書）をもとに最初の作品を生成し、サーバーの履歴に保存します。

```sh
uv run inku-cli paint "白い余白に、黒い太筆の波線を一本引く。" --stage1-model chatgpt:gpt-6.2-sol -o ./test_output --png --save-history
```
`--stage1-model`は描画モデル（指示書を書く工程と補完に共通。引数の名は以前の`Stage 1`の名のまま）を指定します。Secondaryを試すときは`gemini:gemma-4-31b-it`を明示します。省略してサーバーや保存済みCLI設定の既定へ委ねません。

* **期待される出力 (JSON)**:
  生成された作品のメタデータを含む JSON オブジェクト。
  * `history_id`: `"d5989732-9f3a-4dd2-82df-c49c50761119"` (例)
  * `render_hash`: 作品固有のレンダリングハッシュ
  * `paths.json`, `paths.svg`, `paths.png`: 各種出力ファイルのローカルパス
* **AIの判断ロジック**: 出力から `"history_id"` を抽出して `PARENT_ID` として変数に保持します。

### ステップ 3: 派生作品の自動生成（推敲 / Refine）
作成した作品を親ノードとし、特定の要素（構図・色）を変動させた推敲作品を生成して系譜に繋げます。

```sh
# 親ID: PARENT_ID (例: d5989732-9f3a-4dd2-82df-c49c50761119) の配置を推敲
uv run inku-cli refine perform PARENT_ID --kind layout -o ./test_output --png
```
* **パラメータ `--kind` の選択基準**:
  * `layout`: 線の位置や大きさを再構築したいとき。新しい `composition_seed` を置き、指示書の数で書いた範囲と角度を選び直す（モデルを使わない。指示書に穴が残るときだけ補完を通る）
  * `color`: 他の色カタログを適用したいとき。どのカタログかは CLI がくじで選ぶ（LLM呼び出しなし）
  * `arrangement`: 同じ色カタログの中で色の取り合わせを替えたい（`--index N`、`--list` でplan）。`ground`: 地を替えたい（`--material NAME`、`--list`）。`tool`: 道具を替えたい（`--mode`・`--tool IDX=WORD`・`--index`、`--list`。`tool` の `--index` は呼ぶたびに別の候補になるので、`--list` で見た tools を `--tool IDX=WORD` で渡す。`arrangement` の `--index` は安定）。`fit`: 別の紙へはめ込みたい（`--canvas-aspect ID`）。この4種はServerが保存済みの作品から描き、返った `derivation_metadata` をそのまま載せて保存します（`arrangement`・`ground`・`tool` の wild は `--wild` を書いたときだけ。保存の側も同じで、親が wild でも書かなければ wild にしません。`fit` は親の設定を使います）
* **期待される出力**: `-o`を省くと派生作品のメタデータを JSON で表示します。`-o DIR` を付けると DIR に `refine-<kind>-<render_hash_short>.json` と `.svg`（`--png` を付けると `.png` も）を書き、JSON の代わりに `Saved:` の行を表示します。`-o` が無ければ `--png` は働きません。

`--kind` はサーバーへ `derivation_kind` として記録されます（`layout` / `color` / `arrangement` / `ground` / `tool` / `fit` の順に `layout_change` / `catalog_change` / `color_arrangement_change` / `ground_change` / `tool_change` / `canvas_fit`）。系譜のedgeを検証するときはこの値を読みます。古い作品の辺には `touch_change`・`reinterpretation` もありますが、今この種類を作るコマンドはありません。

### ステップ 4: 作品系譜の探索と状態確認
追加した派生作品が、親作品のツリーに対して正しくエッジ（派生タイプ）で連結されているかをコンソール上で探索します。

```sh
uv run inku-cli lineage show PARENT_ID
```
* **期待される出力 (ツリー表示の例)**:
  ```text
  Work lineage:
  - (Root) dfced380 work=d5989732 [Displayed] : 白い余白に、黒い太筆の波線を一本引く。
    - (layout_change) b91ae625 work=7c31f0a2  : 白い余白に、黒い太筆の波線を一本引く。
  ```
* **AIの判断ロジック**: 親ノード（`dfced380`）の配下に、指定した `derivation_kind`（例: `layout_change`）のエッジで子ノード（`b91ae625`）がネストされていることをパースし、系譜が正しく成長していることを検証します。`work=` は作品IDの先頭8文字で、削除された作品と見る権限の無い作品には出ません。

### ステップ 5: 出力画像の確認と選定
書き出したPNGを同じ表示条件で見比べ、入力記述、構図、色、欠落や回帰を確認し、選定理由を記録します。Visionを併用する場合は、本人が公開したVisionのモデル（またはPrimary・Secondary）を明示できるWeb/APIの入口を使い、実際の接続とモデルを確認します。

必要なモデルを選べる入口が無ければ、画像の確認結果だけを記録して止めます。

---

## コマンド API リファレンス（AI高速参照用）

### 0.5 `plugin`

* **`plugin list`** — ロード済み／拒否された v2 パッケージと理由を JSON で取得します。
* **`plugin validate <FILE>`** — ローカルの v2 JSON または zip を管理 API の三段階の検査へ送ります。
* **`plugin preview <FILE>`** — v2 のパッケージ・定義・書き出しファイルを導入せずに描き、`--out-dir`（既定 `plugin-preview`）に SVG と `index.html` を書きます。`--ddl` か `--ddl-file`・`--before`・`--lang`・`--seed`（繰り返し、既定 1 2 3 4）・`--canvas-aspect`・`--color-catalog`・`--png`・`--strict`。描けない描画があると終了コード 1。`--strict` を付けると、診断を報告する描画があっても終了コード 1。
* `plugin validate` は管理者セッション、`plugin list` と `plugin preview` はログイン済みセッションで実行できます。試験で生成するファイルは Git 追跡しません。

### 0.6 `reference`

* **`reference [--md | --json] [-o FILE]`** — 実装内の語彙・定数テーブルの機械生成ダンプを取得します。既定は Markdown、`--json` で構造化 JSON。`-o` でファイルへ保存します。
* 冒頭に APP_VERSION / BUILD_NUMBER / git short hash / 生成日時 / インストール済みの各プラグインパッケージの namespace・name・version・status（拒否されたものを含む）を付けます。
* 収録は7節（歳時記、正規化DDL定型句、Score schema、色解決、weight 特性、演奏、検証規約）で、すべて実装モジュールから取得します。値をどこにも手書きしない「鏡」であり、生成・受理・coerce のいかなる判定にも接続しません。
* 設計・執筆セッションの冒頭資料として、生成した Markdown 一枚を添付する運用に使います。ログイン済みセッションで実行できます。

### 0.7 沈黙する送り手に注意する

**`paint` / `batch` は、書かなかった旗についてサーバーの既定で描きます。**そしてサーバーの既定はWeb UIの既定と同じとは限りません。自律運転の結果をWeb UIの結果と比べる場合は、**`--defaults web` を第一の解にしてください**。設定の「描画デフォルト」（`GET /api/auth/me`）を読み、書かなかった旗だけをWeb UIと同じ値で埋めます（書いた旗が勝ちます。`draw_defaults` を返さない旧Serverは断って止まります）。ある保存作品と同じ選択で描くなら `--like WORK_ID`（`--defaults web` とは併用できません）。旗を一つずつ固定するなら、次を明示します。`--wild` には切の形が無いので、切にするときは書きません。

| 旗 | サーバー既定 | Web UI既定 |
|---|---|---|
| `--sketch` | 切 | ユーザー設定（新規は入） |
| `--route` | `stages` | ユーザー設定（新規は `read_and_draw`） |
| `--composition` | 切 | ユーザー設定（新規は入） |
| `--wild` | 切 | ユーザー設定（既定は切） |
| `--catalog-mode` | `fixed` | ユーザー設定（新規は `auto`） |

```sh
uv run inku-cli paint "TEXT" --defaults web -o ./out --png
# 旗で固定する場合
uv run inku-cli paint "TEXT" --stage1-model chatgpt:gpt-6.2-sol --sketch --route read_and_draw --composition on --catalog-mode auto -o ./out --png
```

全自動で描いた試験作品には、保存と同時に `--save-history --note "test data"` でコメントを付けられます（`--note` は星を変えません）。
変奏は廃止しました。変奏の旧い強度・seedの旗を使わないでください。推敲は配置・色カタログ・色の取り合わせ・地・道具・はめ込みです。保存済みの変奏情報は旧作品の記録として保持し、新規要求や保存には渡しません。pipelineの作品IDとScoreの揺らぎは別の契約で、変更しません。

### 1. `lineage`
* **`lineage show <ITEM_ID> [--depth D] [--limit L] [--json]`**
  * 指定したIDを基点とする系譜ツリーを表示します。
  * `--depth` は子孫をたどる世代の数（既定2）、`--limit` は読むノードの数の上限（1〜200、既定200）です。
  * `--json` を指定すると、ツリーに含まれる全ノードとエッジの接続情報（`parent_node_id`, `child_node_id`）を取得できます。

### 2. `refine`
* **`refine perform <ITEM_ID> --kind {layout|color|arrangement|ground|tool|fit} [-o DIR] [--png] [--no-save]`**
  * 対象作品の保存した指示書（DDL）から局所的な別案を描き、系譜を繋いで履歴に保存します（`--no-save` を付けると保存しません）。記述は読み直しません（`layout` は新しい配置の seed で位置と範囲を選び直すので、DDL の数が変わることがある。`color` は色カタログだけを替える）。`arrangement`・`ground`・`tool`・`fit` の旗と使い分けは基本リファレンスの「推敲と派生生成」にあります。
* **`refine save <PARENT_NODE_ID> --kind layout|color --file SCORE_JSON --input-text T`**（`arrangement`・`ground`・`tool`・`fit` は `refine perform --kind` で保存する。`refine save` は `layout`・`color` のみ受理）
  * ローカルで編集・生成した Score JSON を、任意の親ノードに接続する子ノードとして直接インポートします。

### 2.5 `colophon`

* **`colophon <ITEM_ID|NODE_ID> [--vision-model M] [--language ja|en] [--dry-run] [--json] [-o FILE]`**
  * rootから対象作品までの一本の枝を、vision対応モデルが世代順に一人称で読みます。
  * 通常は署名付き奥書を追記保存します。`--dry-run`は保存せず標準出力だけを行います。
  * 奥書は評価・選別コマンドではなく、生成、推敲、枝選択へ接続してはいけません。

### 2.6 `execution`
* **`execution show <VARIATION_ID>`**・**`execution approve|decline|edit|perform|cancel <EXECUTION_ID>`**
  * `paint` が503（`render capacity is full`）で終わり、メッセージに `execution_id` があれば、表示されたIDで `inku-cli execution perform EXECUTION_ID` を実行します。同じ依頼を送り直すと、新しい実行でAIをもう一度使います。CLIは自動で再送しません。`execution perform` は結果をJSONで出力します。元の依頼に `--save-history` を付けなかった場合は、`result.svg` から絵を取り出します。`batch` の失敗した行には `execution_id` が付かないので、その行を描き直します。
  * `paint`／`batch` が承認待ち・作者編集待ちの409で止まったとき、同じ生成を再送せずに続けます。409のメッセージの末尾に `variation_id`・`execution_id`・`revision` が出ます。`approve` は `--revision R --digest D`、`decline` は `--digest D`、`edit` は `--revision R --file DDL`、全てに `--wait`（busy が false になるまで待つ）。revision と digest は `execution show` で読んだ値を使い、`authority_conflict`／`stale_result` の409では読み直します。

### 2.7 `history mark`・`history trash`・`history restore`
* **`history mark <ITEM_ID> [--star|--no-star] [--note T] [--for-revision|--no-for-revision] [--title T] [--for-share|--no-for-share] [--share-group-id ID]`**
  * `--note` だけのときは今の星を読み直して一緒に送ります（Serverの `/star` は `starred` の既定が false で、コメントだけだと星が外れるため）。
* **`history trash|restore <WORK_ID>...`**（UUIDの全文）

### 2.8 追随の旗（`history`・`models`・`paint`・`render-score`・`config`）
* **`history [--batch-run-id ID] [--trashed] [--model M ...]`**：自分の batch の作品だけ（`batch` の要約JSONの `batch_run_id`）・ごみ箱・使ったモデルで絞ります。
* **`models --list [--purpose drawing|vision]`**：Serverが今出しているモデルと、今使えるか。`--stage1-model` と `--vision-model` は保存の前にServerに確かめます（読めない参照とServerが知らないproviderだけ断り、一覧に出ていない・今は使えないモデルは警告して保存。一覧は開発者モードなどで絞られるため）。保存モデルが効くのは `paint`・`batch`（Vision は `paint --image` と `colophon`）で、ほかは旗かServerの既定です。
* **`paint --composition-form F --main-law L | --thesis T`**：`--route read_and_draw --composition on` が要ります（`--defaults web` でも可）。`--parent` とは併用できず、`--thesis` はほかの二つとも併用できません。書いたときだけ pipeline の実行として送り、結果は `/api/paint` と同じ形です。
* **`paint --image`**：Visionモデルの指定も保存も無ければ送らず、ServerがWebのVision設定を使います。
* **`render-score --wild`**：書いたときだけ送ります。書かなければ、`--from-work` でも、wild で描かれた作品を天井を残して描きます。
* **`config update --limit-max-generated-svg-mib N`**（1〜32）：SVGの安全上限。作品の上限ではないので `--limits` には使えません。

### 3. `inspect`
* **`inspect <TEXT> --models <MODEL_A,MODEL_B,...> -o DIR [--png]`**（`--route`・`--composition`・`--placement`・`--sketch`・`--catalog-mode`・`--color-catalog`・`--catalog-id`・`--canvas-aspect`・`--instruction-lang`・`--ui-lang`・`--defaults`・`--render-seed`・`--composition-seed` も受け取ります。書かなければ、記述とモデルだけを送ります）
  * 同一の入力テキストに対して、指定した複数の LLM モデルを順に（並行ではなく）実行し、それぞれの DDL 解釈と描画ファイルをローカルに一括保存します。各モデルを、指示書を書く工程と補完の全てに使います。
  * 失敗したモデルは標準エラーに出て、`inspection-summary.json` に `"success": false` と残ります。終了コードは0のままなので、このファイルを読んでください。
  * どの LLM モデルが最も表現力に富む出力を生み出せるかを AI が検証・比較する際に使用します。
  * 今後の比較対象は`--models chatgpt:gpt-6.2-sol,gemini:gemma-4-31b-it`です。NIMは含めません。

### 4. `review`
* **`review unread <WORD> --context <CONTEXT>`**
  * 指示書を書く工程（解釈）で AI が自信を持って読み取れなかった語彙（未読語）を、サーバーの未読語フィードバック台帳へ直接登録します。

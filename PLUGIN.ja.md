# inku 語彙プラグイン作成・導入ガイド

この文書は、人間が `inku` の語彙プラグインを設計・導入し、同じ文書を読んだ AI エージェントがユーザーの指示から新しいプラグインを作成・検証できるようにするための完全リファレンスです。

> 日本語版が正本です。英語版は [`PLUGIN.md`](PLUGIN.md) にあります。プラグインの設計境界は [SPEC §4](SPEC.ja.md) を参照してください。

プラグインは実行コードを持たない**データ専用の語彙マクロ**です。定義は通常の DDL の描画指示へ展開されます。新しく作成するパッケージ形式は `inku.plugin-package.v2` のみです（旧 `v1` ファイルは読み込まず、自動変換もしません）。

---

## 1. 全体の流れ（設計・検証・導入）

1. **種類を決める**: 位置や大きさを呼出し側から指定して配置する**物の語（`object`）**か、画面全体（または決まった配置）の情景を描く**情景の語（`scene`）**かを選びます。
2. **定義を書く**: `inku.macro-definition.v2` 形式で JSON 定義を作成します（§2・§3）。複雑な幾何計算や曲線の座標は Python スクリプト等で計算し、`cycle` の表として書き出します。
3. **パッケージにまとめる**: 定義、日英の `note`、任意の例文、任意のプレビュー PNG を `inku.plugin-package.v2` の `package.json`（または PNG を含む zip）にまとめます（§5.1）。
4. **検証して見た目を確認する**: `inku-cli plugin validate` / `inku-cli plugin preview`、または Web / macOS の「プラグインを追加」検査画面で、形・定義・例文描画の 3 段階検査と見た目を確認します（§5.1・§5.2）。
5. **導入して DDL から呼ぶ**: 検査に通ったファイルを Web または macOS アプリから追加し、DDL で `｛星｝を置く。` や `Place {stars}.` のように波括弧で呼びます（§4）。

### 物の語（object）と情景の語（scene）の選び方

情景の語の行には、定義の絵で使う色を示す。色を省いた絵には地色に応じて黒か白を使う。色を引数で受ける語や絵を持たない語には固定色を示さない。

| 観点 | 物の語（`kind: "object"`） | 情景の語（`kind: "scene"`） |
|---|---|---|
| 用途の例 | 星、石、鳥、花、船など、位置・数・大きさを変えて置くモチーフ | 水流、海、雨、若葉、星空など、画面全体や固有の配置で描く情景 |
| 座標の基準 | 見えない箱（`aspect` の縦横比）の `(0.0, 0.0)`〜`(1.0, 1.0)` | キャンバス全体の `(0.0, 0.0)`〜`(1.0, 1.0)` |
| `aspect` 欄 | **必須**（`1`〜`16` の整数二つを `:` でつなぐ。例 `"1:1"`, `"2:3"`） | 書けません（書くと `scene_has_aspect`） |
| `counter` 欄 | 任意（`flat` 枚 / `long` 本 / `general` 個） | 最上位には書けません（`receives: "count"` 引数内でのみ指定可） |
| 呼出し時の位置・数・大きさ・傾き | 外側の箱に自動で働きます（`画面の横0.1〜0.9、縦0.2〜0.4の範囲に、｛星｝を3個並べる。`） | 原則として中身の座標固定。個数だけ内部で受けたい場合は `receives: "count"` を使います |
| 呼出し時の色 | 色引数を宣言しなくても、最も多い literal 色（主の色）が自動で替わります | 色の引数を宣言したときだけ受けます |
| 例文の書き方 | **置く動詞が必須**（例：`画面の横0.1〜0.9、縦0.2〜0.4の範囲に、｛星｝を3個並べる。`）。名だけの `｛星｝。` は何も描きません | 名だけで描けます（例：`｛星原｝。`） |

### AI エージェントでプラグインを作成するときの進め方

AI エージェントがユーザーの指示を受けて新しいプラグインを作成するときは、次の順で作業してください。

1. **要件の確認**: 作りたいモチーフが `object` か `scene` か、日本語名・英語名（`names.ja` / `names.en`）、色や個数の引数が必要かを決めます。
2. **表現の分解**: 使用できる図形は §3.5 の **9 種類**（`circle`, `ellipse`, `triangle`, `square`, `polygon`, `line`, `arc`, `point`, `cloudform`）のみです。定義内に算術は無いため、対称配置・円周配置・傾けた弧（§3.9 図 2）などは外部スクリプト（Python など）で計算し、`exact_decimal` と `cycle` 表の JSON へ出力します（参考：[docs/plugins/scripts/helpers.py](docs/plugins/scripts/helpers.py)）。
3. **厳格ルールの自己検査**: §3.10 のチェックリスト（特に §3.8 の `semantic_ref` ID、`fluctuation_amplitude` と `fluctuation_quality` の併用、並列 `repeat`/`vary` のローカル変数名の一意性、`example_ja` の全角 `｛｝` と `example_en` の半角 `{}`、画面／箱からの非はみ出し、§8 のリソース上限）をすべて確認します。
4. **自動検査と視覚確認**:
   - 利用可能な環境で `inku-cli plugin validate package.json` を実行し、エラーコードが 0 件であることを確認します。
   - `inku-cli plugin preview package.json` で複数 seed の SVG（必要なら `--png` で PNG）を生成し、意図した見た目・はみ出しの有無を確認します。
   - ユーザーへ完成した `package.json`（または zip）と導入手順（§5）を渡します。

---

## 2. 物の語の手本

この定義は一個の黄色い星を描きます。`id` は保存と lock のための安定した識別子、`names` が DDL に書く見える名です。物の語は縦横比 `aspect` を必須で持ち、任意の助数詞 `counter` を宣言でき、個数を受ける `receives: "count"` 引数は宣言しません。

```json
{
  "schema": "inku.macro-definition.v2",
  "namespace": "Sky",
  "id": "Stars",
  "names": {"ja": ["星"], "en": ["stars"]},
  "kind": "object",
  "aspect": "1:1",
  "counter": "general",
  "version": "1.0.0",
  "parameters": {},
  "components": {},
  "body": [{
    "op": "emit",
    "fields": {
      "shape": {"expr": "semantic_ref", "category": "shape", "id": "circle"},
      "movement": {"expr": "semantic_ref", "category": "movement", "id": "place"},
      "relative_scale": {"expr": "semantic_ref", "category": "relative_scale", "id": "small"},
      "color": {"expr": "semantic_ref", "category": "color", "id": "yellow"},
      "touch": {"expr": "semantic_ref", "category": "touch", "id": "pencil"},
      "surface": {"expr": "semantic_ref", "category": "surface", "id": "solid"}
    }
  }]
}
```

物の語の使用例は、位置と数を含めて `画面の横0.1〜0.9、縦0.2〜0.4の範囲に、｛星｝を3個並べる。` のように書くことを勧めます。外側の個数は物全体を繰り返します。

---

## 3. 定義の仕様（inku.macro-definition.v2）

### 3.1 最上位の欄と情景の語の手本

最上位には `schema`、`namespace`、`id`、`names`、`kind`、`version`（SemVer 形式 `MAJOR.MINOR.PATCH`）、`parameters`、`components`、`body` を書きます。`kind` は `"object"` または `"scene"` です。

- **`object`**: `aspect`（1〜16 の整数二つを `:` でつなぐ。必須）と、任意の `counter`（`"flat"`・`"long"`・`"general"`）を持ちます。
- **`scene`**: `aspect` と `counter` はどちらも書けません。情景の語は差し込む形として描きます。

```json
{
  "schema": "inku.macro-definition.v2",
  "namespace": "Sky",
  "id": "StarField",
  "names": {"ja": ["星原"], "en": ["star field"]},
  "kind": "scene",
  "version": "1.0.0",
  "parameters": {},
  "components": {},
  "body": [{"op": "emit", "fields": {
    "shape": {"expr": "semantic_ref", "category": "shape", "id": "circle"},
    "movement": {"expr": "semantic_ref", "category": "movement", "id": "place"},
    "position_x": {"expr": "exact_decimal", "value": "0.500"},
    "position_y": {"expr": "exact_decimal", "value": "0.250"},
    "relative_scale": {"expr": "semantic_ref", "category": "relative_scale", "id": "small"},
    "color": {"expr": "semantic_ref", "category": "color", "id": "yellow"},
    "touch": {"expr": "semantic_ref", "category": "touch", "id": "pencil"},
    "surface": {"expr": "semantic_ref", "category": "surface", "id": "solid"}
  }}]
}
```

### 3.2 名と識別子の規則

- **`namespace` と `id`**: ASCII 英字で始まり、以降は ASCII 英数字・`_`・`-` のみを使えます。
- **`names.ja` と `names.en`**: 見える名の文字列配列で、**日本語・英語の両方に 1 件以上必須**です。先頭要素が主の名（primary name）、2 件目以降が別名（alias）になります。
- **使用できる文字（ホワイトリスト判定）**:
  - 前後に空白を入れられません。
  - 文字（アルファベット・かな・漢字など）を 1 文字以上含む必要があります（数字だけは不可）。
  - 使用できるのは文字・数字・`ー`・`・`・`-` です。**日本語名（`names.ja`）には半角・全角とも空白を入れられません。** 英語名（`names.en`）のみ単一の半角空白 `' '` を使えます（連続空白は不可）。
  - `_`、アポストロフィ `'`、括弧、`.`、読点・句点、制御文字、名前空間付き表記は使えません（違反は `invalid_plugin_name`）。
- **重複と衝突**:
  - 照合は NFKC 正規化・小文字化・連続空白の単一化で行われます。
  - 基本語（歳時記の語）と同じ名は名乗れません（`name_is_core_word`）。
  - 同一定義内で `names.ja` と `names.en` をまたいで正規化後に同じになる名は使えません（`duplicate_plugin_name`）。
  - 1 つの目録で同じ名を複数の語が持つことはできず、既に導入済みの別プラグインが持つ名を名乗るファイルは追加できません（`name_taken`）。

### 3.3 式（expr）と正確な十進数

`emit` の `fields`、`use` の `arguments`、`repeat` の `count`、`transform` の変換量などの式欄はすべて、`expr` キーで種類を示す JSON オブジェクトで書きます（構造欄である `repeat.maximum`・`vary.range` の各数値・`relation.target_endpoint` は例外として生の JSON 値を書きます）。

| `expr` | 他の欄 | 意味 |
|---|---|---|
| `semantic_ref` | `category`, `id` | 意味の語（§3.8）。例：`{"expr": "semantic_ref", "category": "color", "id": "red"}` |
| `exact_decimal` | `value`（文字列） | 正確な十進数。位置と寸法はすべてこれで書きます。例：`{"expr": "exact_decimal", "value": "0.250"}` |
| `integer` | `value`（JSON 整数） | 整数。`repeat` の `count`、`cycle` の `index`、`sides`、`emit` の `count` などに使います |
| `number` | `value`（JSON 数値） | 浮動小数点数（f64）。`transform` の移動・拡縮・回転量などに使います |
| `boolean` | `value`（`true`/`false`） | 真偽値 |
| `list` | `items`（式の配列） | 固定長の並び |
| `cycle` | `items`（式の配列）, `index`（整数式） | `index`（0 以上の整数）番目の項を取ります。末尾を越えると先頭へ戻ります。`items` はすべて同じ型にします |
| `parameter` | `name`（文字列） | 宣言した引数の値 |
| `local` | `name`（文字列） | `repeat` の `index` または `vary` の `binding` の値 |

- **`exact_decimal` の書式規則**: JSON の**文字列**で書きます。任意の符号 `+`/`-`、整数部、および小数点を書く場合は**小数点の後ろに 1 桁以上必須**です（`"1."` や `"."`、指数表記 `"1e-3"`、単位、空白はすべて `invalid_exact_decimal` になります。なお `".5"` も内部では受理されますが、可読性のため `"0.5"` のように先頭に `0` を付ける書式を推奨します）。座標は通常 `0.000`〜`1.000`、寸法は正の値にします。
- **算術はありません**: 足し算・掛け算・三角関数は定義内で書けません。座標や角度を並べたいときは、外で計算して `cycle` の表または `vary` の `choices` に書き出します。

### 3.4 引数（parameters）と主の色の置換

- **情景の語（`scene`）**: 定義が受けない位置・大きさ・傾きなどを呼出しに書いた場合、その欄だけが診断付きで外れ、本体は描かれます。数値の範囲は本体全体に一度だけ効きます。1 個なら、範囲の中央の縦横 2/3 に本体の中心を置きます。大きさは変わらないので、紙ほどの情景を上三分の一に置くと上が紙からはみ出します。2個以上を並べるときは、形と同じく範囲の中心を通り、列の向きに画面を横切る弦を等分し、各区間の中心に一つずつ置きます。
- **物の語（`object`）**: 呼出しの位置・寸法・傾き・数・動き・関係は外側の箱に働きます。色以外の見た目修飾は、定義が引数で受けるときだけ中身に働きます。

`parameters` は「引数名 → 型定義」のオブジェクトです。使用できる型は次に限られます。

| `type` | 他の欄 | 呼出しで結ばれるもの |
|---|---|---|
| `semantic_ref` | `category`、任意の `dimension` | 呼出しに書いたその分類の語（例：色の引数は `赤い｛色星｝。` の「赤い」を受ける） |
| `exact_decimal` | 任意の `dimension` | 呼出しに書いた寸法や座標。`dimension` は `radius`・`diameter`・`length`・`side`・`width`・`height`・`chord`・`sagitta`・`position_x`・`position_y`。呼出し側は `半径1/3` のように分数も使えます。定義内のリテラルは十進数のままです。 |
| `integer` | — | 呼出しに書いた数 |
| `integer`（個数） | `receives: "count"`, `minimum`, `maximum`, `omitted`, 任意の `counter` | 情景の語に書いた個数（下の説明を参照） |
| `number` | — | 呼出しに書いた数 |
| `boolean` | — | DDL 呼出しからは渡せません（**`components` の部品引数専用**） |
| `list` | `length`, `items` | DDL 呼出しからは渡せません（**`components` の部品引数専用**） |

- **必須性**: 宣言した最上位引数は、個数の引数（`receives: "count"`）を除いて**すべて必須**です。呼出しに書かれないと描画されません（黙って既定値を入れることはありません）。そのため `boolean` や `list` を最上位 `parameters` に置くと呼出しから満たせず常に描画不能になります。
- **分類の重複禁止**: 同じ分類の引数を二つ宣言しても、引数名からどちらへ結ぶかを推測しません。分類ごとに一つにします。
- **物の語の主の色（primary color）自動置換**: 物の語には色の引数を宣言しなくても色の語を添えられ、定義の「主の色」がその色に替わります。主の色は、本体の `emit`（使用した部品・`repeat`・`vary`・`transform` 内を含む）に literal の `color` `semantic_ref` で書かれた色を数えて最も多い色（同数なら本体順で先の色）です。引数・`cycle`・`vary` で色を決める `emit` は数えません。替わるのは主の色の痕だけで、差し色は残ります。主の色が無ければ、結ばれない色の語は診断付きで外れます。
- **未宣言の見た目語**: 色の引数を宣言した定義は従来どおり引数に結びます。色以外の未宣言の見た目語、または情景の語の未宣言の色は、その語だけが診断付きで外れ、定義の値を上書きしません。
- **揺らぎの `dimension`**: `{"type": "semantic_ref", "category": "variation", "dimension": "amplitude"}` のように、`dimension` に `amplitude`（幅）・`frequency`（速さ）・`quality`（質）・`spread`（にじみ）を指定して軸を分けられます。

**情景の語の個数を受ける引数（`receives: "count"`）**: 情景の語に書いた個数（`5個の｛星原｝。`、`5 {star field}.`）は、受けると宣言しない限り語全体を外から繰り返します。中の個数として受けるには、整数の最上位引数に `receives: "count"` と範囲を宣言し、本体の `repeat` の `count` でその引数を使います。

```json
{
  "parameters": {
    "star_count": {
      "type": "integer",
      "receives": "count",
      "minimum": 1,
      "maximum": 9,
      "omitted": [3, 4, 5],
      "counter": "general"
    }
  }
}
```

- 情景の語の最上位 `parameters` に 1 つだけ宣言できます。物の語にも `components` の引数にも置けません。
- `minimum` は 1 以上かつ `maximum` 以下、`omitted` は空でなく重複せず範囲内の整数だけを並べます。
- `repeat` の `maximum` は引数の `maximum` 以上にします。
- 個数が省略されたときは、`omitted` の候補から呼出しの種で決定的に 1 つ選ばれます。
- 範囲外の個数は `macro_binding_count_out_of_range` の診断を出してその語だけを外し、他は描きます（丸めません）。
- `counter`（`flat` は枚、`long` は本、`general` は個）は、下絵が日本語 DDL に個数を書くときの助数詞を決めます。

### 3.5 位置と大きさの決まり

- **座標系**: 情景の語の位置はキャンバス全体、物の語の中身の位置は見えない箱に対する割合です。どちらも `(0.0, 0.0)` が左上、`(1.0, 1.0)` が右下、`(0.5, 0.5)` が中央です。`x` は幅、`y` は高さに対する割合になり、物の語の中の名前付き `place` も箱の領域を指します。
- **寸法の基準辺**: 情景の語の寸法はキャンバスの短い辺、物の語の中身の寸法は箱の短い辺に対する割合です。例えば `radius` `"0.24"` は短い辺が 500 px なら半径 120 px になり、正方形でないキャンバスや箱でも円は正円のままです。中心と半径が端を越えると外へはみ出します。
- **`transform` の単位**: `translate_x`・`translate_y` は情景ではキャンバス、物の語の中身では箱の単位です。箱を大きくしても線の太さと質感の細かさは変わりません。
- **物の語の外側の箱**: 呼出しの物全体は `aspect` の見えない四角として、通常の四角と同じく位置・数・動き・大きさ・傾き・関係を解きます。普通の大きさと一辺指定は箱の長い辺に合わせ、幅と高さを両方指定したときはその値を使います。
- **大きさの排他**: `radius` などの数値寸法か `relative_scale` の**どちらか一方**で書きます（併用不可）。大きさを書かない図形は通常の DDL と同じ既定サイズになります（`relative_scale` に `normal` を明示したときとは扱いが異なります）。
- **使用できる図形（9 種類固定）**: `circle`・`ellipse`・`triangle`・`square`・`polygon`・`line`・`arc`・`point`・`cloudform` の 9 種のみです（`free_line`、`semicircle`、`crescent` は `shape` 欄には使えません。半円・三日月は `arc` に `proportion_arc_form` を添えて表します）。プラグインは新しい基本図形を追加できません。

### 3.6 本体の文（body）と具体 JSON 例

`body` は文の配列で、各文は `op` キーで種類を示します。

| `op` | 欄 | 意味と制約 |
|---|---|---|
| `emit` | `binding`（名前か `null`、省略可）, `fields` | 図形 1 つの描画指示（§3.7）。`binding` に名前を付けると `relation` から参照できます |
| `repeat` | `count`, `maximum`, `index`, `body` | 整数式 `count` 回だけ `body` を繰り返します。`maximum` は 1 以上の生整数上限で `count <= maximum` が必須。`index` に `0` からの番号が入ります。literal `0` は定義検証で拒否され、展開時に `<= 0` と評価された場合も失敗します（`RepeatCountInvalid`） |
| `vary` | `binding`, `domain`, `choices` か `range`, `body` | 作品の構図種から 1 つの値を選んで `binding` に入れ、`body` で使います。`choices` は同じ型の式の配列、`range` は `{"start": ..., "end": ..., "step": ...}`（**生の JSON 数値**。`expr` オブジェクト不可。`choices` と排他）。`domain` は他の `vary` と乱数系列を分ける識別名です |
| `use` | `component`, `arguments` | 同じ定義の `components` の部品を呼びます。部品が宣言した引数はすべて渡す必要があります |
| `group` | `body` | 文をまとめます（配置や座標変換は足しません） |
| `transform` | `transform`, `body` | `body` 内の図形をまとめて移動・拡縮・回転します。`transform` オブジェクトには `translate_x`・`translate_y`・`scale_x`・`scale_y`・`rotate_degrees` のうち 1 つ以上を**数値式**（`{"expr": "number", ...}` 等）で書きます。拡縮・回転はまとまりの外接矩形の中心で行い、移動は §3.5 の単位で行います |
| `anchor` | `name`, `fields` | 描かない目印の点。`fields` は `place` か、`position_x` と `position_y` の組のどちらか一方を**必ず指定します**（空の `fields` は描画時に失敗します） |
| `relation` | `kind`, `from`, `to`, 任意の `target_path_position`, 任意の `target_endpoint` | 2 つの `emit`（`binding`）または `anchor` の関係を指定します。使える `kind` は `connected`・`touching`・`not_touching`・`between`・`along`・`cutting` の 6 種です |

**実装上の重要な制約（落とし穴）**：

- **ローカル変数名（`repeat` の `index` / `vary` の `binding`）は本体全体で一意にする**: 並列に並べた別の `repeat` であっても、同じルート本体（または同じ部品本体）内で `"index": "i"` を 2 回使うと **`duplicate_local_binding` で拒否**されます。`i1`・`i2` のように別名にしてください。
- **`vary` は出会うたびに選び直す**: `repeat` 内の `vary` は反復ごとに、x 用と y 用に分けた `vary` はそれぞれ独立に選びます。座標ペアが混ざって重なるのを防ぐには、位置を `cycle` の表で固定し、`vary` は大きさ・色・選択インデックス（整数の `choices`）などに使います。
- **部品の再帰・外部参照禁止**: `components` 内の部品は自分自身を直接・間接に呼べず、他の定義の部品も呼べません。
- **`relation` の順序と隣接制約**:
  - `from` は展開順で `to` より前（`from < to`）である必要があります。
  - `anchor` → `emit` の `connected`、および `connected` に `target_path_position` を付けた場合を除き、**直前の `emit` と直後の `emit`（間に別の `emit` や `anchor` が無い隣り合う 2 つ）**の間でのみ働きます。
  - `between` は `from` とその 1 つ前の `emit` の間に `to` を置くため、`from` の前にもう 1 つ `emit` が必要です。
  - `anchor` を参照できるのは `kind: "connected"` で `from` にアンカー名、`to` に `emit` の `binding` を指定したときのみです。アンカー接続では `target_endpoint` も `target_path_position` も付けられず、`to` 側の `emit` には固定の数値位置（`position_x`/`position_y`）を書かずに吸着させます。
  - `target_endpoint`（生の文字列 `"start"` / `"end"`）と `target_path_position`（`0.0`〜`1.0` の数値式または `"interior"`）は `kind: "connected"` 専用かつ**互いに排他**です（同時指定は `invalid_endpoint_target`）。`target_endpoint` は `from` が `line` または `arc` のときのみ、数値の `target_path_position` は `from` が `line` のときのみ有効です（`"interior"` は `line`・`arc` の両方で使えます）。
  - 2 つの弧を `touching` でつなぎ、後の弧に `surface: solid` を付けると、2 つの弧を 1 つの閉じた輪郭として内側を塗ります（葉の形。[SPEC §4.11](SPEC.ja.md#411-自由度の境界)）。

#### 具体 JSON 例 1：`components` + `use` + `repeat` + `cycle` + `vary`

```json
{
  "components": {
    "petal": {
      "parameters": {
        "x": {"type": "exact_decimal", "dimension": "position_x"},
        "y": {"type": "exact_decimal", "dimension": "position_y"},
        "rot": {"type": "number"}
      },
      "body": [{
        "op": "transform",
        "transform": {
          "rotate_degrees": {"expr": "parameter", "name": "rot"}
        },
        "body": [{
          "op": "emit",
          "fields": {
            "shape": {"expr": "semantic_ref", "category": "shape", "id": "ellipse"},
            "movement": {"expr": "semantic_ref", "category": "movement", "id": "place"},
            "position_x": {"expr": "parameter", "name": "x"},
            "position_y": {"expr": "parameter", "name": "y"},
            "width": {"expr": "exact_decimal", "value": "0.140"},
            "height": {"expr": "exact_decimal", "value": "0.060"},
            "color": {"expr": "semantic_ref", "category": "color", "id": "red"},
            "touch": {"expr": "semantic_ref", "category": "touch", "id": "watercolor"},
            "surface": {"expr": "semantic_ref", "category": "surface", "id": "solid"}
          }
        }]
      }]
    }
  },
  "body": [{
    "op": "repeat",
    "count": {"expr": "integer", "value": 4},
    "maximum": 4,
    "index": "petal_idx",
    "body": [{
      "op": "vary",
      "binding": "rot_jitter",
      "domain": "petal_angle",
      "range": {"start": -8.0, "end": 8.0, "step": 2.0},
      "body": [{
        "op": "use",
        "component": "petal",
        "arguments": {
          "x": {
            "expr": "cycle",
            "index": {"expr": "local", "name": "petal_idx"},
            "items": [
              {"expr": "exact_decimal", "value": "0.500"},
              {"expr": "exact_decimal", "value": "0.620"},
              {"expr": "exact_decimal", "value": "0.500"},
              {"expr": "exact_decimal", "value": "0.380"}
            ]
          },
          "y": {
            "expr": "cycle",
            "index": {"expr": "local", "name": "petal_idx"},
            "items": [
              {"expr": "exact_decimal", "value": "0.380"},
              {"expr": "exact_decimal", "value": "0.500"},
              {"expr": "exact_decimal", "value": "0.620"},
              {"expr": "exact_decimal", "value": "0.500"}
            ]
          },
          "rot": {"expr": "local", "name": "rot_jitter"}
        }
      }]
    }]
  }]
}
```

#### 具体 JSON 例 2：2 つの弧を `touching` で閉じて塗る（葉の形）と `anchor` + `connected`

```json
[
  {
    "op": "anchor",
    "name": "stem_tip",
    "fields": {
      "position_x": {"expr": "exact_decimal", "value": "0.500"},
      "position_y": {"expr": "exact_decimal", "value": "0.620"}
    }
  },
  {
    "op": "emit",
    "binding": "leaf_a",
    "fields": {
      "shape": {"expr": "semantic_ref", "category": "shape", "id": "arc"},
      "movement": {"expr": "semantic_ref", "category": "movement", "id": "place"},
      "chord": {"expr": "exact_decimal", "value": "0.180"},
      "sagitta": {"expr": "exact_decimal", "value": "0.040"},
      "color": {"expr": "semantic_ref", "category": "color", "id": "green"},
      "touch": {"expr": "semantic_ref", "category": "touch", "id": "pencil"},
      "surface": {"expr": "semantic_ref", "category": "surface", "id": "solid"}
    }
  },
  {
    "op": "emit",
    "binding": "leaf_b",
    "fields": {
      "shape": {"expr": "semantic_ref", "category": "shape", "id": "arc"},
      "movement": {"expr": "semantic_ref", "category": "movement", "id": "place"},
      "chord": {"expr": "exact_decimal", "value": "0.180"},
      "sagitta": {"expr": "exact_decimal", "value": "0.040"},
      "color": {"expr": "semantic_ref", "category": "color", "id": "green"},
      "touch": {"expr": "semantic_ref", "category": "touch", "id": "pencil"},
      "surface": {"expr": "semantic_ref", "category": "surface", "id": "solid"}
    }
  },
  {
    "op": "relation",
    "kind": "connected",
    "from": "stem_tip",
    "to": "leaf_a"
  },
  {
    "op": "relation",
    "kind": "touching",
    "from": "leaf_a",
    "to": "leaf_b"
  }
]
```

### 3.7 `emit` の欄と図形ごとの制約

`emit` は次の **32 欄** だけを持てます（これ以外の欄、`surface_fineness` / `surface_density` / `surface_underlayer` / `rotation` 等は受け付けられません）。値の `category` が欄と合わないと拒否されます。書かない欄は通常の DDL と同じ既定になります。

| 欄 | 値の型・分類 | 説明と注意点 |
|---|---|---|
| `shape` | `semantic_ref` (`shape`) | **必須**。§3.5 の 9 図形のみ（`free_line` 不可） |
| `movement` | `semantic_ref` (`movement`) | **必須**。`place`（1 つ置く）、`scatter`（`count` 個散らす）、`draw`（線・弧）、`line_up`、`tile`、`fill` を受理。複合モチーフでは `place`・`scatter` の使用が最も安定しています |
| `place` | `semantic_ref` (`place`) | `position_x` / `position_y` と排他。使えるのは 8 語のみ（`center`・`top`・`bottom`・`left_edge`・`right_edge`・`top_edge`・`bottom_edge`・`corner`）。`start`/`end`/`partway` は不可 |
| `position_x`, `position_y` | `exact_decimal` | 必ず 2 つ組で書きます（`place` と排他）。情景ではキャンバス、物の語の中身では箱に対する割合 |
| `radius`, `diameter`, `length`, `side`, `width`, `height`, `chord`, `sagitta` | `exact_decimal` | 数値寸法（`relative_scale` と排他）。`width` と `height`、`chord` と `sagitta` は必ず組で書きます |
| `relative_scale` | `semantic_ref` (`relative_scale`) | 普通の大きさに対する倍率（数値寸法と排他） |
| `color` | `semantic_ref` (`color`) | 色（9 抽象色） |
| `touch` | `semantic_ref` (`touch`) | 画材（12 種） |
| `continuity` | `semantic_ref` (`continuity`) | 線の連なり（`solid`・`dashed`・`dotted`）。`dashed`/`dotted` は `line` のみ有効（弧・閉図形では診断で除外） |
| `surface` | `semantic_ref` (`surface`) | 面の塗り・質感。`none`（輪郭のみ）、`solid`（塗りつぶし）、`sweep`、`brushmarks`、`grain`、`stipple`、`hatch`、`crosshatch`、`aquatint`（メゾチント） |
| `surface_intensity` | `semantic_ref` (`handling`) | 濃淡（`dense`・`temperate`・`faint`）。デジタル（`computer`）の線・輪郭には効きません |
| `angle` | `semantic_ref` (`angle`) | 傾き（8 語）。`point` には書けません |
| `thinness` | `semantic_ref` (`thinness`) | 線と輪郭の太さ（`extra_fine`・`fine`・`thick`・`extra_thick`） |
| `fluctuation_amplitude` | `semantic_ref` (`variation`) | 揺れの振れ幅（`narrowly`・`broadly`）。**単独では使えません。必ず `fluctuation_quality`（`swaying` または `undulating`）と一緒に書いてください**（単独指定は `fluctuation_amplitude_without_quality` 診断になり検査に落ちます） |
| `fluctuation_frequency` | `semantic_ref` (`variation`) | 揺れの速さ・間隔（`loosely`・`tightly`） |
| `fluctuation_quality` | `semantic_ref` (`variation`) | 揺れの質（`swaying`・`undulating`）。`point` には書けません |
| `ink_spread` | `semantic_ref` (`variation`) | にじみ（`bleeding` のみ）。揺らぎと独立に併用できます |
| `proportion_aspect` | `semantic_ref` (`ratio`) | 縦長・横長（`tall`・`wide`） |
| `proportion_width_extent` | `semantic_ref` (`ratio`) | 全幅・半幅（`full_width`・`half_width`） |
| `proportion_arc_form` | `semantic_ref` (`ratio`) | 弧の形（`semicircle`・`crescent` のみ） |
| `shape_form` | `semantic_ref` (`shape_form`) | 正形（`regular` のみ） |
| `sides` | `integer`（5〜8） | `polygon` の辺の数（省略時は 5） |
| `count` | `integer`（または個数引数） | `scatter` 等で散らす印の数。一つずつ形や位置を変える場合は `repeat` を使います |
| `layout_direction` | `semantic_ref` (`angle`) | 配置の並び方向（`line_up` 等と併用） |

#### 図形ごとの主な制約早見表

| 図形（`shape`） | 主な数値寸法 | `surface` の制約 | その他の制約 |
|---|---|---|---|
| `circle` | `radius` または `diameter` | すべて可 | — |
| `ellipse` | `width` + `height` | すべて可 | `width`/`height` は組必須 |
| `square` | `side` または `width` + `height` | すべて可 | — |
| `triangle` | `width` + `height`（`shape_form: regular` 併用時のみ `side` 可） | すべて可 | `shape_form` 無しの `side` は不可 |
| `polygon` | `radius` または `diameter` | すべて可 | `sides` は整数 `5`〜`8` |
| `cloudform` | `width` + `height`（組必須） | すべて可 | `radius`/`diameter` 不可。輪郭は種ごとに決まる |
| `line` | `length` | `none` / `sweep` / `grain` のみ（`solid`・`brushmarks`・`stipple`・`hatch`・`crosshatch`・`aquatint` は不可） | `dashed`・`dotted` 可 |
| `arc` | `chord` + `sagitta`（組必須。三日月は `relative_scale` または所定比の `width`+`height`） | `none` / `sweep` / `grain`（2 弧を `touching` で閉じるとき、または `proportion_arc_form: crescent` のときは `solid` 可・三日月は `solid`/省略のみ） | `sagitta <= chord / 2` 必須。`dashed`/`dotted` 不可 |
| `point` | `radius` または `diameter` | 面・質感の指定不可 | `angle`、揺らぎ（`fluctuation_*`）指定不可 |

### 3.8 意味の語（`semantic_ref`）完全リファレンス（歳時記 v5）

本文の語彙は `saijiki-v5.json` にある。定義の `semantic_ref` は次の閉じた一覧を使う。本文で退役した位置・向き・寸法・関係の識別子も、定義の中では有効である。

> **ID と表示名のズレに注意**: 画材の「デジタル / digital」の ID は **`computer`**、おもての「メゾチント / mezzotint」の ID は **`aquatint`** です（`mezzotint` は `ground` の ID）。また `saijiki-v2` の旧語（`rotring`, `crayon`, `brush_thin`, `brush_thick`, `burin`, `drypoint`, `dash_dot`, `waxing`, `waning` 等）は v4 で廃止されており `unknown_semantic_id` になります。

| `category` | 使用できる `id`（日本語 / 英語） | `emit` / マクロでの補足 |
|---|---|---|
| `shape` | `circle`（円）, `ellipse`（楕円）, `triangle`（三角）, `square`（四角）, `line`（線）, `arc`（弧）, `point`（点）, `cloudform`（雲形）, `polygon`（多角形） | 左の **9 語のみ**使用可（`free_line` は不可） |
| `angle` | `horizontal`（水平）, `vertical`（垂直）, `diagonal`（斜め）, `rising`（右上がり）, `falling`（右下がり）, `left_rising`（左上がり）, `left_falling`（左下がり）, `rotated`（回転） | 8 語すべて可（`point` には不可） |
| `touch` | `silverpoint`（銀筆）, `pencil`（鉛筆）, `pen`（ペン）, `chalk`（チョーク）, `oil_pastel`（オイルパステル）, `gouache`（ガッシュ）, `watercolor`（水彩）, `oil_paint`（油彩）, `painting_knife`（ペインティングナイフ）, `etching`（エッチング）, **`computer`（デジタル）**, `technical_pen`（製図ペン） | 12 語すべて可 |
| `continuity` | `solid`（実線）, `dashed`（破線）, `dotted`（点線） | `dashed`/`dotted` は `line` のみ |
| `surface` | `none`（空）, `solid`（塗り）, `sweep`（刷き）, `brushmarks`（刷毛目）, `grain`（粒）, `stipple`（点描）, `hatch`（平行線）, `crosshatch`（交差線）, **`aquatint`（メゾチント）** | 線・弧の制約は §3.7 表を参照 |
| `handling` | `dense`（濃い）, `temperate`（程よい）, `faint`（薄い） | `surface_intensity` 欄で使用（`bleeding` は `variation` に属します） |
| `color` | `white`（白）, `black`（黒）, `blue`（青）, `red`（赤）, `green`（緑）, `gray`（灰）, `yellow`（黄）, `orange`（橙）, `purple`（紫） | 9 語すべて可 |
| `variation` | 幅：`narrowly`（小さく）, `broadly`（大きく） ／ 速さ：`loosely`（ゆるやかに）, `tightly`（小刻みに） ／ 質：`swaying`（揺れる）, `undulating`（波打つ） ／ にじみ：`bleeding`（にじみ） | `narrowly`/`broadly` は `swaying`/`undulating` と併用必須 |
| `place` | `top`（上）, `bottom`（下）, `center`（中心）, `left_edge`（左端）, `right_edge`（右端）, `top_edge`（上端）, `bottom_edge`（下端）, `corner`（隅） | 左の **8 語のみ**使用可（`start`/`end`/`partway` は不可） |
| `movement` | `place`（置く）, `line_up`（並べる）, `draw`（引く）, `scatter`（散らす）, `fill`（埋める）, `tile`（敷き詰める） | 6 語受理（標準的には `place`・`scatter` を推奨） |
| `ratio` | `tall`（縦長）, `wide`（横長）, `full_width`（全幅）, `half_width`（半幅）, `semicircle`（半円）, `crescent`（三日月） | それぞれ対応する `proportion_*` 欄へ指定 |
| `thinness` | `extra_fine`（ごく細い）, `fine`（細い）, `thick`（太い）, `extra_thick`（ごく太い） | 省略時は画材の標準幅 |
| `relative_scale` | `very_small`（ごく小さな）, `small`（小さな）, `normal`（普通の大きさ）, `large`（大きな）, `very_large`（ごく大きな） | 本文では退役した語。この 5 語を推奨（互換のため `slightly_small`, `slightly_large`, `extra_large`, `huge` も内部受理） |
| `shape_form` | `regular`（正形） | 歳時記外の閉じた語（`shape_form` 欄用） |
| `relation`（`op: "relation"` の `kind`） | `along`（沿う）, `not_touching`（触れない）, `touching`（触れる）, `cutting`（切る）, `between`（間に）, `connected`（つながる） | 左の **6 語のみ**マクロ `relation` で使用可（`resting_on`, `inside`, `overlapping`, `crossing`, `mirrored` は非対応） |

> `ground`（地）・`fineness`（きめ）・`underlayer`（下塗り）・`sequence`（じゅん）・`process`（こうてい。`scraped`・`reserved`・`restated`）は歳時記 v5 には存在しますが、マクロの `emit` 欄からは指定できません。

リポジトリの手元 checkout で最新の `saijiki-v5.json` と、本文で退役した語を持つ `saijiki-v4.json` から直接一覧を出したい場合は、リポジトリ最上位で次のコマンドを実行します。

```sh
python3 - <<'PY'
import json
from collections import defaultdict

names = {
    "katachi": "shape", "katamuki": "angle", "tezawari": "touch", "tsuranari": "continuity",
    "omote": "surface", "sabaki": "handling", "kime": "fineness", "ji": "ground",
    "iro": "color", "yuragi": "variation", "basho": "place", "ugoki": "movement",
    "jun": "sequence", "wariai": "ratio", "futosa": "thinness", "ookisa": "relative_scale", "kotei": "process",
}
def words(edition):
    """category -> {id: names} of one Saijiki edition."""
    asset = json.load(open(f"core/crates/inku-ddl/assets/saijiki-{edition}.json", encoding="utf-8"))
    by_cat = defaultdict(dict)
    for cat in asset["categories"]:
        for w in cat["words"]:
            by_cat[w.get("semantic_category") or names[cat["key"]]][w["id"]] = f"{w['surface_ja']} / {w['surface_en']}"
    for r in asset["relations"]:
        by_cat["relation"][r["relation_type"]] = f"{r['surface_ja']} / {r['surface_en']}"
    return by_cat

current, before = words("v5"), words("v4")
for title, now, other in (("v5", current, {}), ("本文で退役した語", before, current)):
    print(f"[{title}]")
    for cat, items in now.items():
        left = [f"{i}（{n}）" for i, n in items.items() if i not in other.get(cat, {})]
        if left:
            print(f"{cat}: " + ", ".join(left))
PY
```

### 3.9 座標と形の図

**図 1　弧の基準点。** 弧の `position_x`・`position_y` は弦の中点です。弦は水平に置かれ、弧は上（`y` の小さい方）へ `sagitta` だけふくらみます。`chord` は弦の長さで、半円は `sagitta` が `chord` のちょうど半分です。

<img src="docs/assets/plugin/arc.svg" width="440" alt="水平な弦の中点が position_x・position_y で、弧はそこから sagitta だけ上へふくらむ。弦の長さが chord">

**図 2　傾けた弧の作り方。** 任意の二点を結ぶ弧は `transform` で作ります。

1. 画面（物では箱）の中心に、平らな弧として置きます。外接矩形の中心 C が `(0.5, 0.5)` になるよう、`position_y` は `0.5 + (sagitta / 2) / H`（`H = 高さ / 短辺`。正方形・横長なら `0.5 + sagitta / 2`）にします。
2. `scale_x`・`scale_y`・`rotate_degrees` は、まとまりの外接矩形の中心 C のまわりにかかります。
3. `translate_x`・`translate_y` は、そのあとに全体を動かします（§3.5 の単位）。

平らに置いた時点でも画面（箱）に収まっている必要があります（§3.10）。長い弧は縮めて置き、`scale_x`・`scale_y` で戻します。計算の手本は作例スクリプトの `Box.arc`（[docs/plugins/scripts/helpers.py](docs/plugins/scripts/helpers.py)）です。

<img src="docs/assets/plugin/tilted-arc.svg" width="660" alt="1 画面の中心に平らな弧を置く。2 外接矩形の中心Cのまわりで縮尺と回転をかける。3 そのあと全体を動かす">

**図 3　物の箱の中。** 物の語の中身は見えない箱の中に描きます。位置と `translate_x`・`translate_y` は箱の幅と高さに対する割合、寸法は箱の短い辺に対する割合です（§3.5）。

<img src="docs/assets/plugin/object-box.svg" width="520" alt="画面の中に置かれた箱を拡大すると、左上が(0, 0)、右下が(1, 1)。位置と移動は箱の幅と高さに、寸法は短い辺に対する割合">

### 3.10 実践ノウハウと作成前チェックリスト

検査は形と定義の正しさを見ますが、見た目の良し悪しは見ません。以下の決まりは、作例（[docs/plugins](docs/plugins/README.ja.md)）を共有 core で作りながら確認したものです。

- **描いて確かめる**: 見た目は実際に描かないと分かりません。`inku-cli plugin preview FILE` は導入せずに各語の例文を複数 seed で描き、SVG と比較用 `index.html` を出力します（[CLI リファレンス](manual/ja/cli-reference.md)）。Web では `inku.ddl-export.v2` として「指示書を新規作成」の「読み込む」から 1 作品として描けます。管理者や macOS 利用者は「プラグインを追加」の検査画面で例文の絵を見てから「キャンセル」で閉じることもできます。
- **錨の位置を確かめる。** 数字の点に置いた形は、画面（物では箱）からはみ出しても、変形の前後ともそれだけでは省かれません。最も外の `transform` の後に数字で固定した錨の点が画面や箱の外に出ると、まとまり全体が描かれません（`numeric_transform_group_position_conflict`）。各 `vary` 候補で錨の位置を確かめます。
- **丸めに気をつける**: 寸法は `exact_decimal` の値そのままで、半円の矢高が丸めで弦の半分を超えると描けません（`geometry_dimension_mismatch`）。弦は `0.002` の倍数にするなど、2 で割り切れる値にします。
- **条件分岐の代わりに `cycle` 表**: 回数 `0` の `repeat`（literal `0`、および展開時に `<= 0` となる値）は失敗します。枝や輪ごとの違いは `cycle` の表で書きます。
- **`cycle` の番号は整数**: `vary` の `range` が選ぶ値は小数なので、`cycle` の `index` には使えません。整数の `choices` を `vary` で選び、その値で表を引きます。
- **算術の代わりに外部スクリプト**: 位置・角度・寸法は Python などのスクリプトで計算して JSON へ書き出します（参考：[docs/plugins/scripts](docs/plugins/scripts/README.ja.md)）。
- **散らす（`scatter`）**: `movement` を `scatter` にし、`count`（整数または個数引数）を添えると 1 つの指示で多くの印を散らせます。`place` で領域を、`length`・`radius`・`angle` で印の形を決め、`transform` で全体を傾けられます。
- **揺らぎの見え方の目安**: `broadly` は大きく、`narrowly` はわずかに揺れます（必ず `swaying` または `undulating` と併用）。`loosely` はゆるやかな大きいうねり、`tightly` は細かい縮れ、`undulating` は規則的な波、`swaying` は不規則な揺れ、`ink_spread: bleeding` は線の周りの柔らかい暈しです。
- **物の箱と大きさ**: 縦長など正方形でない箱（`aspect: "1:2"` 等）でも箱に収まる `transform` を描けます。物の普通の大きさは小さめに描かれるため、例文では「大きな」なども試してください。
- **物と図形の数**: 物は作品の図形指示（§8 の 64）に 1 つとして数えられますが、中身の図形は作品全体の雛形の節の数（128）と痕の数（400）の上限に入ります。要素の多い物は例文の個数を抑えてください。

#### 提出・検証前のチェックリスト（人間・AI 共通）

- [ ] `schema` はパッケージが `"inku.plugin-package.v2"`、定義が `"inku.macro-definition.v2"` か
- [ ] パッケージの `namespace` と各定義の `namespace` が一致しているか
- [ ] `names.ja` / `names.en` が両方 1 件以上あり、日本語名に空白が無く、記号や基本語と衝突していないか
- [ ] `object` に `aspect` があり、`scene` に `aspect` / `counter` が入っていないか
- [ ] すべての `semantic_ref` が §3.8 の一覧と一致しているか（`computer`, `aquatint` 等に注意）
- [ ] `fluctuation_amplitude` を書いた `emit` に `fluctuation_quality` も書かれているか
- [ ] 同一本体内の `repeat` `index` と `vary` `binding` に重複名が無いか
- [ ] `example_ja` に**全角** `｛主の名｝`、`example_en` に**半角** `{primary name}` が入っており、物の例文に配置動詞（`置く` / `Place`）があるか
- [ ] `note_ja` / `note_en` が少なくとも一言語あり、100 字以内に収まっているか
- [ ] すべての図形が `[0, 1]` の画面（箱）内に収まり、§8 のリソース上限（128 ノード / 400 痕）以内か

---

## 4. DDL での呼び方

Web や macOS の歳時記と設定には、導入した語の日英の名・種類・`note`・例文・プレビュー絵が表示されます。編集欄では波括弧の入力から名を補完し、共有 core が判定した語の印と理由、ホバー見本を表示します。`note` は下絵（Stage 1）への提示と歳時記の説明の両方に使われます。

DDL では主の名（または別名）を波括弧で囲んで呼びます。日本語は `｛星｝を置く。`、英語は `Place {stars}.` のように修飾を添えます。物の語は構図・法則では `aspect` の四角として置き場と数を扱い、形自体は保ちます。情景の語は差し込みの形として保ちます。保存済みの作品は定義と lock の写しを保持するため、導入済みプラグインを後から置換・削除しても再演できます。

---

## 5. パッケージ化と導入・検証

環境ごとに利用できるプラグイン機能は次のとおりです。

| 環境 | 同梱プラグイン ON/OFF | v2 パッケージの検査・追加・置換・削除 | 書き出しファイル（1 作品限り） | 検証・プレビュー CLI |
|---|---|---|---|---|
| **Web / Server** | ○（管理者） | ○（管理者・設定の「詳細」モード） | ○（全ユーザー） | — |
| **macOS アプリ** | ○ | ○（設定の「詳細」モード） | ○ | — |
| **Android アプリ** | ○ | ×（未対応） | ○ | — |
| **CLI (`inku-cli`)** | 一覧確認（`list`） | 検証（`validate`・要管理者） | 読み込み描画可 | ○（`preview`・要ログイン） |

### 5.1 Web からプラグインのファイルを追加する

§2 の定義を 1 語のパッケージファイルにした例です。この JSON を `package.json` として保存し、Web の設定から追加できます。独自のプレビュー絵を付ける場合は、最上位に `package.json` を置いた zip に PNG を入れ、語の欄に `"preview": "previews/stars.png"` のように相対パスを書きます（先頭 `/` や `..` は不可）。プレビュー PNG を省略すると、日本語例文（`example_ja`）を描画した画像から 216×92 / 432×184 の枠へ自動で生成されます。

```json
{
  "schema": "inku.plugin-package.v2",
  "namespace": "Sky",
  "name": "night",
  "version": "1.0.0",
  "description_ja": "夜空の語。",
  "description_en": "Words of the night sky.",
  "words": [{
    "definition": {
      "schema": "inku.macro-definition.v2",
      "namespace": "Sky",
      "id": "Stars",
      "names": {"ja": ["星"], "en": ["stars"]},
      "kind": "object",
      "aspect": "1:1",
      "counter": "general",
      "version": "1.0.0",
      "parameters": {},
      "components": {},
      "body": [{"op": "emit", "fields": {
        "shape": {"expr": "semantic_ref", "category": "shape", "id": "circle"},
        "movement": {"expr": "semantic_ref", "category": "movement", "id": "place"},
        "relative_scale": {"expr": "semantic_ref", "category": "relative_scale", "id": "small"},
        "color": {"expr": "semantic_ref", "category": "color", "id": "yellow"},
        "touch": {"expr": "semantic_ref", "category": "touch", "id": "pencil"},
        "surface": {"expr": "semantic_ref", "category": "surface", "id": "solid"}
      }}]
    },
    "note_ja": "夜空に黄色い星を描く。",
    "note_en": "Draws a yellow star in the night sky.",
    "example_ja": "｛星｝を置く。",
    "example_en": "Place {stars}."
  }]
}
```

**パッケージの欄**: 最上位は `schema`、`namespace`、`name`、`version`、任意の `description_ja` / `description_en`、`authors`（文字列配列）、`license`、`words` です。各語の欄は `definition`、`note_ja` / `note_en`、`example_ja` / `example_en`、`preview` のみです。

- `note` は少なくとも一言語に必須で、各 100 字までです。無い言語にはもう一方を使います。
- 例文を省くと、情景は `｛主の名｝。`／`{primary name}.`、物は `｛主の名｝を置く。`／`Place {primary name}.` が自動で補われます。明示する例文には、その語の宣言名（通常は主の名）を日本語は**全角 `｛…｝`**、英語は**半角 `{…}`** で必ず含めてください（違反は `example_without_name`）。

**Web UI での操作手順（管理者のみ）**：

1. 管理者ユーザーで Web UI にログインし、「設定」を開きます。
2. 設定モーダル上部の表示モードを「標準」から **「詳細」** に切り替えます（「標準」のままではプラグイン画面は表示されません）。
3. 「拡張と詳細」配下の **「プラグイン」** タブを開き、**「プラグインを追加」** から `package.json` または zip を選びます。
4. サーバーが「ファイルの形」「共有 core の定義」「日英例文の描画」の三段階検査を実行し、プレビュー絵と検査結果を表示します。すべて通ったファイルだけ追加（同 ID の置換も可）できます。

導入したパッケージは `INKU_PLUGIN_PACKAGE_DIR`（既定 `~/.local/share/inku/plugin-packages`）に保存され、新しい作品の目録と歳時記に入ります。管理者は追加・置換・無効化・削除・絵の差し替え・zip 書き出しができます。同梱の `Nature.leaves` は無効化できますが、削除・絵の差し替え・zip 書き出しはできません。

関連 Server API：`GET /api/plugins`、`POST /api/plugins/packages/validate`、`POST /api/plugins/packages`（body: `document` または base64 `archive`、`replace`）、`GET /api/plugins/{id}/export`、`DELETE /api/plugins/{id}`、`PUT /api/plugins/{id}/enabled`、`GET/PUT/DELETE /api/plugins/{id}/words/{heading}/preview`。

### 5.2 macOS アプリ・Android アプリ・CLI での導入と検証

- **macOS アプリ**: 設定（`⌘,`）を開き、表示モードを **「詳細」** に切り替えて **「プラグイン」** タブを開きます。Web と同じ `inku.plugin-package.v2` の JSON または zip を選び、三段階検査を経て追加・置換・有効/無効・削除ができます（保存先は作品 DB と同じディレクトリ内の `plugin-packages/` です）。
- **Android アプリ**: 同梱の `Nature.leaves` の有効/無効切替と、書き出しファイル（`inku.ddl-export.v2`）を読み込んで 1 作品限りで使う操作に対応しています。新規プラグインパッケージの永続導入には対応していません。
- **CLI（`inku-cli`）による一覧・検証・プレビュー**: サーバーへログインした状態で次のサブコマンドを使えます（`validate` は管理者セッション、`preview` は通常ログインセッションが必要で、サーバーの compose API へ送信して描画します。`--base-url` は `plugin` の直後に置き、ソース環境の `uv run` では `--no-sync` を付けて native wheel を保持します）。

```sh
# 導入済みプラグインの一覧
uv run --no-sync inku-cli plugin --base-url http://127.0.0.1:8100 list

# パッケージ JSON または zip の三段階検査（導入せずに検証のみ）
uv run --no-sync inku-cli plugin --base-url http://127.0.0.1:8100 validate package.json

# 導入せずに複数 seed で例文を描画し、SVG と比較用 index.html を生成
uv run --no-sync inku-cli plugin --base-url http://127.0.0.1:8100 preview package.json
```

> zip を作成するときは、`package.json` がアーカイブの直下に来るように圧縮します（親ディレクトリを含めないでください）：
> `zip -r night.zip package.json previews/`

### 5.3 DDL の書き出しファイル（`inku.ddl-export.v2`）

作品の `GET /api/pipeline/history/{id}/ddl-export` は `inku.ddl-export.v2` を返します。`plugins` 配列には保存済み lock が選んだ定義が `{definition, note}` で入り、読み込むとその新しい作品だけで一時的に使えます（サーバーへ永続導入はしません）。同じ ID の導入済み定義より優先され、内容に差があれば診断が出ます（v1 の書き出しは読み込めないため v2 で書き出し直してください）。`"saijiki": "inku.saijiki.v5"` を省略すると旧 v2 扱いとして移行処理が走り、v4 以降で足した語を含む定義は `migration_refused` になるため必ず明記してください。

最小構成の例（Web の「指示書を新規作成」→「読み込む」で試せます）：

```json
{
  "schema": "inku.ddl-export.v2",
  "saijiki": "inku.saijiki.v5",
  "ddl": "画面の横0.1〜0.9、縦0.2〜0.4の範囲に、｛星｝を3個並べる。",
  "plugins": [{
    "definition": { "...": "inku.macro-definition.v2 の中身" },
    "note": "夜空に黄色い星を描く。"
  }]
}
```

### 5.4 Server の manifest と同梱プラグイン

- **Server の manifest**: 環境変数 `INKU_PIPELINE_CONFIG` で指定する共有パイプライン manifest（`inku.pipeline-host.v1`）において、管理者は `pipeline.definitions` に定義を、同じ順の `pipeline.macro_summaries` に note 相当の短い文を置けます。長さが一致しないと `macro_catalog_summary_mismatch` で停止します。
- **同梱プラグイン（`Nature.leaves`）**: 7 つの葉の定義と PNG は `core/crates/inku-ddl/assets/nature-leaves-v2/` に収められており、共有 core の `plugin_package` 入口 `bundled_nature` を通じて Server・macOS・Android のすべてへ供給されます。

---

## 6. note の書き方

何を描く語かを 1 文で、日英それぞれ 100 字以内に書きます。下絵（Stage 1）へ渡す一行の説明と、歳時記の説明文の両方に使われます。位置・画材・色・形などの観察可能な事実を書き、季節感や比喩・連想に頼らないでください。

---

## 7. 三段階の検査と問題コード

### 7.1 三段階の検査

形の検査で問題があっても、読める定義と例文の検査は継続し、問題の場所（`path`）と `code` をまとめて返します。定義自体に問題がある語の例文は描画しません。問題の詳細説明は Web / macOS の検査画面に日英で表示されます。

### 7.2 定義の問題コード

主な定義コード：`invalid_canonical_definition`、`unknown_json_field`、`duplicate_qualified_name`、`name_taken`、`name_is_core_word`、`invalid_plugin_kind`、`invalid_plugin_aspect`、`invalid_plugin_counter`、`scene_has_aspect`、`scene_has_counter`、`object_count_parameter`、`unknown_semantic_id`、`unknown_semantic_category`、`unknown_semantic_field`、`semantic_field_requires_matching_reference`、`geometry_field_requires_exact_decimal`、`invalid_exact_decimal`、`exact_decimal_representation_limit`、`invalid_count_parameter`、`invalid_repeat_count`、`unbounded_repeat`、`undefined_parameter`、`undefined_local`、`undefined_anchor`、`component_cycle`。

その他の定義コード：`anchor_requires_one_explicit_position`, `argument_type_mismatch`, `catalog_entry_limit`, `count_parameter_in_component`, `duplicate_alias`, `duplicate_anchor_or_binding`, `duplicate_count_parameter`, `duplicate_id`, `duplicate_local_binding`, `duplicate_plugin_name`, `empty_cycle`, `empty_transform`, `empty_vary`, `external_component_reference`, `heterogeneous_cycle`, `invalid_alias`, `invalid_anchor_or_binding_id`, `invalid_component_id`, `invalid_cycle_index`, `invalid_emit_count_type`, `invalid_endpoint_target`, `invalid_heading`, `invalid_json`, `invalid_local_binding_id`, `invalid_namespace`, `invalid_parameter_id`, `invalid_plugin_id`, `invalid_plugin_name`, `invalid_semantic_dimension`, `invalid_semantic_version`, `invalid_vary_domain`, `invalid_vary_range`, `invalid_vary_source`, `missing_argument`, `non_finite_number`, `path_position_requires_connected`, `path_position_requires_number`, `resource_bound_overflow`, `transform_requires_number`, `undefined_component`, `unknown_anchor_field`, `unknown_argument`, `unknown_operator`, `unknown_schema`, `vary_choice_type_mismatch`。

### 7.3 ファイル・例文・絵の問題コード

- **ファイル**: `invalid_json`、`package_too_large`、`not_an_object`、`unknown_field`、`wrong_schema`、`rewrite_as_v2`（v1 を v2 へ書き直して再投入する意）、`definition_requires_v2`、`invalid_identifier`、`invalid_semantic_version`、`not_a_string`、`not_a_list_of_strings`、`text_too_long`、`no_words`、`too_many_words`、`namespace_differs_from_package`、`id_differs_from_directory`、`invalid_package_id`、`bundled_package_id`、`no_note`、`example_without_name`、`package_exists`（既存 ID に対し `replace: false` で追加したとき）。
- **例文描画**: `macro_binding_count_out_of_range`、`macro_resolution_missing_lock`、`compiler_diagnostics`、`example_draws_nothing`、`example_not_drawn`。描画の診断が構造化オブジェクトで渡された場合は、その理由の型名（`missing_place_action`、`numeric_transform_group_position_conflict`、`geometry_dimension_mismatch`、`fluctuation_amplitude_without_quality`、`budget_exceeded` 等）が `code` となり、残りの欄は詳細 JSON に入ります。
- **絵と zip**: `not_a_png`、`image_too_large`、`preview_needs_zip`、`preview_not_found`、`invalid_preview_path`、`invalid_zip`、`not_base64`（サーバー受け取り時）、`archive_too_large`、`too_many_archive_members`、`archive_without_package_json`、`not_utf8`。

---

## 8. 上限値（パッケージ・リソース・展開）

### パッケージ・プレビュー・書き出しの上限

| 項目 | 上限 |
|---|---|
| `package.json` サイズ | `1,000,000` bytes |
| 1 パッケージ内の語数 | `64` 語 |
| `description_ja` / `description_en` | 各 `2,000` 字 |
| `note_ja` / `note_en` | 各 `100` 字 |
| `example_ja` / `example_en` | 各 `500` 字 |
| `license` | `200` 字 |
| プレビュー PNG（1 枚） | `2 MiB`、総画素数 `4096 × 4096`（16,777,216 画素）まで |
| プレビュー表示枠 | `216 × 92` px および 2 倍の `432 × 184` px |
| zip アーカイブ | `16 MiB`、`256` ファイル、展開後 PNG 合計 `64 MiB` まで |
| `inku.ddl-export.v2` 読み込み | `4 MiB`、プラグイン最大 `64` 件 |

### 作品・マクロ展開の既定リソース上限

| 項目 | 既定上限 | 備考 |
|---|---|---|
| 作品の図形指示（`max_instructions`） | `64` | 物の語 1 呼出しは 1 指示として計上 |
| 作品全体の雛形の節の数（`template_nodes`） | `128` | 展開後の全マクロノードを含む |
| 作品全体の痕の数（`primitive_marks`） | `400` | 1 指示あたり最大 `240` |
| マクロ呼出し回数（`max_invocations`） | `64` | 1 作品あたり |
| マクロ展開の深さ（`max_depth`） | `16` | 部品連鎖の静的検証上限は `64` |
| 評価ステップ数（`max_evaluation_steps`） | `8,192` | `repeat` / `vary` / `use` の総評価ステップ |
| 1 呼出しあたり展開ノード数（`max_nodes_per_invocation`） | `128` | 作品全体合計（`max_total_nodes`）も `128` |
| カタログ登録語数（`max_catalog_entries`） | `64` | 下絵への提示上限は `8` 語（`max_offered_plugins`） |

---

## 9. 作れないもの（設計境界）

プラグインはコアの語や基本図形の意味を変更できず、実行フック・任意のプログラムコード・新しい DDL 構文・10 番目の基本図形を追加できません。また、`v1` パッケージや `v1` 書き出しファイルは読み込めません。

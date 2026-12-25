<p align="center">
  <strong>日本語</strong> ｜ <a href="README.md">English</a>
</p>

# 作例の語を作るスクリプト

[水・空・秋草の作例](../README.ja.md)の十二の語の定義（`inku.macro-definition.v2`、画材などの語は歳時記 v5 で読める）を作るPythonのスクリプトである。
定義には算術が無いので、位置・寸法・角度の表は、このスクリプトが計算して書き出す。Python 3.10以降の標準ライブラリだけで動く。

| ファイル | 中身 |
|---|---|
| [helpers.py](helpers.py) | 式（`semantic_ref`・`exact_decimal`・`cycle`など）を作る小さな関数、語に共通の画材の組、一つの指示・散らす帯・情景・物を作る関数、物の箱の中に傾けた弧を置く`Box` |
| [water.py](water.py) | `｛川｝`（River 2.0.0）・`｛海｝`（Sea 2.0.0）・`｛水流｝`（Stream 2.0.0）・`｛波紋｝`（Ripples 4.0.0）・`｛水面｝`（WaterSurface 1.0.0） |
| [sky.py](sky.py) | `｛雲｝`（Clouds 2.0.0）・`｛霞｝`（Haze 1.0.0）・`｛大空｝`（Heavens 2.0.0）・`｛雨｝`（Rain 3.0.0）・`｛雪｝`（Snow 2.0.0） |
| [akikusa.py](akikusa.py) | `｛すすき｝`（Susuki 2.0.0、情景）・`｛葦｝`（Reed 1.0.0、物） |
| [build_v2.py](build_v2.py) | 語の定義を集め、作例のファイルと照らす、または書き込む |

## 使い方

このフォルダで実行する。

```sh
python3 build_v2.py            # 作例のファイルの定義と照らす。全て同じなら "all definitions match"
python3 build_v2.py --write    # 定義を作例のファイルへ書き込む
python3 build_v2.py --dump out.json
```

`--write`が書き換えるのは、`../water-nihonga/package.json`・`../sky-nihonga/package.json`・`../akikusa-nihonga/package.json`と、その語を運ぶ`../*.ddl.json`の、各語の`definition`だけである。
note・例文・絵・欄の順は変えない。語を足す・外すときは、先に`package.json`の`words`の項を直接直す。

## 語を直す手順

1. 語のスクリプトの表や値を直し、定義の`version`を上げる（`scene(...)`・`thing(...)`に渡す版）。
2. `python3 build_v2.py --write`で書き込み、`package.json`の`version`も上げる。noteや例文を変えるときは`package.json`を直接直す。
3. zipを作り直す。

   ```sh
   cd ../sky-nihonga   # 水は ../water-nihonga、秋草は ../akikusa-nihonga
   TZ=UTC touch -t 202612250000 package.json previews previews/*.png
   rm -f ../sky-nihonga.zip && zip -X -r ../sky-nihonga.zip package.json previews
   ```

4. `uv run --no-sync inku-cli plugin --base-url http://127.0.0.1:8100 preview ../akikusa-nihonga.zip --before 和紙。`（検証だけなら `validate`）で例文を種を変えて描いて見る（[CLI リファレンス](../../../manual/ja/cli-reference.md)）。
   Web・macOS の設定を「詳細」表示にして「プラグイン」の「プラグインを追加」で検査する（「キャンセル」で追加せずに終われる）。
   定義だけなら、リポジトリの最上位で`scripts/rust-toolchain.sh run -q -p inku-ddl --example compile-score --locked --offline`に定義を渡して検査できる（[PLUGIN §7](../../../PLUGIN.ja.md)）。

歳時記の絵（`previews/*.png`）は、このスクリプトでは作らない。各語の例文を正方形の画面に描き、枠（216×92の2倍）に収まる所を切り出して縮めた（大空だけは、ぼかしの全体が見えるように上下を縮めた）。

## 作るときの決まり

製品のガイドの[PLUGIN §3.10](../../../PLUGIN.ja.md)にも、図と合わせてまとめてある。

- **錨の点を確かめる。** 数字の点に置いた形は、変形の前後に画面（物では箱）からはみ出しても省かれない。長い弧もそのまま置ける。最も外の `transform` の後、数字で固定した錨の点自体が画面や箱を出ると、まとまり全体が描かれない（`numeric_transform_group_position_conflict`）。
- **丸めに気をつける。** 半円の矢高は弦の半分で、丸めて半分を超えると描けない（`geometry_dimension_mismatch`）。寸法は千分の二の倍数にするなど、割り切れる値にする。
- **条件で分けない。** `repeat`の回数は0にできず、文を条件で選べない。輪や線ごとの違いは`cycle`の表で書く。
- **位置は`cycle`で。** xとyを別の`vary`で選ぶと表が混ざる。位置の候補は整数を`vary`で選び、その数でxとyの`cycle`の表を引く。
- **`散らす`は一つの指示。** `movement: scatter`と`count`で、一つの指示が多くの印を散らす（雨・雪）。`transform`で傾けられる。
- **画材と太さ。** 太さは`thinness`（`extra_fine`・`fine`・`thick`・`extra_thick`）で書く。
- **広い画面と縦長の画面。** 位置は画面の幅と高さ、寸法は短い辺に対する割合である。画面を覆う面は、広い画面（2.35:1）や縦長の画面でも端が見えないか、画角を替えて描いて見る。部品を横へずらして別の部品に付けると、広い画面で離れる。両方を同じ角度だけ逆に回し、片方をほぼ真上へずらして、まとまりごと回し戻すと離れない（`akikusa.py`の`row`）。縦長の画面では、これでも離れる。
- **散らす帯は上下に縮めない。** `transform`の軸は描いた痕の範囲の中心なので、縮めると帯の高さが種ごとに動く。
- **物の色は主の色。** 色の引数の無い物の語では、色の語が最も多い literal の色を替える。葦のように色を一つも書かない定義では、線は背景から遠い黒か白になり、色の語は診断付きで外れる。
- **物と図形の数。** 物は作品の図形の指示（64まで）に1つと数え、中身は作品全体の雛形の節の数と線などの痕の数の上限に入る。数の多い物は並べる数を抑える。

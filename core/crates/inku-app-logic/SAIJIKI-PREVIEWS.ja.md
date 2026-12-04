# 歳時記の手描き説明図

説明図は実作品をレンダリングせず、`data/saijiki-previews.json` の日英例文と描画部品を `examples/gen_saijiki_previews.rs` で組み立てる。生成物の語 id と `example_ja`・`example_en`・`svg` の形を保つ。例文は絵の意味と日英を照らして決める。

- 共通の紙は `shape_svg`、viewBox は `0 0 180 92`、角丸の地は `#fffdf8`。基本の墨は `#2b2b2b`、赤は `#c9362d`、青は `#2c5fb8`、案内の線は `#d7d1c4`。他の色は既存の絵を参照する。
- `line` は曲線・線幅・線端・線種と色、`angle` は中心を基準に回した線または長方形、`scatter` は固定位置の点、`size` は半径、`touch` は画材の筆跡を表す。共通部品で表せない形は `shape` の fragment に書く。通常の主線は 5、面の輪郭は 4、位置の案内線は 2。
- `surface` は同じ矩形の clip と輪郭に、`dabs`、`hatch`、`divider`、fragment を重ねる。濃さ・きめは左右の比較で示す。defs 内の filter・clip の id は絵の中で一意にし、同じ HTML に複数の SVG を並べる道具は各 SVG の id と参照に接頭辞を付ける。
- 新しい語は絵の意味と例文を検討し、既存部品の引数で項を追加する。既存部品が不足する場合は再利用できる部品を足し、どうしても表せない部分だけ fragment を使う。汎用図にする語は明示の一覧で管理する。鮮度・語彙網羅試験を通す。
- 再生成は product の `core/` で `cargo run --release --locked -p inku-app-logic --example gen_saijiki_previews`、次に product ルートで `python3 server/scripts/gen_saijiki_previews_ts.py`。生成物と色・形を確認し、変更を検証した候補を Chrome で見る。Android・Swift は同じ core 生成 JSON を読む。

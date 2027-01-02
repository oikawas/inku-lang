# v2 プラグインの作例

[作成ガイド](../../PLUGIN.ja.md) の `inku.plugin-package.v2` に従う、Server（Web）や macOS アプリへ追加できる三つの見本です。各 zip は最上位の `package.json` と歳時記の PNG を含みます。Web・macOS アプリでパッケージを追加・管理するときは、設定ダイアログを「詳細」表示へ切り替えてください。見本のファイルは製品には同梱しません。

- [水の五語（zip）](water-nihonga.zip)・[JSON](water-nihonga/package.json)
- [空の五語（zip）](sky-nihonga.zip)・[JSON](sky-nihonga/package.json)
- [秋草の二語（zip）](akikusa-nihonga.zip)・[JSON](akikusa-nihonga/package.json)
- [語の定義を作るスクリプト](scripts/README.ja.md)（Python。十二の語のv2定義を作り、上のファイルと照らす）

| id | 日本語の名（最初が主の名） | 英語の名（最初が主の名） | 種類 | note（日本語） | note（英語） |
|---|---|---|---|---|---|
| `Water.River` | 川、大河 | river | 情景 | 奥から手前へ曲がりながら広がる水の流れ。淡い岸の間に残した余白が水で、数は手前の水の筋。 | Water winding from the distance and widening toward the viewer. The count is the near strands. |
| `Water.Sea` | 海、わたの原 | sea | 情景 | 水平線まで続く海の面（海の中や深海ではない）。数は手前の波。 | Open sea up to the horizon, not underwater. The count is the near waves. |
| `Water.WaterSurface` | 水面 | water surface | 情景 | 水平線も岸も無い、静かな水の面。淡い横の線だけで描き、数は手前の筋。 | A calm water surface with no horizon or bank. Pale level strokes; the count is the near ones. |
| `Water.Stream` | 水流 | stream | 情景 | 横へ流れる水の筋。ゆるいS字で画面を横切り、数は筋の本数。 | Strands of water flowing across. They cross the picture in a gentle S; the count is the strands. |
| `Water.Ripples` | 波紋 | ripples | 情景 | 斜めから見た、水に広がる輪。数は輪の数。 | Rings spreading on water, seen at a low angle. The count is the rings. |
| `Sky.Clouds` | 雲 | clouds, cloud | 情景 | 空に浮かぶ白い雲のかたまり。数は雲の数。 | White masses of cloud. The count is the clouds. |
| `Sky.Haze` | 霞、霧、靄 | mist, fog | 情景 | ほかの物を描いた後に置く、横にたなびく薄い霞・霧・靄の帯。先に置くと、後の物に隠れる。数は帯の数。 | Thin bands of mist, fog or haze, placed after all the other shapes. The count is the bands. |
| `Sky.Heavens` | 大空、青空、夜空 | sky, skies, heavens | 情景 | 上の端から下へ薄れる藍の空で、昼にも夜にも使える。数は摺り重ねる回数で、増やすと濃くなる。 | An indigo sky fading down from the top edge, for day or night. A higher count makes it deeper. |
| `Sky.Rain` | 雨 | rain | 情景 | 斜めに降る細い雨。数は中くらいの雨脚の本数で、風の向きは種で替わる。 | Fine rain falling at a slant. The count is the mid-length streaks; the seed picks the slant. |
| `Sky.Snow` | 雪 | snow | 情景 | 空から降る雪の粒（積もった雪ではない）。画面全体に淡い灰を敷く。数は小さい粒の数。 | Falling snowflakes, not snow on the ground. A pale gray covers the picture; the count is flakes. |
| `Akikusa.Susuki` | すすき、ススキ、芒 | silver grass, pampas grass, susuki | 情景 | 画面の下に群れて靡くすすき。三列の丈と傾きを違え、数は手前の穂の本数。 | Silver grass massed along the bottom, bowing in the wind. The count is the front plumes. |
| `Akikusa.Reed` | 葦、芦、蘆 | reeds, reed | 物 | 水辺に立つ細い葦の一本で、置き場・大きさ・本数を書いて並べる。色は背景に合わせて黒か白になる。 | One slender reed standing by water; write its place, size and number. Black, or white on dark. |

「空」は基本語と重なるので、`Sky.Heavens` の主の名は「大空」です。DDL は `｛水流｝。`、`｛夜空｝。` のように、名のどれかを括弧で書きます。名に名前空間を付ける旧形式（`Water.Stream`など）は、書いても描かれません。

**物と情景。** `｛葦｝`だけが物の語で、図形と同じように、置き場・大きさ・数を書いて置きます。

```
「下」（横0〜1、縦2/3〜1）に、幅0.072、高さ0.36の｛葦｝を9本並べる。
画面の横0.5、縦0.5の位置に、幅0.16、高さ0.8の｛葦｝を1本置く。
```

葦は色を決めていないので、線は背景から遠い黒か白になります。色の語を書いても替わりません。ほかの十一の語は情景で、画面の上の位置・大きさ・色を定義が決めます。文に置き場・大きさ・色を書いても、そこだけが外れて同じ絵になります。数字の範囲は絵の全体をその範囲へずらすので、情景の語には書きません。`5本の｛すすき｝。`のように書いた数は、中の数（手前の穂・輪・雨脚など。表の note）として受けます。書かなければ、語ごとに決めた数の中から選ばれます。

**組の個数。** `｛葦｝と円の組を3個散らす。` の3は組の個数です。情景の語も組ごとに繰り返すため、語の中の痕も含めて作品の上限が適用されます。

**交互・順の個数。** 情景の語を図形や別の語と並べるとき、並び全体の個数は語の中の数にはなりません。`｛すすき｝と円を交互に8個並べる。`では手前の穂は既定の本数です。`5本の｛すすき｝と円を交互に8個並べる。`では、手前の穂は5本、並び全体は8個です。

**数の範囲。** 川 1〜9、海・水面・水流・大空 1〜12、波紋・雲 1〜8、霞 1〜5、雨・雪 1〜80、すすき 1〜30。範囲の外の数を書くと、その語は描かれません。

**重ねる順。** 書いた順に重なります。背景になる語（海・大空・雪など）は先に、霞は後に書くと見えやすくなります。

**歳時記 v5。** 定義の画材・おもて・揺らぎなどの語は、現行の歳時記 v5 で読めます。位置と向きの語は、本文では退役しましたが、定義の中では有効です。

**図形の数。** 一つの作品の図形の指示は64までです。情景の語は、数を書かないとき、川 6・海 5・水面 4・水流 5・波紋 6〜8・雲 8・霞 4・大空 2・雨 3・雪 4・すすき 8 の指示を使います。波紋は輪一つにつき2、雲は一つにつき4、霞は帯一本につき2、大空は数と同じだけ使います。物の語の葦は、何本並べても1つと数え、中身は作品全体の雛形の節の数（一つの文で19、作品全体で128まで）と線などの痕の数（1本につき9、作品全体で400まで）に入ります。詳細は [PLUGIN §3.10](../../PLUGIN.ja.md) にあります。

**前の版（1.x）を入れている時。** 新しい zip に置き換えると、その後の新しい作品では次の二つが変わります。

- 水輪・尾花・すすき原の三語が無くなり、`｛水輪｝`などを書いた文は描かれません。輪は`｛波紋｝`、群れは`｛すすき｝`、一本ずつ置く草は`｛葦｝`で描けます。
- `｛すすき｝`は、一株ずつ置く物から、画面の下に群れる情景に変わりました。`3本の｛すすき｝を下に並べる。`は、手前の穂が3本の群れになります。

保存した作品は変わりません。その指示書を描き直しても、保存した時の定義で描きます。そのため、前の版で保存した作品の指示書に水面・霞・葦を書き足しても描かれません。新しい作品で使います。記述から描き直すと、新しい定義で描きます。

## DDL の書き出し見本

各 `*.ddl.json` は `inku.ddl-export.v2`（`"saijiki": "inku.saijiki.v5"` 付き）です。`plugins` は `{definition,note}` の並びで、v2 の見える名を括弧で呼びます。Web・macOS・Android の新しい指示書の「読み込む」か、CLI の `uv run --no-sync inku-cli paint --input-mode ddl --file` で、インストールせずに一つの新しい作品だけに定義を渡せます。

- 全語：[水・日本語](water.ja.ddl.json)／[英語](water.en.ddl.json)、[空・日本語](sky.ja.ddl.json)／[英語](sky.en.ddl.json)、[秋草・日本語](akikusa.ja.ddl.json)／[英語](akikusa.en.ddl.json)
- 単語：[水流](water-stream.ja.ddl.json)、[波紋](water-ripples.ja.ddl.json)（それぞれ `.en.ddl.json` もあります）

## 見本の絵

日本画の余白、濃淡、筆の粗密を参照しました。淡い面は輪郭の出ない銀筆、手前の線は主に先の細るガッシュの細い筆で、ほかの物と重ねても前に出すぎないように描きます。川は両岸の間に残した余白を水に見立て、大空は木版画のぼかし、すすきは琳派の秋草図の、風に靡く群れを参照しました。これらは新しい図形や実行コードを足さず、コアの `emit`、`repeat`、`vary`、`transform` と意味語で構成しています。歳時記のプレビューは zip の PNG です。Web のパッケージ検査は定義だけでなく日英の例文を実際に描いて確かめます。

下の三枚は、DDL をそのまま渡して描いたもので、LLM は使っていません。

### 水

`｛雲｝`は空の見本の語です。この絵は、水と空の二つの見本を追加すると描けます。

```
画面比1:1。
背景を白で埋める。
｛海｝。
画面の横0.618034、縦0.3333の位置に、直径0.4の赤のガッシュの濃い塗りの円を1個置く。
3個の｛雲｝。
5個の｛波紋｝。
```

<img src="water.png" width="420" alt="白い空の下に、淡い藍の海が水平線まで広がる。右寄りの大きな赤い円が水平線にかかり、その前を白と灰の雲が三つ横切る。水面には黒い短い波の線と、幾重にも広がる波紋の輪がある">

<sub>色カタログ Ink &amp; Season ・ seed 7</sub>

### 空

```
画面比1:1。
背景を青で埋める。
画面の横0.5、縦0.42の位置に、幅0.44、高さ0.05の赤のガッシュの濃い塗りの四角を1個置く。
画面の横0.5、縦0.52の位置に、幅0.36、高さ0.035の赤のガッシュの濃い塗りの四角を1個置く。
画面の横0.37、縦0.62の位置に、幅0.04、高さ0.4の赤のガッシュの濃い塗りの四角を1個置く。
画面の横0.63、縦0.62の位置に、幅0.04、高さ0.4の赤のガッシュの濃い塗りの四角を1個置く。
60個の｛雪｝。
```

<img src="sky.png" width="420" alt="濃い青の地の中央に、横の二本と縦の二本の赤い帯で組んだ鳥居が立つ。その周りと手前に、大きさの違う白い雪の粒が一面に散る">

<sub>色カタログ Ink &amp; Porcelain ・ seed 7</sub>

### 秋草

```
画面比1:1。
背景を黄で埋める。
画面の横0.62、縦0.4の位置に、直径0.56の白のガッシュの濃い塗りの円を1個置く。
14本の｛すすき｝。
```

<img src="akikusa.png" width="420" alt="黄色の地の右寄りに、大きな白い満月。画面の下半分にすすきが並び、右へ垂れる灰色の穂が月の前に重なる。細い茎と葉が弧を描いて下へ伸びる">

<sub>色カタログ Ink &amp; Porcelain ・ seed 7</sub>

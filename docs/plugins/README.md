# V2 plugin examples

These three installable examples follow the [authoring guide](../../PLUGIN.md) for `inku.plugin-package.v2` and can be added to Server (Web) or the macOS app. Each zip holds `package.json` at its root and Saijiki PNGs. Switch the Settings dialog to "Detailed" mode to install or manage plugin packages in Web and macOS. The examples are not bundled with the product.

- [Five water words (zip)](water-nihonga.zip) and [JSON](water-nihonga/package.json)
- [Five sky words (zip)](sky-nihonga.zip) and [JSON](sky-nihonga/package.json)
- [Two autumn grass words (zip)](akikusa-nihonga.zip) and [JSON](akikusa-nihonga/package.json)
- [Scripts that make the word definitions](scripts/README.md) (Python; they build the twelve words' v2 definitions and check them against the files above)

| id | Japanese names (the first is primary) | English names (the first is primary) | Kind | Japanese note | English note |
|---|---|---|---|---|---|
| `Water.River` | 川、大河 | river | scene | 奥から手前へ曲がりながら広がる水の流れ。淡い岸の間に残した余白が水で、数は手前の水の筋。 | Water winding from the distance and widening toward the viewer. The count is the near strands. |
| `Water.Sea` | 海、わたの原 | sea | scene | 水平線まで続く海の面（海の中や深海ではない）。数は手前の波。 | Open sea up to the horizon, not underwater. The count is the near waves. |
| `Water.WaterSurface` | 水面 | water surface | scene | 水平線も岸も無い、静かな水の面。淡い横の線だけで描き、数は手前の筋。 | A calm water surface with no horizon or bank. Pale level strokes; the count is the near ones. |
| `Water.Stream` | 水流 | stream | scene | 横へ流れる水の筋。ゆるいS字で画面を横切り、数は筋の本数。 | Strands of water flowing across. They cross the picture in a gentle S; the count is the strands. |
| `Water.Ripples` | 波紋 | ripples | scene | 斜めから見た、水に広がる輪。数は輪の数。 | Rings spreading on water, seen at a low angle. The count is the rings. |
| `Sky.Clouds` | 雲 | clouds, cloud | scene | 空に浮かぶ白い雲のかたまり。数は雲の数。 | White masses of cloud. The count is the clouds. |
| `Sky.Haze` | 霞、霧、靄 | mist, fog | scene | ほかの物を描いた後に置く、横にたなびく薄い霞・霧・靄の帯。先に置くと、後の物に隠れる。数は帯の数。 | Thin bands of mist, fog or haze, placed after all the other shapes. The count is the bands. |
| `Sky.Heavens` | 大空、青空、夜空 | sky, skies, heavens | scene | 上の端から下へ薄れる藍の空で、昼にも夜にも使える。数は摺り重ねる回数で、増やすと濃くなる。 | An indigo sky fading down from the top edge, for day or night. A higher count makes it deeper. |
| `Sky.Rain` | 雨 | rain | scene | 斜めに降る細い雨。数は中くらいの雨脚の本数で、風の向きは種で替わる。 | Fine rain falling at a slant. The count is the mid-length streaks; the seed picks the slant. |
| `Sky.Snow` | 雪 | snow | scene | 空から降る雪の粒（積もった雪ではない）。画面全体に淡い灰を敷く。数は小さい粒の数。 | Falling snowflakes, not snow on the ground. A pale gray covers the picture; the count is flakes. |
| `Akikusa.Susuki` | すすき、ススキ、芒 | silver grass, pampas grass, susuki | scene | 画面の下に群れて靡くすすき。三列の丈と傾きを違え、数は手前の穂の本数。 | Silver grass massed along the bottom, bowing in the wind. The count is the front plumes. |
| `Akikusa.Reed` | 葦、芦、蘆 | reeds, reed | object | 水辺に立つ細い葦の一本で、置き場・大きさ・本数を書いて並べる。色は背景に合わせて黒か白になる。 | One slender reed standing by water; write its place, size and number. Black, or white on dark. |

The name `空` conflicts with a core word, so the primary name of `Sky.Heavens` is `大空`. DDL calls any of a word's names in braces, such as `{stream}.` or `{skies}.` The old qualified spelling, such as `Water.Stream`, is not drawn.

**Objects and scenes.** Only `{reeds}` is an object. Like a shape, it takes a place, a size and a number.

```
Line up 9 width 0.072, height 0.36 {reeds} at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
Place a width 0.16, height 0.8 {reeds} at horizontal 0.5, vertical 0.5.
```

A reed sets no color, so its lines are black or white, whichever is farther from the background. A color word does not change it. The other eleven words are scenes: the definition decides their place, size and color. A place, a size or a color written in the sentence is dropped and the picture stays the same. A numeric range shifts the whole picture to that range, so do not write one for a scene. A number, as in `5 {silver grass}.`, is an inner count (front plumes, rings, streaks of rain and so on; see the notes in the table). Without a number, one is chosen from the word's own few.

**Group counts.** `Scatter 3 groups of a {reeds} and a circle.` places three groups, each containing the word and a circle. Each group repeats the whole word, so the work’s limit includes all the marks inside each scene.

**Counts in a sequence.** When a scene word alternates with a shape or another word, or repeats with them in order, the total count belongs to the sequence. In `Line up 8, alternating a {susuki} with a circle.` the front row of grass keeps its default number of heads. In `5本の｛すすき｝と円を交互に8個並べる。` the grass has five heads in front and the sequence has eight members.

**Range of the number.** River 1–9; sea, water surface, stream and sky 1–12; ripples and clouds 1–8; mist 1–5; rain and snow 1–80; silver grass 1–30. A word with a number outside its range is not drawn.

**Order.** Words lie over one another in the order written. Write a word that serves as background (sea, sky, snow and the like) first; mist shows better when written late.

**Saijiki v5.** The words for tools, surfaces, variation and the like in these definitions are read by the current Saijiki v5. Place and angle words are retired from documents but remain valid inside definitions.

**Figure count.** A work holds at most 64 figure instructions. Without a number, the scenes use: river 6, sea 5, water surface 4, stream 5, ripples 6–8, clouds 8, mist 4, sky 2, rain 3, snow 4, silver grass 8. Ripples use 2 per ring, clouds 4 per cloud, mist 2 per band, and sky as many as its number. Reeds, an object, count as one however many are lined up; their content counts toward the work-wide template nodes (19 per sentence, at most 128 per work) and marks (9 per reed, at most 400 per work). See [PLUGIN §3.10](../../PLUGIN.md).

**If you have an earlier version (1.x).** Replacing it with the new zip changes two things in new works drawn afterward.

- Three words are gone: `{rings}`, `{silver grass plume}` and `{silver grass field}`. A sentence that calls one of them is not drawn. Use `{ripples}` for rings, `{silver grass}` for a mass and `{reeds}` for stems placed one by one.
- `{silver grass}` has changed from an object, a clump you place, to a scene, a mass along the bottom of the canvas. `Line up 3 {silver grass} at the bottom.` now draws a mass with three front plumes.

Saved works do not change. Drawing a saved work's DDL again still uses the definitions saved with it. For that reason, water surface, mist and reeds are not drawn when you add them to the DDL of a work saved with the earlier version. Use them in a new work. Drawing again from the description uses the new definitions.

## DDL export examples

Every `*.ddl.json` is `inku.ddl-export.v2` (with `"saijiki": "inku.saijiki.v5"`). Its `plugins` carry `{definition,note}` and its DDL calls visible names in braces. Import through Web, macOS, or Android's new DDL dialog, or CLI `uv run --no-sync inku-cli paint --input-mode ddl --file`; definitions apply to that one new work without installation.

- All words: [water in Japanese](water.ja.ddl.json) / [English](water.en.ddl.json), [sky in Japanese](sky.ja.ddl.json) / [English](sky.en.ddl.json), [autumn grasses in Japanese](akikusa.ja.ddl.json) / [English](akikusa.en.ddl.json)
- Single words: [stream](water-stream.en.ddl.json) and [ripples](water-ripples.en.ddl.json) (Japanese counterparts are also present)

## Sample pictures

The words refer to the empty space, the gradation and the varied brushwork of Japanese painting. Pale faces are in silverpoint, which leaves no outline, and most near lines in a fine gouache brush that tapers, so the words do not push forward when laid over other things. The river leaves the paper between its banks as water, the sky follows the gradation of woodblock prints, and the silver grass follows the windswept masses of Rinpa autumn-grass paintings. They use the core's `emit`, `repeat`, `vary`, `transform`, and meaning words rather than new primitives or executable code. The zip supplies each Saijiki preview PNG. The Web package check draws both Japanese and English examples as well as validating definitions.

The three pictures below were drawn straight from the DDL, without an LLM.

### Water

`{clouds}` is a word of the sky sample. Add both the water and the sky samples to draw this picture.

```
Aspect ratio 1:1.
Fill the background with white.
{sea}.
Place one red gouache dense flat circle diameter 0.4 at horizontal 0.618034, vertical 0.3333.
3 {clouds}.
5 {ripples}.
```

<img src="water.png" width="420" alt="Under a white sky, a pale indigo sea spreads to the horizon. A large red circle right of center sits across the horizon, with three white and gray clouds passing in front of it. Short black wave lines and widening rings of ripples lie on the water">

<sub>Color catalog Ink &amp; Season · seed 7</sub>

### Sky

```
Aspect ratio 1:1.
Fill the background with blue.
Place one red gouache dense flat square width 0.44, height 0.05 at horizontal 0.5, vertical 0.42.
Place one red gouache dense flat square width 0.36, height 0.035 at horizontal 0.5, vertical 0.52.
Place one red gouache dense flat square width 0.04, height 0.4 at horizontal 0.37, vertical 0.62.
Place one red gouache dense flat square width 0.04, height 0.4 at horizontal 0.63, vertical 0.62.
60 {snow}.
```

<img src="sky.png" width="420" alt="A torii built of two level and two upright red bars stands in the middle of a deep blue ground. White snowflakes of different sizes are scattered all around and in front of it">

<sub>Color catalog Ink &amp; Porcelain · seed 7</sub>

### Autumn grasses

```
Aspect ratio 1:1.
Fill the background with yellow.
Place one white gouache dense flat circle diameter 0.56 at horizontal 0.62, vertical 0.4.
14 {silver grass}.
```

<img src="akikusa.png" width="420" alt="A large white full moon right of center on a yellow ground. Silver grass lines the lower half of the picture, its gray plumes bowing to the right across the moon, with thin stems and leaves curving down">

<sub>Color catalog Ink &amp; Porcelain · seed 7</sub>

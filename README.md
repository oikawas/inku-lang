<p align="center">
  <img src="docs/assets/incu-icon-512.png" width="120" alt="The inku icon: small gray, black, blue, red, and green squares arranged in a cross on a dark gray rounded square">
</p>

<p align="center">
  <strong>English</strong> ｜ <a href="README.ja.md">日本語</a>
</p>

# inku

**The LLM reads. inku draws.**

inku is an application that draws pictures from text or images. It asks an LLM to write the drawing instructions and uses those instructions to draw.

When you ask an LLM to draw directly, all you get to see is the finished picture. You cannot see how it read the request, what it chose as the subject, or how it arranged the materials. There is no division of the work between the person and the AI.

inku gives the person and the AI distinct roles.

- **Reading** — The LLM reads the text and writes instructions in **DDL** (Drawing Description Language). The instructions say what to draw, with which material and color, and where to place it. The reading varies by model and by run, giving each work its own character
- **Drawing** — The drawing engine draws from the DDL. DDL is a language, and the engine is the compiler that interprets it. The engine defines how its 11 drawing materials and 7 grounds behave. The same instructions produce the same picture

Materials and colors come from a limited vocabulary, the Saijiki. DDL itself has no words for judgment or feeling. DDL instructions are text you can read. You can change just the material or just the color and draw again, keeping the rest as it was.

<!-- Key visual: work b91376ce-0f24-40e6-93bb-c5124e280ac4 (parent cddfa66e, Build 1849, render engine 134). The saved parent was drawn again as a child with `inku-cli replay cddfa66e --save-child`, then written as a 1000×1000 PNG with `inku-cli history png b91376ce --size 1000` (I-030: large pictures in the body are still PNGs) -->
<p align="center">
  <img src="docs/assets/readme/key-visual.png" width="560" alt="A black swan asleep at the lower right of a flat yellow ground. Several long blue curves lie across its great black back, and above it the neck makes a black loop. Inside the loop is a drop of the same yellow as the ground; at the bottom of the drop the tip of the red triangular bill touches the feathers. A thin blue arc beside the bill marks the closed eye">
</p>

<p align="center"><sub>
Input: A black swan asleep against a flat expanse of yellow. The great back fills the bottom right with long curved strokes of blue and black. The neck makes one slow black loop above it. Caught in the loop is a drop of the same yellow, and at the bottom of the drop the red bill just touches the feathers.<br>
Model GPT-6.3 Astra · color catalog Neon &amp; Plate · seed 983980928241806
</sub></p>

---

## Example: sentence → DDL → SVG

The input is an ordinary sentence.

```
Twenty squares, black and white by turns, one inside another, each turned five degrees more than the last and shrunk until its corners just touch. Nobody drew a curve, but four arms spiral inward to a small red square.
```

The LLM reads it and writes DDL.

```
Aspect ratio 1:1.
fill the background with white.
place one black technical pen flat square width 0.96, height 0.96 rotated 0 degrees at horizontal 0.5, vertical 0.5.
place one white technical pen flat square width 0.88614, height 0.88614 rotated 5 degrees at horizontal 0.5, vertical 0.5.
place one black technical pen flat square width 0.817963, height 0.817963 rotated 10 degrees at horizontal 0.5, vertical 0.5.
place one white technical pen flat square width 0.755031, height 0.755031 rotated 15 degrees at horizontal 0.5, vertical 0.5.
place one black technical pen flat square width 0.696941, height 0.696941 rotated 20 degrees at horizontal 0.5, vertical 0.5.
place one white technical pen flat square width 0.64332, height 0.64332 rotated 25 degrees at horizontal 0.5, vertical 0.5.
place one black technical pen flat square width 0.593824, height 0.593824 rotated 30 degrees at horizontal 0.5, vertical 0.5.
place one white technical pen flat square width 0.548137, height 0.548137 rotated 35 degrees at horizontal 0.5, vertical 0.5.
place one black technical pen flat square width 0.505965, height 0.505965 rotated 40 degrees at horizontal 0.5, vertical 0.5.
place one white technical pen flat square width 0.467037, height 0.467037 rotated 45 degrees at horizontal 0.5, vertical 0.5.
place one black technical pen flat square width 0.431104, height 0.431104 rotated 50 degrees at horizontal 0.5, vertical 0.5.
place one white technical pen flat square width 0.397936, height 0.397936 rotated 55 degrees at horizontal 0.5, vertical 0.5.
place one black technical pen flat square width 0.36732, height 0.36732 rotated 60 degrees at horizontal 0.5, vertical 0.5.
place one white technical pen flat square width 0.339059, height 0.339059 rotated 65 degrees at horizontal 0.5, vertical 0.5.
place one black technical pen flat square width 0.312973, height 0.312973 rotated 70 degrees at horizontal 0.5, vertical 0.5.
place one white technical pen flat square width 0.288894, height 0.288894 rotated 75 degrees at horizontal 0.5, vertical 0.5.
place one black technical pen flat square width 0.266667, height 0.266667 rotated 80 degrees at horizontal 0.5, vertical 0.5.
place one white technical pen flat square width 0.24615, height 0.24615 rotated 85 degrees at horizontal 0.5, vertical 0.5.
place one black technical pen flat square width 0.227212, height 0.227212 rotated 90 degrees at horizontal 0.5, vertical 0.5.
place one white technical pen flat square width 0.209731, height 0.209731 rotated 95 degrees at horizontal 0.5, vertical 0.5.
place one red technical pen flat square width 0.193595, height 0.193595 rotated 100 degrees at horizontal 0.5, vertical 0.5.
```

The compiler turns the DDL into a JSON intermediate representation (the Score), and the renderer outputs the SVG.

<!-- Work dec98d55-1dcc-4390-b85d-ebd53d4c0719 (Build 1849, render engine 134), drawn from the same sentence as work 701769b9 with `inku-cli paint -f sentence.txt --like 701769b9 --stage1-model anthropic:claude-opus-5-6 --parent 701769b9 --derivation-kind model_comparison --save-history`, then written as a 1000×1000 PNG with `inku-cli history png dec98d55 --size 1000` -->
<p align="center">
  <img src="docs/assets/readme/squares.en.png" width="420" alt="Black and white squares nested one inside another, each turned a little further, on an off-white margin. The thin slanting bands between their edges line up into four arms that spiral inward, and a tilted red square sits at the center">
</p>
<p align="center"><sub>Model Claude Opus 5.6 · color catalog Ink &amp; Porcelain · seed 3824429879782648</sub></p>

DDL is written in English or Japanese sentences that you can edit directly to draw the work again.

The DDL that LLMs write today tends to be full of numbers, such as "width 0.88614, height 0.88614" in the example above. A limited vocabulary such as "draw on the right" or "draw on the left" makes it hard to specify a composition.

inku draws on principles of painting such as the golden ratio to determine how to draw and place lines. The result is a set of numerical positions that are hard to adjust by hand today. [Looking ahead](#looking-ahead) describes how inku aims to address this.

The DDL above has none, but a quoted line such as `"The great back fills the bottom right"`, from the DDL of the swan at the top of this page, labels a group of shapes without affecting the drawing. The compiler treats it as a block and ignores the label's contents. A quoted place name inside a sentence, as in `at "lower right" (horizontal 0.765, vertical 0.761)` from the same DDL, is a note: the numbers in parentheses decide where the shape is drawn.

### Change the model

The same sentence, read by a different model, gives a different reading and a different picture. The choice of model is one more variable of expression. Even the same model reads differently each time, so here, too, there is sway.

The square sentence above fixes the count and the angles, and when five models drew it the pictures came out nearly the same (only one made the red center smaller and added thin pale arcs). So this comparison uses another sentence.

```
On a sheet of bright red paper, one white origami crane. Only its shadow is a black triangle.
```

<!-- Works 3477ced7, d48be0cc, a060a5d6, 3652ad3a, and 2bf70e28, one per model, all children of work de277973 (the first drawing of the same sentence by GPT-6.3 Astra, not shown here). 3477ced7 (GPT-6.3 Astra) and d48be0cc (GPT-6.2 Sol) were drawn with `inku-cli paint -f sentence.txt --like c2afce79 --stage1-model MODEL --catalog-mode fixed --color-catalog ink_season --parent de277973 --derivation-kind model_comparison --save-history`: the color catalog was fixed and they were drawn again because the "bright red" paper had come out orange in the first drawings. a060a5d6, 3652ad3a, and 2bf70e28 were drawn with `inku-cli paint -f sentence.txt --like c2afce79 --stage1-model MODEL --parent de277973 --derivation-kind model_comparison --save-history`. The five were exported with `inku-cli export-animation 3477ced7 d48be0cc a060a5d6 3652ad3a 2bf70e28 --pattern cut --hold 1.0 --height 480` (Build 1849, render engine 134, GIF, 480×480, 5 frames, cut, 1.0 s each, endless loop, 0.05 MiB. I-030) -->
<p align="center">
  <img src="docs/assets/readme/crane-models.en.gif" width="420" alt="Pictures of the same origami crane sentence, drawn by five models, change every second. Each has a white crane and a black triangular shadow on red. A crane with gray-shaded wings over a wide triangle lying flat. A crane with broad wings and its head to the right, above a large triangle. A small crane in the middle over a dark triangle. A crane with two gray wing faces and a long, narrow shadow reaching to the lower right. A crane with gray wing and fold, its shadow set apart at the lower right">
</p>
<p align="center"><sub>Frames in order: GPT-6.3 Astra → GPT-6.2 Sol → Gemini 4 Neon → Claude Sonnet 5.6 → Claude Opus 5.6</sub></p>

---

## Features

| | Ask an LLM to draw directly | inku |
|---|---|---|
| What can vary | The reading, the placement, and the way it is drawn can all change at once | Only the reading and placement can vary. The engine, acting as the compiler, draws deterministically |
| What the LLM writes | Coordinates and shapes that make up the picture itself | **Instructions (DDL)** for what to draw, what to draw it with, and where to place it |
| Materials and strokes | Limited to what the LLM can describe in tokens | **Defined by the engine** (11 materials and 7 grounds) |
| Changing one part | Asking again can change the whole picture | Change the **material, color, or reading model independently** |
| Vocabulary | Unlimited | Tools and colors have a **finite vocabulary** with no words for judgment or feeling |

The output is SVG, so it stays sharp at any size. Edits and redraws form a derivation tree that shows what changed from each version. You can edit the DDL and refine the composition and colors until the work feels finished.

---

## From abstract to figurative

inku began as a generator of abstract pictures (getting it to interpret a sentence and draw a picture whose meaning comes through turned out to be harder than expected). It can now draw concrete motifs as well.

- **Position and size in coordinates** — as in "at horizontal 0.6, vertical 0.4, width 0.1, height 0.3", position and size are given as fractions of the canvas. The turned squares above are written this way
- **Motif words you can add** — plugins add words to the vocabulary. Scene words, for a stream, the sea, rain, or silver grass, draw their defined picture as it is. Object words, such as one for reeds, can be placed like shapes, with position, count, size, and tilt. A plugin word is called by its name in braces, as in `Line up 9 width 0.072, height 0.36 {reeds} at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).` A plugin holds word definitions (macros) that expand into the form of ordinary DDL
- **Composition** — the LLM can also choose a composition from general principles of painting, design, and music, decide the position and size of the motifs, and then write the DDL
- **Starting from an image** — a model with Vision looks at a photo or a picture and writes DDL. It is an easy way to see what DDL can express. The result remains as editable DDL

With the sample plugin "autumn grasses" added, these four lines draw the picture.

```
Aspect ratio 1:1.
Fill the background with yellow.
Place one white gouache dense flat circle diameter 0.56 at horizontal 0.62, vertical 0.4.
14 {silver grass}.
```

<!-- Plugin example: work 851ef2b3-d9cc-4d78-9bc4-8c36c0c2760b (v2.15.758 / Build 1851, render engine 134). A file holding these four lines was drawn with `inku-cli paint --input-mode ddl -f akikusa.ddl --catalog-mode fixed --color-catalog ink_porcelain --render-seed 7 --save-history` and written as a PNG with `inku-cli history png 851ef2b3 --size 840` -->
<p align="center">
  <img src="docs/plugins/akikusa.png" width="420" alt="A large white full moon right of center on a yellow ground. Silver grass lines the lower half of the picture, its gray plumes bowing to the right across the moon, with thin stems and leaves curving down">
</p>
<p align="center"><sub>Color catalog Ink &amp; Porcelain · seed 7 (drawn straight from the DDL, without an LLM)</sub></p>

The picture uses the word `{silver grass}` of the sample "autumn grasses". The 14 is the number of front plumes, and the moon is a circle, a core word. → [Plugin examples](docs/plugins/README.md)

Words of judgment or feeling, such as "beautifully" or "sadly", are not in the vocabulary. DDL can say only what can be checked by looking: shape, tool, position, motion, and relation. This is a design decision, to keep the LLM's nondeterminism out of DDL. What to express is up to the writer.

---

## Who it is for

- **Illustration and design** — draft vector illustrations from a sentence and refine them into a finished work by editing the DDL. Export the SVG and edit it in other applications
- **Generative art and creative coding** — for generative works written in sentences instead of code. Seed-driven sway, a brush engine that draws 11 tools (pencil, watercolor, oil paint, etching, and more), 7 paper and canvas grounds, and 13 color catalogs to work with, and batches for many trial drawings at once
- **Language implementation and compilers** — built as a natural-language DSL that can be written in English or Japanese. It implements a typed semantic representation that keeps source positions, and error recovery that does not guess at a clause it cannot read but drops only that clause, with a diagnostic. → [SPEC.md](SPEC.md)
- **LLM applications and agent development** — a design that alternates nondeterministic LLM steps with deterministic programs. Structured output under a JSON Schema keeps the LLM's output inside the vocabulary. A CLI that can drive every API. → [Architecture](docs/architecture/README.md)
- **Poets and readers of poetry** — give a poem as it is, and see its world as a picture. Combined with an LLM, one sentence can draw out many different images.

---

## Architecture

```
  Input                      LLM (nondeterministic)
  ───────────────────────────────────────────────────────────────
  Sentence ─┬─ Direct          reads the sentence, writes DDL, looks at the rendered result, and fixes it once
            └─ Structured      DDL is built mechanically from structured output bound by a JSON Schema
  Image ────── a model with Vision looks at the image and writes DDL
  By hand      the user writes DDL directly
                    │
                    ▼
  DDL               readable, editable source. From here on, everything is deterministic
                    │  typed compiler
                    │  (for a clause it cannot interpret, the LLM proposes a completion and the user approves it)
                    ▼
  Score (JSON)      the intermediate representation stored in the DB
                    │  renderer
                    ▼
  SVG
```

**The LLM takes part only up to writing the DDL.** From DDL on, everything is deterministic: the same Score, the same seed, and the same drawing conditions give the same SVG. A different seed gives an SVG whose line tremor and placement differ a little.

**There are two modes.** The default is direct (shown in the UI as "In words"). The LLM reads the background of the sentence, by default also chooses composition and colors, writes the DDL including numbers for position and size, and revises it once after seeing the rendered result. The result is a more figurative picture. In structured mode ("With a plan"), the sentence is taken more mechanically: the LLM returns JSON built only from vocabulary enums, and the DDL is generated from it mechanically. The result leans toward the abstract.

The interpreting model can be chosen (OpenAI, Anthropic, Gemini, or a local LLM). No model is bundled with the app: cloud models are called through an API, and local models (Ollama, MLX, or downloaded LiteRT-LM on Android) run locally. Sign in with ChatGPT (painting with your own ChatGPT plan's allowance) can also be used. A different model changes the output a great deal.

The compiler, the Score, the renderer, and the state machine of the drawing pipeline live in a **shared Rust core**. The server (Python), Android (Kotlin), and macOS (Swift) all call the same core, so the same DDL gives the same result everywhere.

→ The real Score and the detail of each layer are in [How it works](docs/guide/how-it-works.md); the implementation boundaries are in the [architecture documents](docs/architecture/README.md).

---

## DDL

```
place one black technical pen flat square width 0.96, height 0.96 rotated 0 degrees at horizontal 0.5, vertical 0.5.
place one white technical pen flat square width 0.88614, height 0.88614 rotated 5 degrees at horizontal 0.5, vertical 0.5.
place one black technical pen flat square width 0.817963, height 0.817963 rotated 10 degrees at horizontal 0.5, vertical 0.5.
```

(Three consecutive sentences from the DDL the model wrote for the squares above, as written.)

Design principles:

1. **Readable by people** — placed between natural language and programming languages
2. **Only words that can be checked by looking** — no words of judgment or feeling
3. **Independent of resolution** — position and size are fractions of the canvas, never pixels. The aspect ratio the work was made for can be declared with "Aspect ratio 1:1.", and the work can still be drawn on a canvas of another ratio
4. **The output is a still image**
5. **Randomness is part of the specification** — the LLM's interpretation and the renderer's seed-driven sway are both allowed
6. **Free text is never run directly** — it is first turned into DDL and checked by a typed compiler
7. **The renderer keeps no backward compatibility** — see "Renderer versions" below

### One line at a time

DDL is drawn from the top line down. The animation below starts from the finished picture, goes back to the bare ground, and shows the picture after each added line of DDL: the DDL on the left, the picture on the right, with the line just drawn in bold.

```
元日の朝、黒い漆の重箱を真上からのぞく。中は三つずつ三段に仕切られて、九つの部屋。まるく艶やかな黒豆、淡い黄の数の子、桃色と白を市松に並べた蒲鉾、金色の栗。まんなかの部屋には、梅の花のかたちに抜いた真っ赤な人参が、ひとつだけ大きく。それから、深い緑の昆布巻き、穴のあいた白い蓮根、渦を巻いた卵色の伊達巻、菊の花に切った白い蕪。どの部屋も、ふちまでぎっしり詰まっている。
```

(A sentence in Japanese: "On New Year's morning, looking straight down into a black lacquer box of New Year's dishes. It is divided three by three into nine rooms. Round, glossy black beans, pale yellow herring roe, pink and white fish cake set in a checkerboard, golden chestnuts. In the middle room, just one large, bright red carrot cut in the shape of a plum blossom. Then deep green kelp rolls, white lotus root with holes, egg-colored rolled omelet in a swirl, and white turnip cut like a chrysanthemum. Every room is packed to the edges." Translation for this README.)

<!-- Work fe1b3385-8d50-43b7-ad33-b3c5f94e09f6 (parent 12bc2dbd, Build 1849, render engine 134). The saved parent was drawn again as a child with `inku-cli replay 12bc2dbd --save-child`, then exported with `inku-cli export-animation fe1b3385 --hold 0.5 --height 480` (line animation with the DDL shown, GIF, 912×480, 66 frames, 0.5 s each for a 33 s loop, restarting from the beginning, 2.21 MiB). Under I-030 the first frame is the finished picture -->
<p align="center">
  <img src="docs/assets/readme/jubako-lines.gif" width="720" alt="DDL on the left and a box of New Year's dishes on the right. After the finished picture, it goes back to a black ground, and every half second a line of the DDL turns bold as the picture grows. A thin white frame and nine gray rooms appear, then the rooms fill with black beans, herring roe, fish cake, chestnuts, kelp rolls, lotus root, rolled omelet, and turnip, which becomes a chrysanthemum as narrow ellipses are laid on one by one. The red carrot in the center, the dividers, and the lacquer rim come last, and the finished picture returns. The DDL column scrolls to follow the bold line">
</p>
<p align="center"><sub>Model GPT-6.3 Astra · color catalog Ink &amp; Porcelain · seed 4025991377808137</sub></p>

The last picture is the black box seen from directly above, three rooms by three. The top row holds black beans, herring roe, and checkered fish cake; the middle row chestnuts, the red plum-blossom carrot, and kelp rolls; the bottom row lotus root, rolled omelet, and the chrysanthemum-cut turnip. The label line 「まるく艶やかな黒豆」 ("round, glossy black beans") keeps the word for "glossy", but a label does not affect the drawing. The gloss on the beans is drawn by the 16 small white ellipses of the line named 「肩の光」 ("light on the shoulder").

The sentence is in Japanese, so the model wrote the DDL in Japanese.

<details>
<summary>The DDL of this picture (78 lines, Japanese)</summary>

```
画面比1:1。
背景を黒で埋める。

「黒い漆の重箱」
「箱の外縁」（横0.5、縦0.5）に、幅0.99、高さ0.99の白の製図ペンの空の細い四角を1個置く。

「三つずつ三段に仕切られて、九つの部屋」
「九室の底」（横0.02〜0.98、縦0.02〜0.98）に、幅0.31、高さ0.31の灰のガッシュの塗りの四角を9個敷き詰める。

「まるく艶やかな黒豆」
「左上の粒」（横0.02〜0.34、縦0.02〜0.34）に、直径0.079の黒のガッシュの濃い塗りの小さく揺れる円を16個敷き詰める。
「粒の肩」（横0.007〜0.327、縦0.004〜0.324）に、白・灰の順に段々に移して、幅0.025、高さ0.012の回転325度のガッシュの塗りの楕円を16個敷き詰める。
「肩の光」（横0.011〜0.331、縦0.001〜0.321）に、幅0.014、高さ0.006の回転330.0度の白のペンの塗りの楕円を16個敷き詰める。

「淡い黄の数の子」
「上の中央」（横0.5、縦0.18）に、幅0.314、高さ0.314の白のガッシュの塗りの四角を1個置く。
「淡い地」（横0.5、縦0.18）に、幅0.314、高さ0.314の黄の水彩の薄い塗りの四角を1個置く。
「密な粒」（横0.5、縦0.18）に、幅0.314、高さ0.314の黄のガッシュの薄い細かい密な点描の四角を1個置く。
「粒の照り」（横0.35〜0.65、縦0.03〜0.33）に、直径0.006の白のペンの点を58個散らす。

「桃色と白を市松に並べた蒲鉾」
「右上の地」（横0.82、縦0.18）に、幅0.32、高さ0.32の白のガッシュの塗りの四角を1個置く。
「右上の市松」（横0.66〜0.98、縦0.02〜0.34）に、幅0.064、高さ0.064の赤の水彩の薄い塗りの四角と幅0.064、高さ0.064の白のガッシュの塗りの四角を交互に25個敷き詰める。

「金色の栗」
「左の中段」（横0.18、縦0.5）に、幅0.314、高さ0.314の橙のガッシュの塗りの四角を1個置く。
「金の丸み」（横0.02〜0.34、縦0.34〜0.66）に、直径0.111の黄のガッシュの塗りの小さく揺れる円を9個敷き詰める。
「金の肩」（横0.004〜0.324、縦0.321〜0.641）に、幅0.066、高さ0.044の回転325.0度の白の水彩の薄い刷きの楕円を9個敷き詰める。
「金の下縁」（横0.02〜0.34、縦0.371〜0.691）に、幅0.061、高さ0.018の橙の鉛筆の細かい密な粒の楕円を9個敷き詰める。

「深い緑の昆布巻き」
「右の中段」（横0.82、縦0.5）に、幅0.316、高さ0.316の黒のガッシュの塗りの四角を1個置く。
「緑の巻き口」（横0.66〜0.98、縦0.34〜0.66）に、直径0.08の緑のガッシュの塗りの小さく揺れる円を16個敷き詰める。
「巻きの内側」（横0.66〜0.98、縦0.34〜0.66）に、直径0.062の黒の水彩の濃い塗りの円を16個敷き詰める。
「巻きの層」（横0.664〜0.984、縦0.34〜0.66）に、直径0.044の緑のペンの空の太い円を16個敷き詰める。
「緑の芯」（横0.66〜0.98、縦0.34〜0.66）に、直径0.019の黒のガッシュの塗りの円を16個敷き詰める。

「穴のあいた白い蓮根」
「左下の切り口」（横0.02〜0.34、縦0.66〜0.98）に、直径0.164の白のガッシュの塗りの小さく揺れる円を4個敷き詰める。
「左奥の穴」（横0.1、縦0.69から横0.135、縦0.705から横0.15、縦0.74から横0.135、縦0.775から横0.1、縦0.79から横0.065、縦0.775から横0.05、縦0.74から横0.065、縦0.705から横0.1、縦0.69まで）に、直径0.027の灰のガッシュの塗りの円を8個並べる。
「右奥の穴」（横0.26、縦0.69から横0.295、縦0.705から横0.31、縦0.74から横0.295、縦0.775から横0.26、縦0.79から横0.225、縦0.775から横0.21、縦0.74から横0.225、縦0.705から横0.26、縦0.69まで）に、直径0.027の灰のガッシュの塗りの円を8個並べる。
「左手前の穴」（横0.1、縦0.85から横0.135、縦0.865から横0.15、縦0.9から横0.135、縦0.935から横0.1、縦0.95から横0.065、縦0.935から横0.05、縦0.9から横0.065、縦0.865から横0.1、縦0.85まで）に、直径0.027の灰のガッシュの塗りの円を8個並べる。
「右手前の穴」（横0.26、縦0.85から横0.295、縦0.865から横0.31、縦0.9から横0.295、縦0.935から横0.26、縦0.95から横0.225、縦0.935から横0.21、縦0.9から横0.225、縦0.865から横0.26、縦0.85まで）に、直径0.027の灰のガッシュの塗りの円を8個並べる。
「切り口の芯」（横0.02〜0.34、縦0.66〜0.98）に、直径0.015の灰のペンの塗りの円を4個敷き詰める。

「渦を巻いた卵色の伊達巻」
「下の中央」（横0.5、縦0.82）に、幅0.314、高さ0.314の橙のガッシュの塗りの四角を1個置く。
「卵の外巻き」（横0.34〜0.66、縦0.66〜0.98）に、直径0.155の黄のガッシュの塗りの小さく揺れる円を4個敷き詰める。
「焼き色の輪」（横0.34〜0.66、縦0.66〜0.98）に、直径0.12の橙のガッシュの塗りの円を4個敷き詰める。
「卵の折り返し」（横0.353〜0.673、縦0.66〜0.98）に、直径0.103の黄のガッシュの塗りの円を4個敷き詰める。
「内巻きの影」（横0.35〜0.67、縦0.651〜0.971）に、直径0.072の橙のガッシュの塗りの円を4個敷き詰める。
「内巻きの折り返し」（横0.335〜0.655、縦0.653〜0.973）に、直径0.058の黄のガッシュの塗りの円を4個敷き詰める。
「渦の芯」（横0.338〜0.658、縦0.661〜0.981）に、直径0.029の橙のガッシュの塗りの円を4個敷き詰める。

「菊の花に切った白い蕪」
「右下の丸み」（横0.82、縦0.82）に、直径0.315の白の水彩の塗りの円を1個置く。
「菊の横」（横0.82、縦0.82）に、幅0.314、高さ0.033の白のガッシュの塗りの楕円を1個置く。
「菊の右下」（横0.82、縦0.82）に、幅0.318、高さ0.034の回転15.0度の白のガッシュの塗りの楕円を1個置く。
「菊の右下」（横0.82、縦0.82）に、幅0.339、高さ0.035の回転30.0度の白のガッシュの塗りの楕円を1個置く。
「菊の対角」（横0.82、縦0.82）に、幅0.378、高さ0.036の回転45.0度の白のガッシュの塗りの楕円を1個置く。
「菊の下」（横0.82、縦0.82）に、幅0.339、高さ0.035の回転60.0度の白のガッシュの塗りの楕円を1個置く。
「菊の下」（横0.82、縦0.82）に、幅0.318、高さ0.034の回転75.0度の白のガッシュの塗りの楕円を1個置く。
「菊の縦」（横0.82、縦0.82）に、幅0.314、高さ0.033の回転90.0度の白のガッシュの塗りの楕円を1個置く。
「菊の左下」（横0.82、縦0.82）に、幅0.318、高さ0.034の回転105.0度の白のガッシュの塗りの楕円を1個置く。
「菊の左下」（横0.82、縦0.82）に、幅0.339、高さ0.035の回転120.0度の白のガッシュの塗りの楕円を1個置く。
「菊の対角」（横0.82、縦0.82）に、幅0.378、高さ0.036の回転135.0度の白のガッシュの塗りの楕円を1個置く。
「菊の左」（横0.82、縦0.82）に、幅0.339、高さ0.035の回転150.0度の白のガッシュの塗りの楕円を1個置く。
「菊の左」（横0.82、縦0.82）に、幅0.318、高さ0.034の回転165.0度の白のガッシュの塗りの楕円を1個置く。
「菊の芯」（横0.82、縦0.82）に、直径0.087の灰の鉛筆の薄い細かい疎な点描の円を1個置く。

「梅の花のかたちに抜いた真っ赤な人参が、ひとつだけ大きく」
「中央の黒い底」（横0.5、縦0.5）に、幅0.316、高さ0.316の黒のガッシュの塗りの四角を1個置く。
「梅の上弁」（横0.5、縦0.418）に、直径0.144の赤のガッシュの濃い塗りの小さく揺れる円を1個置く。
「梅の左弁」（横0.418、縦0.478）に、直径0.144の赤のガッシュの濃い塗りの小さく揺れる円を1個置く。
「梅の右弁」（横0.582、縦0.478）に、直径0.144の赤のガッシュの濃い塗りの小さく揺れる円を1個置く。
「梅の左下弁」（横0.446、縦0.582）に、直径0.144の赤のガッシュの濃い塗りの小さく揺れる円を1個置く。
「梅の右下弁」（横0.554、縦0.582）に、直径0.144の赤のガッシュの濃い塗りの小さく揺れる円を1個置く。
「梅の切り芯」（横0.5、縦0.505）に、直径0.112の赤のガッシュの濃い塗りの円を1個置く。

「三つずつ三段に仕切られて、九つの部屋」
「左の仕切り」（横0.34、縦0.5）に、幅0.012、高さ0.96の黒のガッシュの塗りの四角を1個置く。
「右の仕切り」（横0.66、縦0.5）に、幅0.012、高さ0.96の黒のガッシュの塗りの四角を1個置く。
「上の仕切り」（横0.5、縦0.34）に、幅0.96、高さ0.012の黒のガッシュの塗りの四角を1個置く。
「下の仕切り」（横0.5、縦0.66）に、幅0.96、高さ0.012の黒のガッシュの塗りの四角を1個置く。

「黒い漆の重箱」
「漆の左縁」（横0.014、縦0.5）に、幅0.015、高さ0.986の黒の製図ペンの塗りの四角を1個置く。
「漆の右縁」（横0.986、縦0.5）に、幅0.015、高さ0.986の黒の製図ペンの塗りの四角を1個置く。
「漆の上縁」（横0.5、縦0.014）に、幅0.986、高さ0.015の黒の製図ペンの塗りの四角を1個置く。
「漆の下縁」（横0.5、縦0.986）に、幅0.986、高さ0.015の黒の製図ペンの塗りの四角を1個置く。
「漆の内縁」（横0.5、縦0.5）に、幅0.957、高さ0.957の黒の製図ペンの空のごく太い四角を1個置く。
```

</details>

### Change the tool

Change one tool word in the DDL, and the same shapes are drawn another way. The animation below takes the DDL written for the sentence in [the example above](#example-sentence--ddl--svg), which names the technical pen in 21 places, and sets all of them to the same single tool, one tool per frame. Apart from the tool, it is the DDL of the example above, and the LLM is not called.

<!-- Work dec98d55 and its children 04384a08, 458663a1, 05141311, ade8cad6, 4b323702, drawn with `inku-cli refine perform dec98d55 --kind tool --all-tools TOOL --save-history` and exported with `inku-cli export-animation dec98d55 04384a08 458663a1 05141311 ade8cad6 4b323702 --pattern cut --hold 0.8 --height 480` (Build 1849, render engine 134, GIF, 480×480, 6 frames, cut, 0.8 s each, endless loop, 0.43 MiB. I-030) -->
<p align="center">
  <img src="docs/assets/readme/squares-touches.en.gif" width="420" alt="The same nested, turning squares with a red square at the center change their tool every 0.8 seconds. The original, in flat black and white. Fine crossing lines that turn it into shades of gray. A sandy grain that also speckles the red. Wavy, bleeding grays with a pale red center. Coarse pixel edges with navy and plum stripes. Broad white, gray, black, and red strokes of a knife">
</p>
<p align="center"><sub>Frames in order: the original (technical pen) → etching → silverpoint → watercolor → digital → painting knife</sub></p>
<p align="center"><sub>Model Claude Opus 5.6 · color catalog Ink &amp; Porcelain · seed 3824429879782648</sub></p>

### Vocabulary

The vocabulary dictionary (called **Saijiki** in the apps) holds a carefully chosen set of words. In the apps, choosing a word shows a sample drawing and what the word does, so you can write without memorizing the vocabulary.

<details>
<summary>The vocabulary (v4, 16 categories and relations)</summary>

| Category | Words |
|---|---|
| forms | circle, ellipse, triangle, square, line, arc, free line, point, cloudform, polygon, semicircle, crescent |
| angles | horizontal, vertical, diagonal, rising, falling, left-rising, left-falling, rotated |
| touches | silverpoint, pencil, pen, chalk, oil pastel, gouache, watercolor, oil paint, painting knife, etching, digital, technical pen |
| continuity | solid, dashed, dotted |
| surfaces | empty, flat, sweep, brushmarks, grain, stipple, hatch, crosshatch, mezzotint |
| handling | dense, moderate, faint, bleeding |
| fineness | fine-grained, coarse-grained, packed, sparse, underpainted |
| widths | very thin, thin, thick, very thick |
| sizes | very small, small, normal-sized, large, very large |
| grounds | paper, washi, ink wash ground, charcoal ground, canvas, drawing paper, mezzotint |
| colors | white, black, blue, red, green, gray, yellow, orange, purple |
| movements | narrowly, broadly, loosely, tightly, swaying, undulating |
| places | top, bottom, center, left-edge, right-edge, top-edge, bottom-edge, corner |
| motions | place, line-up, draw, scatter, fill, tile |
| order | alternating, in order |
| proportions | tall, wide, full-width, half-width |
| relations | along, not touching, cutting, between, touching, connected, resting on, inside, overlaps, crossing, mirrored |

Color names are drawn with the colors of the chosen color catalog. Plugin words (such as `{stars}`) are macros: they only expand into combinations of core words; they do not change the core vocabulary. → [PLUGIN.md](PLUGIN.md)

</details>

---

## Editing and derivation history

<table><tr><td><img src="docs/assets/ui/describe-and-paint-dark.en.png" width="900" alt="On the left, the Description box with the DDL below it, each word colored by its kind. On the right, a large canvas shows a work of white lines crossing a blue ground, and a row of history thumbnails runs along the bottom"></td></tr></table>

The first output is a starting point. Edit the DDL, change the color catalog, redraw the placement. Choose one candidate, and it becomes the parent of the next edit. Parent and child are saved as a **derivation tree**.

| Operation | What changes | What stays | LLM |
|---|---|---|---|
| Edit the DDL | The edited lines | Everything else | Not called (called only to propose a completion for a clause that cannot be interpreted) |
| Change the color catalog | Color assignment | DDL, placement, sway | Not called |
| Redraw the placement | Tilt angles, corner positions | DDL, tools, colors, counts | Not called |

Every operation runs only when the user asks for it. → [Editing and derivation in detail](docs/guide/revision.md)

---

## Renderer versions

The renderer keeps no past versions. An old Score can be drawn by the latest renderer, but the result differs from the original. There are no branches for backward compatibility.

Instead, the SVG that was output is saved as it is, so the original output can always be seen. Rendering again saves a new version made by the latest renderer. → [Render engine history](docs/spec/render-engine-history.md)

---

## Getting started

The easiest way to start is the macOS app with your own ChatGPT plan (or an API key). See [SETUP.md](SETUP.md) for the complete setup guide, including macOS installation, API key configuration, and cost notes.

| How to use it | Steps |
|---|---|
| **A step-by-step guide to the screens** (Web: from installation to the first work, refining and the share card) | [Help](https://oikawas.github.io/inku-lang/help/) |
| **macOS app** (no server, Universal, macOS 15 or later) | [SETUP.md (macOS app)](SETUP.md#installing-the-macos-app) / [apple/README.md](apple/README.md) |
| **On your own PC (Mac / Windows WSL 2) with your ChatGPT plan** (single user) | [Start with Docker Desktop](docs/guide/docker-desktop.md) |
| **Run the Docker image on a server** (API keys, multiple users) | [`deploy/README.md`](deploy/README.md) |
| **Android app** (no server, Android 15 or later, arm64) | [Installing the APK](docs/guide/android-apk.md) |
| **API setup, local LLMs, and running from source** | [SETUP.md](SETUP.md) |

There is no native Windows app for now. On Windows, run the Docker container (WSL 2) and use the web UI (Sign in with ChatGPT on Windows is untested).

To run it with Docker Desktop, start like this:

```sh
git clone https://github.com/oikawas/inku-lang.git && cd inku-lang
printf 'INKU_CHATGPT_PLAN_ENABLED=1\nINKU_CHATGPT_SELF_HOSTED=1\n' > .env
docker compose up -d --build   # → http://localhost:5173
```

After it starts, bring your ChatGPT sign-in into the container and choose a model ([steps](docs/guide/docker-desktop.md)).

---

## Status

| | Status |
|---|---|
| **Web** (SvelteKit + FastAPI) | The main line of development is this server version. Almost every feature is available, including multi-user use. No camera |
| **CLI** (`inku-cli`) | A CLI that can do everything the GUI can, through the public API only. Meant for use by AI agents |
| **Android** | Distributed ([`android/VERSION`](android/VERSION)). Calls the shared core on the device. Camera input |
| **macOS** | Distributed ([`apple/VERSION`](apple/VERSION)). Calls the shared core on the Mac. Shipped as a signed and notarized `.dmg` |
| **Shared core** (Rust) | Implements the compiler, the Score, the renderer, and the state machine of the drawing pipeline |

DDL supports English and Japanese, and the author maintains both. The Score JSON does not depend on language, but DDL needs tuning for each language, and there is no mechanism yet for adding other languages. Contributions in other languages are welcome.

---

## Looking ahead

Sol LeWitt's instructions used rich language to describe positions and relationships, even when the lines and shapes were simple. Certified draftspeople put the instructions onto the wall, and the same instructions gave rise to different wall drawings.

inku aims for that degree of freedom. Tools and colors would keep their limited vocabulary, while positions could be described freely in words. The LLM would read those words and turn them into numbers for placement. The engine would read the numbers and draw. The next goal is for all three to coexist in DDL: the person's words, the LLM's numbers, and the compiler's picture. Reading the placement instructions again could yield a different picture, with variations like those between draftspeople. Different LLMs already give the DDL a character of its own. You could adjust the coordinates by hand on the picture and record in words why you moved them.

The current version already maps a limited vocabulary to numerical ranges, as in "at the lower right (horizontal 0.67–1, vertical 0.67–1)." The plan is to extend that mechanism.

---

## Background

The first idea of DDL came on April 2, 2026, at the exhibition "Sol LeWitt: Open Structure" at the Museum of Contemporary Art Tokyo. LeWitt's wall drawings are painted on the wall by craftspeople, following instructions the artist wrote. The starting point was the question: could a computer take the craftsperson's part?

| Source of the idea | What inku took from it |
|---|---|
| **Sol LeWitt's instructions** | The written description itself is the work. The one who describes and the hand that draws are separate |
| **Bonsai** | A narrower vocabulary leads to better expression |
| **Tanka** | A short sentence that holds many meanings is the expected input |

---

## Documentation

- [PROJECT_CONTEXT.md](PROJECT_CONTEXT.md) — start here, for developers and AI
- [SPEC.md](SPEC.md) — the public English specification (the canonical specification is [SPEC.ja.md](SPEC.ja.md) in Japanese)
- [How it works](docs/guide/how-it-works.md) · [Editing and derivation](docs/guide/revision.md) · [Gallery](docs/guide/gallery.md)
- [Architecture documents](docs/architecture/README.md) · [PLUGIN.md](PLUGIN.md) · [SETUP.md](SETUP.md)
- [CHANGELOG.md](CHANGELOG.md)

## License

MIT. See [LICENSE](LICENSE).

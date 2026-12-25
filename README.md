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

<!-- Key visual: the saved SVG of work c0e3251b-5f94-4cec-b752-bef70e99408d (parent 74dbedfe, Build 1385, render engine 96), rasterized by the core's svg_to_png to a 1000×1000 PNG (I-030: large pictures in the body are still PNGs) -->
<p align="center">
  <img src="docs/assets/readme/key-visual.png" width="560" alt="On a deep blue ground, four long clouds with thin outlines float in the upper half, each with an ocher streak running through it, and thin white wavy lines flow across between them. Below center stands a figure facing forward, with black hair, wide white sleeves spread to the sides, a red sash, and a purple skirt">
</p>

<p align="center"><sub>
Input: 天つ風　雲の通ひ路　吹き閉ぢよ　をとめの姿　しばしとどめむ[古今和歌集・僧正遍昭・平安時代前期 9世紀]<br>
(A 9th-century waka by Archbishop Henjō, compiled in the Kokin Wakashū in 905: "Winds of heaven, blow shut the paths through the clouds, and keep the maidens' forms here a little longer." Translation for this README.)<br>
Model GPT-6.1 Sol · color catalog Ink &amp; Season · seed 8569402127366273
</sub></p>

---

## Example: sentence → DDL → SVG

The input is an ordinary sentence.

```
After the summer rain, a lone red umbrella lay open upon the glistening cobblestones.
```

The LLM reads it and writes DDL.

```
Aspect ratio 1:1.
fill the background with black.

"glistening cobblestones"
Tile 100 watercolor flat ellipses width 0.094, height 0.09 in the range horizontal 0.015 to 0.985, vertical 0.015 to 0.985, shifting through white and gray in order.

"Water leaves a sheen across the paving beneath and around the umbrella."
scatter 58 white pencil thin lines length 0.026 in the range horizontal 0.04 to 0.96, vertical 0.04 to 0.96.
scatter 25 white watercolor faint flat ellipses width 0.045, height 0.009 in the range horizontal 0.06 to 0.94, vertical 0.08 to 0.94.

"a lone red umbrella lay open"
draw one white thick line from horizontal 0.638034, vertical 0.638034 to horizontal 0.758034, vertical 0.718034.
place one red gouache flat ellipse width 0.32, height 0.24 at horizontal 0.618034, vertical 0.618034.
draw one white pencil thin line from horizontal 0.598034, vertical 0.578034 to horizontal 0.458034, vertical 0.618034.
draw one white pencil thin line from horizontal 0.598034, vertical 0.578034 to horizontal 0.618034, vertical 0.498034.
draw one white pencil thin line from horizontal 0.598034, vertical 0.578034 to horizontal 0.778034, vertical 0.618034.
draw one white pencil thin line from horizontal 0.598034, vertical 0.578034 to horizontal 0.618034, vertical 0.738034.
draw one white pencil thin line from horizontal 0.598034, vertical 0.578034 to horizontal 0.731034, vertical 0.702034.
place one red gouache flat circle diameter 0.018 at horizontal 0.598034, vertical 0.578034.
```

The compiler turns the DDL into a JSON intermediate representation (the Score), and the renderer outputs the SVG.

<!-- The saved SVG of work 86a9a876-1eed-4a71-8955-0c021ed54ae5 (parent 07964592, Build 1385, render engine 96), rasterized to a 1000×1000 PNG -->
<p align="center">
  <img src="docs/assets/readme/umbrella.en.png" width="420" alt="On a dark slate ground, a hundred gray watercolor discs with soft, uneven edges are tiled ten by ten like cobblestones, with faint white flecks and thin pale ellipses scattered over them. Right of center lies a large red ellipse, the open umbrella, with thin white ribs running out from a small red hub and a short white handle at its lower right">
</p>
<p align="center"><sub>Model GPT-6.1 Sol · color catalog Weathered Heritage · seed 3886759235775369</sub></p>

DDL is written in English or Japanese sentences that you can edit directly to draw the work again.

The DDL that LLMs write today tends to be full of numbers, such as "horizontal 0.381966, vertical 0.618034" in the example above. A limited vocabulary such as "draw on the right" or "draw on the left" makes it hard to specify a composition.

inku draws on principles of painting such as the golden ratio to determine how to draw and place lines. The result is a set of numerical positions that are hard to adjust by hand today. [Looking ahead](#looking-ahead) describes how inku aims to address this.

A quoted line such as `"glistening cobblestones"` labels a group of shapes without affecting the drawing. The compiler treats it as a block and ignores the label's contents.

### Change the model

The same sentence, read by a different model, gives a different reading and a different picture. The choice of model is one more variable of expression. Even the same model reads differently each time, so here, too, there is sway.

<!-- Work 86a9a876 (GPT-6.1 Sol) and its children 009ea32d, 66dc1105, 3de5c74d, dfeddfa2, drawn with "Change the model" in the work edit menu, exported with the web's "Transition animation" (GIF, 480×480, cut, 1.0 s each, endless loop, 0.17 MiB. I-030) -->
<p align="center">
  <img src="docs/assets/readme/umbrella-models.en.gif" width="420" alt="Pictures of the same red umbrella sentence, drawn by five models, change every second. Gray watercolor discs tiled like cobblestones on a dark slate ground, under a red ellipse. Rows of gray ovals and thin blue vertical lines on a pale gray ground, with a large red circle left of center. A red circle with dark specks on a blue-gray ground ruled by a thin blue grid. A red circle at lower left on blue-gray, with pale ellipses at upper right and a chain of thin circles along the bottom. A red circle over a chain of black rings along the bottom, with a pale cloudy shape at upper right">
</p>
<p align="center"><sub>Frames in order: GPT-6.1 Sol → GPT-6.1 Terra → Gemini 3.8 Flash → Claude Sonnet 5.5 → Claude Opus 5.5</sub></p>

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

- **Position and size in coordinates** — as in "at horizontal 0.6, vertical 0.4, width 0.1, height 0.3", position and size are given as fractions of the canvas. The red umbrella above is written this way
- **Motif words you can add** — plugins add words to the vocabulary. Scene words, for a stream, the sea, rain, or young leaves, draw their defined picture as it is. Object words, such as one for stars, can be placed like shapes, with position, count, size, and tilt. A plugin word is called by its name in braces, as in `{stars}.` A plugin holds word definitions (macros) that expand into the form of ordinary DDL
- **Composition** — the LLM can also choose a composition from general principles of painting, design, and music, decide the position and size of the motifs, and then write the DDL
- **Starting from an image** — a model with Vision looks at a photo or a picture and writes DDL. It is an easy way to see what DDL can express. The result remains as editable DDL

<table><tr><td><img src="docs/plugins/water.svg" width="420" alt="A plugin sample drawing a pale indigo sea up to the horizon, with ripples spreading on the water, on a washi ground"></td></tr></table>

This is the output of the plugin sample "water" (after the sea and the ripples of Japanese painting, drawn from `{sea}.` and `3 {ripples}.`). → [Plugin examples](docs/plugins/README.md)

Words of judgment or feeling, such as "beautifully" or "sadly", are not in the vocabulary. DDL can say only what can be checked by looking: shape, tool, position, motion, and relation. This is a design decision, to keep the LLM's nondeterminism out of DDL. What to express is up to the writer.

---

## Who it is for

- **Illustration and design** — draft vector illustrations from a sentence and refine them into a finished work by editing the DDL. Export the SVG and edit it in other applications
- **Generative art and creative coding** — for generative works written in sentences instead of code. Seed-driven sway, a brush engine that draws 11 tools (pencil, watercolor, oil paint, etching, and more), 7 paper and canvas grounds, and 13 color catalogs to work with, and batches for many trial drawings at once
- **Language implementation and compilers** — built as a natural-language DSL that can be written in English or Japanese. It implements a typed semantic representation that keeps source positions, and error recovery that does not guess at a clause it cannot read but drops only that clause, with a diagnostic. → [SPEC.md](SPEC.md)
- **LLM applications and agent development** — a design that alternates nondeterministic LLM steps with deterministic programs. Structured output under a JSON Schema keeps the LLM's output inside the vocabulary. A CLI that can drive every API. → [Architecture](docs/architecture/README.md)
- **Poets and readers of poetry** — give a poem as it is, and see its world as a picture. Combined with an LLM, one sentence can draw out many different images. The key visual and the "One line at a time" example on this page start from classical Japanese waka and tanka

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
"a lone red umbrella lay open"
draw one white thick line from horizontal 0.638034, vertical 0.638034 to horizontal 0.758034, vertical 0.718034.
place one red gouache flat ellipse width 0.32, height 0.24 at horizontal 0.618034, vertical 0.618034.
```

(The start of one group in the DDL the model wrote for the red umbrella above, as written.)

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
清水へ　祇園をよぎる　桜月夜　こよひ逢ふ人　みなうつくしき[みだれ髪・与謝野晶子・明治34年 1901年]
```

(A tanka by Yosano Akiko, from *Midaregami*, 1901: "To Kiyomizu, crossing Gion on a night of cherry blossoms under the moon — everyone I meet tonight is beautiful." Translation for this README.)

<!-- Work ddb757dd-e40c-4245-9931-4b294172a416 (parent 55f5278a, Build 1385, render engine 96), exported with the web's "Line animation" on 5173 (v2.15.310 / Build 1386; manual §15.3. "Show DDL" on, GIF, 912×480, 18 frames, "Line interval" 1.0 s for an 18 s loop, an exception to I-030's 3 to 5 s chosen by the author, repeat "Restart", 0.53 MiB). Under I-030 the first frame is the finished picture -->
<p align="center">
  <img src="docs/assets/readme/tanka-lines.gif" width="720" alt="DDL on the left and a picture on a navy ground on the right. After the finished picture, it goes back to the bare ground, and every second one line of the DDL turns bold as its shapes are added to the picture: thin white lines drawn across and on a slant, clusters of small circles scattered, and four white circles placed, until the finished picture returns. The DDL column scrolls to keep the bold line near the middle">
</p>
<p align="center"><sub>Model GPT-6.1 Sol · color catalog Lantern &amp; Dew · seed 754190306630586</sub></p>

In the last picture, a thin white line crosses the navy ground from lower left to upper right, and another runs across it. Four white circles of different sizes sit along the lines, and clusters of small circles gather around the horizontal line. No line of the DDL corresponds to "everyone … is beautiful": DDL has no words of judgment.

The poem is in Japanese, so the model wrote the DDL in Japanese.

<details>
<summary>The DDL of this picture (18 lines, Japanese)</summary>

```
画面比1:1。
背景を青で埋める。
画面の横0.118、縦0.882から横0.882、縦0.118まで、白のガッシュの細い線を1本引く。
画面の横0.06、縦0.37から横0.94、縦0.296666まで、白のガッシュの細かく揺れる線を1本引く。
画面の横0.12、縦0.365から横0.25、縦0.26まで、白のガッシュの細かく揺れる細い線を1本引く。
画面の横0.56、縦0.328333から横0.83、縦0.406666まで、白のガッシュの細かく揺れる細い線を1本引く。
画面の横0.05〜0.23、縦0.26〜0.406666の範囲に、中心から外へ薄れさせて、半径0.009の白のガッシュの塗りの円を18個散らす。
画面の横0.44〜0.95、縦0.26〜0.406666の範囲に、中心から外へ薄れさせて、半径0.009の白のガッシュの塗りの円を38個散らす。
画面の横0.333333、縦0.333333の位置に、直径0.095の白のガッシュの細かく揺れる塗りの円を1個置く。
画面の横0.686371、縦0.313629の位置に、幅0.0573、高さ0.061884の白のガッシュの細かく揺れる塗りの楕円を1個置く。
画面の横0.703561、縦0.296439の位置に、直径0.022156の白のガッシュの細かく揺れる薄い塗りの円を1個置く。
画面の横0.703561、縦0.298561の位置に、弦長0.008、矢高0.002の白のガッシュの細い弧を1本引く。
画面の横0.464128、縦0.535872の位置に、幅0.092709、高さ0.100126の白のガッシュの細かく揺れる塗りの楕円を1個置く。
画面の横0.491941、縦0.508059の位置に、直径0.035848の白のガッシュの細かく揺れる薄い塗りの円を1個置く。
画面の横0.491941、縦0.511492の位置に、弦長0.012943、矢高0.003236の白のガッシュの細い弧を1本引く。
画面の横0.2405、縦0.7595の位置に、幅0.15、高さ0.162の白のガッシュの細かく揺れる塗りの楕円を1個置く。
画面の横0.2855、縦0.7145の位置に、直径0.058の白のガッシュの細かく揺れる薄い塗りの円を1個置く。
画面の横0.2855、縦0.720056の位置に、弦長0.020942、矢高0.005236の白のガッシュの細い弧を1本引く。
```

</details>

### Change the tool

Change one tool word in the DDL, and the same shapes are drawn another way. In the animation below, every drawing sentence of the DDL is set to the same single tool, one tool per frame. Apart from the tool, the DDL is the same, and the LLM is not called.

```
On the night of the blackout, candles flickered to life in the apartment windows, one by one, until an uneven grid of light emerged from the darkness.
```

<!-- Work 763e2b5a and its children e5abfbb4 (etching), 506cc532 (silverpoint), ff141585, 2bf6d565, a8715026, drawn with "Change the touches" (Same tool for every sentence) in the work edit menu, exported with the web's "Transition animation" (GIF, 480×480, cut, 0.8 s each, endless loop. I-030). The web exported the works oldest first (silverpoint before etching); frames 2 and 3 were then swapped to match the Japanese version, with every frame's pixels unchanged (0.25 MiB). The DDL names a tool in only 13 of its 33 drawing sentences; "Same tool for every sentence" writes the tool word into the other 20 too -->
<p align="center">
  <img src="docs/assets/readme/candle-touches.en.gif" width="420" alt="The same picture of an apartment block, with candles lit in nine windows, changes its tool every 0.8 seconds. The original. A picture scored in fine slanting parallel lines. A picture in grainy, fine horizontal streaks. A picture with a gray wash spreading wide over the ground. Coarse-pixel windows on a bright pale blue and pink ground. A picture crossed by broad gray, white, and orange strokes of a knife">
</p>
<p align="center"><sub>Frames in order: the original (pen, watercolor) → etching → silverpoint → watercolor → digital → painting knife</sub></p>
<p align="center"><sub>Model GPT-6.1 Sol · color catalog Lantern &amp; Dew · seed 8069091770428325</sub></p>

In the original picture, a large gray square stands for the apartment block on a black ground, and gray window rectangles are lined up on it, five across and four down. Nine of the windows glow with an orange or yellow oval of light, each with a small candle and a flame inside.

<details>
<summary>The original DDL (43 lines)</summary>

```
Aspect ratio 1:1.
fill the background with black.

"the dark building"
place one gray faint flat square width 0.86, height 0.88 at horizontal 0.5, vertical 0.49.
place one gray faint flat square width 0.86, height 0.88 at horizontal 0.5, vertical 0.49.

"apartment windows"
line up five gray pen flat squares width 0.09, height 0.12 rotated 0.0 degrees from horizontal 0.22, vertical 0.25 to horizontal 0.78, vertical 0.25.
line up five gray pen flat squares width 0.09, height 0.12 rotated 0.0 degrees from horizontal 0.22, vertical 0.41 to horizontal 0.78, vertical 0.41.
line up five gray pen flat squares width 0.09, height 0.12 rotated 0.0 degrees from horizontal 0.22, vertical 0.57 to horizontal 0.78, vertical 0.57.
line up five gray pen flat squares width 0.09, height 0.12 rotated 0.0 degrees from horizontal 0.22, vertical 0.73 to horizontal 0.78, vertical 0.73.

"Small, broken patches of light"
place one orange faint watercolor ellipse width 0.066, height 0.086 at horizontal 0.22, vertical 0.25.
place one yellow faint watercolor ellipse width 0.05, height 0.074 at horizontal 0.64, vertical 0.25.
place one orange faint watercolor ellipse width 0.054, height 0.078 at horizontal 0.36, vertical 0.41.
place one yellow faint watercolor ellipse width 0.072, height 0.094 at horizontal 0.5, vertical 0.41.
place one orange faint watercolor ellipse width 0.045, height 0.064 at horizontal 0.78, vertical 0.41.
place one orange faint watercolor ellipse width 0.052, height 0.074 at horizontal 0.22, vertical 0.57.
place one yellow faint watercolor ellipse width 0.068, height 0.09 at horizontal 0.64, vertical 0.57.
place one orange faint watercolor ellipse width 0.06, height 0.08 at horizontal 0.5, vertical 0.73.
place one yellow faint watercolor ellipse width 0.046, height 0.07 at horizontal 0.78, vertical 0.73.

"candles flickered to life"
place one white flat square width 0.008, height 0.025 at horizontal 0.22, vertical 0.275.
draw one yellow thick swaying line from horizontal 0.22, vertical 0.26 to horizontal 0.223, vertical 0.239.
place one yellow flat square width 0.007, height 0.022 at horizontal 0.64, vertical 0.276.
draw one orange thick swaying line from horizontal 0.64, vertical 0.263 to horizontal 0.636, vertical 0.245.
place one white flat square width 0.008, height 0.024 at horizontal 0.36, vertical 0.435.
draw one yellow thick swaying line from horizontal 0.36, vertical 0.421 to horizontal 0.363, vertical 0.402.
place one white flat square width 0.009, height 0.028 at horizontal 0.5, vertical 0.435.
draw one yellow thick swaying line from horizontal 0.5, vertical 0.419 to horizontal 0.495, vertical 0.395.
place one yellow flat square width 0.006, height 0.02 at horizontal 0.78, vertical 0.437.
draw one orange thick swaying line from horizontal 0.78, vertical 0.425 to horizontal 0.783, vertical 0.411.
place one yellow flat square width 0.007, height 0.023 at horizontal 0.22, vertical 0.595.
draw one yellow thick swaying line from horizontal 0.22, vertical 0.581 to horizontal 0.216, vertical 0.563.
place one white flat square width 0.009, height 0.026 at horizontal 0.64, vertical 0.595.
draw one yellow thick swaying line from horizontal 0.64, vertical 0.58 to horizontal 0.645, vertical 0.557.
place one white flat square width 0.008, height 0.024 at horizontal 0.5, vertical 0.755.
draw one yellow thick swaying line from horizontal 0.5, vertical 0.741 to horizontal 0.496, vertical 0.721.
place one yellow flat square width 0.006, height 0.021 at horizontal 0.78, vertical 0.755.
draw one orange thick swaying line from horizontal 0.78, vertical 0.743 to horizontal 0.783, vertical 0.728.
```

</details>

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

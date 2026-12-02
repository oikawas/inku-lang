# How it works, in detail

This continues "Architecture" in [README.md](../../README.md). The score
itself, the vocabulary of each layer, the whole pipeline, surface and ground texture, and plugin
vocabulary are collected here.

## Vocabulary and layers

| Term | Layer / act |
|---|---|
| **Description** | The poem-like input the author writes. The top layer of the work (inku-specific; no LeWitt counterpart) |
| **Interpretation** | The act of reading the description into instructions or an underdrawing (LLM). In the default "In words" route, Writing and Review carry this out; in "With a plan", Fill the plan does |
| **Underdrawing** | The design of the picture that Fill the plan ("With a plan") returns: which shape, in which material and color, placed where and how, filled into fixed fields using only Saijiki words. It is transient; what the work keeps are the instructions and the score |
| **Instructions (Normalized DDL)** | The executable specification written directly by "In words" or printed deterministically from the underdrawing. Corresponds to LeWitt's instruction sheet. The author can also write and edit them by hand |
| **Score (JSON Score)** | The intermediate form the Typed Compiler writes out from the instructions. Stored deterministically |
| **Performance (SVG)** | The one-time result of playing the score |
| **Headnote** | The description raised beside the finished work — kotobagaki, the note set beside a poem |

## One work, followed through the layers

Take the early archived example ["the silver of the shoal"](../assets/gallery/armistice-morning-silver-shoal.png) to see what each layer holds. It was drawn on Build 667, when the LLM wrote the instructions directly and another LLM step built the score. Today the default "In words" route writes the instructions and compares them with the painted result, while the structured "With a plan" route prints instructions from an underdrawing; in either path, the Typed Compiler builds the score. What each layer holds is the same. The description was this sentence:

```
戦争が終わった朝、対岸の狙撃手と漁師は、同じ魚群の銀色を見ていた。
（On the morning the war ended, the sniper and the fisherman on opposite banks
 were watching the same silver of the shoal.）
```

Interpretation reads it into instructions (normalized DDL). Neither the sniper nor the fisherman nor the war survives — only shape, material, and motion.

```
背景を白で塗りつぶす。
画面下半分に灰色の細筆の横線を二十本並べる。
中央付近に白い小さな楕円を百二十個、波打つ軌跡に沿って散らす。
右端に黒い鉛筆の縦線を一本引く。
（Fill the background with white. Line up twenty gray fine-brush horizontal lines
 across the lower half. Scatter one hundred and twenty small white ellipses near
 the center, along an undulating path. Draw one black pencil vertical line at the
 right edge.）
```

Structuring writes those instructions down as a score (JSON Score). This is the excerpt actually stored at the time (Score 0.1.0) — the second of three instructions, the shoal itself, with `null` fields omitted.

```json
{
  "version": "0.1.0",
  "canvas": "square",
  "background": "white",
  "instructions": [
    {
      "primitive": "ellipse",
      "center": [0.5, 0.5],
      "size": [0.02, 0.01],
      "rotation": 18.0,
      "filled": false,
      "weight": "pencil",
      "color": "black",
      "variation": {
        "amplitude": "medium",
        "frequency": "slow",
        "quality": "wave",
        "dimensions": ["position_x", "position_y"]
      },
      "arrangement": {
        "count": 110,
        "layout": "scatter",
        "path": "wave",
        "color_cycle": ["black", "white"],
        "density": "high",
        "cluster_count": 7,
        "fade": "outward",
        "rhythm_spacing": "loose"
      },
      "surface": {
        "texture": "wash",
        "opacity": 0.6,
        "tone_steps": 3
      }
    }
  ]
}
```

"Shoal" landed in `count` and `cluster_count: 7`; "along an undulating path" landed in `path: wave`; "silver" landed in `color_cycle` and `surface.texture: wash`. The "opposite bank" became the single vertical line at the right edge. The renderer performs this score — slightly differently each time. Because the output is vector, it holds up framed on paper, stretched across a wall, or viewed on a phone. There is no physical size constraint. Today's scores (0.10 and later) do not write out the placement of each repeated element one by one; they keep a recipe that performs the same placement again.

## The pipeline as a whole

From description or image to SVG, the layers run in this order. Only the layers marked use an LLM; everything else is deterministic.

| Group | Layer | What it does | LLM |
|---|---|---|---|
| Optional pre-steps | Automatic color catalog selection | Chooses a color catalog that suits the description in two steps | ● |
| Optional pre-steps | Sketch from life | Adds notes on the breadth of the place and the light of the season and hour to the description, without rewriting it | ● |
| In words (default) | Composition & laws → Writing → Review (optional) → Colors | Writes visible DDL directly from the description, optionally compares with the rendered picture to revise once, and applies composition, laws, and colors | ● |
| With a plan | Fill the plan → Printing → Composition reading → Laws → Colors | Reads the description into an underdrawing JSON, deterministically prints visible DDL, then runs composition, laws, and colors | ● (Printing is deterministic) |
| From an image | Color catalog choice (optional) → DDL writing → Review | A Vision model writes DDL from the image and revises once after comparing with the rendered drawing | ● |
| Shared downstream (after CAS save) | Typed Compiler | Turns the instructions into verified meaning; plugin words expand into core vocabulary here | |
| Shared downstream (when needed) | Completion (formerly Stage 2) | Proposes a completion for a phrase that cannot be read through, and waits for the author's approval | ● |
| Shared downstream | Intermediate filter (formerly Stage 1.5) | Checks and settles the verified meaning as the input to scoring | |
| Shared downstream | Scoring (Plan, resource selection, materialization) | Checks resource limits and writes a compact JSON Score | |
| Shared downstream | Renderer performance | Draws the score as SVG (Render Engine 104) according to the seed, resolving sway, regions, and relations | |
| After save (optional) | Work title | Assigns a short title to the saved work (a failure never blocks saving) | ● |

A failed Sketch from life or color catalog selection never stops the drawing. Painting from instructions you write yourself starts at the CAS save and Typed Compiler. These decisions live in the shared Rust core, which the server, the Android app, and the Apple (macOS, iPad, and iPhone) apps all use. The path of each decision is in [description to SVG](../architecture/description-to-svg.md).

## Surface and ground texture

Scores may also carry surface and ground texture. The quality of a shape's surface (the Saijiki's "surfaces": flat, sweep, stipple, hatch, crosshatch, mezzotint, and more) goes into `instruction.surface`; a ground such as washi, charcoal ground, canvas, or mezzotint (the Saijiki's "grounds", 7 in total) goes into `canvas.ground`. In the instructions, a surface quality is written as a modifier of the shape, as in "a sweep circle," and a ground as a sentence of its own, such as "Washi." Those fields stay abstract. The renderer performs both surfaces and grounds as pure vector elements (clipped vector marks and stroke groups) without relying on SVG `<filter>` primitives. For export you can choose among four SVG profiles — `display`, `editable`, `compat`, and `live` (animated) — and you can also inspect works in the experimental 3D viewer.

## Plugin vocabulary

Outside the core, the bundled `Nature.leaves` package supplies **plugin words** such as young leaves. A plugin is a validated `inku.plugin-package.v2` file (JSON or zip), not code; instructions invoke its visible name in braces, for example `{young leaves}`. It cannot add shapes, Score fields, or executable code. A saved work keeps the definitions it used with its locks, so updating or removing a plugin does not change replay. A plugin word named in the description can be chosen in both "In words" and "With a plan". An unresolved word omits its sentence with a reason while the rest draws. A work exports the definitions it actually used and their notes as `inku.ddl-export.v2` for import elsewhere as new DDL. Web (Server) and the macOS app support installing and managing packages; Settings shows loading and rejection, Saijiki shows names and notes, and the CLI offers `plugin list / validate / preview`. See [PLUGIN.md](../../PLUGIN.md) for plugin design and installation.

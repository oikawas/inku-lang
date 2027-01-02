# inku — Drawing Description Language Specification

**Current version authority:** `web/APP_VERSION` (§2.1)
**Canonical source:** [SPEC.ja.md](SPEC.ja.md)

This document is the official English specification for public review, contest
submission, and non-Japanese readers.  It is adapted from `SPEC.ja.md`, which is
the canonical source because the author works in Japanese.  When the
specification changes, update `SPEC.ja.md` first, then refresh this English
version.

**The Japanese and English versions correspond section for section.** A change
to the specification is written in `SPEC.ja.md` first and then reflected here.

## About This Document

**inku** is the reference implementation project for DDL (Drawing Description
Language). DDL is the language specification; inku is the name for its
implementations as a whole.

This document records the **design principles, the language design, and the
current principal contracts**.  For ordinary development, read the short entry
point [`PROJECT_CONTEXT.md`](PROJECT_CONTEXT.md) first and come back here only
for the sections a task actually touches.  The chronological implementation and
design record is kept separately in [`CHANGELOG.md`](CHANGELOG.md).

### The Name "inku"

- From インク, the Japanese reading of **ink**
- The material of writing is itself the name -- structurally expressing DDL's
  concept that the description is the work
- The association with 墨 (sumi): the world of calligraphy and ink painting,
  echoed by the shades of ink that appear in the strokes
- The `-lang` suffix places it as a language project, beside rust-lang, go-lang
  and the like

### Ecosystem Naming

Derived projects and components follow the `inku-` prefix or platform identifiers:

- `inku-core` -- the shared Rust core (the crates under `core/crates/`). Server, web tooling, Apple (macOS / iPadOS / iOS), and Android share its Renderer, Typed Compiler, and generation state machine
- `inku-saijiki` -- the vocabulary dictionary, aiming to be minimal yet sufficient
- `inku-plugin` -- drawing-extension plugins; they do not extend the vocabulary and act as macro sets
- `inku-server` -- the FastAPI server implementation (`server/`)
- `inku-web` -- the container-based web UI implementation (`web/`)
- Apple clients (`apple/`, `app.inku.macos` / `app.inku.ios`) -- SwiftUI apps for macOS, iPadOS, and iOS (standalone, calling the shared core over UniFFI)
- `inku-android` -- the single-user Android implementation (`android/`), including camera features
- `inku-cli` -- the command line tool (`cli/`)

---

## 1. Core Concepts

### 1.1 A Language for Writing Visual Tanka

DDL is not merely a language for describing graphics. It is positioned as a language
for **writing visual tanka**.

`inku` is the reference implementation of DDL. It is not a drawing program in
the usual sense: a short written description is the durable work, its typed
document retains shared meaning, and the resulting Score is performed once as
SVG. Hosts share that Score contract; sway appears only while performing and
does not rewrite the description or its meaning.

It rests on three pillars of constraint:

| Source idea | What inku drew from it |
|---|---|
| **Sol LeWitt's instructions** | The idea that the description itself is the work; the separation of the roles of description and drawing |
| **Bonsai** | Unlimited vocabulary and specifications constrain the maker; limited choices foster better creation |
| **Tanka** | The kind of writing to take as a target: writing that carries abundant meaning and belongs to an established tradition |

### 1.2 The Underlying Stance

- **Do not assert, present** -- the author's feeling and reading must not
  intrude directly into the work (this does not deny the author's role as its
  carrier)
- **A short description is the essence** -- a long description leans toward
  assertion. Brevity is what makes presentation of the essence possible
- **The form pares away the ego** -- it is precisely because there is a fixed
  form and a constraint that the essence surfaces

### 1.3 Origin

- 2026-04-02, the exhibition "Sol LeWitt: Open Structures" at the Museum of
  Contemporary Art Tokyo
- To reproduce, in the different medium of drawing, the experience the author
  had known through writing: that the fog of the mind is pared away and what
  was there all along becomes visible

---

## 2. Design Principles

1. **Descriptions are human-readable** — they sit between natural language and a description language.
2. **Sway is part of the specification** — architectural variation in an LLM is not eliminated as a bug. Sway exists at two scales, micro (line wobble and bleeding) and macro (composition and placement), and both are realized in the performance (Renderer) (Sections 13.8 / 14.4).
3. **Emotional vocabulary is excluded** — use numbers and the vocabulary of physical materials rather than words such as "beautifully."
4. **There is no fixed size** — size and position are expressed relative to a reference edge, not as absolute pixel values. The work scales to a wall as readily as to a screen. **The aspect ratio is not fixed either** — it is a constraint that shapes the world of the work. A DDL declares the ratio it was written for with `Aspect ratio W:H.` (DDL 26, the author, 2026-10-23; the former rule that a DDL carries no ratio was retired). The declaration records the ratio the composition was laid out in and does not bind the paper: the same DDL can be drawn on a paper of another ratio, fitted into it or drawn to it (§19).
5. **Output is a still image** — the viewer moves, not the image. **How a surface is** is a state of the still image, not the passage of time (author's ruling, 2026-08-12). Fill and texture enter the vocabulary as **state nouns** — "flat", not "to paint". A verb would collide both with this principle and with §3.1's "placing, not drawing", which is why 描く was pruned in v1.92. **Words for how a mark is made (the handling category, sabaki) may still name the movement of the brush, such as its speed over the time of drawing** (author's ruling, 2026-09-29). The movement stays in the still image as the state of the mark, and the output remains a still image. Surface words stay state nouns.
6. **The design converts prose into normalized DDL for validation by the Typed Compiler** — input may be free, but DDL has a clear form and rules. Completely free-form input overwhelms the user; appropriate structure supports creation. The normal Server and Web are connected to the shared Typed Compiler; §12 describes the active generation path.
7. **The engine does not go backwards.** Like a woodblock being carved, the drawing engine only moves in one direction. Past versions are not kept in the system and cannot be selected. **What remains is the printed work — the saved SVG — not the block as it was before the cut** (§2.1).

### 2.1 Performance Versions, Identity, and Preservation

An older app that does not know Score 0.27.0 can omit instructions using the technical pen. Check its warning when sending a work to an older environment.

The `score_version` in `/api/info` is the newest Score version the shared core can read and write.

**A Score newer than this core is drawn, with a warning, not refused** (2026-12-19, author: "an app that is too old cannot draw it" is unkind). A Score whose `score.version` is `MAJOR.MINOR.PATCH` numbers past the `score_version` (written by a newer inku), or a version string that no `ScoreEdition` has (`0.9.5`, `x`, empty), is not refused by the render; it is drawn and `metadata.render_warnings` gets a warning: `newer_score_version` (a newer version; updating the app draws it right), `unsupported_score_version` (any other unknown version), or `score_version_mismatch` (the Score uses a field newer than its stated version; a saved Score with no version is read as 0.1.0, so this is its usual case). Each has `name`, the version string (cut at 32 characters). `ignored_fields` names the unknown fields the core did not read (a Score's fields; an instruction's as `instructions.<name>`; null and empty values are not counted, nor are `render_seed`, `render_wild` and `wild`, which a host stores beside a Score). `reason` is, for `score_version_mismatch`, the version gate's words, and for `newer_score_version`, why the first omitted instruction could not be read. A saved Score that stores a resource policy, and whose version names no edition or is behind the fields it uses, is performed under that policy by the earliest edition that accepts its fields (from 0.10.0), so that it is drawn and not stopped. A warning does not change the drawing, `render_hash` or the engine version. A host shows `newer_score_version` and `unsupported_score_version` as one open line near the drawing (the list is `fixtures/render-notice-kinds.json`); `score_version_mismatch` is shown only among the diagnostics.
- **A newer version is drawn by the latest edition the core knows (`ScoreEdition::LATEST`).** A version string that is no edition and not newer enables no edition's fields (the oldest side).
- **When a saved Score (`render_saved*`) of a newer version names a value the core does not know (a new medium or shape), only the instructions that name it are left undrawn and the rest is drawn.** An omitted instruction is replaced in place by a placeholder (the numbers that groups, anchors and relations name do not move) that the drawing hides. `omitted_instructions` lists their numbers and `reason` says why. An unknown value in a Score that is not newer, or outside its instructions, is still refused as `invalid_saved_performance`.
- **`render_saved_layers` (2026-12-24) splits a saved Score's picture into three SVGs at the named instructions (`held`).** `below` draws the background, the ground and what is painted before the first held mark; `held` draws the held marks alone; `above` draws what is painted after it, the plate tone and `layer_20_presence`. The split follows the painting order (carving last), only `below` has a background, and laid over each other in order the three make the whole picture. A picture that draws nothing is `null`. The input is `{"render": <the input of render_saved_svg_limited>, "held": [instruction numbers]}`, a success answers `inku.saved-layers.v1`, a refusal is as in `render_saved_svg_limited`, and the SVG limit applies to each picture.
- A saved Score with no version is read as 0.1.0 (the compatibility changes for `canvas: null`, `hair`, `thickness`, `contact` and `absorbency` are made by the same reader, `read_saved_score_value`). `read_saved_score_json` (used by Onpu and the experiments) still refuses an unknown version, a newer one, and a Score that fails the version gate.

Only deterministic layers carry versions. The sends that write the instructions and the completion sends are LLM layers that can vary for the same input, so they retain the digest of the prompt actually sent as provenance rather than a version (in the execution record of §12.7.1; a work's `stage1_prompt_digest`, `stage1_prompt_base_digest` and `stage2_prompt_digest` are read-only values only works from before 2026-09-14 hold, and new works do not write them). `render_engine_version` rises when the same Score and seed perform differently, or when the performable vocabulary grows. A rename of a word or tool does not raise it and does not by itself require updating a reference record. `ddl_engine_version` rises when a deterministic transform's output changes and when `Instruction` field declaration order changes; changing the order measures both the field that moves and the field that gives up its position. `ddl_version` rises when grammar or vocabulary is added, changed, or retired; Score `version` rises when the schema structure changes. `ddl_version` and `ddl_engine_version` count from 1. `onpu_engine_version` (the version of the sound engine that makes and plays an Onpu: the Onpu JSON's `engine_version` and `/api/info` `onpu_engine_version`) rises, like the drawing and DDL engines, when the same input makes another Onpu or other sound, or when the playable vocabulary grows. During Onpu development it stayed 0; with all music-core stages complete it became 1 on 2026-12-12 and rises by this rule from then on. The synthesizer and the clients do not play an Onpu of another version. `MODEL_CONFIG_VERSION` rises when measurements, recommendation levels, or selectability change and applies builtin metadata to matching ids in a stored catalog. `web/APP_VERSION` is the single authority for `APP_VERSION`, read by the UI, `/api/info` `version`, and the CLI; the distributed version in `server/pyproject.toml` changes only for a release tag. `web/BUILD_NUMBER` is a shared serial that also moves for UI changes and is excluded from identity. Implementations and saved works own the current values. Record a new version's values, reasons, and results only in the [changelog](CHANGELOG.md). The [render engine version history](docs/spec/render-engine-history.md) preserves existing version records as historical material and also receives a summary section for each new engine.

Versions and identity IDs are separate namespaces. The work-edition ID is `rh3`, derived from `score`, `render_seed`, `render_wild`, the render engine ID and version, and `render_color_catalog_id`. `render_build_number` and the Score-side `vary_seed` are excluded from identity. Stored `rh2` remains legacy: it is neither recalculated nor compared with `rh3`.

Saved reference corpora remain comparison records for the versions they froze. Do not rewrite a frozen version's output, and retain its existing case IDs. At an explicit checkpoint after an overall migration is complete, perform one full update and record the difference from the prior version in its manifest. An intermediate render or DDL engine bump, or a rename alone, does not require a full corpus update, a current-version reference directory, or running a generator or manual comparison. Choose focused validation from the change risk. Render records remain SVGs; DDL records remain DDL text or JSON.

Finite values passed through the shared SVG number formatter follow the shared core's master grid, rounding to at most six fractional digits and removing trailing zeros and an unnecessary decimal point (§19). Six fixed places are not guaranteed. A negative value that rounds to zero is written `0`, never `-0`. This does not prescribe every digit elsewhere in SVG that bypasses the formatter. The application has no mechanism to choose an old engine for replay: replay uses the latest engine, while a past edition is reproduced by returning its saved SVG. The version history retains the historical rationale and measurements.

A recorded engine version is provenance, not an input to replay. The UI reports when it differs from the current version. Reinterpreting DDL also uses the latest implementation and creates a new edition. Saved SVG, Score, seed, and edition ID remain intact.

The Web Replay dialog fills the viewport and compares the saved SVG with the current engine's performance, stacked on narrow screens. Save this performance as a child sits to the left of Close and retains the source work's Score, colors, seeds, wild setting, paper, and render limits, saving the current result in normal history as a `replay` child. Comparison and saving share the Server's saved-source request, so browser changes to JSON number notation cannot change the replay. Explicit `replay_saved_work=true` on `/api/render-score` requires `work_id` and uses that stored work's Score and conditions instead of the submitted ones. Ordinary performance requests retain their explicit conditions. Saving does not increment the generation count. It validates read access to the source and its parent node, and returns 409 without saving if either the preview's rh3 or SVG SHA256 differs. Repeated clicks are blocked while saving; retries use the same idempotency key. Managed works retain their saved authority and policy link in children saved by their owner. A managed work owned by someone else returns 409 before inserting a child when that link cannot be retained. The source work remains unchanged.

When importing a refinable work pack, the Server records its saved authority so a redraw of an imported work can also be saved as a child. A refinement child does not inherit per-save inputs and flags (stroke-limit lift, sketch input text, artifact saving, generation-count increment, and the like) from its parent; they are decided by the child request or API defaults.

PNG is derived from the canonical SVG. Reducing its size must not silently omit material or ground filters. Do not use `cairosvg`, which omits `feTurbulence`, `feDisplacementMap`, and `feGaussianBlur`; if the required rasterizer is unavailable, stop rather than fall back to a degraded PNG. Server and CLI call the shared core Python wheel's `inku_render.svg_to_png` through `shared/src/inku_analysis/rasterizer.py` and record `inku_render.raster_identity_json()` as the PNG renderer. It uses the core's bundled resvg, the same renderer as Android's native raster API in §12.14. `svg_to_png` refuses, before drawing, an SVG larger than 64 MiB and dimensions whose output exceeds 600,000,000 pixels (2026-11-06; before, it tried to draw them, and huge dimensions could exhaust memory. The limit matches the Server's export limit, so no export accepted today is refused). The font database handed to the renderer is reused within the process while the font files' paths, sizes, and modification times stay the same (2026-11-06; before, fonts were read again for every image). The PNG bytes do not change.

---

## 3. Separating Core From Extensions

### 3.1 What Belongs in the Core

The core vocabulary is the thirteen Saijiki categories plus **relations** (あいだ).
The vocabulary dictionary is called Saijiki, following the haiku term for a
seasonal word dictionary.  In inku, Saijiki is consulted rather than kept open
at all times.

The core vocabulary consists of thirteen Saijiki categories plus relations. The source of truth is `core/crates/inku-ddl/assets/saijiki-v5.json`; Server and host displays follow it. The machine-generated reference §1 publishes the current values.

| English | Japanese | Vocabulary |
| --- | --- | --- |
| forms | かたち | circle, ellipse, triangle, square, line, arc, free line, point, cloudform, polygon, semicircle, crescent |
| touches | てざわり | silverpoint, pencil, pen, chalk, oil pastel, gouache, watercolor, oil paint, painting knife, etching, digital, technical pen |
| continuity | つらなり | solid, dashed, dotted |
| surfaces | おもて | empty, flat, sweep, brushmarks, grain, stipple, hatch, crosshatch, mezzotint |
| handling | さばき | dense, moderate, faint, bleeding |
| fineness | きめ | fine-grained, coarse-grained, packed, sparse, underpainted |
| widths | ふとさ | very thin, thin, thick, very thick |
| grounds | じ | paper, washi, ink wash ground, charcoal ground, canvas, drawing paper, mezzotint |
| motions | うごき | place, line-up, draw, scatter, fill, tile |
| order | じゅん | alternating, in order |
| processes | こうてい | scraped (削り跡), reserved (塗り残し), restated (重ね描き) |
| movements | ゆらぎ | narrowly, broadly, loosely, tightly, swaying, undulating |
| relations | あいだ | mirrored |
| colors | いろ | white, black, blue, red, green, gray, yellow, orange, purple |

Saijiki v5 has 83 words (DDL 48, DDL engine 97, Render 132). Write positions as coordinates or quoted placement phrases, dimensions and counts as numbers, and rotations in degrees. Two endpoints set the direction of a line or row. Mirroring is the remaining relation under “How it's placed”. Saved Scores retain their relation sounds. New drawings keep sounds from mirroring and relations inside Macro definitions.

Only a crescent arc accepts a width alone (for example, “crescent arc width 0.36”). Its height equals the width divided by the reference aspect ratio.

If the compiler cannot read a numeric placement and no shape in the sentence has a position, it omits the sentence instead of drawing at the center. A named position, relation, fill target or group placement keeps the sentence. Sentences without coordinates are unchanged by this rule.

When tiling leaves gaps in the last row, choose the complete grid whose cells are closest to square. Use it if the longer side of a cell is at most 1.25 times the shorter side. Otherwise keep the original grid.

In a horizontal row of two or more straight lines with no angle specified, lines longer than 1.5 times the center spacing turn 90 degrees. Specify a rotation of 0 degrees to keep them horizontal.

The existing diagnostic records omission of the sentence. Layout laws print zero degrees explicitly for horizontal lines in a horizontal row.

Starting with DDL engine 90, a word bound to a definition counts as a member of an alternating or ordered sequence. In “a {reeds} with a red circle”, red belongs to the circle. In Japanese a braced word can immediately follow と, as in 円と｛葦｝の組. A scene word takes its own explicit count and leaves the overall count to the sequence.

For grouped, alternating or repeating shapes, a single leading placement phrase, numeric range, point or pair of points applies to the entire group (a point and two points since DDL 42). They are read as in a sentence of one shape: two points are the ends of an evenly spaced row, and around one point a line-up runs horizontally with the point at its center, while placing puts every shape on the point. Two points belong to a line-up only; placing, scattering or tiling between them is left out with its reason. Give each size before its shape. For example, `In the range horizontal 0.9 to 1, vertical 0 to 1, place a diameter 0.02 black point and a diameter 0.1 white circle.`

Saijiki v5 uses DDL 46, DDL engine 94 and `inku.work-plan-capabilities.v5`, with `density` for texture packing in the work plan. A Score takes the lowest version that the features an instruction needs require (an ordinary polyline row requires 0.26.0, `process` requires 0.25.0, and the v3 tools require 0.24.0; for the other features see the “Score x.y.z” of each feature in §18). When none of them is needed it is 0.10.0 on the production path, which takes resource limits (0.9.0 on the view-level flat lowering, `lower_verified_stage15_score`, which only tests call). Render engine 106 draws the processes (§13.5, “The making processes”). Macro semantic reference categories retain v3 names `ratio`, `variation` and `underlayer`; only the categories visible to authors and readers move.

Processes (こうてい, key `kotei`, English name `processes`, bundle `with`; DDL 32, DDL engine 80) hold three words: 削り跡 / scraped, 塗り残し / reserved and 重ね描き / restated. They are displayed in the Saijiki but not offered to the reader or the work plan (`prompt: false`, `display: true`). Each is lowered to the Score's `process` field (`scraped`, `reserved`, `restated`; see `Instruction.process` above). Rules of acceptance: 塗り残し goes on a closed shape, a point or a crescent arc, including painted outlines among closed forms and excluding open lines, ordinary arcs and open free lines (diagnostic `unsupported_process`, only the word is left out); none of the three goes on the box of an object type or on a macro (the caller's word is turned away as unbound); two or more in one sentence are all left out with `conflicting_surface_processes`. A sentence with 塗り残し needs no color or tool word to be complete; if it has them they are written to the Score and kept. Whether 塗り残し falls on a closed arc pair cannot be told at compile time (the painter builds it at run time); that is left to the painting step, which draws such a pair without the word (`process_dropped_on_arc_pair`).

Stipple, hatch, crosshatch and mezzotint on an open line, arc or open free line are diagnosed and omitted from Score and the work plan matrix. Flat on open lines and open free lines, handling, surface and continuity on digital lines and outlines, and sway on points are also diagnosed and omitted while the mark remains. Dashed and dotted on arcs and closed shapes are omitted for all tools with `unsupported_continuity_without_line`; lines and free lines retain their behavior.

A Japanese sentence that writes 点線, 破線 or 実線 as the thing drawn is read as a line of that kind (DDL 42), only when the sentence has no shape word and the word is followed by を, が, は, も or と, a number, or the sentence's end: 「点線を引く。」 gives the same Score as 「点線の線を引く。」, and color, thickness, tool, count and position apply to that line. Sentences with a shape word, and forms such as 「点線で」 or 「点線の上に」, read as before. The lexeme stays the one word 点線; its 線 becomes the shape when the sentence is assembled. English needs the shape word (`a dotted line`).

In v1.92 the words 描く (ja draw) and 髪 / hair were removed from the vocabulary by the author's decision. In v2.7.9, 髪 / hair was replaced by 銀筆 / **silverpoint** — 0.5px, the least wavering line a hand can draw. A one-time Server migration changes `hair` to `silverpoint` in saved Scores below 0.10; the core refuses `hair` supplied afterward.

Pen, solid, empty, and black remain historical baselines for comparison with legacy Score / coerce behavior, rather than values inserted into typed meaning. When visible DDL omits a corresponding field, typed meaning remains `unspecified`; neither the parser nor semantic association fills it. The shared path resolves omissions while lowering a lock-verified view to an actual Score for supported standalone shapes, repeated placements, groups, and Macro Emits. Omitted touch becomes pen, continuity becomes solid, and surface becomes filled for closed shapes and points but unfilled for lines, ordinary arcs, and free lines. Omitted count is one for place and draw and eight for a standalone line-up, scatter, or tile; groups and fills use their dedicated count rules below. An omitted place/draw position uses the center region shrunk to two thirds about its center; a distributed placement uses the whole canvas. Explicit numeric positions, named regions, numeric ranges, and numeric segments take precedence. An omitted color compares the actual work color-catalog background against actual black and white by absolute OKLCH L distance, choosing the farther color and black on a tie. On a support that covers the background (the charcoal ground and the mezzotint), it compares the OKLab L of what the support shows there (its body laid over the background) instead of the background (DDL engine 61). Each explicit value wins independently, and these resolutions are not written back into source meaning. Legacy Stop and OmitAndContinue inputs remain accepted, but a recoverable field or execution-unit failure uses shared local recovery: it records a typed diagnostic, omits only that unit, and continues with the remaining drawing. This rule does not retroactively change physical Renderer fallbacks or read compatibility for existing works.

Order specifies finite sequences of values of one attribute, such as color or material, or of shapes and groups. `Line up five circles, alternating red and gray.` produces red, gray, red, gray, red. `Line up eight, repeating a red circle, a blue line, and a gray arc in order.` produces circle, line, arc, circle, line, arc, circle, line. Alternating takes two entries; in order takes a nonempty list and preserves ordered duplicates. Colors in order may also shift once through a line-up or a tile instead of repeating (`shifting through yellow, orange, and red in order`, DDL 23, §18). Line-up, scatter, tile, and fill use the explicit count as the total number of placement units, regardless of list length. Multiple entries without an order operator do not imply a cycle. An invalid sequence produces a local diagnostic while independent drawing continues.

In DDL 44, DDL engine 92, `Scatter 8 groups of a red circle and a black point.` produces the same Score as `Scatter 8, repeating a group of a red circle and a black point in order.` The short form requires at least two shapes, one group marker, no order operator and a single count immediately before `group of` or `groups of`. In Japanese the count follows 組. The shapes in each group share a center.

DDL engine 96 fixes how an ordered sequence is split into entries (alternation is unchanged). Japanese splits at `・` right after a shape name and at `と`, `、` or `・` right after `組`; a `・` inside the words of a shape, as in `赤・青の四角`, does not split. A section that holds `組` makes all the shapes before it one entry, and a section without it makes each shape an entry (`A・BとCの組・DとEの組` is A, BC, DE). A group takes two or more shapes, except that when the sequence has only one group and every shape before it is joined by `・`, as in `A・B・Cの組`, they form one group. An English group starts at `group of` and ends at the shape after the first `and`, including further `and`s that no separating comma precedes (`a group of A, B, and C` is one group; `a group of A and B, and C` is a group and C). Shapes before and after a group are one entry each. Forms using `with` read as before. A comma separates only when what follows begins an entry, such as `a`, `an`, `one` or `group of`. A count written on one entry of a sequence with two or more entries (`repeating 3 red circles and a blue circle in order`) is not turned into the count of the whole sequence. `repeating 3 groups of A and B in order`, whose only entry is the group, reads as three groups. A sentence whose split is not certain is `invalid_sequence_unit_syntax`.

A group is a noun phrase, such as a group of a red circle and a blue line, rather than a parenthesized command. `Line up five, alternating a group of a red circle and a blue line with a gray arc.` places five units: group, arc, group, arc, group. It draws three circles, three lines, and two arcs. Shapes inside a group do not multiply the outer placement count, but all contribute to resource demand. Group and Macro bodies retain their internal instructions. An over-budget outer placement is omitted before instances are produced, while later drawing continues. Group is grammar and adds no Saijiki category or chip.

Japanese accepts the counter つ for one through nine, the count ten as `10`, `十`, or `とお`, and 個 forms such as `1個`, `2個`, `10個`, and `11個`. `10つ` and `11つ` are not count expressions. A Japanese prenominal modifier may stand before the count phrase (number, counter, and の) as well as after it: `太い四本の赤い線`, `赤い太い四本の線`, and `四本の太い赤い線` mean the same, and `細い三本の黒い線を引く` draws three lines just as `三本の細い黒い線を引く` does (DDL 13). The Japanese sentence `赤い円と青い線の組を、灰の弧と交互に5つ並べる。` has the same five-unit meaning as the English example.

Color and tool may also be written as an instrument phrase instead of a prenominal modifier (DDL 30). In English the phrase is `with` or `in`, an optional article, then a color, a tool, or a color and a tool (`red chalk`). It may follow the shape (`draw 100 green lines with chalk.`, `draw a line in red chalk.`, `place a circle in red at the center.`) or open the sentence before a comma (`With chalk, draw a green line.`). `with` is read only when the phrase contains a tool (`with red` is not), while `in` takes a color, a tool, or both. In Japanese the phrase is the run of color and tool words, joined by の, directly before で (`チョークで`, `赤で`, `黒いペンで`, `灰色のガッシュで`). It may stand before the shape phrase (`チョークで緑の線を100本引く。`) or between を and the action (`緑の線を100本チョークで引く。`, `円を赤で中心に置く。`). The phrase is associated with the shape only when its clause, including a line ended by a newline, has exactly one shape, and the result is the same Score as the prenominal sentence. When the shape phrase already has a value of the same kind, the result is the same `conflicting_colors` or `conflicting_touches` as writing it twice before the noun. These stay unassociated as before: a clause with two or more shapes, a group, a plugin invocation, fill (where で delimits the motif phrase), the background sentence (`fill the background with blue.`, `背景を青で埋める。`), a sentence without a shape (`In chalk.`), listed colors or tools (`in red, blue, green`, `赤と青で`), a relative clause (`ペンで書いた四角`), and a surface or texture phrase. The recommended form, and the fill-the-plan, read-and-draw, and completion prompts, keep the prenominal modifier.

Color sequences retain the shared Score `Arrangement.color_cycle`. Other sequences retain complete member templates in existing placement or fill groups and select them in order using Score 0.14 `cycle_members.occurrence_count`. Each placement starts at the first entry. Saved works retain their smallest required Score edition, existing resource limits, and omitted-count rules. Repeating and group phrases are ordinary grammar, not additional Saijiki entries.

Canvas format is neither vocabulary nor a plugin. It is a resolved host option owned by the shared-core `inku.canvas-format-registry.v1`. Its eleven formats are `square` / `golden` / `a4` / `b4` / `pillar` / `oban` / `wide` / `byobu` / `vertical` / `sd_monitor` / `hd_monitor`. A format ID is not written into visible DDL or macro definitions: the format is the paper, and what a DDL writes is the ratio it was laid out in, `Aspect ratio W:H.` (§19, DDL 26).

**Properties of the core:**

- vocabulary of physical material only (zero words for feeling)
- centered on the act of *placing* rather than the act of *drawing* -- the
  sense in which a bonsai branch is "placed". Words for how a mark is made
  (sabaki) may still name the movement of the brush (§2 item 5, author's
  ruling, 2026-09-29); the motion words stay verbs of placing
- the design of the motion vocabulary matters most: place, line up, fill --
  these are the verbs of presentation
- **the movements category describes irregularities in marks**: "swaying narrowly",
  "undulating loosely", and "bleeding" are allowed; "swaying beautifully" and
  "swaying violently" are excluded (§13 has the detail). Narrowly and broadly
  set how far a mark sways, loosely and tightly how far apart its waves are
  (how many waves it has). English amplitude words are adverbs only (`narrowly`,
  `broadly`), apart from the relative size `large` (Saijiki v2, DDL 16). An
  amplitude word goes with a word that says what sways (swaying, undulating):
  without one, narrowly or broadly makes no sway, and a diagnostic
  (`fluctuation_amplitude_without_quality`) leaves out that word alone (DDL
  engine 68; until then it was read silently as the default irregular sway, and
  the circle of 「細かく点描の円」 swayed). The reading of loosely and tightly
  does not change
- **the relations category holds observable relations only**: the relation Saijiki v5 keeps is mirroring, and only relations an outside observer can verify belong there (positional relations such as along and touching are written in v5 as numeric ranges and two points). Words of
  intent or personification, such as "nestling against" or "answering each
  other", are excluded (§14 has the detail). This is the addition of a
  predicate (syntax), not of vocabulary (nouns), so it does not contradict
  plugin principle 1
- **the surfaces category holds state nouns for the techniques of surfaces and
  marks**: use a noun such as "flat", not the act of painting. Its words name the
  quality only (empty, flat, sweep, brushmarks, grain, stipple, hatch, crosshatch,
  mezzotint); density belongs to handling. Paper grain belongs to the support (the grounds
  category). Grain and sweep remain applicable to lines and arcs: grain raises
  support tooth, while sweep changes no sheet properties and
  produces a band at three times the width (a thick or extra-thick line's or
  arc's band adds to three default widths only what the word adds to a round
  mark, and so does a saved wash, render engine 92). A sweep has no paleness of its own
  (a line's band at 0.8 of its tool's opacity, a closed shape's sweeps at 0.5,
  the values the author chose on the comparison sheet, 2026-09-29; on a closed
  shape the bands of one pass merge into one film at 1.2 times that, render
  engine 90); paleness
  belongs to the handling word faint. Brushmarks (刷毛目, DDL 25, the author's
  decision of 2026-10-22) goes only on the face of a closed shape: it lays the
  bands a sweep lays one by one, each at 0.5, so that they darken step by step
  where they overlap (render engine 89's closed-shape sweep, drawn inside the
  contour; render engine 91). The sweep's film and the brushmarks' streaks are
  told apart by how the face looks. Only works with brushmarks use Score 0.22.0
  (`surface.texture="brushmarks"`). On a line, an arc or a free line only the
  word is left out with a diagnostic (`unsupported_surface_brushmarks`) and the
  mark is drawn as it is without it; a point takes no surface word, brushmarks
  included. A saved Score's `wash` (v1's pale ink
  wash) still draws as the pale band at three times the width and 0.35 of the
  opacity. The migration turns a pale ink wash into a faint sweep, which draws a
  little darker (0.44 and 0.275 against the wash's 0.35 and 0.22). Stipple, hatch, crosshatch and mezzotint on lines, ordinary arcs and free lines are omitted with `unsupported_surface_without_face`. No texture is transferred to a preceding closed shape. A line or free line whose path returns to its start and makes a painted outline (§18) takes surface words as a closed shape does; the omissions above for lines and free lines do not apply to it. On a closed
  shape, an explicit sweep, brushmarks, grain, stipple, hatch, crosshatch, or
  mezzotint is itself the area's performance and adds no flat base fill beneath it (DDL
  engine 46). A flat fill comes only from an explicit flat surface or the
  omitted-surface default of a closed shape, except that a texture with the
  underlayer word underpainted lays the tool's fill beneath it (DDL 24). Current
  bleeding is an independent handling word, not a surface quality. An
  instruction to fill the background is not about a surface** either; it goes to
  the document-owned `background` field. The finite form is `fill [the]
  background with <abstract color>.` When a clause has a background marker but
  its color head or background action does not resolve, its exact source span
  and reason remain a local diagnostic instead of being replaced by a missing
  canonical identity. No word is coerced to another color or background form;
  resource-aware execution may omit only that clause and continue independent
  drawing. `fill` densely fills a surface or region;
  `scatter` distributes elements irregularly; and `tile` covers a region by
  arranging shapes regularly and repeatedly. These movement meanings are
  distinct and are never substituted for one another. A typed fill plan targets
  the whole canvas, an existing named area, or one inline closed primitive and
  retains dense irregular placement and its clipping recipe within that region,
  plus the target's source owner, geometry, and count provenance. Omitted
  count is `ceil(A / d²)` and explicit count is retained. A mixed-count group
  distributes the remaining area using the omitted kinds' mean `d²`, nearly
  evenly with source-order remainder and a minimum of one for each omitted
  kind; an all-explicit group performs no density calculation. A Macro is one
  motif whose reference footprint retains its body, internal counts, and inner
  Transform while excluding outer count, seed, material, instruction angle, and
  performed-relation translation. Invalid targets receive local diagnostics
  while independent drawing continues. The resource-aware compiler stores this
  as compact Score 0.10 `fill_groups`, without sampled instance coordinates,
  retaining owners, namespace-scoped ordinals, count origin, target geometry,
  boundary, and sampling recipe. Counts and shapes remain exact; procedural
  filter / pattern count approximation is rejected, while filters may express
  material appearance. Display and Editable clip after appearance. Compat uses
  neither filters nor `clip-path`; it clips the whole group to bounded geometry.
  A clip failure omits the complete source or coordinated group, never a partial
  count, and independent later drawing continues.
An explicit source background takes precedence over host context while lowering
to Score. An omitted background or a conflict between multiple backgrounds uses
the context background; only the conflict records a local diagnostic. `draw`
delivers line and arc through the shared geometry, count, and place resolvers
exactly once. An omitted source position remains None. The shared resolver chooses a
performance-time position from the middle cell shrunk to two thirds,
`[7/18, 7/18, 11/18, 11/18]`, for place and draw at one spot, and uses the
whole canvas as the range of a line-up, scatter, or tile (§18). Explicit
positions take priority, and an explicit `center` uses the middle cell as its
range. `inku.geometry-resolution-policy.v1` records omitted
placement and fill meaning; its current digest is
`5eea7780c4358eeeece030ea713530551005290fb1614effdb741b0117cf308d`.
Single objects, Macros, and coordinated groups share the omitted range: the
shrunk middle cell for place and draw, and the whole canvas for a line-up,
scatter, or tile. Fill's omitted target is also the whole canvas. A valid ground alone is
drawable content in both Score and Plan; omitting another invalid drawing
instruction preserves that ground and its diagnostics.

A background color alone is not drawable residual content. When an omission
leaves neither an instruction nor valid ground, execution stops instead of
saving or delivering an empty Score with its background as an omitted success.

  The current vocabulary keeps `stipple` in surfaces as 点描 and `bleeding` in handling as にじみ. It is independent `ink_spread:"bleed"`, so it can combine with Wave, Perlin, and stipple without creating Perlin or an intensity by itself. The old words v1 read as input (`点` for stipple, `滲む` / `blurring`, `震える` / `trembling` / `trembles`, `中央` / `middle`) are rewritten to the current words by the Saijiki v2 migration, and v2 does not read them (§3.3); the shape `点` names the point alone. Saved Scores retain the old rendering meaning of `surface.texture="bleed"` and `variation.quality="pink"`; editing or regenerating creates a new variation.

- **the handling category names how ink or paint is laid on a mark** (Saijiki
  v2, 2026-09-29): dense, moderate, faint, and bleeding—a dimension apart from
  surface quality; density applies per tool except to digital lines and outlines.
  They are relative to the tool, not an absolute darkness. Moderate
  (the author's ruling, 2026-09-30) lays the medium at the tool's own density and
  draws as a mark with no handling word does (the Score's `normal`). The
  underdrawing (filling the plan) names the handling of every layer (a required field of
  the response type, 2026-09-30): left optional, the reader skipped it on about
  half of the layers and dropped the faintness a description stated. Words for the movement of
  the brush, such as its speed, may join this category (§2 item 5)
- **Fineness** holds fine-grained and coarse-grained (texture mark size), packed and sparse (packing), and underpainted (the tool's fill beneath). One word may be chosen from each of the three fields; two in one field conflict. They apply to the seven named textures of the six closed shapes (excluding semicircles and crescents) and of painted outlines (§18). Other uses omit only the word with `unsupported_surface_fineness` or `unsupported_surface_underlayer`. Macro-emitted marks do not take them.
- **the grounds category holds the names of supports** (added 2026-08-15, render
  engine 34): **paper, washi, ink wash ground, charcoal ground, canvas, drawing
  paper, mezzotint** -- the seven values of `canvas.ground.material`. **Where
  surfaces says how the inside of a closed shape is, grounds says what the
  canvas itself is**, and a description names it as a sentence of its own, such as “washi.” or
  “ink wash ground.” Headed forms such as `Ground: ...` and `Surface: ...` are
  not accepted (2026-09-24); a surface quality is written as a modifier of its
  shape, as in “a sweep circle”. **A ground is made of three parts (render
  engine 80)**: rects that paint the whole canvas (the background's colour, with
  the ink, the charcoal or the plate laid over it for the ink wash ground, the
  charcoal ground and mezzotint), a broad layer of soft lighter and darker shapes
  drawn once and never tiled, and fine textures in `<pattern>` tiles. Each texture
  is split over tiles whose sizes never line up on the canvas (dots' tiles are
  also turned), and a mark crossing a tile's edge is written again on the other
  side, so no single tile's repeat stands out. Each mark's depth follows the
  lightness of what lies under it, and on a dark support a darkening mark turns
  pale. The charcoal ground is a dark grey ground rubbed with charcoal, the
  ink wash ground a pale grey ground washed with thin ink, and mezzotint a black
  ground whose plate covers the background, so on one background paper, ink wash
  ground, charcoal ground and mezzotint step down in lightness. The ground layer
  carries no transform, and its painting rects cover the canvas exactly. **It uses
  no `<filter>`, so the three SVG profiles emit the same ground.** **The cost limit
  is the byte size of the ground layer (24 KB), not a count of elements.**

`Random` is not forbidden as an author word.  The restriction applies to internal normalized DDL and JSON Score: unordered placement must be interpreted into observable placement such as dotted across the whole canvas, scattered, varied, top-to-bottom, or along a trace.

The core color vocabulary is the nine abstract colors that authors can write: white, black, blue, red, green, gray, yellow, orange, and purple. Color catalogs are shared-core metadata (`core/crates/inku-pipeline/data/color-catalogs.json`) that change how those nine colors are resolved at render time; they are not vocabulary extensions. **Yellow, orange, and purple were added in v2.9.11.** Catalog `palette` entries already carried twelve yellows, a nominal 13.6%, yet yellow reached only 0.6% of what was actually drawn: there was no word to leave by. The three are peers of the other abstract colors, and `color_hint` remains the place for nuance that no abstract color holds. **From v2.9.12 (render engine 17) the nine are assigned deterministically from the catalog's `palette`, once per work**, from `(render_seed, catalog_id, abstract color)` and nothing else: the six chromatic words by OKLCh hue band (CIELAB cannot separate blue from purple), the three achromatic roles by reserving the hex that equals their own `map` value and then taking the nearest lightness. The background goes through the same assignment, and `color_hint` now acts only as a table that names a band (ASCII matched on word boundaries).

**When the description says a color outright, the assignment is not left to the seed (2026-12-26).** For the hue bands that hold more than one paint (one in each of the 13 catalogs), the shared core (`description_paints.rs`) reads the description and takes the paint chosen by hand for that catalog. The words are 真っ赤, 真っ青, 真っ黄, 真緑 and 真っ紫 with their kana forms, 朱, and in English `pure` with a color, `true` with a color (`true blue` is an idiom and is left out), `fire-engine red` and `vermilion`. Denials (`not pure red`, 真っ赤ではない) and uses that are not about a color (`true-blue`, 真っ赤な嘘, 真っ青な顔, 朱鷺, 朱に交われば) are not read. The choice is written into `render_color_map` as `recolor:<other paint>` entries. A work has one color map, so when a description writes both an outright red and a plain red, both take the chosen paint. An outright red and vermilion together follow the outright red: vermilion is a red, so red does not miss it, while vermilion misses 真っ赤. The Night Sea of `sea_stone` also stands in for purple, which that catalog lacks, so it does not move; only its Pale Sea gives way. The renderer, its version and the Score do not change. A child drawn from the work's DDL in the same catalog (edited instructions, a changed layout) keeps its parent's `recolor:` entries as they are, so both a paint fixed by the words and colors changed with a color arrangement stay. Another catalog takes none of them, and the words choose again among its paints.

**Five bands also follow named colors (2027-01-01).** 赤 (in any form, such as 赤い, 赤の or 赤く, but not other colors such as 赤紫 and 赤土, nor words that name no color such as 赤ちゃん and 赤道), `red` (including `bright red`) and `scarlet` select the outright red in `fresco_study`. 黄, 黄色い and `yellow` select the outright yellow in `open_air_light` and `dye_earth`. 深い青, 濃い青, 暗い青, 群青, `deep blue` and `dark blue` (including comparative and superlative forms), `cobalt` and `ultramarine` replace the light blue in `neon_plate` and `sea_stone` with the deeper blue. Plain `blue` leaves the choice alone. Night Sea in `sea_stone` stays in place. The other eight bands and other colors keep their previous rules.

Both languages apply regardless of the work's language. Denials, unrelated meanings such as 赤道 and 黄昏, and other colors such as brick red and yellow-green are excluded. A mention of pink or cherry blossom anywhere in the description suppresses ordinary red, but `scarlet` still applies. A mention of light or pale blue suppresses the deep blue choice. Outright words always take priority. Both the catalog selector and the writer receive the resulting colors, all drawn from the existing catalog.

Colors in JSON Score are abstract color names.  Rendering resolves them through
the selected color catalog.  The shared core owns the color catalog definitions
(`core/crates/inku-pipeline/data/color-catalogs.json`), which the server exposes
through `/api/color-catalogs`; clients select a `catalog_id` rather than owning
their own catalog tables.  When user
instructions include color nuance, the system may preserve `color_hint` so
rendering can resolve the best catalog color without losing intent (old
Scores carry it; the shared lowerer writes none).
The default catalog (`default`) is a neutral baseline, not a cultural default.
Together with `default`, there are thirteen catalogs; the twelve named catalog
ids use material-, light-, and technique-based names: `ink_season`, `fresco_study`,
`open_air_light`, `ink_porcelain`, `cool_material`, `dye_earth`, `vivid_material`,
`weathered_heritage`, `sea_stone`, `moss_bark`, `neon_plate`, and
`lantern_dew`.
Catalog `map` values must preserve the meaning of the nine abstract colors;
stronger identity colors belong in `palette` rather than replacing structural
colors.  Since v2.9.14 (render engine 18) every catalog carries a nine-key
`map`, and each of those nine names a color from that catalog's own `palette`.
A catalog holds exactly three achromatic and seven chromatic `palette` colors, so
a description that asks for a band is answered from that band rather than from
the nearest hue the catalog happened to hold.  One band is left empty on
purpose: `sea_stone` holds no purple-band color and assigns its dark blue
`Night Sea` to `purple` (distinct from its `blue`, `Deep Sea`).  **From v2.11.11 the canonical colors for redrawing a stored
work are the ones the work itself recorded**: when a request names a work (the
`work_id` field of `/api/render-svg` and `/api/render-score`, or the CLI's
`--from-work`), the server draws from that row's `render_color_map` and never
reads today's definition of the catalog.  **A renamed catalog and a retired one
both draw** this way, because the id is never resolved and so cannot answer 422.
An older work that recorded no colors falls back to the current definition, and
that fallback does not answer 422 either.  A request that names no work behaves
as before: a retired catalog id resolves to nothing rather than to the
default, so a drawing that asks for one is drawn with the default catalog.  The Build 265 review leaves
`open_air_light`, `dye_earth`, and `desert_mineral` (retired in v2.9.14) as
known tuning targets:
their dark backgrounds, high-chroma accents, or paper/sand tones can dominate
quiet prompts, so future tuning should adjust core brightness and saturation
instead of branching into prompt-specific exceptions.
Build 266 lightens those three catalogs' core colors to reduce background and
dark-color dominance.  Catalog `sub` remains the English UI description, while
`sub_ja` carries the Japanese UI description.  `palette` color names use `name` as
the English canonical label and may include `name_ja`; the Japanese UI displays
those entries as `English（日本語）`, while the English UI displays `name` only.

When saving a work drawn from direct instructions, the shared core writes `null` for both `stage1_model` and `stage2_model` if `provider_usage` is an empty object, `earlier_sends` is not `true`, and either there is no parent or `parent_models_unrecorded` is `true`. Missing or `null` usage leaves the previous behavior because it does not establish whether a send happened. The host supplies the optional `row_input` field `earlier_sends` as `true` when a preceding, unsaved run had a send, and `parent_models_unrecorded` as `true` when both parent model fields are unrecorded (or the unsaved parent run had no send and no parent with recorded models). Both fields default to `false` when absent. The decision uses the information at each row's save time: a provisional work saved before completion has no model record if no send has occurred, while a separately saved work after completion records the models used. The earlier row is not rewritten; if the same row is updated after completion, the update records the models used. Canceled sends remain excluded. A redraw that bypasses the core's decision and does not call an LLM inherits both model records from its parent without replacing them with the current selection. When refining a model-less parent with an LLM, use the model selected in the screen, or the default if none is selected, and record it in the child. This rule does not change saved works or works drawn from descriptions or images. Opening a work retains the existing default-selection rules, and drawing a work does not change the current selection. When a work has no recorded model, Change the model does not exclude any model.

Render JSON produced by the server records the concrete render context.  Paint,
compose, the JSON tab, and saved artifact JSON include the resolved
`stage1_model` / `stage2_model` that were actually used, plus
`render_platform`, `render_build_number`, `render_color_profile`, `render_engine_id`,
`render_engine_version`, `ddl_version`, `ddl_engine_version`,
`render_canvas_aspect`, `render_hash`,
`render_hash_short`, `render_color_catalog_id`, `render_color_catalog_name`,
`render_color_catalog_sub`, `render_color_map`,
`instruction_lang_requested`, `instruction_lang_resolved`, `ui_lang`, and `render_seed`, where
abstract colors and `palette:<name>` entries are expanded to the exact
`#RRGGBB` codes used for SVG rendering.  `ddl_version` and `ddl_engine_version`
name the DDL layer that decided the picture; a render response always carries
both, and among saved works only rows written before those versions were
recorded lack them. A resource-aware Score 0.10 performance also records
`resource_execution`: demand recomputed from the Score, complete atomic units
omitted for budget excess, their causes, and relations omitted with a missing
target. When a host color value is not `#rrggbb`, the render core does
not use it: a named color is drawn in its default, a catalog entry
(`palette:<name>`) or other key is left out, drawing continues, and the render
metadata's `render_warnings` holds `{"kind": "invalid_color", "name": …}`
(never the value). The Score version warnings (`newer_score_version`, `unsupported_score_version`, `score_version_mismatch`; §2.1) add three more. The making processes (§13.5) add seven kinds, each with the
`instruction_index` it concerns: `process_scrape_residue_small`,
`process_reserve_unused`, `process_reserve_covers`,
`process_dropped_on_arc_pair`, `process_reserve_too_complex`, and, in Compat,
`process_scrape_kept` and `process_reserve_kept` with a `reason`. The Web,
Android and macOS/iOS give each kind its own words. Hosts show it with the work and log it: the Server logs it
for every render, keeps it in a pipeline work's diagnostics (only when there is
one) and returns it from `/api/render-score`, and the Web lists it among the
work's diagnostics. When the core will not draw a saved Score again, the Server
answers 422 with the core's stable code, which the Web states in the page's
language, and logs the core's own reason. The engine id is
`render_engine_id: "default"`; the implementation and saved works own the
current `render_engine_version` (§2.1).  The full catalog `map` / `swatches` / `palette`
snapshot is not duplicated in render JSON because `render_color_map` is the
concrete color record needed for replay and audit.
`render_hash` is the work-edition identifier; what it is derived from, and why
the build number and the Score-side seed stay out of it, is in "Separation From
the Render Engine" below.
`render_platform` is the device that drew the work (`server`, `android`,
`apple-macos` or `apple-ios`, spelled as a work pack header's `producer.host`)
and `render_build_number` is the build number of the app on it; each device
numbers its builds separately, so the two are always read as a pair
(2026-12-07). A render answered by the Server and a work the Server saves record
`server`; an imported work keeps the pack's values. Both are facts of the
drawing: a child never takes its parent's, and neither is part of identity
(`rh3`). The Web shows `render_platform` in the JSON tab's wrapper, outside
`score`, and shows the build with its device in the generation info, the
lineage details and the contact sheet. A work the Server saved before registry
v13 gets `server` once during that migration when it has a build; a work
without one stays empty.
`score.canvas` remains the score-level canvas instruction, while
`render_canvas_aspect` records the canvas aspect actually used for this rendered
artifact.  From v2.13.14 the two may disagree: the old Stage 2 was told which paper it
composed for, and what it declared is kept as the record of what the composition
was built for, while the paper actually performed on rides in
`render_canvas_aspect*`.  Works saved before that version carry the requested
aspect in both.  A redraw reads the performed paper from the work's row, so an
old work redraws exactly as it did.
`render_canvas_aspect_id` is the explicit canvas aspect identifier for new
metadata, and `render_canvas_aspect_ratio` records the actual rendered
width/height ratio as a number.  `render_canvas_aspect` remains for
compatibility; old records can be backfilled in responses by deriving the new id
and ratio from it.

### 3.2 What Is Separated Out as an Extension

- the **Nature plugin** (rain, leaves, water, wind, and the like)
- concrete vocabulary such as a **bamboo extension**

**The principle: do not pollute the core.**  Every concrete or culturally
specific vocabulary is offered in a form that can be added as an extension.

### 3.3 Vocabulary Principles

Technical pen is added within Saijiki v5; `technical-pen` is the same English word. A Score using it requires 0.27.0. Dense, bleeding, sweep, brushmarks, grain, stipple, mezzotint and incompatible texture and process words are omitted with reasons while the other words and shape remain.

Plugin names cannot claim a core word, and each visible name belongs to only one word in a catalog.

Saijiki words and the grammar's modifiers are shared by the writer, the reader
(the sends that write the instructions), the compiler, and the renderer. A word is added, moved, or changed
under these principles (author's ruling, 2026-09-29).

The Web Saijiki previews follow the current categories too. The nine surface
words each draw a distinct face inside the same contour; only empty leaves it
unmarked. Sweep shows two passes, each one film of merged bands (render engine
90; the film's opacity is the surface opacity default 0.28 times the handling
factor, 1 for moderate, 1.35 for dense and 0.55 for faint, times 0.5 for the
bands and 1.2 for the film, so 0.168 when moderate; the tool's opacity is not
used), and brushmarks shows its bands laid one by one at 0.5, darker where they overlap (render engine 91). Bilingual
handling previews compare the same pencil stipple: moderate on the left,
dense, moderate or faint on the right, relative to that tool. Mark counts and
positions stay fixed so density is not confused with opacity. The four
fineness words and underpainted also compare the same stipple, the default on
the left (render engine 89's factors): fine-grained lays dots of half the size,
four times as many, and coarse-grained dots of twice the size, a quarter as
many (the same cover); packed and sparse lay dots of the same size, four times
and a quarter as many. Underpainted paints the tool's colour on the right and
lays the dots over it 45% toward white, twice as strong (up to 0.75). These are
explanatory drawings and do not change performances of saved Scores.

- **Draw what is written**: every word of the visible DDL is drawn as written.
  The compiler, lowerer, and renderer never reread a word as another word or
  value because of its pairing or its neighbors (for example, a surface given
  faintness is not drawn as one without it). This is the same reason §8.4
  stopped rereading a written position as a focal candidate.
- **Correct a bias in the vocabulary**: when the reader's choices lean toward
  particular words or pairings and narrow the range of expression, look for the
  cause in the Saijiki's words, categories, and descriptions and in their
  projection (the work plan vocabulary, the capability matrix, and the response
  schema), and correct it there, not with a rendering adjustment and not with a
  hidden dictionary outside the Saijiki. **The Saijiki is still never made a
  characterless, neutral list**: a fully neutral vocabulary is artistically
  meaningless, and the choice of a limited vocabulary is itself what gives the
  works their world (§1.1).
- **One word, one meaning**: one Saijiki word (a category and spelling pair) has one meaning. The same spelling may stand in two categories only when its syntactic place determines the category (the ground sentence “Mezzotint.” and the shape modifier “mezzotint circle”), both name the same technique, and the author decides each word individually (mezzotint, from Saijiki v4 on). Surrounding words do not determine its meaning.
- **A word sits in the category of its nature, and its name says its
  meaning**: surfaces name techniques for a surface; movements name the shape
  of a mark's sway.
- **Carry a change through structure**: a word changes in its owner (the shared
  Saijiki asset or the grammar's modifier table) and reaches the reader through
  its projection into the work plan vocabulary, the capability matrix, and the
  response schema. Changing only the instruction text is not a change of the
  vocabulary.
- **Raise the version and migrate**: changes to a word's form, meaning or category raise the Saijiki version; the current asset is `inku.saijiki.v5`. Read a saved document under its old edition and overwrite each word once with the new edition's word. When no word has the same meaning, use the near word chosen individually by the author and retain its position in the migration result (for example dash-dot → dashed, slightly small → small). Saved Scores and SVGs are not rewritten, so saved pictures do not change. This migration creates no new variation and is separate from §12.8 re-normalization. Saved Macro definitions are rewritten and their locks moved to the new definitions.

V3 waxing and waning become a semicircle with a numeric rotation. Where the rotation cannot be written, they become a near semicircle and its position is recorded in `approximated_words`. Macro definition migration returns JSON paths of approximated semantic references in `approximated_refs`. Approximated words and waxing/waning rewrites can change the semantic document and thus other random choices in the same work. For a mark that writes packed or sparse alone, the semantic digest uses the v3 fineness slot and stays the same as v3; a mark that writes both size and packing uses separate slots.

Saijiki v2 (2026-09-29) removed the exceptions of v1: English `large` for both
an amplitude and a size, the surfaces `dense` and `faint` (adjectives) and
`pale ink wash` (a material), the movements `slowly` and `quickly` (a number of
waves), and the work plan values `fine`, `large`, and `solid` and field name
`place`. There are no exceptions now.

Saijiki v3 (author's decision, 2026-10-31; DDL 29, DDL engine 75) reorganised
the touches. Tools used little and drawn alike were merged (rotring into pen,
crayon into chalk, fine-brush and thick-brush into gouache, burin and drypoint
into etching), and painting tools that were missing were added (oil pastel,
watercolor, painting knife), turning twelve words into eleven. The other
categories are as in v2. Saved documents and macro definitions rewrite each
retired word once into its new word. A width word moves to the new tool's step
whose width is nearest the original (for example, rotring becomes thin pen,
thick-brush becomes thick gouache, thick thick-brush becomes extra-thick
gouache, and burin becomes thick etching; widths in §13.4). Where a width cannot
be attached per tool (a macro parameter, a sequence of tools), only the tool
word changes and the migration reports the place (`unassociated_tools` for a
document, `unadjusted_thinness` for a definition). A v1 document takes the v1
rewrite and the tool rewrite in one pass and becomes v3. The six retired values
in saved Scores (`rotring`, `crayon`, `brush_thin`, `brush_thick`, `burin`,
`drypoint`) are not rewritten and replay as they were drawn (§13.4, §13.5).
Only a work that uses one of the five new values (`gouache`, `watercolor`,
`oil_pastel`, `painting_knife`, `etching`) becomes Score 0.24.0. English also
reads `oil-pastel`, `painting-knife`, and `watercolour` as the same words; these
are spellings, not aliases for retired words.

Saijiki v5 (2026-12-15; DDL 40, DDL engine 86) moved position, angle, proportion and size from words to numbers. It no longer reads four categories — angles (8 words), places (11), proportions (4) and sizes (5) — and ten relation words (along, not touching, cutting, between, touching, connected, resting on, inside, overlapping, crossing). The only relation left is mirroring, so the Saijiki holds 81 words in 13 categories and one relation word. Saved documents and macro definitions rewrite each retired word once into its new form. The targets are:
- A position word becomes a quoted phrase: `中心に` becomes `「中心」（横1/3〜2/3、縦1/3〜2/3）に`, and `右下に` becomes `「右下」（横0〜1、縦2/3〜1）に`.
- A size or proportion word becomes numeric dimensions: `小さな円` becomes `直径0.12の円`, `大きな円` becomes `直径0.36の円`, `縦長の四角` becomes `幅0.12、高さ0.24の四角`, and `全幅の線` becomes `長さ1の線`.
- An angle word becomes a numeric angle or two points.
- A word that cannot be decided (`斜めの線`, `隅`, and the like) becomes an empty parenthesis, `「斜め」（）に`, and the placement helper places it when drawing (§12.17).
- A relation phrase other than mirroring (`前の円に沿う線` and the like) is not rewritten and stays an unreadable phrase.

Saved Scores and SVGs are not rewritten, so saved pictures do not change. Macro definitions and a work's lock move to the new definitions, as above. A word of v4 or earlier written in new DDL is diagnosed as an unreadable phrase (`unresolved_clause`) and has no effect. The details of the diagnostic are in manual reference §4.2.

---

## 4. Plugin Model

In this section, a plugin means a data-only **vocabulary macro** invoked explicitly by a bracketed name such as `{young leaves}`. Only the migration function reads the old `Nature.YoungLeaves` spelling; drawing does not. It is not an external code hook. Canvas is a shared-core host option and a Render Engine Pack replaces the drawing core; neither is a plugin in this sense.

### 4.1 Why the Plugin Model Is Designed From the Start

DDL designs the plugin mechanism **from the beginning rather than adding it
later**.  The reasons are:

**To keep the core pure.**  Concrete vocabularies such as the Nature plugin
(rain, leaf, water, wind) are already ruled out of the core.  That ruling assumes
that a plugin mechanism exists from the start.

**To make the boundary with the core explicit.**  What is core and what is
extension.  If that line is drawn late, the line itself becomes vague.

### 4.2 The Emacs Lisp Lesson

Freedom in a plugin system cuts both ways.

**The cost of free extensibility like Emacs's**
- the boundary between core and package is vague
- packages collide with each other
- the core itself swells as extensions pull on it
- the learning curve differs per person, which weakens it as common ground

### 4.3 Five Principles

**Principle 1: a plugin is limited to a macro over vocabulary.**
It cannot add a new primitive.  It cannot add new syntax.  It only names a
combination of existing core words.

**Principle 2: a plugin cannot change the core.**
No plugin can rewrite what "place" means.  Core vocabulary is immutable.

**Principle 3: a plugin is referenced explicitly.**
Its name is enclosed in braces, as in `{young leaves}`. The bare vocabulary
space stays unpolluted. Only the migration function reads the old `Nature.YoungLeaves` spelling; drawing does not.

**Principle 4: a plugin stands alone.**
Plugin A may not depend on plugin B.  With no chain of dependencies, installing
and removing are independent acts.

**Principle 5: the core alone can write it.**
Every plugin expands into semantic nodes composed only of core meaning. A plugin
is shorthand, not a new capability.

### 4.4 Ownership of Canvas and Vocabulary Macros

The canonical owner of Canvas is the shared-core `inku.canvas-format-registry.v1`, not a vocabulary plugin or a system plugin. Canvas selection is a resolved host option outside visible DDL and MacroInvocation / MacroDefinition. The same DDL can be used on different canvases. A host boundary with no selection may choose `square` as its host default, but that does not mean the DDL compiler inserts `square` as a semantic fact. The host carries the selection through Score / render context / history, and the Renderer resolves SVG `width`, `height`, and `viewBox` (§19). The canvas selection is the paper, apart from the ratio a DDL declares (`Score.canvas.declared_ratio`, DDL 26); a host writes the paper's ratio into a new DDL as its first sentence (§19).

The current runtime's `plugin_storage["canvas-aspect"]`, `canvas_aspect` request alias, stored `Score.canvas` / `render_canvas_aspect*`, system / user plugin directories, and plugin-status / enable controls remain as legacy compatibility operations. They permit reads, updates to the enabled state, and deletion of legacy plugin documents that carry no definitions. The API that created, updated, and read plugin documents, and the settings editor, are retired (2026-09-28, I-703). The settings screen marks a document that switches a bundled package as used for drawing and any other as not used for drawing, and shows its words (name, aliases, surfaces, notes, preview) read-only. A document that switches a bundled package cannot be deleted (409). That does not make them semantic authority or a new MacroDefinition authoring / loading API. Storage and API compatibility remain for saved settings and catalog discovery; they do not execute the old semantic decision layer. If the completion send receives canvas through the current compatibility path, it is host-resolved composition context, not visible-DDL metadata. It does not rewrite DDL coordinates, words, or canonical meaning.

### 4.5 Expansion Through MacroDefinition

The two description routes offer up to eight words by default, in order: words braced by the author, words in the DDL under review, then names appearing in the description. Both languages' primary and other names are matched. Only the first summary sentence, at most 100 characters, is shown; definition bodies are not sent. The run records the reasons and words omitted by the limit.

A scene word’s line lists the colors its marks use. Marks without a specified color use black or white according to the ground. Words with a color parameter or no marks list no fixed colors. The prompt asks for shape words when the description specifies a color missing from the line, a place touching another thing, or a size compared with another thing. Words explicitly written in braces always take precedence.

Writing and review show how many sentences a scene word uses toward `max_sentences` if it can use at least 10 sentences with the count omitted. The upper bound sums marks inside components and uses the maximum number of repetitions. For words whose cost varies with count, the line gives the maximum without a count and the cost per item plus any fixed cost with a count. If the cost per item varies, the line gives the maximum with a count instead.

A vocabulary plugin is a data-only macro that gives a name to a combination of core vocabulary. A visible invocation uses braces, as in `{young leaves}`; only the migration function reads the old qualified form; drawing does not. Definition version / canonical digest, document / compiler identity, and source / generated provenance are stored in a sidecar lock rather than authored as DDL metadata. Read caller coordinates, dimensions and corresponding arguments as measurements under §18.1. Decimal literals in definition JSON and dimensionless arguments keep their previous grammar.

Every domain uses the versioned `inku.macro-definition.v1` or `inku.macro-definition.v2`. There are no domain-specific Tree / human / water grammars, per-plugin parsers, or plugin code. The compiler resolves and locks the visible invocation, binds closed typed parameters, then performs late expansion without an LLM into semantic nodes from the attested composition seed and caller-owned finite bounds, rejoining ordinary typed lowering. The Renderer does not understand plugins; it receives only the later ordinary Score. On the Description path the model sees the selected names, short descriptions and accepted words; MacroDefinition bodies and expanded DDL are not sent. An unknown or ambiguous qualified term in direct DDL is never filled by a hidden LLM fallback; that sentence alone is omitted, the rest is drawn, and the author is told why (§4.12).

Inline and continuation forms that resolve uniquely to the same subject and explicit instructions have the same source-independent canonical meaning. With the same drawing conditions, policy / definition identity, and attested seed, surface sentence splitting or anaphoric syntax alone does not change a macro seed or effective meaning. Unknown, ambiguity, and conflict are not guessed equivalent; meaning-bearing relations, order, quantity, attributes, actions, parameters, and genuine multiple macro invocations remain. This rule does not guarantee general word-order exchange or graph isomorphism.

Meaning bound to a declared parameter is read from the expansion result. Attributes left on the outside of an invocation become source-owned diagnostics without reimplementing parameter binding. When OmitAndContinue omits only an unbound appearance field, existing color, touch, continuity, and surface values in the MacroDefinition remain. Unused parameters stay accepted; this adds no parameter defaults, optional parameters, or new whole-invocation conversion semantics. The one exception is a parameter that receives the word's count (§4.6): the definition decides it when a call writes no count.

At this boundary the Renderer needs to know only core meaning, while a plugin cannot add primitives or syntax or rewrite core semantics. Plugins cannot depend on other plugins, so installation and removal remain independent.

### 4.6 Generic MacroDefinition v1

V2 adds an `id`, Japanese and English `names`, and `kind`. An object word has an `aspect` and optional `counter`. V1 canonical bytes and digests remain unchanged. Unbound caller position, size, angle, and similar fields are omitted individually with `UnboundMacroCallerMeaning`, retaining the scene body. The outer placement consumes a numeric range (§4.14).

A Transform containing only Anchors uses the center of their resolved bounding box. A single Anchor is its own center. When drawable shapes are present, the existing combined drawable-shape bounding-box center is used, and Anchors follow the same transform.

The current consumer accepts rotation plus `scale_x` / `scale_y` and `translate_x` / `translate_y`. Only finite values are accepted; negative scale reflects and zero scale degenerates. It transforms child geometry only: scale about the exact combined child bounding-box center before rotation, rotate about that same center, then translate by a normalized-canvas-axis delta. Shape geometry and spacing change while stroke width and grain pitch remain fixed. General affine transforms compose inner to outer. If placement is determined during performance, that placement resolves before the bounding box is computed. A `group` is transparent structure that carries the range, references, and ownership; it creates neither placement nor a drawing instruction.

Transform reaches both count-one actual Scores and compact repetition recipes. Score 0.5.0 `transform_groups` retains the range, rotation, scale, translation, and original instruction indices of numerically fixed members. Rotation-only Score 0.4.0 groups, saved 0.1.0 / 0.2.0 / 0.3.0 Scores, and versionless artifacts retain their existing compatibility. An empty group list stays off the wire; `surface_intensity` is valid from Score 0.3.0 onward. The shared lowerer selects the minimum Score version required by the representation: flat compatibility without an explicit path connection remains Score 0.9, resource-aware compact recipes start at Score 0.10, and only works carrying a mirror relation require Score 0.15. Score 0.8.0 direct `placement_groups` place one contiguous source-order member range once. Each Macro is one placement member, retaining its body positions, internal counts, Transforms, Anchors, and ownership ranges. Outer Macro repetition is stored separately in `repetition_groups`, so inner and outer counts and ordinal namespaces do not collide. Group-level repeated actions reach compact recipes under the count rules below. Omitted internal placement uses `overlap`, which aligns bounding-box centers; explicit “place in a row” retains `horizontal_source_order`; explicit “overlap” uses `overlap`; scatter and tile use `scatter` and `tile`. The group bounding-box center moves to one named region resolved from the performance seed, retaining each member's owner, count, seed, and geometry. An omitted line-up count is one for every member. Scatter and tile preserve explicit counts and divide the remainder up to a total of eight evenly among omitted members, assigning any remainder to earlier omitted members in source order. Each omitted member receives at least one, even when explicit counts plus those minima exceed eight. The same rule applies when all counts are omitted: nine listed kinds receive one each. Fully explicit counts are not topped up to eight. Line-up and place assign one only to omitted members. External Connected, Touching / Along / Cutting, and NotTouching / Between attempt one whole-group translation while retaining transformed geometry, direction, and named or numeric placement authority. NotTouching retains the existing gap and Between the existing recipe based on the two prior bounding-box centers. Failure records an error, removes only the relation, and leaves the group at its original transformed placement. Numeric fixed members, legacy Stop input, and owners, original indices, seeds, and lost references retain their rules. `compile_ddl_to_score_with_resources` and `render_with_resources` are the shared-core entrances used by the normal Server, Web, and Android paths. Saved Score and history retain the format compatibility needed for reading and replay.

An Anchor is a non-drawing reference point for line connections, with an explicit `place` or paired `position_x` / `position_y`. Anchor `place:center` means the single canvas-center point (0.5, 0.5), distinct from the central region a drawn shape at `center` uses. Other named positions use the existing placement regions. On a canvas that is not square, an Anchor's position is measured on the short side like a numeric one, and a named position picks its point in the same frame a drawn shape's named position uses (render engine 87). Score 0.6.0 stores `anchors` separately from drawing instructions, and `target_anchor_index` names a Connected target. Original references, ownership, drawing order, and seeds remain intact; Anchors follow the translation, scale, and rotation of their enclosing Transform. Numeric-position authority and legacy Stop-input compatibility remain, but a recoverable relation failure records an error, removes only its relation, and does not stop drawing. A missing position is not filled from nearby shapes or the invocation position. Saved Score 0.1.0 through 0.5.0 and versionless artifacts retain their compatibility.

A Macro Connected relation may name a prior Line as `from` and explicitly provide a numeric `target_path_position` expression. Its finite value lies from 0 to 1: zero is the Line start, one its end, and intermediate values interpolate uniformly by sample order along the performed centerline. The Line need not be immediately adjacent; its original reference within the Macro is retained. The connected source follows existing position authority and aligns its endpoint with that point. Connection resolution and final rendering share the same centerline, including variation, and common outer transforms move it together with the attached source. The numeric field alone selects Score 0.11.0. A `target_endpoint` or `ink_spread` selects 0.12.0; the `"interior"` selector described below selects 0.13.0. With none of these fields, outputs retain flat 0.9 or compact 0.10. Flat 0.11 does not require a resource snapshot, while compact 0.11 retains the existing caller-owned resource contract. General Along, adjacency for Connected without a path position, and Touching closure remain unchanged. Invalid or omitted targets produce a diagnostic and remove only the relation while other drawing continues.

Ordinary DDL of Saijiki v4 and earlier accepted `connected/connects to [the] start/end of [the] [previous] line/arc` (v5 ordinary DDL does not read it; it remains for the connections of saved Scores and as a relation inside macro definitions) to select only the target endpoint of an existing previous reference. The current shape always uses its canonical start, preserving Line from→to and Arc angle_start→angle_end identity. The existing endpoint-free connection remains prior end to current start. `target_endpoint` and `target_path_position` cannot coexist. A Score carrying `target_endpoint` or `ink_spread` uses at least 0.12, or 0.13 when it also carries an interior selector. Existing fields in versions 0.9, 0.10, and 0.11 keep their prior meaning.

Ordinary DDL of Saijiki v4 and earlier accepts `connected partway along the previous line/arc` to join the current start to a point on the prior Line or Arc, excluding both ends (Saijiki v5 ordinary DDL does not read it; it remains in saved Scores and as a relation inside a macro definition). `partway` belongs to places (up to Saijiki v4) and is not an alias for center. Score retains `target_path_position:"interior"`; performance chooses a position strictly inside the path using the existing instance identity and performance seed. The same Score and performance seed reproduce the same contact on the actual varied centerline, including outer rotation, reflection, and translation. This does not align tangents or resize the shape. Macros use the same `target_path_position:"interior"` selector. Only works carrying this string require Score 0.13. Existing numeric expressions and numeric Score positions retain their Line-only 0–1 range and interpolation. Combining the selector with an endpoint or targeting an anchor is an invalid relation.

`Mirrored with the previous shape` belongs to relations: the two shapes have mirrored positions and orientations across the axis between them. It applies to a complete Macro, such as a leaf, or an ordinary group as well as a single shape. The axis is the perpendicular bisector of the two positions resolved by existing placement. The target and follower positions stay fixed while omitted follower dimensions and overall orientation are resolved from the reflected target. Explicit shape, dimensions, direction, color, tool, and surface remain authoritative. Incompatible corresponding shapes or explicit facts, or coincident positions with no defined axis, produce a diagnostic and remove only the relation; other drawing continues. Inner layouts and transforms precede mirroring, followed by shared outer transforms. Explicit outer nonuniform scaling remains in force without another reflection of the final image. Each shape retains its own performance seed for material variation. Only works carrying the new `mirror_relations` require Score 0.15. The relation refers to existing standalone instruction, standalone Macro repetition, placement member, or placement group boundaries.

Fluctuation parameters keep asset category `variation` and may constrain candidates with an optional closed `dimension`: `amplitude`, `frequency`, `quality`, or `spread`. For example, `{"type":"semantic_ref","category":"variation","dimension":"amplitude"}`. Other categories cannot specify a dimension. Omitted / None preserves legacy category-only matching and canonical bytes / digest; Some participates in the definition digest. Flat Emit uses `fluctuation_amplitude`, `fluctuation_frequency`, `fluctuation_quality`, and `ink_spread`, each carrying an existing `SemanticRef { category: variation, id }` from its dimension. A field name does not change semantic identity. Definition validation, component `use`, binding, and execution boundaries share the same seven-word current classification.

The legacy `variation:trembling`, `variation:blurring`, and `place:middle` IDs v1 accepted for saved MacroDefinitions are rewritten by the Saijiki v2 migration to `swaying`, `ink_spread:bleeding`, and `center`, and v2 does not accept them (author's ruling, 2026-09-29). The Pink sway blurring drew is no longer reachable from DDL and stays only in saved Scores. Body changes receive a new definition version and digest, and saved configs are never rebound to the current catalog definitions. A Saijiki version migration (§3.3) is the exception: it rewrites saved macro definitions into the new version's words and moves the locks works hold to the new definitions (author's ruling, 2026-09-29). A lock moves only from the digest its definition was saved with, computed with that definition's words read in the retired edition; a supplied definition of the same name and version with another digest is another definition, and the document is refused (`lock_digest_mismatch`) rather than rebound to it. For old works that kept a lock without saving its definition, the core holds the built-in Nature definitions earlier releases shipped (`core/crates/inku-app-logic/assets/nature-historical-definitions.json`, the same bytes as the Server's table) and, only when no supplied definition matches, moves the lock to the one of them whose digest it names; a name and version alone never choose one. A definition moved from the table comes back in the document answer's `recovered_definitions`, and a host that saves definitions with its works saves it (2026-11-01). The migration operation itself keeps a definition's version and changes only its digest (the current bundled `Nature.leaves` is 2.1.0 with count parameters below, except `AutumnLeaves` at 2.0.0).

Every declared parameter remains required. Declaring three parameters and supplying only one value produces a binding error such as MissingCompatibleFact. Declaring only an amplitude parameter and delivering it to Emit lets the same resolver in §13.6 resolve the other two slots. Undeclared caller overlays, guessing three slots from one generic variation field, and optional parameters are not introduced.

The only exception is a parameter that receives the word's count (author decision 2026-09-28, I-702). A count written on a word (`｛若葉｝を10枚`, `Place 10 {young leaves}`) stays an outer repetition of the whole word unless the definition declares that it receives it. A definition takes it as its inner count by declaring an integer parameter such as `{"type":"integer","receives":"count","minimum":1,"maximum":12,"omitted":[4,5,6]}`. Only one top-level parameter may declare it, never a component parameter. `minimum` is at least 1 and at most `maximum`; `omitted` is a nonempty list of distinct integers inside the bounds. An integer parameter without `receives` carries none of these fields, and its canonical bytes stay the bare `{"type":"integer"}`. Only a standalone number written on the call binds to it, never a sides modifier, and the parameter then owns that count, so it does not also repeat the word. A call that writes no count takes one of the `omitted` choices, selected deterministically from the call's attested seed and the parameter name. A count outside the bounds omits only that call with the `macro_binding_count_out_of_range` diagnostic and draws the rest; it is never clamped silently. This diagnostic is not a hole offered to LLM completion. In bundled `Nature.leaves` 2.1.0 every word but AutumnLeaves declares it (author decision 2026-10-01). YoungLeaves, FallenLeaves, and WitheredLeaves take their leaf count (1–12, 1–16, and 1–8; 4–6, 8–12, and 2–4 when omitted), SummerLeaves the leaves on its branch (1–12; 6–8 when omitted), and Undergrowth and WitheredGrass their number of clumps of three to five blades (1–3; one or two when omitted; each clump's blade count comes from the seed). AutumnLeaves draws the lobes of one maple leaf, so it declares none, and a written count stays the number of maple leaves through the outer repetition. The copies of an outer repetition are not stacked in one place: they become one member of a placement group that lays them out once (author decision 2026-10-04, I-708). No action, placing, scattering, and drawing use `cells` (Score 0.19.0, recipe `{"kind":"cells"}`), which cuts the canvas into cells sized to the largest performed copy (laid from the canvas's top-left corner, on a canvas that is not square too; render engine 86). Each axis has as many cells as fit the copy, at least one and at most the number of copies. The performance seed gives each copy a cell of its own and shifts it inside its cell without leaving it. Only when there are more copies than cells are the cells used again in the same order, so copies overlap. A copy's size follows its shape after relations have moved its parts, so it is not resolved at compile time. Lining up and tiling use the group layouts `horizontal_source_order` and `tile`. A call with a position, a fill, an order, or a relation, and a call that a mirror takes as its target, keeps the outer repetition as before. The optional `counter` (`flat`, `long`, or `general`) names the kind of thing counted and decides only the Japanese counter a printed count takes (枚, 本, 個); it never changes what the count means. The underdrawing of filling the plan passes a count written in a description to its plugin (§12.6).

`inku.macro-definition.v1` has closed typed parameters, definition-local `components`, and only the shared operators `emit`, `use`, `group`, `anchor`, `relation`, bounded `repeat`, typed `transform`, and deterministic bounded `vary`. It forbids arbitrary code, I/O, unbounded loops, recursion / component cycles, filesystem / network / clock / environment access, external-macro dependencies, and generation of raw SVG / Score / Renderer instructions. Expansion is effect-free and returns deterministic semantic nodes with source / generated typed provenance from the attested composition seed and explicit bounds.

A finite cyclic selection is written as `{"expr":"cycle","items":[{"expr":"integer","value":1},{"expr":"integer","value":2}],"index":{"expr":"local","name":"i"}}`. A non-negative integer index wraps by the list length and selects one item from a homogeneous list. Empty lists, mixed types, and non-integer indices produce definition diagnostics; negative runtime indices produce evaluation diagnostics. This preserves the repeat count, including odd counts, while expressing alternating colors or ordered positions. The selected value retains its exact-decimal or semantic-ID type and canonicalization and is evaluated within the existing budget. It introduces no new randomness, general arithmetic, or external effects.

Exact decimals use a closed typed expression such as `{"expr":"exact_decimal","value":"0.240"}` and the same ExactDecimal representation as ordinary DDL. The original definition retains its spelling; canonical identity normalizes `0.240` and `0.24` to the same value. Existing `number` / `Number(f64)` meaning and definition bytes remain unchanged, and exact values are never reconstructed from f64. Literals, declared parameters, locals, components, and finite choices preserve the exact type. This adds no general arithmetic or implicit conversion into numeric ranges or transforms.

Declare a parameter with, for example, `{"type":"exact_decimal","dimension":"radius"}`. The optional dimension is closed to `radius` / `diameter` / `length` / `side` / `width` / `height` / `chord` / `sagitta` / `position_x` / `position_y`. Binding matches explicit caller dimensions and values uniquely and completely; parameter names imply no meaning. An omitted dimension matches only a standalone number without a dimension. A clause mixing an ordinary primitive with an exact-parameter Macro retains the existing unsupported numeric-ownership boundary and reports an ambiguous assignment; separate clauses are unaffected. Compound width/height, chord/sagitta, and X/Y facts transfer only when every component binds to the same invocation, retaining the original keyword and decimal provenance.

Flat Emit fields with those names accept exact values. `width`+`height`, `chord`+`sagitta`, and `position_x`+`position_y` require both components; missing or mistyped values produce diagnostics. Numeric position and named `place` have separate authority and cannot silently overwrite one another. Dimensions and positions reach the ordinary DDL resolver, including diagnostic recovery to the smaller overlapping size. Definition literals belong to their generated Emit and do not receive fabricated source spans. Count-one/place reaches actual Score; repetition reaches the resolved plan and leaves instance generation to later materialization.

The current finite consumer that reaches an actual Score projects each complete `emit` as one instruction into the same semantic input used by ordinary DDL. It also traverses nested `group` containers that carry no placement or transform in their original order, retaining generated ownership and reference IDs already resolved in lexical scope. A Group does not create placement, coordinate transforms, or drawing instructions of its own. `shape` is limited to `line` / `circle` / `ellipse` / `cloudform` / `square` / `triangle` / `polygon` / `arc` / `point`, `movement` must explicitly be `place`, and `place` accepts the explicit `center` / `top` / `bottom` / four edges / `corner` regions in §18. `color` / `touch` / `continuity` / `surface` / `angle` may carry an existing ID from the category of the same name; omission uses the ordinary lowerer's same defaults. Angle uses the same resolver; Point rejects an explicit angle because it has no orientation. `thinness` accepts `fine` / `extra_fine` / `thick` / `extra_thick`, and `relative_scale` accepts the closed core values `slightly_small` / `small` / `very_small` / `normal` / `slightly_large` / `large` / `very_large` / `extra_large` / `huge`. Size uses ordinary DDL normal geometry and its existing factor exactly once, keeping explicit `normal` distinct from omission. `count` reaches the current Score only when omitted or `Integer(1)` and `Number(1.0)` is not treated as equivalent. The consumer adds no field aliases or raw Score fields and does not recover decimal meaning from an `f64`.

The macro head is joined exactly across its source instruction slot, source invocation ordinal, locked definition, and expanded invocation. An Emit's `place:center` resolves to the same central region as in ordinary DDL. Multiple complete Emits replace the head in their existing order as ordinary instructions; an origin through `use`, bounded `repeat`, or `vary` is not itself a rejection. Output instructions correspond in order to either a direct source slot or generated provenance. Adjacent bound Emits in the same Macro and original generated order deliver `connected` / `touching` through the same checked relation rules as ordinary DDL, preserving original reference order, ownership, and numeric-fixed or named-movable position authority. Touching joins both Line / Arc endpoints with the existing Arc reconstruction and fixes explicit relative scale (including normal), dimensions, and chord direction. `not_touching` and `between` also reach the shared checked performer from adjacent bound Emits in the same Macro. NotTouching retains the existing Medium gap, while Between retains the existing recipe using the bounding-box centers of the current Emit's immediately preceding Emit and the Emit before it. Named and noncenter placement is movable; numeric placement is fixed and is never overwritten. Between's `from` is the immediately preceding Emit, with the one before it retained as its second reference and with both owners preserved. `along` / `cutting` also reach the same checked performer from adjacent bound Line Emits, using named-movable or numeric-fixed position authority and the direction/dimension rules in §14.4. Adjacency includes unbound Emits in the original order, and an omitted from or either Between reference never retargets to a survivor. Regardless of legacy Stop or OmitAndContinue input, an incomplete Emit, unknown key, category or type mismatch, unbound caller fact, or expanded unsupported Transform axes / an unpositioned `anchor` / unsupported `relation` omits its established minimum field, Emit, subtree, or invocation with a diagnostic and continues the remaining Score. Unrelated siblings, including those inside Groups, remain in source and generated-provenance order. A missing reference omits only the relation while retaining its original dependency and any independently drawable Emit; it never retargets to a survivor. No child Emit is extracted from an unsupported structural subtree, and adjacency is not created across an unsupported subtree. An unused parameter or unreferenced Emit binding ID alone is not rejected.

An unbound caller action does not omit the entire Macro invocation. Only the outer action is omitted as `macro_caller_field { field: action }`, retaining its original owner, spans, and reason while preserving the definition's Emits, transforms, counts, order, seed, and provenance. The outer action is neither distributed into the body nor interpreted as a different action. A word repeated as a whole (a count of two or more) is the exception: its caller action lays out the copies' placement group and is not omitted (§4.6, I-708). This does not grant unconditional recovery for other unbound caller fields; exact-join integrity failures and the absence of drawable residual content still stop execution.

Repeated Direct and Macro plans retain checked Connected, Touching, Along, and Cutting intents symbolically, including the verified original target and position authority. This does not materialize instances.

Macros execute in invocation order after meaning resolution. A mention used only for anaphora does not execute twice or shift the semantic ordinal of a later macro. Source occurrence ordinal remains separately for ownership and provenance. The original sentences and rhythm, source spans, continuation edge / target, all bindings, and source / generated provenance are retained and verified. A full compiler-lock digest that includes them is an attestation of source integrity; equivalent expressions need not have the same digest. Source-record differences do not enter meaning selection, while source alteration is rejected.

The old `.inku-plugin.md`, `fires_on`, localized expansion templates, and old Stage 1.5 / Stage 2 expander are retired as the semantic canon for new plugins. The compatibility importer returns a `legacy_plugin_format` warning and a per-macro `Imported | Omitted` outcome instead of failing the whole application. Old works prefer their stored Score / expanded artifact; the old expander is not a permanent fallback. An `Omitted` macro with no artifact must not silently render partially or turn into a different figure.

The shared Rust compiler foundation exists through parse / validation / identity / lock / binding / deterministic expansion and carries the finite Emit subset above, including placement-free Groups, through the ordinary lowerer to an actual Score. The normal Server, Web, and Android runtimes and bundled package catalog are connected. The Server installs an `inku.plugin-package.v2` (one JSON of MacroDefinition v2 definitions, bilingual notes and examples, and Saijiki display, also accepted and exported as a ZIP with the PNGs of its pictures) that an administrator adds from the Web only after it passes three checks — its shape, the shared core's definition checks, and drawing its examples — and puts it in a new work's catalog ahead of the bundled editions (`PLUGIN.md` §5.1). Saved works redraw from copies of the definitions they used. Android has no user-package loader yet. macOS has a settings package loader and follows the current Saijiki and names. `PLUGIN.md` is the current authoring guide governed by this section; it must not treat an unimplemented loader or directory-addition procedure as authority.

Visible source thinness and size bind only a unique complete assignment to parameters explicitly declaring the matching `SemanticRef` category. Size uses the existing modifier-before-head syntax, also recognizing a qualified Macro head. Core values carry no Saijiki asset metadata; their original span, clause, atom, parameter, and definition remain attached, and ordinary entity modifiers do not consume them again. Literals, outer parameters, and definition-local component parameters rejoin the same Emit fields and ordinary lowerer. Missing or ambiguous binding follows the existing upstream error policy; undeclared caller facts follow the existing lowering policy. A bound parameter alone does not become a new continuation predicate, and undeclared attributes do not automatically overlay or fan out. Source or owner integrity failures stop both modes.

### 4.7 Separation From the Render Engine

A vocabulary plugin is a macro over core vocabulary; it is not a way to replace
the drawing core.  The drawing core carries a heavier responsibility and is
treated separately, as the **Render Engine**.

A render engine is the boundary that takes `JSON Score + render options +
server-owned color metadata` and returns `SVG + render metadata`.  In the
current server runtime, `renderer.py` is an SVG-only compatibility facade over
the default engine; a thin adapter sends one request containing the validated
Score and resolved options to the native `inku_render` binding.

The deterministic rendering core is the Rust crate `core/crates/inku-render`.
Server uses the native wheel, Android uses JNI, and the Apple clients (macOS /
iPadOS / iOS) use UniFFI to reach the same core. The Swift implementation is a
single-user standalone host that owns providers, SQLite, and native UI without
duplicating Server DDL meaning or retry decisions. Swift-specific behavior,
current implementation scope, and update rules are defined by
[`apple/SWIFT_SPEC.md`](apple/SWIFT_SPEC.md); the build guide is
[`apple/README.md`](apple/README.md). This document owns shared-core meaning.
Swift specifications and history follow Android's Japanese-canonical and
maintained-English workflow.

The canonical metadata format read by history, the JSON tab, the CLI, and the
benchmarks stays stable.  `render_hash` is the work-edition identifier; SVG
text, input text, normalized DDL, and raw LLM responses are never part of the
hash payload.

**The current form is `rh3:<sha256>` (v2.4.5).** Identity is derived from the saved canonical JSON Score, `render_seed`, `render_wild`, the render engine's ID and version, and `render_color_catalog_id`. **`render_build_number` and the Score-side seed (`composition_seed`, called `vary_seed` until v2.8.0) are excluded.** The build number is whatever sits in `web/BUILD_NUMBER` and moves for UI-only changes, so it gave a new edition ID to a drawing that had not changed by a single byte — a false difference. It stays as provenance metadata and leaves the definition of identity. The Score-side seed is redundant: a different Score already yields a different ID. **The color map (`render_color_map`) is not part of it either.** A color arrangement and a paint chosen by the description's words (§3.1) change only the map's `recolor:` entries, so pictures in different colors share an ID when the rest is the same. The lineage badge therefore says "Same Score and seed", not that the picture is the same.

> **The key name `vary_seed` in the legacy `rh2` material stays frozen** (v2.8.0). **The material of an identity ID is not its name** — changing the characters of the key would rebuild the `rh2` of every saved work. The value is taken from the renamed `composition_seed`.

**`render_wild` joined the material in engine 12; the format name stays `rh3`.** Extending the material does make a separate hash space, but **`render_engine_version` sits inside the same payload**, so a value computed under the old material always contains `"11"` or lower and one under the new always contains `"12"` or higher. The two can never coincide, so no `rh4` is needed. **This argument holds only because the engine version moved at the same time; the material must never be extended on its own.**

**`rh2` (v1.60 through v2.4.4) is retained as legacy and never recalculated.** Stored `rh2:` rows keep their values and no destructive migration runs, matching how the earlier 64-character hex hashes were left in place. **`rh2` and `rh3` are separate hash spaces and must not be compared to decide whether two works are the same edition.** The startup backfill writes `rh3` only for rows whose `render_hash` is empty. `render_hash_short` — the four-character uppercase suffix used in the UI and CLI — is unchanged across both forms.

Loading arbitrary external code is not implemented at this point.  The internal
boundary and the metadata record come first; distribution format, safety, and
dependencies get designed once a second real engine is actually needed.

### 4.8 Retired

### 4.9 Reference Vocabulary Names

`Nature.leaves` is the bundled `inku.plugin-package.v2` stored in the shared core at `core/crates/inku-ddl/assets/nature-leaves-v2/package.json` with its PNGs. It has seven scene words with ids YoungLeaves, Undergrowth, SummerLeaves, AutumnLeaves, FallenLeaves, WitheredGrass, and WitheredLeaves. The shared asset supplies their Japanese and English names, notes, definitions, examples, and pictures to the host. Server can disable this bundle but cannot delete it. Saved works replay from their locked definitions. `Bamboo`, `Nature.雨`, and `Nature.風` remain future or illustrative names, not current definitions.

### 4.10 Namespace Convention

Definitions keep a namespace and id for locks and storage. DDL writes a visible name in braces, such as `{young leaves}`, without the namespace. Names are matched after NFKC, lowercasing, and whitespace folding; a name shared by definitions is diagnosed as ambiguous. Only the migration function reads the old qualified form; drawing does not.

### 4.11 The Boundary of Freedom

The current canon is that a plugin is limited to a macro over vocabulary.
Widening that freedom requires a separate author ruling, schema / version, and
compatibility design; nothing is added implicitly to MacroDefinition (v1 / v2).

#### Accounting for the form "touching" (v1.90.0)

- **Gained:** a closed organic contour — a leaf shape (vesica) made of two arcs
  that touch at both ends — can be written without freezing coordinates into the
  score, keeping the performance's sway of position and tilt.  The dilemma the
  sketches showed, "it closes but becomes a stamp / it varies but it splits," is
  resolved by one observable relation word.
- **Lost:** for the first time a relation puts an exact constraint, endpoint
  coincidence, into the space between.  The family of relations was until now
  uniformly loose — distance ranges that the performance resolves — and that
  uniformity is gone.  The cost is judged smaller than the expressive absence of
  being unable to write a closed form.

Only when a checked `Touching` to the immediately preceding ordinary Arc
succeeds, the follower's explicit Solid fill intent reaches renderer input
either as `filled=true` with `surface=None` or as a `surface.texture=solid`
compatible surface, and both members retain the same performed fill scope and
mode, the follower uses the two arcs as one closed contour. An explicit Macro
Solid normalizes through the common lowerer to the former representation, while
a saved direct Score may retain the latter. Variation, each rotation, enclosing
Transforms, repetition occurrence, and the successful relation placement feed
that contour. Its interior uses the follower's resolved color and material
below both unchanged outlines. Every tool paints that interior, and faint or dense
handling applies to it once, as in a circle or any other closed shape (render engine
115; until then watercolor, oil pastel, the painting knife and etching left it
unpainted, and faint or dense handling applied twice). `wash` / `none`, crescents, unchecked, failed,
or omitted `Touching`, and arbitrary overlap do not create this fill.

Questions any future proposal to change this boundary must answer:

- how far meaningful expression reaches with core primitives alone
- whether limiting plugins to vocabulary macros still expresses concrete worlds
  such as Nature or Bamboo
- how far to relax the principle if extension needs show that macros are not
  enough

**Even when a principle is relaxed, keep an explicit line that avoids becoming
Emacs.** When freedom is increased, decide only after stating what that freedom
takes away and giving the change a separately ruled schema / version and
compatibility boundary.

---

### 4.12 Unresolved Plugins and DDL Export

During editing the shared core's `inku.plugin-calls.v1` resolves plugin spans and states against the work's catalog and the enabled and disabled names. Web marks those spans and shows the reasons; the call neither draws nor saves a work.

A bracketed name matching multiple locks is reported as `plugin_name_ambiguous` with candidates. The shared diagnostic entrance accepts `plugin_names` entries carrying visible names, qualified ids, and enabled state.

A sentence whose plugin name does not resolve where it is drawn is omitted alone and the rest is drawn. The work does not stop, the sentence stays in the author's DDL, and no LLM rewrites it into other words. The shared Rust explainer (pipeline binding `explain_plugin_diagnostics`) combines the compiler's resolution diagnostic with the host's enabled and disabled plugin names and the work's own definitions, and returns one reason per sentence: `plugin_not_installed` (no such name), `plugin_disabled` (installed but disabled), `plugin_name_mismatch` (no installed name matches; one installed name with the same heading under another namespace, a case-only difference, or at most two edits away with at least one character shared by the normalized names is suggested), `plugin_version_mismatch` (the same name with different content), or `plugin_count_out_of_range` (the name resolves but the written count lies outside what the word receives, §4.6). The host stores it with the work's diagnostics and shows it in place of the generic entry for the same range.

A saved work keeps the exact definitions it used, so removing a plugin does not change its replay. A derivation that uses the saved work's DDL (a DDL edit, a tool or color catalog change, drawing the laws again, and so on) also draws with those definitions. A derivation that writes the DDL again from the description (drawing again with the description unchanged, a description edit, and so on) offers the writer, and passes the compiler, only the plugins enabled now, as a new work does. A plugin switched off is not written even when a selected work is drawn again (fixed 2026-11-05 from the author's report). To carry DDL between environments, a work exports as `inku.ddl-export.v2`: the visible DDL, its language, Saijiki edition (`saijiki: inku.saijiki.v5`), the definitions it used with their notes, and the export source. An export without the Saijiki field is v2; on import, v2 and v3 DDL and definitions migrate to the current v4; a refused migration or unknown edition is not imported. Definitions are selected by the work's actual locks, not by searching the DDL text. Imported definitions are used for the new work only, ahead of an installed definition of the same name, and are never installed. When one differs from the installed edition or is not installed here, a catalog diagnostic (`imported_plugin_differs_from_installed` / `imported_plugin_not_installed`) says which was used. Definitions are data-only and pass the shared Rust validation boundary again when read.

The shared `saved_work` JSON action `work_plugin_context` takes the work's `work_kind` (`new`, `legacy`, `saved`, or `execution`), a saved work's `context_bytes` or an execution's `snapshot_bytes` as JSON text, `legacy_bytes` for an old history row, `manifest` inputs for a new configuration, installed `packages` with `id` and `words` (each `definition` and `summary`), and the current `disabled_packages`, `imported`, and `language`. When `draw_kind` is `description`, the saved config is the parent and current definitions replace its definitions; otherwise the saved definitions, locks, and compiler are kept. It returns definitions, summaries, locks, compiler, enabled, disabled, plugin_names, diagnostics, and `pictures_allowed` (digest agreement by name). Enabled is the union of currently enabled words and saved definitions named in the work's locks. `Nature.leaves` is bundled and the default catalog limit is 64. Image locations and file I/O remain in the host. When the `manifest` it builds is refused (such as `unknown_color_catalog` or `unknown_canvas_format`), the answer is that refusal with its own `code` and `reason`; a stored-work context given as `saved` is refused as `definition_missing`, and any other fault is `invalid` with the field as its `reason`.

The Server passes saved contexts and execution snapshots to core as bytes and supplies preview URLs only for names allowed by `pictures_allowed`. Web DDL import sends the file text to the authenticated `POST /api/ddl-export/import` route and uses core's validation and migration result.

The same entry's `ddl_export` selects definitions matching the names and versions in `locks`, without duplicates, from `ddl`, `language`, `definitions`, `summaries`, `locks`, and `exported_from`, and returns a `file`. `ddl_import` takes `text` and an optional fallback `language`, returning DDL, plugins, names, and the migration count. Text in another format stays plain. Any invalid definition refuses the entire import; an empty note stays empty on import. When a new work's catalog needs a summary, it substitutes the word's qualified name. The existing `plugin_calls` input and output stay unchanged.

`ddl_import` also reads legacy `inku.history_item` and two-text `inku.ddl-export.v2` records, using the persistence contract's fixed Unicode White_Space set to decide whether a body exists. A `ddl` with a body wins (`normalized_ddl` when the `ddl` key is absent); otherwise an `expanded_ddl` with a body is selected unchanged and marked `ddl_source_origin: legacy_expanded`. If neither has a body, the original null, empty, or whitespace `ddl` and its existing origin are retained. Selection does not trim, change line endings, or normalize Unicode. `ddl_export` retains a null DDL and writes `ddl_source_origin` only when it is `legacy_expanded`; other values are refused. `work_plugin_context` returns the saved or running config's `language`, the resolved history language or config language for a legacy work, and the input language for a new work.

The imported words' `names` use the language automatically detected from the DDL body, falling back to the file language and then to the input fallback. Saijiki migration and the returned language continue to prefer the file language.

### 4.13 Canonical Names and Aliases

A v2 definition has primary and alternate names in Japanese and English. A name may not match a core word or duplicate another name in the definition after normalization. V1 definitions remain only in saved-work locks. Their digests and saved-work locks remain unchanged. A bracketed name matching multiple locks receives `plugin_name_ambiguous`.

### 4.14 Scene and Object Words

Composition, laws, and colors treat an object word as a square with its definition's aspect ratio. Its name remains its shape; shape changing laws do not apply. Only a declared color parameter permits recoloring. A scene word remains a plugged in shape.

A scene word draws its own body. An unbound caller position, size, or other field is omitted with a diagnostic while the body remains. An object word resolves position, count, movement, size, angle and relations through the ordinary square as an invisible box with the definition's aspect, and draws its body in place of the outline. Its ordinary size and `side` set the long side to the square's side; explicit width and height set both dimensions. Body positions are fractions of the box's width and height; dimensions are fractions of its short side. Stroke thickness and texture scale do not change with the box. Only appearance words declared as parameters bind; each other appearance word is omitted with a diagnostic. Copies share one expansion, with placement and drawing seeds for each copy. Score 0.23.0 stores the square instruction index, aspect and single body in `object_templates`; render engine 94 performs it. Older Scores retain their drawing. A numeric range on a scene word applies once to the whole body. For a single copy its center falls in the central two thirds of each axis of the range. The body keeps its scale, so a page-sized scene placed in the top third can extend above the page. Multiple copies form a group. As for shapes, a row of two or more follows the chord crossing the canvas through the center of the range in the direction of the row. Divide the chord into equal intervals and center one copy in each. A canvas fill uses the range as its fill region. Laws and object moves do not measure a scene range. A body draws as the same instruction does outside it (render engine 111): a free line in a body turns away from the other marks of the body and the marks outside, the colors of a body's instructions join the mixing of the media outside and inside it, and the ink spread of a closed arc pair goes on the pair's fill once. A body cannot hold a `process` (`scraped`, `reserved`, `restated`); a Score that has one is refused at acceptance.

## 5. The Three-Layer Pipeline

The author writes a short description.  The system interprets it into a
controlled DDL vocabulary, expands it through deterministic filters, structures
it as JSON, and renders it as SVG.

```text
description -> normalized DDL -> expanded DDL -> JSON Score -> SVG
human          writing the      compile        lowerer       Renderer
writes         instructions     writes plugin  structures    draws
                                words down
```

### 5.1 What Each Layer Does

- **Description**: the human layer.  Written as natural sentences in the
  author's own language; tanka-like brevity is encouraged.  It is a poetic
  layer standing one step above the executable specification.
- **Normalized DDL**: the executable specification the stages that write the
  instructions transcribe from the description (there is also an entrance for
  writing DDL directly). An enabled vocabulary plugin may appear here as a braced
  name such as `{young leaves}`. Plugin expansion inside compile deterministically
  writes that term down to core DDL; the intermediate filter and the lowerer read
  the expanded DDL.
- **JSON Score**: the score in between.  Language-independent and
  machine-readable.
- **SVG**: the result of the performance.  It happens once.  The description
  stays; the output is born and lost each time.

**The tool schema of the old Stage 2 (the LLM that wrote the Score; no LLM writes the Score now, §12.7) reached the model with its property order intact.** An optional field's
fill rate therefore **depends monotonically on where it is declared**: moving `Instruction.thinness`
alone through five positions gave **0%** at the head, **18%** at position 14 (where render engine 16
declares it), **48%** at 19, **83%** at 22 and **89%** at the tail (25 distinct inputs, the same
Stage 1 output, the same Stage 2 prompt, `nvidia:google/gemma-4-31b-it`, counted over the 21 that
completed all five groups). **The head scoring 0% rules out "sitting next to a related word is what
hurts": the further back a field sits, the more often it is filled.** Field declaration order is
therefore part of the specification, not a matter of readability. The rule for raising the version when that order changes is in §2.1.

**`thinness` moved to sit immediately before `surface` in v2.9.33, giving the tail back to `surface`.**

**There is only one seat at the tail.** While `thinness` held it, from v2.9.5 through v2.9.32,
`surface` lost it and its carry fell **92% → 42%**, which **halved Stage 2's output**: the median
dropped from 172 output tokens to 94.5 and from 2.45 instructions per run to 1.43, and because
nobody wrote `surface.opacity` any more its schema default of 0.28 became the production value
(168 runs, measured 2026-08-02). **"The further back, the more often filled" also means whatever
gives up the back falls.** `thinness` itself carries 67% here rather than 89%, but this is the
position that does not shrink the rest of the Score.

**It must not be moved back beside `weight`**: as a word it belongs next to thickness, but
**the position is the more binding specification** (beside `weight` it carries 3%).
**The last slot in `Instruction` is reserved for `surface`** — appending a new optional field
after it repeats the same regression.

### 5.2 What inku Adds to LeWitt

LeWitt's instruction sheet was itself the concrete, executable instruction.
What corresponds to it in inku is the **normalized DDL**, and writing the
instructions stands where LeWitt stood when he wrote the instructions.

inku adds two things to LeWitt.

1. **The writer and the executor become one person.**  LeWitt kept the writer
   (LeWitt) and the executor (the draftsman) apart.  In DDL it happens inside
   a single person — between the author and the LLM.
2. **An input layer one step above.**  What the author writes is not the
   instructions (the normalized DDL) but the poem-like description a step
   above it.  The instructions are transcribed on the author's behalf by
   the stages that write the instructions: the author writes a poem, and the machine fair-copies it into
   LeWitt-style instructions.

What came from within returns from outside — and somewhere in that round trip
is the moment the fog lifts.

### 5.3 Vocabulary and Layers

This table is the same content as the UI's vocabulary dialog (App Info,
"Vocabulary & Layers"), and this table is the single source of truth for both.

| Term (ja) | Term (en) | Layer / act |
|---|---|---|
| 記述 | Description | The poem-like input the author writes. The top layer of the work (inku-specific; no LeWitt counterpart) |
| 解釈 | Interpret | The **act** of reading the description into instructions (done by the stages that write the instructions) |
| 指示書（正規化DDL） | Instructions (Normalized DDL) | The executable specification the interpretation produces. **Corresponds to LeWitt's instruction sheet** |
| 楽譜（JSON Score） | Score (JSON Score) | The structured intermediate form of the instructions. Stored deterministically |
| 演奏（SVG） | Performance (SVG) | The one-time result of playing the score (the draftsman's realization) |
| 詞書 | Headnote | The description raised beside the finished work — kotobagaki, the note set beside a poem |
| 読み取り | Reading | Rebuilding candidates by re-reading the words (another interpretation); removed as a refinement on 2026-10-14 (§8.4) |

---

## 6. The Base Language Question

### 6.1 The Question

What to do about DDL in Japanese, in English, and in other languages.

### 6.2 The Approach (provisional)

**Split the language by layer:**

| Layer | Language |
|---|---|
| DDL text (the layer humans write) | Japanese and English are implemented. Another language is accepted only after its support is added to the Instruction Language Registry. |
| JSON Score (the layer machines read) | English keys throughout |
| LLM (the converting layer) | uses the prompts of the registered language for the sends that write the instructions and for completion |

### 6.3 Why the Design Is That Way

The JSON is a score, not a performance.  A score may be written in an
international notation and the performer still performs it out of their own
cultural background.  In the same way, the description can be in the author's
own language while the score is written in a common one.

To hold the principle that a description must be in one's own words, the DDL
text layer has to admit the author's native language.  Tanka can be written in
English too, but for most people the fog lifts more readily in their own
language.

### 6.4 Where the Responsibility Ends (the stance as OSS)

**What the author (Shinichiro Oikawa) is responsible for:**
- the Japanese DDL (the reference implementation, as Base Language)
- the English DDL

**What is left to the community:**
- implementations in other languages (Chinese, Korean, French, and the rest)
- vocabulary extensions specific to a language

**What is treated as fixed specification:**
- the JSON Score uses English keys throughout (a language-independent
  intermediate layer)
- primitive names and field names are English

### 6.5 UI Display Language and Instruction Language

The UI display language and the instruction language are separate metadata.
The writing tab does not ask users to choose a language: normal generation
always sends `instruction_lang: auto`. Users may run the Japanese UI while
writing English instructions, or use the English UI while writing Japanese
instructions. API requests retain explicit `ja` and `en` values for compatibility,
replay, and developer diagnostics, while `ui_lang` provides display context.
With `auto`, the server lightly detects Japanese or English from the input text
and uses the UI language only when the text itself has no language signal. The resolved language
is passed to the sends that write the instructions, the intermediate filter, completion, and demo-instruction generation. Render metadata
records `instruction_lang_requested`, `instruction_lang_resolved`, and
`ui_lang` for audit and replay context. The Web names the language of a DDL in the
headings of the instructions section and the instructions editor, as
"Instructions (Japanese DDL)" or "Instructions (English DDL)" in place of
"Instructions (normalized DDL)": the section shows the work's `instruction_lang_resolved`
(or the auto rule on the text when none is recorded), and the editor applies the
auto rule to the text being written. Its note says a single hiragana,
katakana, or kanji character makes a DDL Japanese.  These language metadata fields are not
part of the current canonical `render_hash` payload, so existing history hashes
and benchmark references remain stable.

The Instruction Language Registry (`inku.instruction-language-registry.v1`, in
the shared core's `inku-ddl`) holds the supported language codes (`ja`, `en`),
the requestable codes (`auto`, `ja`, `en`) and the rule that resolves `auto`.
The prompts of the sends that write the instructions and of the completion, and
the Saijiki words, are kept per resolved language in the core. The intermediate
filter's expander/filter and the Score coerce layer are retired, so there is no
per-language marker set. A third-party language such as Spanish is added to this
registry first, with its prompts, Saijiki words and parser vocabulary in the
core, before touching the JSON Score schema or the renderer.

### 6.6 Why Developing in Two Languages Matters

Developing in Japanese and English side by side is a process of referring to
each other's drawing results and raising the quality of the design.

When the same concept is written in both and one of them comes out unnatural,
that is the sign that the core's choice of words is leaning.  Only what can be
written naturally in both stays in the core.

**Examples of the judgment:**
- 「置く」 ⇔ *place* — natural in both, so it goes into the core
- 「佇む」 ⇔ *stand still, but with presence* — English cannot make it one
  word, so it is treated as an extension on the Japanese side rather than as
  core

Developing in one language only lets a language-specific bias into the core
without anyone noticing.  Having two makes the language-independent core and
the language-specific extension separate on their own.

### 6.7 The English Instruction Path

This subsection is on the operational side.  It records what the English path
actually does and how it was measured.

Build 403 through 427 extended the English instruction path beyond structural routing (historical background: as noted in §6.5, the former Stage 1.5 expander/filter and Score coerce layer have since been retired, and language differences now live in the shared Rust core and prompt layer). At that time Japanese and English held separate language files for Stage 1 prompts, Stage 1.5 expansion/filter behavior, Stage 2 prompts, and coerce marker sets while sharing the JSON Score schema, renderer, and color catalogs. Keeping language-specific behavior at the prompt and vocabulary boundary remains the design principle.

The English path is tuned to preserve English-specific phrasing instead of
performing word-by-word translation.  Temporal and relational phrases such as
`before`, `after`, `again and again`, `as if`, and `at once`, along with
composition cues such as `diagonal`, `same beat`, `shifted`, reflection, fog,
road, sound, flock, and transparent-event language, are treated as cues for
abstract visual parameters and focal events.

Build 427 was checked with 30 Japanese/English equivalent prompt pairs rendered
with the same square canvas and default color catalog, without saving benchmark
history.  Expert review found the English path close to Japanese quality:
English tended to score slightly higher on color resonance, while Japanese
remained slightly stronger on constraint adherence and visual-event presence.
The remaining English risk is becoming too orderly and letting the event moment
sink into background structure.  The remaining Japanese risk is compressing
quiet poetic scenes into marks that are too small to carry a visible event.
Future tuning should strengthen focal-event size, contrast, and neighboring
reactions without increasing overall density.

---

## 7. UI Design Policy

### 7.1 A UI That Assumes Repetition

DDL is not finished in one pass. The round trip — **description -> output ->
revision** — is a premise of the design.

### 7.2 Screen Composition (in concept)

Show “off the law” only after the author acts on a phrase. The “reference moved” tag offers Reposition. Bind again remains in the work’s refinement menu (§7.8).

The making screen's left panel keeps its input tabs and drawing action visible while input and conditions scroll. Description and picture modes have a separate scroll for the displayed work's record; Batch has none.

The current reference UI places description input and interpretation results,
the drawing canvas, the history strip, and refinement on the making screen.
Saved works are managed in a separate Library screen. Moving between the two
retains the input, refinement state, and Library browsing state. The
normalized DDL the instructions were written into may appear before drawing finishes, and a saved work exposes its
DDL, Score, provenance, and lineage. Refinement shows its relation to the source
work through derivation metadata and presentation; a programmer's diff is not
the center of the making surface.

The Library search field has an × button that clears the query and returns
focus to the input. The history strip uses small text and recognizable compact
provider/model names, such as `SIWC GPT6.1So`, `Cl So5.5`, and `Ge 3.5FlL`.
Company names, separators, and download sizes are omitted while versions,
families, parameter sizes, and quantization remain distinguishable. Adjacent
numbers retain a separator; unfamiliar long names wrap rather than losing
their suffixes. Tooltips retain the full provider and model names.

**How much is shown is the writer's choice (v2.9.8).** The number of tools on
screen is too many for someone opening inku for the first time and too few for
someone building a work up, so the visible surface is one of three **UI modes**,
stored per logged-in user in the server database. **Simple UI** shows what
is required and the history — the rail logo, the user menu, the way into settings, the single
description input, `Examples`, `New`, the drawing controls, the canvas and the history. When
work tools are hidden, the left panel hides `Change the composition and laws`
and `Change the layout` while retaining the composition and laws record. **History
is one of the required things so that the simple screen is not one where a work
is drawn, looked at and lost, and because both doors that take a work out as one
sheet (the share card) belong to the history group** (v2.13.9). **The canvas
toolbar stays in every mode**; under Simple UI the share card is the only control
left on it. **Full UI** shows everything, as
before. **Custom UI** adds any of seven groups (Picture and batch input tabs, drawing settings,
instruction tools, detailed status, work tools, history, auxiliary controls) to
that required set. **A newly created account starts in Simple UI.** A mode
changes the display layer and nothing else: the feature paths, the history and
the stored data are untouched, so a hidden tool works again the moment the mode
is changed back. The modes are not named after proficiency. **If the mode is
changed while an input method or a work tab that it cannot show is selected,
the view returns to the single description input or to the canvas.**

**The mode can also be switched from an icon on the rail, and the icon says which mode is on by how many of its bars are dark (one for simple, two for custom, three for full). The menu is listed in that order** (v2.13.18): an icon that draws the same picture for all three modes cannot say which one is chosen.

**The settings dialog carries two modes on the same reasoning (v2.13.18).** `Standard` shows only the settings in daily use; `Detailed` adds the `Plugins`, `Limits`, `Unread Word Ledger` and `Other (server)` tabs. **One module holds the tab names, and both the tab bar and the guard on the body read that same table**: if the bar hides a tab the guard admits, there is a panel nothing can reach, and the other way round leaves a button that does nothing. The detail-level choice stays in the browser and changes nothing stored on the server. The `Demo` tab under `Making` is visible to regular users in Standard mode, and the opened settings tab is stored per user.

### 7.3 LLM Model Inspection

Refine's model comparison explicitly selects from the available LLMs and shows
how writing the instructions or completion differs from the same source work. The current contract
does not fix a particular model name; it records the models actually used and
the resulting differences.

### 7.4 The Design of the Instruction Box

**The basic stance: the opposite of IntelliSense**

IntelliSense reduces mistakes by offering candidates *before* you write.  DDL
takes the opposite view: **the moment of making lives inside the writer's
hesitation**.  In the stillness where the hand stops for an instant while about
to write "place," the realization arrives that "line up is closer."  When
candidates keep appearing, thought is pulled toward them and no gap is left in
which to look inward.

**What is adopted**

1. **A blank writing area**: the description box does not automatically offer
   completions while the writer uses their own words. Close to the purity of a
   tanka manuscript sheet
2. **The vocabulary dictionary placed elsewhere, as Saijiki**: the writer goes to
   consult it actively
3. **Interpretation feedback after writing**: inspect the normalized DDL and
   interpretation differences after drawing (§7.6)
4. **What the writer notes for themselves is not description**: a **leading
   number** (`1. `, `01. `, `０１．`, `１　`, `12）`, `3:`) and a **bracketed
   comment** (`[疎  紀友則 / 古今和歌集（春下）]`; both `[]` and `［］`) are
   **kept verbatim in the stored work and handed to no layer of the drawing**,
   **sketch from life included**.  The describe and batch editors grey the
   **background of those characters** to say that they will not be drawn.
   **There is one rule**: the server cuts with `description_labels.py`, and
   Android, which does not go through the server, cuts with the shared core's
   copy of the same rule (`pipeline_description` in `inku-pipeline-uniffi`,
   through JNI), so it holds for the web, the CLI and Android alike. Both are
   checked against the same cases in `server/tests/data/description-label-cases.json`.
   Lines break at `\n` only (`\r`, U+2028 and the like do not start a line), as
   in the Web, Swift and the shared core.  Digits count as a number
   only when a separator or an ideographic space follows, so `2026年` and
   `3本の線` stay description; an **unclosed `[` is description** as well, and
   does not swallow the rest of the line

**What is rejected**

| Design | Why it is rejected |
|---|---|
| IntelliSense-style autocompletion | it takes away the still time of making; too procedural |
| a permanently displayed candidate list in the description box | it requires choosing existing vocabulary before writing in one's own words |

**The grounds for the design**

The description box does not push candidates at the writer, allowing them to
start in their own words. Direct instruction authoring and editing instead
show the Saijiki from the start, so the writer can survey vocabulary and compose
short instructions. These activities have different purposes; the user decides
whether to consult the Saijiki or close it while writing.

### 7.5 Saijiki

DDL's vocabulary dictionary is called **Saijiki**.  The English edition keeps the
name.

**Grounds for the name**

- the internationalization of haiku has already given the word some recognition
  among English speakers
- it states plainly that the concept comes from Japan
- for an English speaker, the very act of opening a button labeled "Saijiki"
  becomes an experience of seeing vocabulary from another culture's point of view

**Category structure**

Saijiki displays 13 categories — forms, touches, continuity, surfaces, handling, fineness, widths, grounds, colors, movements, motions, order, processes — plus relations (mirroring) and the words of any loaded plugin.  The current values of the vocabulary are given by
the §3.1 table and by reference §1, and the web Saijiki display is served from
that same saijiki table (v1.92: `GET /api/saijiki` plus a synchronized store over
the snapshot bundled into the build).

The Japanese category names are written in hiragana.  Kanji is stiff; hiragana
lowers the threshold of writing.  The English category names are forms / touches / continuity / **surfaces** / handling / fineness / widths / **grounds** / colors / movements / motions / order / processes, plus relations.

**Placement policy**

- vocabulary candidates do not appear automatically in the description box
- the browsing drawer opens explicitly from the button below the canvas
- the instruction editor initially shows the Saijiki below the text and lets
  the user close it as needed (§7.8)

The Saijiki drawer previews words and inserts a chosen word into the instructions
box when that box is visible and editable. It only previews while read-only, in batch mode,
or while the editor dialog is open. The inline Saijiki in the DDL editor dialog
also inserts words and shows loaded plugins' qualified vocabulary. The drawer
was read-only in v1.98. Its toggle sits in the toolbar below the canvas.

### 7.6 Interpretation Feedback

Current feedback is an observation surface for the transformation, not a score
on the writer's source text. It shows the single DDL used for saving and redraw,
plugin warnings, limit notes, and
interpretation differences. The written instructions may arrive first over the stream, but early
display is not a judgment of correctness.

Per-word confidence, ink-density coloring, and inline English glosses are not
implemented current behavior and are not part of this contract. Unread words
and fallbacks are distinguished through the warnings and metadata actually
stored or returned.

The writer can see the gap between "the words I wrote" and "how the LLM interpreted them." That gap itself becomes material for the next description:

- "If the LLM read it as 'place quietly,' next time I can just write 'place.'"
- "No, 'let it linger' is closer to what I meant. The fact that the LLM could not read it suggests there is something I have not yet seen clearly."

Both reactions are creative. **The gap produces thought.**

### 7.7 Making the Difference Visible (the Course of Refining a Description)

Principles for visualizing before-and-after differences during refinement (as in §7.2, without putting a programmer's diff at the center of the workspace):

- it is designed not as a programmer's diff but as **the visualization of a
  process of paring a text down**
- what changed and what was added can be seen
- it remains as the trace of refinement

Combined with §7.6's interpretation feedback, the writer can confirm both "the
part I rewrote" and "the degree to which the LLM read it" on a single screen.

### 7.8 The Reference Web Application

“Change the placement” explains each skipped candidate and keeps the successful candidates in order (§12.6.3).

Fold the numbers in parentheses and give the words a dotted underline. In the instructions, click a range name or quoted phrase with a dotted underline to show its numbers, then click it again or click outside the phrase to hide them. Exclude the word spans returned by core from Saijiki highlighting. Show “words edited”, “moved from the words” or “not placed yet” after the phrase. Placed and unrecorded phrases have no state label. Only when automatic placement has targets, show their count below the editor and explain that drawing places just those phrases. Labels never block drawing.

The placement overlay shows a cross for a point, a frame for a range and a line with endpoints for a segment, each with the first 20 characters of the words. A path of three or more points is shown as a polyline through its points; dragging it moves the whole path and keeps its shape. Touching either text or mark highlights both. When numbers change, connect the dashed recorded mark to the solid current mark with a thin line. Dragging a mark suspends panning and calls core `move` to edit numbers, keeping the difference visible. Binding again uses `bind` to record the current pair as the author’s. Placing again rereads selected phrases or all of them. Both actions are available without a record. Toggle marks beside the zoom controls. The moved tag offers binding and the off-law tag offers refitting. Operations for untagged phrases or all phrases belong to the work’s refinement menu. Repositioning shows the model, progress, a stop control and reasons for failure.

Show a path as a polyline. Dragging a vertex or edge translates every vertex together. Offset labels from handles.

Show a rotation handle for one object with a definite center and a numeric rotation, even without quotes. Core’s `move` changes only degrees and sets no placement flag. Only when the author drags the handle, round the angle to the nearest whole degree and write 0 if it rounds to 360. Preserve all decimal places in typed angles and leave saved source text unchanged. Before drawing, show “Uses an LLM” and the count when placement needs the model.

Overlay “fitted by a law” and “reference moved” on the state. The “reference moved” tag offers only Reposition and never triggers it automatically. Bind again remains available for that phrase in the work’s refinement menu. For a work drawn from words, show “off the law” beyond tolerance when the saved composition and laws allow measurement and the author moved the position, edited the words or requested repositioning. Never show it on initial generation, even for a phrase too far away for automatic fitting. Refitting selected phrases or all of them restores targets without a provider call even beyond the automatic distance limit, preserves words and records `by: law`. Repeating it has no further effect. Hide this label and action if the answer is missing or unreadable.

The lineage tab above the canvas shows the maximum generation followed by the current generation, as in “Lineage 3-2”. A standalone or unsaved work shows “Lineage 1-1”. With no work or while the newly saved work's history is loading, the tab shows “Lineage”. The conditions strip starts with its items. Each item's label is a small icon (canvas, model, color catalog, how to draw, sketch, composition, stroke limit, size, created) with the written label kept as its hover text and screen-reader name (the model's reads "Image model" on the picture tab); the values stay words, so on and off are never shown by color alone. Each value reads by itself (“No sketch from life”, “With composition”, “Stroke limit” or “No stroke limit”, and “Placed in words” or “Placed in numbers”; 2026-12-24). The English values are short enough for a work with common settings to fit two rows at a width of 1440. Work information and lineage details name the item beside the value, so they keep On and Off. In the history list, work reads, and history items in lineage responses, the Server returns `lineage_max_generation`, the highest `lineage_generation` among readable nodes across the tree connected by primary-parent edges. The root counts as 1, and the value is null when there is no lineage. The graph's display limit does not affect this number.

The “Change the composition and laws” refinement (renamed from “Change the composition form” on 2026-11-13) chooses what to change with buttons side by side (the form or the main law) and draws one or four candidates from the parent's reading; when none exists it asks for a reading. The form offers seven forms. The main law offers the 18 laws other than B21 as tiles with figures, grouped by family (proportion, balance, rhythm, gradation, card), and gives the chosen law's one-line summary; the form stays the parent's (none is fixed when the parent's record has no form), and the parent's main law is marked "Now". Either way, "Stays" and "Decided again" are shown below the list; only the list scrolls, and they and the draw buttons stay in view. The generation info adds "(chosen by the author)" to a form or main law the author named (`requested_form`, `requested_main_law`). It switches to In words with composition enabled and saves selected executions as children. A description-locked work cannot use it. Below the target's card it shows the form and main law chips and the thesis of the target's composition record as "Now", and each of the seven forms carries its small figure (2026-11-13).

Next to the form and the main law, `What to change` in “Change the composition and laws” offers “Thesis” (step 4c, 2026-11-14). “Write the thesis yourself” takes one sentence from the author (1 to 400 characters once the spaces around it are dropped) saying how the picture of this description is built on the canvas, and draws one option only. “Have the AI propose other theses” first asks `POST /api/composition/theses` for four theses, different from the current one and from each other, and draws one option for each, four only (each seat's label shows the head of its thesis, so which seat draws which thesis reads while they draw; the author's earlier works are not used). Both send the run options `composition_thesis` and `composition_thesis_source` (`author` or `proposed`), with `composition_thesis_prompt_digest` for the AI's theses, and the form and the main law are decided again to fit the thesis. “Stays” is the description, the reading and the things the description names (the description wins even if the thesis says to leave a thing out); “Decided again” is the form, the laws, how the things are drawn and the colors. A lineage edge that records `thesis_from` and `thesis_to` reads “Composition and laws (Thesis: 〈old head〉… → 〈new head〉…)”. In the generation info, the thesis of a work drawn with a fixed thesis (the record's `requested_thesis`) adds “(written by the author)” or “(proposed by the AI)” (the saved metadata's `thesis_source`).

Of the refinement windows, those that always call the LLM -- “Change the description”, “Redraw with or without sketch from life” and “Change the composition and laws” -- show a “Model” row (the model's name and “Edit”, 2026-11-15). It starts at the painting model of the next work's conditions when the window opens (the model the draw button uses), and “Edit” opens the same model selection as the next work's conditions (LLM models only) in front of the refinement window. The chosen model is used only for that window's `stage1_model` and `stage2_model`, and for the theses' `model`; the next work's model and the user's model settings do not change. Opening the window again returns it to the starting model. “Change the composition and laws” drew with the parent's model before. “Change the model” remains the screen that chooses models to compare, and “Change the placement” has no such row.

On the options of the refinements that read the description again (Change the composition and laws, Change the model), each card shows, beside its number, chips for the form and main law of the option's composition record, and below them its thesis (up to two lines). A chip that differs from the target's takes the accent color, and its title names the target's value. An option that fell back without a composition shows a "No composition" chip. The card's hover cover shows the full thesis and the reason before the instructions. The options of the other refinements (catalog, color arrangement, ground, touches, composition) keep their parent's record, so they show no chips and no thesis. In every refinement, pressing an option sets it beside the target at the same size, with the option's name (its catalog, model and the like) under its picture and, in the refinements that read the description again, the chips, thesis and reason of each. The pressed state is the refinement's `previewId` alone; pressing again or "Back to all options" returns to the grid. While they stand side by side, "Pick this option" selects it (then "Picked"; a saved option shows a disabled "Saved"), and the previous and next buttons or the left and right arrow keys move to the neighboring option; at either end the button beyond it is disabled (2026-12-24). A card in the grid shows only the seeds that differ between options. A lineage card's spoken label and the "Derived by" row of a work's details add both forms' names to a `composition_form_change` edge that records `form_from` and `form_to`, as in "Composition and laws (Form: Bands → Grid)", and both laws' names to one that records `main_law_from` and `main_law_to`, as in "Composition and laws (Main law: Golden section → Progression)" (the kind's name changed from "Composition form" in step 2, 2026-11-13); the label above the card stays the kind's name (2026-11-13).

The information dialog's License section opens Show third-party licenses. Following the Swift layout, a grouped list on the left selects an item whose version, license, source, and selectable, copyable full notice appear on the right. The reader displays the Web's bundled MIT notices and the running Server's distribution notices, dictionaries including UniDic, and fonts. Container-specific SQLite, CPython, and Rust notices appear only when that Server actually ships the files. Failure to fetch one catalog leaves the other readable, with an error and retry action. Narrow screens place the list above the text. Reading notices requires no login, and notice text is never interpreted as HTML. Tab stays within the child dialog; Escape or Close returns focus to the information dialog's opener.

What follows records what the reference interface actually provides.  It is
operational rather than conceptual.

In the Web implementation, `+page.svelte` is the route-composition shell and
retains route lifecycle, view composition, history/lineage cross-owner actions,
short presentation projections, and owner wiring. One route-instance owner holds mutable state and asynchronous
identity for each of Session, single work, Batch, Demo, history/lineage, Canvas
viewport, Refinement, and Settings. Stateless operations receive only resolved
inputs and named capabilities for one Paint, history save/replay, or refinement
plan and adoption. Focused Canvas and Settings views own presentation and local
drafts, but do not duplicate domain state, transport, request serialization, or
await boundaries. If an old asynchronous result returns after the selected work
has changed, it cannot update the current screen unless its run or target
identity still matches.

Short English tabs, buttons, and labels follow the correspondence table in
`docs/i18n/glossary.md` and the style rules in `web/src/lib/i18n/GLOSSARY.md`
(the correspondence table was consolidated into the former on 2026-08-17); the
latter's rules are enforced by `npm run lint:i18n` (v2.7.1). On narrow screens or
with enlarged text, Canvas tabs and work conditions wrap while keeping each
label with its value. The left panel also scales with the viewport.

The web app is the current reference interface. v1.72 makes refinement and model comparison first-class authoring surfaces. A refinement changes exactly one element per step, so each lineage edge remains attributable to one cause. Touch and reading were removed by the author's decision on 2026-10-14 (§8.4).

Variation, the refine element chosen with an amplitude and a variation seed, was retired on 2026-10-04 (§12.13).

Another reading (calling Stage 1 again, once per candidate, on the same description, with the candidates set apart only by the model's sampling) was removed on 2026-10-14 by the author's decision, and with it Edit drawing parameters in the work-editing menu, which drew nothing else. `interpretation_seed`, the opaque value that identified a re-interpretation, was never an input to Stage 1 and was only recorded, so requests no longer carry it; the `interpretation_seed` and `reinterpretation` edges of earlier works remain as records. One or four candidates vary only the selected element, use the same selection-and-save workflow, and are displayed in a two-column grid (a single candidate fills the full width) sized to fit within the dialog.

Saving selected refinement candidates keeps them in ordinary history without automatically starring them; the save control distinguishes unsaved, saving, and saved states, and a saved candidate cannot be saved again. Candidate generation disables other generation and drawing actions; after three seconds it exposes the shared Stop control, backed by request abortion. Progress copy names the work actually being performed. Change the model's candidates expose normalized DDL on image hover.

In “Change the placement”, pressing Make one option or Make four options first saves the unsaved options checked at that moment into ordinary history; the same applies to Make four options in Change the touches (the author, 2026-10-17). Only after all those saves succeed does it draw the requested number of new options and replace the displayed set. Unchecked options are not saved. If a save fails, no new round starts; the existing options and unsaved selections remain. Options already saved are not saved again.

Render seeds are JavaScript-safe random integers carried from initial generation through candidates, history, and replay. The vary seed was retired on 2026-10-04, and saved values are only read (§12.13). The touch candidates that existed until 2026-10-14 derived a 64-bit seed from words, so some saved seeds pass 2^53. JSON answers carry `render_seed` and `composition_seed` as decimal strings, so a seed past 2^53 reaches a JavaScript client exact, and requests take either a number or a decimal string. Display rendering makes touch-seed changes visible without changing canonical composition coordinates.

A color-catalog refinement keeps DDL, Score, canvas, layout seed, and render seed fixed while applying a catalog other than the parent's, drawing every catalog but the parent's in catalog-list order, one option each (the option count does not apply and no model is called). All non-color refinements inherit the displayed parent work's effective catalog and canvas rather than the next-drawing controls. Color edges use `catalog_change` and record the before/after catalog IDs.

Caption visibility, horizontal/vertical writing mode, and left/right position are persisted per user and shared by the normal canvas and presentation mode. Previous/next navigation keeps the Refine dialog open and changes only its target work.

Change the color arrangement (the author's request of 2026-10-14) is a separate work-editing action within the same color catalog, placed after “Change the color catalog” in both the Work tab's Refine menu and the lineage menus. Opening it draws up to 8 options; Next 8 options replaces the displayed page once the next unseen options are ready. Earlier options and selections are cleared, keeping at most 8 options visible. A page that failed or was stopped is drawn again by the next press; only a page shown complete counts as offered (2026-12-24). Ordered assignments to the catalog colors used by the source work are enumerated without repetition, excluding its current arrangement. They are offered in a spread order: the assignments' lexicographic ranks are visited by a stride near the golden ratio of their count (and coprime with it), from a start the work's identity decides. In plain rank order the first options ran the last color through the catalog's colors and then moved the one before it (the author, 2026-10-14). The recorded index is a position in this spread order; children saved before it record a lexicographic rank. Each work keeps its next index; when the possibilities run out, only the remainder is offered. The parent's DDL, Score, canvas, composition and performance seeds, and render limits remain fixed; the stroke limit switch uses the current choice. No LLM is called. Only selected options are saved, as children of kind `color_arrangement_change`; the record names the index and the catalog (`color_arrangement_index`, `catalog_id`), and the color assignment stays in the child's color map. On saving, the Server draws the child again from the parent and rebuilds the record, ignoring the one sent (the author, 2026-10-17). The rules for options and replacement belong to the shared core (response schema `inku.saved-variants.v1`), which Server, Android and Swift call alike (2026-10-17). Saving and replay retain that assignment, including the recorded colors of renamed or retired catalogs. Saving, discarding, and keeping the dialog open over unsaved options follow the other refinement dialogs.

Change the ground (the author's request of 2026-10-14) is a separate work-editing action that replaces only the work's ground (the grounds category) with each named ground the work is not on, placed after Change the color arrangement. On opening it draws, in the saijiki's order, the 6 remaining grounds for a work that names one, or all 7 for a work that names none (its ground is `plain`). Only `canvas.ground.material` in the saved Score is replaced: a ground sentence reaches the Score as its material alone, so this is the ground the edited instructions would draw. Placement, color, touch, canvas, seeds, and render limits stay the parent's; the stroke limit switch uses the current choice. No LLM is called. The instructions are not recompiled, because seeded angles are drawn again from the whole document and would move more than the ground. Only selected options are saved, as children of kind `ground_change`, recording the old and new materials. The child's instructions replace the ground sentence with the new ground's, or place one first when there is none, in the work's saved instruction language or, without one, the language the shared instruction-language rule reads (the author, 2026-10-17). The rules for options and replacement belong to the shared core (response schema `inku.saved-variants.v1`), which Server, Android and Swift call alike (2026-10-17). On saving, the Server draws the child again from the parent and ignores any sent Score or instructions. Saving, discarding, and keeping the dialog open over unsaved options follow the other refinement dialogs.

Change the touches (the author's request of 2026-10-14) is a separate work-editing action that replaces only the touches of the work's sentences (the saijiki's touches: silverpoint, pencil, pen, chalk, oil pastel, gouache, watercolor, oil paint, painting knife, etching, digital, technical pen) with other drawing tools, placed after Change the ground. A radio in the dialog chooses Same tool for every sentence (the default: each option gives every sentence one tool, and a tool every sentence already has is not offered) or A different tool for each sentence (each sentence draws a tool other than its own). Opening the dialog draws nothing. Make four options draws four options in the chosen way, and pressing it again discards the options shown and draws four new ones (the author, 2026-10-14). A sentence can change when its head is a shape and no sequence sets its tool (a plugin word's sentence does not change). Each instruction's `weight` in the saved Score is replaced by the tool asked for its source sentence (`owner.instruction_index`); changing one instruction's tool does not move another's strokes. The tools given are the twelve of Saijiki v5. Choosing the technical pen raises the Score to at least 0.27.0. A sentence containing dense, bleeding or another word the technical pen would omit is excluded with a reason. A sentence a saved Score drew with one of the six retired values (§3.3) shows that value under its Saijiki v2 name as its current tool, and a retired value is never given again. Giving one of the five new values raises a Score of an earlier version to 0.24.0; a Score before 0.20.0 then joins a line to the nearest point of a closed shape's outline, as current Scores do (2026-10-31). Placement, color, ground, canvas, seeds, and render limits stay the parent's; the stroke limit switch uses the current choice. No LLM is called. The child's instructions are written by the shared core's `saved_variants` (`inku.saved-variants.v1`), whose `tool_plan` and `tool_render` use `retouch` (response schema `inku.touch-change.v1`; its standalone JSON entries, UniFFI, JNI and Python `pipeline_retouch`, were removed as no host called them): a written touch word is replaced by the new one, and a sentence without one (drawn with the default pen) gets the new word just before the shape's name (`チョークの円`, `chalk circles`). The core reads the rewritten instructions back and answers only when every asked sentence reads the asked tool and every other sentence reads as before; an option that does not read back is not offered. In both modes, valid options keep their order and untried assignments fill any gaps. The per-sentence mode checks at most 32 assignments, including the initial choices. If the candidates run out or the limit is reached before four options pass, only those verified so far are shown. Only selected options are saved, as children of kind `tool_change`, recording the way (`tool_mode`), the tool per sentence (`tools`), and the sentences that changed (`changes`). The rules for options and replacement belong to the shared core (response schema `inku.saved-variants.v1`), which Server, Android and Swift call alike (2026-10-17). On saving, the Server draws the child again from the parent and ignores any sent Score or instructions. Saving, discarding, and keeping the dialog open over unsaved options follow the other refinement dialogs.

Shared core selection rules for phones (see `fixtures/phone-series-choices.json`).

- `saved_variants.color_choice` identifies the ground and drawn color names from the parent's Score, SVG, color map, catalog and render seed. The host lists unused catalogs in catalog order, excluding those used anywhere in the series, then up to eight arrangements in page order, excluding those used by children of this parent. It supplies the series color maps including the parent in `taken`. Each color map uses the parent's seed. IDs are returned farthest first by distance to the nearest previous or selected look. OKLab distances give equal weight to the ground and the mean over drawn colors, or use the ground alone when there are no drawn colors. Input order breaks ties. Once remaining slots are no more than the number of missing kinds, only missing kinds are eligible.
- `saved_variants.uniform_tool_choice` tries uniform tools in seed order from 0 through 31. It skips duplicates and tools the host collected from children of this parent, stopping at the requested count (normally three, at most four) or the first seed with no entries. It reads the parent once and reuses each tool's verification result.
- `saved_work.instruction_sections` returns unique nonempty titles in DDL order and their phrases in description order as half-open UTF-16 ranges. Longer phrases by grapheme count take precedence, then lower numbers, then DDL order. Ranges never overlap. A trailing ASCII number of two or more numbers a title unless the unnumbered section is absent and the description contains the literal numbered title. Matching ignores case and canonical spelling differences and keeps runs of ASCII letters and digits intact.

Adjustment candidates are temporary state owned by their source work: explicitly selecting a work from history, lineage, or navigation, or starting a new generation or DDL render, clears them. While unsaved candidates exist, the Refine dialog cannot be closed until they are saved or discarded. It also stays open while candidates are being drawn: an outside click or Escape says to stop drawing before closing. The close button is hidden during drawing and while unsaved candidates exist, and closing or reloading the browser tab requests confirmation in either state. A target change also resets the target-owned model-comparison results, reading diff, replay error, intermediate-lineage notice, and lineage fetch state. Any in-flight model comparison is aborted, and only the latest lineage request may update the view.

The web UI keeps direct operational labels while the specification retains the musical metaphor: performance is shown as touch, composition as layout, and interpretation as reading. Model comparison opens from the work-editing menu's `Change the model` as its own view (dialog) and shows no judge values. The user explicitly selects up to four models, and each selected model runs every send. Comparisons that fix the model of some sends are retired. A model used by the target work cannot be selected; when an old work used different models for its instructions and its completion, neither can be selected (floating tooltips on model-selection screens were removed on 2026-11-12; state is shown inside the button, §8.4). No unselected fallback model is run. Changing the target clears stale comparison results and aborts any comparison still in flight. The drawings are laid out as options, as in “Change the color catalog”, and only the ones chosen with `+` are saved. A saved option records the actual model under both the `stage1_model` and `stage2_model` keys. Old works' model records are not rewritten.

The Refine control over the top right of the Work tab's canvas and Lineage cards share the same work-editing menu (the author moved Refine there from the tabs' row on 2026-11-05). It holds ten items, lightest first in three groups, each under a small heading and a rule: Color and texture (“Change the color catalog”, Change the color arrangement, Change the ground, Change the touches), Form and instructions (“Change the placement”, Instruction editor), and Redraw from the description (Change the description, Change the composition and laws, Redraw with or without sketch from life, Change the model) (2026-10-18 author; before, the items were ungrouped and “Change the placement” came first. On 2026-11-13 the author removed Juxtapose and, with the group Leave it to the AI, the Autonomous refinement process; Records of the Removed Autonomous Refinement). The items that always call the LLM (the four that redraw from the description) carry a small LLM mark. “Change the placement” and the Instruction editor call it only to fill a hole left in the instructions, so they carry none. The headings are not actions; the arrow keys move between the items only. Opening the menu does not draw or save. The Refine control targets the displayed saved work and asks the user to save an unsaved preview first. DDL-authored works omit Change the description, Change the composition and laws, Redraw with or without sketch from life, and Change the model. Edit drawing parameters is gone since 2026-10-14, when the touch and the reading it drew were removed. Composition and model changes open the target's existing Refine workspace without duplicating comparison logic. “Change the placement” has its own dialog: choose By principle or By chance, then explicitly draw one or four options. Opening it does not draw. “Change the color catalog” is a dialog of its own too: on opening it draws the same Score in every color catalog except the target's, in catalog-list order, without calling an LLM. Change the model is a dialog of the same shape: it lays out the options the chosen models draw, and shows each option's progress while they are drawn. Since 2026-11-13 its options are drawn the way Change the composition and laws draws: a fork of the target's pipeline (`save_history: false`, `derivation_kind: model_comparison`), drawn the way the target itself was drawn (In words or With a plan, the sketch from life, the composition on or off; not the input panel's current values). A chosen option is saved as that run by `POST /api/pipeline/executions/{execution_id}/save`, so the child keeps its composition record. The save refuses 422 `invalid_candidate` when the run's `derivation_kind` differs from the request and 422 `candidate_parent_mismatch` when the parent differs, and builds the metadata (`comparison_mode`, `compared_model`, `stage1_model`, `stage2_model`) from the run's configuration. A fork from, or a save onto, a parent held by its description is refused 409, as for the composition form. Generations are counted per option drawn (until then, only the saved options were counted, when saved). These dialogs share saving, discarding, and staying open while options are unsaved with “Change the placement”. Description and instruction dialogs initialize from that work and save a `description_edit` or `ddl_edit` child. Closing without saving returns to the originating work or Lineage view without replacing the description being written. After saving children, Lineage focuses the newest child and its ancestors while retaining the other saved branches; newest does not mean best. The Refine views retain their panel layout, and the former Manual Refine modal has no menu entry. A flag icon and an explicit revision-mark label distinguish the mark from editing; the stored `for_revision` meaning is unchanged.

The history strip has a search field right of its filter buttons (the author, 2026-10-16; moved on 2026-10-18 from beside the Lineage tab in the canvas header). It matches the beginning, end or whole of a UUID, part of a work title or description, or the beginning, end or whole of a render or description hash, without case distinctions. The characters `%` and `_` match literally. A full work ID (UUID) selects only the work with that ID. Hashes may include or omit their version prefix. Results appear in the same strip, and paging retains the same query. When the search or a mark filter matches no work, the strip stays and shows one empty thumbnail tile reading "No matches". While the answer is awaited the same tile reads "Searching…", and the thumbnail row never becomes lower than it has been, so the canvas keeps its proportions (the author, 2026-10-18). Searching or filtering alone does not switch the displayed work; selecting a thumbnail opens it. The Current mark and the number on the canvas appear only while the work on the canvas is in the present listing. When a drawing starts, the picture stays until another replaces it, and so does its mark; meanwhile the star, the To refine mark, the title and the exports are that work's. If the drawing is stopped with the picture still there, that work is open again. The instruction box returns to the work's saved instructions, and those the stopped drawing had written so far are dropped. When the stopped drawing was made from the instructions, they stay in the box as an edit of the work's. The description in its box stays in either case. A drawing that ended without writing instructions (its description could not be read, for one) or failed with an error gives the work back the same way, and only the reason stays, until the next drawing or another work. When the run wrote instructions but no picture came (they wait for approval, or need mending), they stay in the box, to be answered or mended. Drawing from a picture, a picture folder and the demo keep the picture and its work the same way until their first picture comes, and give the work back when they stop or fail without one; once a picture came, it stays. Instructions written from a picture that stay in the box are no edit of the work on the canvas, so the next drawing has no parent. A picture folder leaves the author's edited instructions in the box. Why the demo drew nothing is also shown as the error of the drawing panel. Otherwise, and while the canvas is empty (as right after New) or shows a picture that is not saved, no thumbnail is marked, the number reads "– / total", and newer, older and latest all open the first work of the listing (2026-12-24). The × button clears the query and returns focus to the field. Only a condition in effect is filled dark, and `Clear filters` is shown while a filter or a search is in effect; it removes the filters and the search together (2026-12-24). The button always keeps its place, so conditions move nothing. While the strip is collapsed with conditions in effect, it shows “Filtered” and `Clear filters`. Existing mark filters and read permissions still apply. This query is independent of the Library search.

The history strip's current page number uses the same field as the Library (the author, 2026-10-18). Type a number and press Enter or leave the field to go to that page. Out-of-range numbers land on the first or last page; nonnumeric input and Escape restore the displayed number. The search and mark filters stay in effect, and the first work on the destination page opens, as with the existing page controls. The field is disabled while history is loading or a demo is running.

History lists place the description in a wide column beside the thumbnail without a character cutoff. A preview of up to three lines expands or collapses by mouse or keyboard without selecting or drawing a work; the thumbnail view also offers the full text. Model names are combined only when both stages record the same complete provider-qualified ID. Missing values remain unrecorded for their respective stages, and details retain the provider and full model name. Presentation changes do not alter the saved description or conditions.

History management opens as an in-app **Library** and does not rebuild the making view, its input, or temporary refinement state. Returning retains the query, filters, display form, bulk selection, and read-only preview. When the saved work selected in Work or Refine matches the Library's current search and filters, the page starts with that work and continues to older works (the author, 2026-10-17). It sits at the upper left in thumbnails or the top in a list, with keyboard focus. Grouping by Lineage instead starts with its lineage and continues to older lineages, expanding the selected work and focusing it. If the work is excluded or none is selected, the previous page and browsing position remain. This navigation does not save unsaved candidates. An existing preview follows the focused work; a closed preview stays closed. Switching to or from the trash closes the preview, and so does moving the previewed work to the trash or deleting it; changing the search, filters or grouping does not (2026-12-24). Reading a preview does not change the next-drawing conditions. A single click on an image opens its preview; a double click opens the clicked work in Work for chronological grouping or in Lineage for lineage grouping, and focuses it. The preview's actions start with Refine and Export, followed by Open work and Open lineage (2026-12-24). Display form (thumbnails/list) and grouping (chronological/Lineage) are separate control groups. A changed search, filter, or trash view updates the page and bulk selection. Cross-page selection and clearing it are explicit, and active-history and trash selections do not mix. At the standard text size the controls fit two rows from a width of 1280 (2026-12-24): grouping, order, display and paging, then search, filters and the actions on the selection. When narrow, words give way to their icons in steps, and stay as screen-reader names and tooltips. Conditions and selections change neither the height nor the positions. `Clear filters` works as in the history strip, for the Library's own conditions. When nothing matches, the Library says so and offers `Clear filters`.

The Library's pager reads, left to right, `Latest`, `Newer`, the page number field with "/ total", `Older`, `Oldest`; `Newer` carries a left-pointing arrow icon before its word and `Older` a right-pointing one after it (the arrows are icons, not characters; Build 1594). After opening with the selected work or its lineage first, `Newer` can page through works or lineages preceding that starting point (the author, 2026-10-17). The query, filters, bulk selection and reading preview remain. Newer navigation becomes unavailable at the latest position. Page numbers count from the newest, and typing a number into the page field and pressing Enter goes to that page (out-of-range numbers land on the first or last page; Escape puts the number back; the author, 2026-10-18), so a Library opened at the selected work includes the pages in front of it; `Newer` lowers the number by one and `Older` raises it by one (the author, 2026-10-18; the total can drop by one only when reaching the newest realigns the pages). Toggling a preview or changing the measured page capacity keeps the displayed first work.

In the Web Library's chronological thumbnails and list, arrow keys move between works and show their reading preview, continuing to the adjacent page at a page edge.

In the Web Library, `Clear selection` sits immediately to the right of `Select all` and clears selected works on other pages too. It is disabled when nothing is selected.

Library selection boxes show the selection order as numbers, closing gaps when a work is deselected. The shared export menu can export one work, selected works, or a lineage path as an `.inkupack` work pack, preserving saved times. The Server refuses the whole request if any work is unreadable or in the trash. It reads the works, their lineage and their colophons, and decides access and the trash, at one moment of the database, so a change saved while the pack is read does not reach it (2026-12-11).

The Web Library header offers work pack import when drawing is idle. After selecting a file, review the counts of works to import, works to skip because they are already present, and refinement records, along with a few titles; works skipped because they are in the trash are counted on a line of their own that asks to restore them from the trash. On confirmation, the Server imports the works for the signed-in user, skips existing works and nodes, including works in the trash, and preserves saved times and trash status. A permanently deleted work is imported again: its lineage node, kept as a tombstone under the same ID, is written back as a live node, the stored edges stay as they are, and the edge metadata the deletion emptied comes back from the pack. A colophon kept on that node is overwritten; a colophon with the same ID on another node fails the whole import (2026-12-11). It reconstructs refinement context when a work pack includes refinement records. Work packs exclude diagnostics and connection information.

When a work pack restores a refinable work, the Server records its saved authority so a redraw can also be saved as a child. A refinement child does not inherit per-request inputs or flags, including the stroke limit, supplied sketch text, artifact saving, or whether to count a generation; its request or API defaults decide them.

Library search matches substrings of work IDs, titles, descriptions, DDL, render hashes and their short forms, stage models, color catalogs, canvas aspects and notes. It uses Unicode lowercase for case-insensitive matching and treats `%` and `_` literally. Read access, filters, and page totals remain intact. The history strip accepts UUID prefixes and suffixes of 1–36 characters with the standard hyphen positions. The Provenance drawer's Identity section shows the displayed saved work's ID (UUID). An unsaved preview shows Not saved instead of its parent's ID, and an empty canvas shows a dash.

The Details tab of the Provenance drawer starts with Comment on the work. For your own saved work, add or edit a comment of up to 240 characters, as in the Library, and choose Save. Saving an empty field clears the comment. A failed save retains the entered text and shows an error. Other people's shared work is read-only; an unsaved preview neither shows nor saves its parent's comment. For a work written from an image (§12.6.6), an Image · Source note section comes before the comment and shows the source note read-only. Such a work has no description, so the history strip, the Library and the reading preview show its source note in the description's place (the history strip's tooltip labels it Source note).

With Library thumbnails grouped by Lineage, lineages with at least two works matching the current search, filters, and visibility are shown, running horizontally from the root in generation order. Even a larger lineage is omitted when only one work matches, except that the work selected when opening the Library keeps its lineage visible when it matches the conditions. The lineage List view has no such minimum. A note and a tooltip at the count say that some are left out. When no lineage is left to show, the view does not say that nothing matches: it says that only lineages with two or more works appear and offers `Show the timeline`, with `Clear filters` as well while a condition is in effect. Thumbnails by description do the same (2026-12-24). Each group retains the height its thumbnails need; Lineages scroll vertically, and long Lineage rows scroll horizontally. The thumbnail of the work shown on the canvas carries the same Current badge as the history strip: at the picture's lower right in time order, and in place of the generation number at the upper right by lineage. The List views carry no badge (2026-10-18 author, matching the macOS Library).

The Library's third grouping, By description (2026-11-13), puts the works of the same description in one group and lays them out in columns by the form their composition took (in the names table's order; a form the table lacks follows, sorted by id), oldest first in a column, with a last column "No composition record". The form is the work's own record's, else its `composition_inherited` (§12.6.7); such a child stands in its ancestor's column marked "〈kind〉 child", and every card adds its main law's name. The grouping key is the shared core's `description_group_key` (Python `pipeline_description_group_key`; there is no UniFFI export, as no Apple code groups by it): per line it drops bracketed comments ([] and ［］, with their content) and a leading number (`#` or `＃` with digits, digits followed by `. ． 、 , ， ) ） : ：`, or digits followed by a space, tab or full-width space; digits followed by a letter, as in `3羽の鳥` or `2026年`, are not a number), then removes every whitespace character and newline, normalizes to NFC, and is `dg1:` with the SHA-256 hex of that string; `(AI)` stays; a text left empty has no key. The shared fixture `server/tests/data/description-group-cases.json` records the cases. The Server answers `GET /api/history/description-groups` (the lineage groups' parameters; `{groups: [{key, representative, item_count, starred_count, for_revision_count, latest_at}], total, offset, limit}`, newest group first) and `GET /api/history/description-groups/{key}/items` (the history items; a key with no visible works answers an empty list). Works with an image provenance and works whose key text is empty are left out. The key is not stored: the Server keeps a `description_hash` to key map in memory and reads every visible row once per request, so it reads in proportion to the number of works. In the thumbnail tab only descriptions drawn two or more times are listed, plus the selected work's. Choosing, the bulk actions and the double press that opens a work's lineage are those of By lineage. It is a mirror: it never feeds a drawing, and it shows no shares, ranks or charts.

The Library and the history strip filter by model (2026-12-08 author). A menu after Starred, Revision and Shared, set to All models by default, lists a work when its `stage1_model` or `stage2_model`, without surrounding blank space, is exactly one of the chosen values; No model record lists the works whose two columns are both null or blank. The choices come from `GET /api/history/models` (`{models: [{model, count}], unrecorded_count}`): per value, the number of works the listing's visibility (`_readable_by`) lets the caller read, without the trash; a work with two values counts once under each, and the Starred, Revision and Shared marks do not narrow it. The Web joins the values that resolve to one display name (`modelDisplayName`) into one choice that sends them all; choices run from most works to fewest, equal counts by display name, with No model record last. Every listing API (`/api/history`, the lineage and description groups and their members) and its positioning (`anchor_id`) takes `model` (repeated) and `model_unrecorded`; sent together, a work that meets either is listed. With the other filters only works meeting all of them remain. The choice is not stored.

The Library and the history strip each keep their own filters (Starred, Revision, Shared, Model): the strip looks around the work on show, the Library at the whole, so they may filter differently. This has been so since 2026-08, and on 2026-12-08 the author chose to keep them separate. The Web has one function that puts the four on a request and one that keys them for requests, caches and group queries (`web/src/lib/features/library/history-filters.ts`), and the five places that ask for a listing (the strip's fetch, the Library's fetch and positioning, the lineage and description groups and their members) use them. When the strip clears filters to show the selected work, the notice names every filter it cleared, the model included.

Lineage thumbnails initially show 200 works per lineage; Show more adds 200 at a time.

Lineage browsing state is separate from the selected work. Within one rooted tree it retains expanded branches, normal and overview scroll positions, orientation, overview openness, and scale. Selecting a node in the overview does not close it. A new root or unauthorized response discards that state and does not substitute old work images or text; deleted or private nodes follow the fresh Lineage response. The Lineage header groups view controls, the displayed work, the root-to-displayed path, checked works, and colophon or root actions. The displayed work and the checked set are distinct targets.

The web UI follows recorded derivations through Lineage. The Score-similarity-ranked Nearby works display and automatic loading are retired, together with the dedicated `GET /api/history/{item_id}/neighbors` endpoint. Switching works or completing generation does not trigger a similar-work search or fetch. Saved works and Lineage data are retained.

Saved-work export uses a shared menu with a fixed scope. The displayed work or one selected work offers SVG, PNG, a share card, DDL (with plugin definitions), and line animation. The first level of this one-work menu has five entries: PNG, SVG, share card, line animation and More (2026-12-24). PNG, SVG and More open their choices in place; More holds the instructions (DDL), the onpu and the work pack. The browser remembers the last format exported, and the menu starts with “Same as last time: …”. That line is absent when nothing is remembered or when the remembered PNG size no longer exists. Multiple checked works offer chronological work animation and review or AI contact sheets. A Lineage path uses root-to-displayed order. The checked set and the path never mix. The menu snapshots its target when opened and validates each work immediately before export; trashed, unavailable, or failed-validation works are not exported.

The shared core exposes SVG frames for line animation from a saved work's DDL, definitions and locks, compiler settings, and rendering conditions. It compiles the complete Score with the current compiler and resolves it with the current renderer, then reveals one instruction at a time after frame 0, which shows only the ground. Each frame carries its source line ranges; when one sentence produces several instructions, its line is highlighted on the last of them. Source ranges of continuation sentences that affect the same instruction are included. The final image equals ordinary rendering of the same Score and conditions; byte equality with the saved SVG is reported separately. A host may request the DDL beside an image that fills the frame's height, or the image alone. DDL wraps without splitting numbers or words, with fixed line spacing; when it does not fit, the window follows the current line, and frame 0 starts at the beginning. The host supplies the font family and files, and uses those files when rasterizing the SVG. The entry is available to Python and UniFFI.

`line_animation` (Python: `pipeline_line_animation`) accepts UTF-8 JSON bytes with `document`, `definitions`, `compiler`, render `options`, `clip`, `saved_svg`, `show_ddl`, `font_family`, and `font_files`. The first five use the existing compile and render boundary types. Each item of `frames` contains `instruction_count`, the currently highlighted `lines` as one-based inclusive ranges, and the selected `svg` (the DDL-and-picture composite when `show_ddl` is true, otherwise the picture only). `matches_saved_svg` compares the last frame's picture, before it is composed, with the saved SVG, not the composite. The answer also includes the compiler `outcome`, diagnostics, and omissions. `font_files` is returned for the host to pass to rasterization; the core does not choose a system font.

An optional integer `frame_limit` of at least 2 selects at most that many evenly spaced frames from all N+1 frames. The selected index is integer division `k * N / (count - 1)`, where `count = min(N+1, frame_limit)`; a single frame has index 0. The first and last frames are included, and each selected frame is identical to the corresponding full animation frame. Omission returns all frames; a value below 2 is refused with `invalid_animation_input`.

An optional integer `max_frames` of at least 1 refuses the request with `too_many_frames` (an `error` and a `message`, as the other refusals) before any frame is drawn when the number of frames returned (after `frame_limit`) would exceed it. Omission draws every frame without a limit, as before. Zero, a negative number, a non-integer and `null` are refused with `invalid_animation_input`. The Server's single-work export computes from the export height and the canvas proportions how many frames fit its encoded-pixel limit and passes that number. When the core refuses with it, the Server returns the same 400 response as its pixel check after drawing every frame (`this resolution and replay setting produce too many frames`); that check remains.

Pass the saved Score JSON in `saved_score` to replay that Score using instruction origins produced with the saved compiler settings. The core checks the canonical digests and instruction counts of the compiled and saved Scores and returns `saved_score_mismatch` if they differ. It checks the canvas format and aspect ratio and applies the saved render and clipping settings and the compiler's resource policies. A successful replay includes `source: "saved_score"`. A final picture that differs from the saved SVG is still returned with `matches_saved_svg: false`. Omitting the field keeps the existing compiled path and response.

UniFFI's `prepare_raster_fonts(font_files)` reads only the supplied font files and refuses an unreadable file with `font_file_unreadable`. The `RasterFonts` it returns prepares each scene with `prepare_scene(svg)` using only those fonts, so multiple frames reuse the same fonts. The default `prepare_raster_scene` does not load fonts.

The input side identifies the conditions for the next drawing, while the work side identifies the displayed work's conditions. Reading a Library preview alone does not change the next-drawing conditions, and differing values are not an error. Settings hold fifteen pages in four groups (2026-12-24; Examples was added on 2026-12-26): Viewing (Display, Exhibit), Making (Drawing defaults, Examples, Demo, Export), Connections and administration (ChatGPT, Models, Users, DB settings, Other (server), Log retention, Limits), and Extensions and details (Plugins, Unread words). Permission visibility and stored forms are unchanged, and a group with no visible page shows no heading. A page is titled with its navigation name, except that ChatGPT is titled Sign in with ChatGPT. The batch retry count is in Drawing defaults under Batch: descriptions, the source-note choices for pictures are there under Picture, and Clipboard is the sixth tab of Export. A remembered page with an old name opens the page and tab that hold its contents now. Controls that are chosen save at once; typed fields, and fields that take effect together, wait for Save. A setting kept only in this browser says so beside it. On/off settings use a checkbox, two or three choices use radio buttons, four or more use a select, and numbers use a field with − and +, except where a blank means no limit or not set. Body text and descriptions use 14px; supporting information and small buttons use 12px. Selection is shown with checks or a displayed label as well as borders. Small actions have keyboard focus, and closing the edited-work, export, or settings modal restores focus to its entry point.

The Display page includes a text-size slider with five steps: 90%, 100%, 110%, 120%, and 130%, with 100% as the default. Changes appear immediately and are saved to the account when the adjustment is committed. A reset returns to the default. If saving fails, the displayed size remains available with an error and retry action. Missing or invalid values use the default; preferences and pending save responses do not carry over to another account. The pixel sizes above describe the 100% setting. Fixed UI font sizes use shared CSS size definitions and one scale, while relative sizes follow the same root font size. The left panel width follows the text scale, capped at 42% of the viewport on narrow screens. The retained history-strip height is kept separately for each text size and field set. Work SVGs, pictures, and export dimensions are unchanged.

The left panel keeps the input tabs fixed, and scrolls description or picture input and conditions separately from the displayed work's record. Batch has no lower record. The upper region grows to its content, leaving at least 140px for a record when one is present; the drawing action, progress and stop stay between them in every tab. When the next drawing has a parent, a line below the action says it will be drawn as a child and points to New for starting a new work. The parent is the work on the canvas, also when nobody opened it: a batch's latest work, or the child saved from fitting a work to another paper. A drawing after `Start a new origin` has no parent (2026-12-24). A held work without a description shows, in place of that line, that it has none and points to New.

The Description tab places the input, next-work conditions, and drawing action in that order. The input tabs are `Description`, `Image`, and `Batch` (since 2026-10-24; the Image tab, §12.6.6, places the picture file and source note, the next-work conditions, and the drawing action in the same order, and its conditions show only the Vision model, the color catalog and the canvas, without Drawing, Steps and Lift the stroke limit). Each model or catalog row groups its label, change control, and current value, truncating long names with an ellipsis and retaining the full name in the title. The next-work model shows the one drawing model shared by every send. The conditions then show Drawing (In words / With a plan), Steps (the chips Sketch from life and Composition, laws and colors), and Flow (§12.6.7). When the stroke limit is lifted, a read-only mark appears at the end of Flow. The conditions heading shows the canvas value and change control. New instructions are beside the lower instruction heading; the displayed work's sketch, composition and instructions follow a divider and the heading "Sketch from life, composition and instructions of the displayed work" (the heading changed and the composition was added on 2026-11-13). The lower panel scrolls as one region, with the instruction heading and its actions staying at its top and bottom. The section "Composition and laws", between the sketch from life (reading) and the instructions, only reads the displayed work's composition record (§12.6.7). Folded, it still shows the thesis (up to two lines) and the names of the form and the main law with their small figures. Open, it shows a table of the form, the main law, the other laws, the color laws and the reason, and the list of things (number, role, what it is, where a law put it, and the quoted words, with a "From the reading" mark when those words are not in the description), and a button that opens the refinement "Change the composition and laws" (not pressable for a work held by its description; not shown for a work drawn directly from DDL). A record that fell back without a composition shows "No composition" and its reason; a work with no record shows "No record". Whether it is open is saved in the user's setting `composition_open` (folded by default). Open on a saved work, it joins the things to the instructions, the drawing and the caption (2026-11-13). Pointing at a thing in any of its row, the drawing or a line of the instructions shows the same thing in the other three: the drawing frames the box of its chunks with a solid frame and a label (its number and name), the instructions give the lines of its chunks a background, and the caption lights the words the thing quotes when they are in it (spaces aside). Where several boxes hold the point on the drawing, the smallest one's thing is pointed at. Pressing a thing's row sends the instructions to the first line of its chunk. The chunks come from `GET /api/history/{item_id}/composition-boxes` (only while the section is open, once per work and DDL; an answer that arrives after the work changed is not applied). That route is the shared core's `chunk_moves` action `boxes`: it divides the work's DDL into chunks by its title lines (an untitled DDL by its composition record's thing titles), and returns for each chunk its title, its thing's number, its lines in the original DDL (from 0) and the union of the boxes of the sentences whose numeric position it could read. A chunk whose sentences have no readable position (plugin words alone, for example) has no box and joins only its lines and caption words. A work fitted into its paper (a `canvas_fit` work, and a work whose Score's `canvas.fit` declares a ratio other than the paper's) returns no boxes. A work whose configuration cannot be built answers 422 `binding_unavailable`, and a work the user cannot see answers 404. To a work without a composition record of its own, the Server adds `composition_inherited` to its history item (`history_id`, `at`, `via`, `answer`, `requested_form` and `requested_main_law` only; 2026-11-13). It walks the lineage from child to parent the way `description_locked` does (readable edges only, stopping at a cycle), along `replay` (only when the DDL, whitespace normalized, equals the parent's), `tool_change`, `ground_change`, `catalog_change`, `color_arrangement_change`, `canvas_fit`, `layout_change`, `chunk_move` and `touch_change` edges only, and stops at the first ancestor that keeps a composition record; when that record has no answer, nothing is added. `via` names the kinds walked, from the child up. It uses the ancestors and saving contexts the listing already reads, without a query per item. The Web shows the inherited record in the section and on the thesis line marked "Parent's composition", and the open section says "This work is a "〈kind〉" child. Below are the composition and laws of its parent work (date)." The things' links (`composition-boxes`) measure the child's DDL with the ancestor's record. Laws are shown by name; their codes stay only in the generation info's details, in parentheses after the name. The names of forms, laws, color laws, roles, kinds of things and places come from the shared core's names table (schema `inku.composition-names.v1`; the Web's generated module is written from the shared fixture `server/tests/data/composition-names-v1.json`). Instruction editing sits beside the text heading, and drawing from instructions sits directly below the text. Existing input locking, progress, stopping, errors, notices requiring a decision, saved disclosure states, and saving an instruction edit as a child remain intact.

New and edited instructions share a dialog and editor. The default layout supports composing short instructions from the Saijiki: a few lines of text sit above a wide vocabulary overview. Category headings and words form a multicolumn list, with examples and explanations in a separate region that does not move the word buttons. Vocabulary starts visible on narrow screens too, with fewer columns and an adapted preview position. Vocabulary and the quick guide can be toggled; hiding vocabulary expands the text editor. The text retains line numbers that follow wrapping, syntax colors, and line and character counts. Words follow the language of the current text and replace the selection or insert at the cursor. The dialog offers no drawing model and no Lift the stroke limit control: both new and edited instructions use the input panel's current drawing model. New instructions use the tab's stroke limit; edits use the work's recorded value, or off if it was not recorded (the author, 2026-11-19). Drawing, cancellation, progress, stopping, and errors stay below the text. Closing the instruction dialog returns focus to its entry point. New instructions start empty and draw an independent work; editing starts from the target work and draws a child. Failure or stopping retains the draft. Drawing disables text editing, vocabulary insertion, condition changes, and closing.

The settings modal is centered, with each tab's heading and explanation outside the scrolling body. Navigation and fields adapt to narrow screens, while wide tables scroll within their own regions. Model administration edits one selected service at a time, showing published models before expandable connection details. Model rows expose names, IDs and publication; evaluation fields open explicitly for editing. Search and publication filters preserve drafts, and bulk selection or clearing affects only models currently visible. Publication counts, unsaved status, and save actions stay outside the scrolling list. List refresh is disabled while edits are unsaved, and failed saves retain inputs and the dialog. Tab cycles within child dialogs; Escape closes only the child dialog and returns focus to its opener.

The Limits tab lists Drawing volume, Count representation, and Safety limits with consistent rows for field names, explanations, and inputs. Saved values, defaults, and units sit beside the inputs, and changed rows are marked. Narrow screens stack explanations and controls. Only the content scrolls; save feedback and actions remain outside it without covering fields. Edits and restoring defaults remain drafts until an explicit batch save; users can review the number of changes or discard them. Successful saves adopt the server response and identify normalized fields. Refresh is disabled with unsaved changes, editing is disabled during saving, and failures preserve inputs.

Export settings separate Save location, PNG, Animation, Share card, and Watermark. PNG templates use explicit per-row saves, requiring a name and an integer height from 64 to 12000 px. Add, update, and delete requests run one at a time, and failed saves retain drafts. The UI distinguishes account-level PNG templates from browser-local export defaults and explains browser-default downloads when folder selection is unavailable. Animation settings switch between one work's layers and transitions between multiple works, sharing the same format and resolution defaults.

User administration provides search and a single permission/no-group filter, with wrapping names, emails, and groups. Only the selected account is edited, and the add-user form opens explicitly. Unsaved edits prevent list refresh and reselection; failed saves retain the inputs and error. Permission and membership explanations accompany the fields, and group management is expandable. Existing authorization rules are unchanged.

Major UI areas:

- App rail: compact navigation with an explicit expand/collapse toggle, user
  menu, profile, settings, language and theme controls. Help (icon `rail-help`,
  between the tooltips switch and the settings, shown in every UI mode) opens the
  user help in a new tab in the display language (`/help/ja/web.html` or
  `/help/en/web.html`; other languages get English). The About inku-lang window
  links to it the same way. The help is static HTML that
  `docs/help/tools/build.mjs` builds from the Markdown sources in `docs/help/`
  into `web/static/help/` before the Web build and dev server, served under
  `/help/` and kept out of git. The same pages are published to GitHub Pages
  (`https://oikawas.github.io/inku-lang/help/`)
- Input panel: description, image, and batch modes
- DDL display and editing: one DDL in the drawing flow, with word highlighting
  and `Draw from DDL`. The box is directly editable in single view with DDL and
  a lineage target, outside generation, demo, or grid processing. Redraw is
  disabled for an absent body. The box shares its editor with the DDL dialog,
  which adds line numbers, inline Saijiki, and a short syntax guide
- Canvas panel: SVG display, zoom, pan, output tabs, work-conditions header,
  and work actions and export at the bottom. Web zoom controls (buttons, wheel,
  and keyboard) keep the point on the work at the center of the visible area fixed,
  including after panning and when crossing the fitted scale. An explicit fit
  recenters the work.
- History strip: recent works, hover metadata, star markers, pagination. **The reader chooses
  which information is printed under each thumbnail** — up to three of generation, model, engine version
  and file size, and **zero may also be selected** (choose nothing and only the pictures are shown)
- History manager: larger history view, trash, restore, permanent delete, star filter,
a shared-only filter, and
per-work sharing. The sharing dialog has two parts. `Group sharing` lets the work's destination group (the user's organisation group) view the work and grants no edit permission. `Individual sharing` picks a recipient (a `User` or a `Group`) and a permission (`Can view`, or `Can edit`, which also allows starring, trashing and deleting) and
lists who currently holds the work, each with `Remove`; the Library list view opens it from each row's `Share settings` too. **A work shared by somebody else carries a mark** — this
is the screen where people select and delete, and without the mark another member's work sits
there looking exactly like their own. **Recipients can be picked by name among the members of
your own organisation group**; a member who cannot fetch candidates types an id directly (the
full roster is not opened)
- Settings modal: fifteen pages in four groups (Viewing, Making, Connections and
  administration, Extensions and details); the pages shown follow permissions and
  the Standard/Detailed selection
- Confirmation window (2026-12-24): one shared window with a heading, a message
  and buttons, in front of every other window; the browser's own confirm is
  used only for reloading the page or closing the tab. Opening it focuses `Cancel`, and closing it returns the focus. Escape and
  a press outside mean `Cancel`: they close the confirmation only, and the
  settings, Library or editor behind it stay as they were. A window that only
  reports has `OK` and no `Cancel`. A message about deleting says whether it can
  be undone and what goes with it. Restoring from the trash does not ask. When a
  drawing started from a window such as Change the description is refused at its
  confirmation, that window and its text stay. On the question about unsaved
  writing, the button that stays reads `Keep writing`
- Failed actions (2026-12-24): when the answer to a proposed DDL completion
  (accept it, keep the saved DDL) or the cancelling of an interrupted operation
  fails, the reason is shown beside the button, which can be pressed again. When
  a star, a To refine mark or group sharing cannot be saved, the mark goes back
  and the window "The works could not be changed" gives the reason; the sharing
  dialog says so inside itself. Dark or light mode, tooltips and the download
  folder go back when they cannot be saved, and the window "The setting could not
  be saved" gives the reason. The caption's display, direction and position and the
  automatic title stay as chosen, and the same window says that reloading the page
  brings back the setting from before; it says so once per setting until a save
  goes through. The demo settings (also when they could not be read) and the models
  picked for the model comparison are treated the same way; the saves a running demo
  makes by itself, and the removal of a model that left the list, say nothing.
  A copy button reads "Could not copy" when nothing was copied
- Stops and sign-outs that did not arrive (2026-12-24): a pipeline drawing (single,
  picture, picture folder, instructions, refinement options, repositioning) is carried
  forward by the Server, so the remaining LLM sends and the drawing may go on when a
  stop does not reach it. When the stop fails to arrive or ends in a 5xx, the window
  "The stop did not reach the server" says that it may still be running, and
  `Stop again` sends it once more, as often as it takes. Options stopped by one press
  share one window. A description batch shows the same window when the record of its
  end did not arrive; sending again finds the batch's running lines through
  `GET /api/pipeline/activity` and stops them. Nothing is shown when the Server
  answered with a 4xx or the session has ended. When a sign-out does not arrive, the
  page is cleared and the sign-in screen says that this browser is still signed in,
  with `Sign out again`. A 401 means the session had already ended and counts as
  arrived. The notice goes once the sign-out arrives or someone signs in
- What the browser keeps, and whose it is (2026-12-24): anything holding a user's own
  words, folder and file names or save location is kept per user id, and is read and
  written only while that user is signed in: the batch failure report, the
  picture-folder history, the download folder, the watermark author, instruction
  drafts, and the last animation settings. Preferences of look and export format stay
  per browser. Records from before the split are shown to nobody. The failure report
  and the download folder are removed; a picture folder moves to the user whose batch
  the Server lists it as (`GET /api/pipeline/batches`). The remaining folders and the
  author name exist nowhere else, so they are left in place, unshown
- Examples (2026-12-26, the author): `Examples`, just left of `New` in the
  Describe tab's heading, opens a window that lists example descriptions. Two tabs
  switch between Japanese and English; the language of the screen comes first and
  is the one shown. Choosing a text starts a new work as `New` does (no parent, and
  the next conditions and the model go back to Drawing defaults) with that text in
  the description box. Nothing is drawn. An example left as it is does not count as
  unsaved writing. Declining the unsaved-writing question leaves the window, the
  work and the text as they were. Simple UI shows the button too. The Server keeps
  the examples per user. The Examples page of the settings (in Making) rewrites,
  adds, deletes and reorders each language's texts and stores them on `Save`: at
  most 10 in a language, each up to 4,096 characters, with outer spaces removed and
  empty boxes left out. A language emptied on purpose stays empty. `Restore the
  original … examples` works on one language and also takes effect on `Save`. The
  first examples are 10 in Japanese and 10 in English, and are not translations of
  each other. A language left unchanged is not stored and follows the release. `Save`
  sends only the languages that were changed, so the other one, saved in another
  window, stays. The
  shared core holds the first examples, the limits and the normalization
  (`example_descriptions` in `settings_defaults`, and
  `normalize_example_descriptions`); the API is `GET` and `PUT
  /api/auth/me/example-descriptions` (`PUT` leaves an omitted language as it is, and
  null puts its first examples back). This is separate from Demo, which keeps
  drawing by itself
- Unsaved writing (2026-12-24): the confirmation window asks before an action that
  would lose text a person changed and has not kept as a work or a draft. It looks
  at the description, the instructions box, an image's source note and the batch
  descriptions, and at a chosen picture or folder that has not been drawn. A
  difference in outer spaces only, an emptied field, text the program put there,
  and text in `Batch description history` do not ask. It asks on opening another work (history strip, previous, next,
  latest and oldest on the canvas, arrow keys, paging, Library, Lineage), on `New`,
  on choosing a text from `Examples`,
  on closing the instruction editor or Change the description, on starting a
  drawing that replaces the writing (new instructions, `Paint again from this
  description`, the demo, a batch started, resumed or repeated for its failures, a
  picture folder), and on picking from `Batch description history`. Choosing another picture is itself
  the order to replace, and does not ask. Refusing leaves
  the work, the selection and the text as they were. After discarding, browsing on
  does not ask again. One press never brings two questions in a row: `New` over a
  resumable batch asks only that, and the picture upload notice and the canvas-fit
  question name the writing that would go.
  The instruction editor also offers `Save a draft and close`, and does not ask when
  the text equals the saved draft. What a person did not start never asks and never
  rewrites unsaved writing: the child drawn from a window such as Change the
  description, the results of a picture folder, a failure after another work was
  opened, and a description typed while its drawing runs. Moving the displayed work
  to the trash shows its neighbor, but not over unsaved writing: then only the text
  stays, belongs to no work, and is drawn as a new work without a parent.
  Signing out also asks first, about unsaved changes on the Examples page too. Reloading the page or closing the tab brings the
  browser's own confirmation, only while a box holds unsaved writing or an open
  instruction editor or Change the description window holds a change (or, as before,
  a refinement holds unsaved options, and also while the Examples page of the
  settings holds unsaved changes); except for those examples, never during
  the demo, and on the sign-in screen only while writing waits there (next item). The reload the app itself makes after
  restoring a backup, and opening the Mac helper for the ChatGPT connection, do not
  bring it. The confirmation before a restore says that unsaved writing is lost
- Unsaved writing and an ended session (2026-12-24): when the session ends by itself
  and not by signing out, the unsaved writing (what the item above looks at, text just
  sent to be drawn, the edit in an open instruction editor, the text in an open
  Change the description window, and unsaved changes on the Examples page) and the conditions for the next drawing that the user
  changed (all four input tabs) wait in the page's memory, tied to that user. They are written neither to browser storage nor to the
  Server. The page is cleared of everybody's text before the sign-in screen appears,
  which says only that writing is kept, not whose or what. When the same user signs in
  again, the work the writing belonged to is opened instead of the newest one and the
  writing goes back over it, with the same parent for the next drawing, the same work
  for the title and the same instructions to compare with; after `Start a new origin`
  there is still no parent. If that work no longer opens, only the text comes back,
  without a parent. The Change the description window comes back open, with its stroke
  limit and model. Changed conditions alone come back too, but are not called unsaved
  writing: neither the sign-in screen nor a reload mentions them. The position notation
  follows the settings. Unsaved refinement options do not come back. Nothing is kept when another user signs in, when the user signs
  out, or when nothing was unsaved: the newest work opens
- The rail's look (2026-12-24 author): every button, the logo and the languages included,
  is a 30px square with a 20px icon (the logo's is 22px). Expanding the rail stretches the
  square to the row and leaves the icon in place. An open menu and the open settings take
  the accent colour for frame and ground. Round buttons float over a picture; square ones
  operate the app
- Close × (2026-12-24): 30px without a frame on every dialog and drawer. The ones that
  float over a picture, on the lineage map and in the presentation, stay round
- To refine mark and deletion icons (2026-12-24 author): the To refine mark is a flag,
  filled on a marked work and outlined on others, and the filter for it shows the same
  flag; the gem is the Refine action alone. Moving to the trash is a trash can everywhere,
  and the permanent delete a trash can with a × at its lower right
- Tooltips (2026-12-24): never cut by a panel or the window's edge, and in front of
  the open window. They appear under the pointer and on keyboard focus, and go
  when the button is pressed, on scrolling, and when the button moves or goes away.
  When a press changes the text ("Copied"), the tooltip returns with it. A side
  without room gives way to the opposite one. The rail's `Hide tooltips` also covers
  the settings, the Library, the refinements and every window. The description shown
  over a history strip thumbnail is not a tooltip and stays
- Saijiki drawer preview (2026-12-24): its frame has one height from the start, so
  the words below do not move whichever word is pointed at. A longer explanation
  scrolls inside the frame

In the Library, inline delete is on the list view and on the cards grouped by
lineage or by description. The thumbnail cards in time order have none: select works and
move them to the trash together. Thumbnail cards do not show Share settings. It
remains available in the work preview and list view.

The work-conditions header shows the displayed work's models, color catalog,
and canvas. Work actions, including star and sharing marks and export, appear
below the canvas.

For history display, model, catalog, and canvas values come from the history
item when available. Conditions for the next drawing come from the current
selections. The canvas header compactly groups labels and values for the
displayed work's generation, models, color catalog, canvas, SVG size, and
creation time. On the Work tab, the thesis line sits under the header (2026-11-13):
the label "Thesis", the displayed work's thesis (one line, cut with an ellipsis, the
full text kept in the title) and, on the right, the names of the form and the main
law with their figures. It only reads and has nothing to press; a narrow panel hides
the names. A work whose composition record has no thesis shows no line. Over the thesis line sits the
title line (2026-11-28, the author). A work need not have a title; a title is one line of 1 to 100
characters once its outer spaces are trimmed, and an empty one is no title (the shared core's
`work_title` rule). On a work the author may edit (their own), pressing the title (or "Add a title"
when it has none) opens one line: Enter saves, Escape cancels, and saving it empty removes it
(`PATCH /api/history/{item_id}/title`; a refused title is 422 `title_too_long` or
`title_control_character`). A title being typed belongs to the work it was opened for. When the work on the canvas
changes, by a finished drawing or by opening another, the text stays, under "Title of the previous work" with that
work's description, and is saved to that work; meanwhile the title of the work now shown is read-only on the line
below. An editor with nothing changed closes. The questions before signing out, reloading and closing the tab count a
title being typed as unsaved writing (2026-12-24). A work that may not be edited and has no title shows no line. The title and thesis lines open and close together by one button at the right end of the condition strip (`right-tabs`), past the creation time (2026-12-08, the author). It is shown on the Work tab only, with the history strip's open / close icon (`history-collapse` while open, `history-expand` while closed) and size (28 × 24 px); its aria-label and title are "Collapse the title and thesis" and "Show the title and thesis" (Japanese 「作品名と命題を仕舞う」「作品名と命題を表示」). Closing them gives the canvas their room. When a narrow panel drops the conditions to a row below, the button stays at the right end of the tabs' row. The state is kept in the browser's localStorage `inku-work-header-collapsed` (`collapsed` or `open`; any other value, or a store that cannot be read, leaves them open), so it holds across a reload and when another work is opened. The history strip's open / close button is kept the same way in `inku-history-strip-collapsed` (before, it lived only in the component and a reload opened it). Library cards
and the representative of a lineage group show the title over the head of the description. A child made
by refining takes its parent's title when it is saved (the author's choice). When the author's setting
`auto_title` is on (Settings > Drawing defaults, off by default, not shown in the Description tab), only a
drawing from a description without a parent (a Description tab drawing or a batch line) sends the shared
core's `generate_title` stage once (prompt `inku.work-title-prompt.v1`, reading only the description with
its labels cut), after the catalog is chosen and before the sketch and the plan or the reading, and saves
the title it answers. It is sent with the drawing model and counted among the sends as the stage `title`.
A failed, empty or refused answer leaves the work untitled and the drawing goes on. A title does not change
the picture, so the drawing options record (`draw_options`) does not hold it. Adding, changing or removing a title takes effect
on the next search in the Library and the history strip. In the input panel, the current color catalog and its change
control share a row, with long names truncated with an ellipsis and the full name retained in the title.

The Display page of the settings modal carries the choice of **which facts the history strip prints**.  Up
to **three** of generation, model, engine version and file size are chosen, and they
are printed in the declared order rather than the order they were picked.
**Choosing none is a stored answer, not a return to the default**, so **an account
that has not answered and an empty selection are treated as different things**.  A
fourth choice is refused rather than allowed to evict an existing one, and the
limit is shown on screen.  **File size is a quantity the server reports about a
stored work**, not a count of the SVG the browser received: the listing that fills
the strip does not carry the picture, so counting what arrived would report every
work as nothing.

The canvas panel also supports viewing-oriented controls.  A fullscreen icon in
the drawing tab opens presentation mode, which maximizes the current SVG and
shows a compact control bar for history navigation, latest item, star toggle,
instruction caption toggle, and close.  Escape closes presentation mode.  A
caption icon in the drawing tab toggles an instruction caption. In horizontal
mode, the normal canvas caption uses 10% left and right margins relative to the
drawing tab and is clipped inside that tab; presentation captions use 10% left
and right margins relative to the window. Headnotes containing Japanese offer
Horizontal/Vertical controls in both views. Vertical text reads top to bottom
and right to left, preserving line breaks and emphasis. Long vertical headnotes
scroll within their frame. The defaults are horizontal and left; text without
Japanese stays horizontal without changing the saved preference. Headnote
position in Settings > Display selects left or right for vertical placement and
horizontal text alignment. Captions display the original
user-facing instruction text, not the internally augmented prompt of the sends that write the instructions; this
keeps emotion-hint or system prompt material out of presentation captions.

The history DB remains the source of truth for renders saved by the web UI,
`inku-cli`, Android headless CLI, and other API clients.  The web UI periodically
refreshes the latest normal history page while the signed-in user is viewing the
latest non-filtered history.  It also refreshes when the browser window regains
focus or a hidden tab becomes visible.  This allows CLI-saved renders to appear
in the history strip without a manual reload, while preserving the currently
selected history item when it is still present.  The UI does not auto-replace
history while the user is viewing starred-only history, search results, older
history pages, or while a history request is already in flight.

PNG export options are managed as per-user templates in the settings modal's
export tab.  Each template has a name, description, and y-axis height in pixels.
The default templates are `PNG 1080px`, `PNG 2160px`, and `PNG 4320px` (the
older stored defaults `1024px` / `2048px` are replaced automatically, while
templates the user edited are kept). Android keeps heights up to 2160px and has
no `PNG 4320px` (author's decision, 2026-10-06). The PNG choices in the shared Export menu
are generated from these templates, and export width is computed from
the target work's canvas aspect ratio.

`Copy to clipboard` on the Work tab's canvas copies the displayed work as a picture. Under `Settings` → `Export` → `Clipboard` the user chooses `Format` (`Picture only` or `Card`) and `Picture height (px)` (256 to 4096, default 1080); this is kept in the browser (`localStorage`). The card uses the share card's settings and can be copied for a saved work only. When the page is not on a secure (https) connection the browser may refuse, and a notice says so.

Share cards are composed by the shared core (`core/crates/inku-app-logic` `saved_work` action `card_svg`) as a 1080px-wide sheet with 32px margins on `#fcfbf8` above a warm lower plate (`#f4f0e8` separated by a 1px `#e6e0d5` rule) and rasterized everywhere with the bundled variable `NotoSerifJP-Variable.ttf` so every surface produces the same sheet. The headnote (`19.5px` weight 400) and bottom-right seal (`inku_card_seal`, pairing the official 5×5 15-tile inku mosaic logo with `inku`) are on by default; optional title (`23px` weight 600), date, and model (`12.5px` weight 400) default to off and can be opted into per host (Server `POST /api/history/export-card` `include_title` / `include_date` / `include_model`, Web `Settings` → `Export` → `Share card`, CLI `export-card --include-title` / `--include-date` / `--include-model`, Apple `ExportSettingsView` and `ExportView`, Android `composeShareCardSvg`). Visible corner watermarks are omitted on share cards so they never overlap `inku_card_seal`.

Exported works (SVG, PNG, share cards, clipboard copies, and contact sheets) can carry a digital watermark built by the shared core (`core/crates/inku-app-logic` `saved_work` actions `watermark_defaults`, `watermark_svg`, `watermark_png`, `watermark_png_chunks`, and `watermark_read`). Watermarking runs strictly as export-time post-processing: the canonical SVG stored in the database, `canonical_score_digest`, and `render_hash` stay byte-for-byte unchanged. Invisible metadata is embedded in SVG as `<metadata id="inku_watermark">` (coexisting with `inku_metadata`) and in PNG immediately after `IHDR` as an uncompressed UTF-8 `iTXt` chunk with keyword `inku:watermark` plus `tEXt` `Software=inku` (compressed `iTXt` payloads are refused on read). The JSON payload carries `v` (`1`), `generator` (`"inku"`), optional user-selected fields (`render_hash`, `work_id`, `created_at`, `export_kind`, `author` up to 120 XML-safe characters), and `digest` (a SHA-256 hex digest of the other canonical fields for integrity checking only, not cryptographic authenticity). Defaults enable invisible metadata (`enabled: true`) and `render_hash` (`include_render_hash: true`), while all instance- or host-identifying fields (`include_work_id`, `include_created_at`, `include_export_kind`, `author`) and the optional bottom-right corner signature (`visible`, drawn with bundled Noto Serif JP and omitted on share cards to avoid duplicating the seal) default to off. Each host exposes these toggles under its Export settings (Web `Settings` → `Export` → `Watermark`, Android `ExportSettingsPanel`, Apple `ExportSettingsView`). On Web, turning watermarks off keeps the local browser canvas path untouched; when enabled, PNG and clipboard picture exports keep browser-drawn pixels and splice core-built chunks from `POST /api/history/watermark-chunks` after `IHDR`. Server also provides `POST /api/history/export-svg`, `POST /api/history/watermark-read` (kept for inspecting exported SVG/PNG files through the Server without requiring the native wheel locally), and `POST /api/history/export-card` (`watermark` override); the read-only watermark routes (`export-svg`, `watermark-chunks`, `watermark-read`) are exempt from the DB write lock, and `GET /api/history/{item_id}/svg` keeps its canonical output, `ETag`, and gzip behavior unchanged. The CLI provides `--no-watermark`, `--watermark-visible`, `--watermark-author`, `--watermark-include-work-id`, `--watermark-include-created-at`, and `--watermark-include-export-kind` on `history png` and `export-card`, plus `inku-cli watermark-inspect <path>`.

The shared Export menu on a work, Library, or Lineage opens Line animation for one work and Transition animation for multiple works. For one work, the current compiler and renderer show the finished picture first, then the ground and each DDL instruction in turn. Choose DDL beside the picture or the picture alone, the interval (0.1–30 seconds, default 0.3), and replay behavior. The Server reports whether the final picture matches the saved SVG and the compiler outcome; Web shows a notice for a mismatch or incomplete compilation.

For two or more works, checked works switch from oldest to newest, while a
Lineage path switches from its root to the displayed work. The settings export tab holds defaults for the shared
format (APNG/GIF), resolution, and custom height, single-work DDL display,
interval, and replay behavior, and the multiple-work transition and hold time.
The export modal shows the controls for the selected number of works. Size and
save location are shared by both modes. Supported browsers offer a save-location
button to choose a folder. Starting an export saves its settings per user in
this browser for next time; the settings tab can also change them. A folder
chosen in the modal applies only to this export. Without a destination override,
the existing save settings apply; browsers without folder selection use their
own download settings. Failure to write to a folder chosen for this export stays
visible in the modal and does not redirect the file to another destination.

Lineage provides separate Export menus for the displayed work, the path from
the root to the displayed work, and checked works. Each menu snapshots its
target when opened; exporting checked works does not add unchecked ancestors or
the displayed work automatically.

---

## 8. The Cost of Choosing and the Balance of Making

### 8.1 The Problem

"For most people, choosing is a cost" — and yet "making is a succession of
choices."  How does DDL hold that balance?

### 8.2 The Approach

**Axis 1: the grain of a choice**
- what is left to the author is the **coarse choice, at the level of intent**
- fine choices (parameters) are left to the LLM and to sway

**Axis 2: the timing of a choice**
- minimize the choices made in advance (writing the description)
- put the weight on the choices made afterwards (picking among several outputs)
- a choice that has something to compare against is cheap

### 8.3 What That Implies for the Design

Once the description is written, several options are generated at once, and the
author picks one, rewrites the description, or regenerates.  The cost drops from
"make something out of a blank page" to "look at what is laid out."

### 8.4 Making the Afterwards Choice Concrete: Regenerating the Composition (v1.52)

Regeneration happens at the composition stage.  It does not break the default
determinism, and changes only on an explicit action.  The performance stage
(Another performance: the refinement "Change the touch with words", and the
touch of autonomous refinement and of the CLI's `refine --kind touch`) was
removed on 2026-10-14 by the author's decision, because the words were used only
as a seed and never for their meaning.  The performance seed (§13.8 / §14.4) is
decided when a work is drawn and is not changed by refinement.  `touch_change`
works saved before then redraw from their saved `render_seed`.

| Stage | Name | What changes | Cost |
|---|---|---|---|
| Composition | Change the placement | The ranges written as numbers, by principle or by chance (§12.6.3) | no LLM call (rebuilt from the saved normalized DDL with its numeric ranges chosen again) |

“Change the placement” chooses again the ranges written as numbers, by principle or by chance as the author picks (§12.6.3). A work with no numeric range redraws the same. The concrete angle of a tilt word and the corner among its four candidates, which works of Saijiki v4 and earlier carried, are rewritten into numbers by the migration to v5, so they are no longer reselected in new works. It must not invent or reselect a composition family, technique, color, touch,
relation, or element count.
Stage 1.5 used to reinterpret `center` as one of six focus candidates and let
variation move that focus; on 2026-09-27 this was removed so an author's
position word is never read as another position, and variation, left with
nothing to move, was retired on 2026-10-04 (§12.13). A feature that decides composition is to be designed separately. The
description, normalized DDL, and explicit attributes remain unchanged.

This composition regeneration is the substance of §8.2's "put the weight on the choices made
afterwards."  A generator with wide dispersion also produces more misses, but a
miss is handled by the human act of choosing among what is laid out, not by a
governor that averages it away beforehand.  Choosing is part of making, standing
beside the refining of the description.  The final judgment of quality belongs
to this afterwards choice as well: the judge metric is a reference value for
regression detection, never an acceptance gate.

**Labels in the UI.**  This specification and the internal design keep the
musical figure — description, score, performance.  The main action buttons
replace those figures with plain operational words, so that someone touching the
app for the first time can predict what a button does: performance is shown as
touch, composition as layout, and interpretation as reading.  How the work-editing menu
realizes this — the three refinement groups, model comparison, and the Lineage
card menu — is in §7.8, "The Reference Web
Application."

Model comparison follows the placement, selection and saving rules in §7.8. Each selected model runs every send; comparisons that fix the model of some sends are retired.

Normal drawing uses one drawing model for every send, while reading image input uses a separate Vision model setting. The Image tab (§12.6.6) paints with the model of that Vision setting, and the model selection it opens shows only the Vision list. The model-selection dialog opened from settings has `LLM` and `Vision` tabs; the description, batch and image change controls open the relevant list without a tab bar. Both lists show the same published, active models in the same order. When a saved Vision choice is absent or unavailable, Web tries the shipping default, the drawing model and the first usable entry, in that order. If the saved Vision or colophon model uses Sign in with ChatGPT, Web keeps that selection even if the account disconnects or the model is unpublished. `GET /api/models` retains the LLM `catalog` for old CLI clients and returns identical `llm_catalog`, `drawing_catalog` and `vision_catalog` lists. Each user retains a colophon-specific model choice, initialized from the normal Vision default and restored on opening the colophon. Explicit model requests and old settings follow §12.5.

All model information is kept in one file, `core/crates/inku-pipeline/data/model_catalog.json`, in the common format `inku.model-catalog.v2` (the author's decision of 2026-10-13): every provider's and Sign in with ChatGPT's models, with their recommendations, mean seconds, estimated costs, Japanese/English comments and labels. The Server reads it and hands it out through the API, and macOS and Android bundle the same file when they are built. A measurement is reflected by editing that file and deploying it. When the file changes, its information is laid whole over the matching ids an installation stored (the name the installation shows stays). A provider an administrator added rather than a builtin one is followed the same way when the catalog names its id (Mac local LLM, `local-mlx`, the author's decision of 2026-10-15); its name, address and model list stay the installation's. An administrator's edits in model settings last until the catalog next changes. A model that first appears in a refetched list takes what the catalog knows about it, except an end-of-life mark, since the list offers it.

The shared core decides the builtin and retired providers, defaults, normalization and updates of provider and user model settings, model-reference splitting, qualification and resolution, list refresh, and validation. The Server owns environment variables, HTTP, DB access, and encryption and decryption of keys, and returns the decisions through its API. Web reads lists and references from the API, hides the list while loading, and offers a retry if loading fails. Apple clients (macOS / iOS) and Android also use the same shared core's `model_catalog` (`send_target`, `model_choices`, and the like, §12.5), while each host owns credential storage, HTTP transport, and UI ordering.

The shared core embeds this JSON at build time and decides the catalog labels and picker metadata; Server returns those decisions through its APIs. When the catalog changes, rebuild the shared core native wheel so the Server picks up the update.

Models carry labels. The label table (the catalog's `labels`) gives each a Japanese and an English name and says whether a model carrying it can be published: Measured, Unmeasured and End of life (the author, 2026-12-05; Older model, Not supported, No response when measured and Paid plan only were removed). Only End of life keeps a model from publication, and only it makes a fold (two groups, in service and End of life, the latter closed at first). The other labels are badges on a row: they do not group and do not block. End of life is not written in the catalog; each installation sets it from its refetched lists and from /api/show. The core works out Measured and Unmeasured from the row: a row holding at least one measured value (a recommendation, a speed, a cost or a comment) is Measured, and a row holding none is Unmeasured. A model can be published when it does not carry End of life. The three badges differ in shape (the author, 2026-12-05: "make Measured and Unmeasured tell apart at a glance"): Measured is a pill with a faint accent ground, same-colour text, a thin solid border and a leading check; Unmeasured is an unfilled pill with a muted dashed border and text and a leading empty circle; End of life is a solid warning-coloured outline. They share one height, text size and corner radius, and their colours come from the theme in both light and dark. The model chooser, the settings picker and model administration's published-model row (Web), Android and macOS/iPhone use one component each, and the chooser's first star row is named Fast & cheap like the Drawing quality row. The Sign in with ChatGPT models whose ids the OpenAI API also has (gpt-6-luna, gpt-6.2-sol, gpt-6.2-astra, gpt-6.1-terra) carry the OpenAI API's measured values (seconds, cost, Fast & cheap, Drawing quality, comment), the comment starting "Measured on the OpenAI API. ". Every listed model carries the `labels` and `fold` worked out for it, and the responses carry the table as `model_labels` (the booleans `eol`, `not_supported` and `legacy` stay alongside for older readers). The same rules are listed in `core/crates/inku-pipeline/data/model-catalog-cases.json`, against which the Web, macOS and Android check themselves.

Each model can carry a shared five-level recommendation (narrowed per stage where a model was measured per stage), Japanese/English comments, a speed class and label, an approximate USD cost (`cost_usd_llm` per drawing) and measured mean seconds (`speed_llm_seconds`). The cost and the means carry over through saving and catalog refresh; a value that is not a number, a negative value and zero seconds are dropped. **A model without a cost shows "N/A" on every host; a model of a free provider or a provider on the user's machine shows 0** (the author, 2026-12-08). The provider definitions decide which, by `cost_free`: nvidia and ollama in `provider-definitions.json`, `local-mlx` in the catalog's providers and Android's `local-litert-lm`. A catalog row may also carry `cost_free: true`, for a model free inside a provider that is not; today the eight Gemma rows of the Gemini API carry it (the author, 2026-12-10: sends to Gemma did not reduce the Gemini API credit, and the pricing page gives Gemma 4 no paid tier). No other Gemini API row carries it. When the core builds a list (`provider_catalog`) it fills an absent cost of such a model with 0 after the labels are worked out and marks the row `cost_free: true`; the 0 is no measurement, so the Measured or Unmeasured label does not change, and saving a marked row does not store the 0 (`normalize_models`). A model of another provider or row without a cost, such as a Gemini API model other than Gemma or any Ollama Cloud model (gemma4 included), keeps the field absent and shows N/A. Catalog 5.0.0 removes model purpose flags. Old settings, imports and registrations retain their publication choices. The core discards `purposes`, `model_purposes` and Vision-specific ratings, costs and timings. Settings and list rows omit the flags. Drawing and image selection share the sole outer key `llm` in `levels`, `tiers` and `sort_keys`. Free providers receive a zero only for drawing cost. The legacy `recommendation_level` supplies a missing `recommendation_llm`. Model administration edits the shared recommendation in the same three tiers, stored as 5, 3 and 2, and the cost and the means; it has no speed-class field. Sign in with ChatGPT models are edited with the same fields (§12.5). Catalog 4.3.0 keeps details only for the 13 models measured on 2026-12-02, 12-05 and 12-30 (four from OpenAI, five from Anthropic and four from Gemini). Every other row holds its id and name and is Unmeasured (the author, 2026-12-05). Publication selection files the end-of-life models into a fold below the list, closed at first. A model's row shows every label it carries, a label that keeps it from publication in the warning colour. Selecting or clearing the shown models acts only on the list and the folds that are open. **The screens that choose a model show nothing floating** (the author, 2026-11-12: "abolish every float shown when choosing a model"). The evaluation card (purpose badges, recommendation, cost, speed, comment, status) and the tooltips for the selected model's name, and the purpose buttons, rate limits and service ID in model administration were removed. The user's model selection, the model selection dialog, refinement's Change model and model administration all show a model only by the name, stars and status labels inside its button. The stars read stored 4–5 as ★★★, 3 as ★★☆ and 1–2 as ★☆☆; the five stored levels stay the measurement scale and still order the cards. Beside Fast & cheap, the LLM list shows a separate Drawing quality star row (the author, 2026-12-05): the field `drawing_quality_llm` (a level; ★★★, ★★☆ and ★☆☆ are 4, 3 and 1) is held only by the 13 measured models and counts as a measured value. The author rated Claude Sonnet 5.6 ★★☆ for drawing quality on 12-30. Its ten texts and the app version differed from the 12-02 survey, so comparisons of time and cost are approximate. The ratings for the original 12 models were determined by adding, with equal weight, the author's "usable" marks over the 24 works (12 models × narrative and geometry) and the mean of the two passes (forward and reversed) of Fable 5.2 (a model's full mark is 4): 3 or more is ★★★, 2 or more ★★☆, less ★☆☆. The core returns it as `selection.drawing` (level and tier), a model without it shows "N/A", the list order stays Fast & cheap and is never changed by it, and model administration edits it in the same three tiers. The cost, the measured means and the comments are read in model administration's edit fields.

The screens call this rating "Fast & cheap" (Japanese 速くて安い度; the author, 2026-12-05, formerly "Recommendation"). The 13 measured models are ranked by the mean seconds of one drawing and the cost of one drawing, the two ranks are added, and the four lowest sums receive ★★★, the middle five ★★☆ and the four highest ★☆☆. These ratings are stored as `recommendation_llm` 4, 3 and 1 (no Vision or stage value). The model selection panel and model picker dialogs show the stars (★★★, ★★☆, or ★☆☆) at the right edge of each model button. Ordinary Web drawing-model selection uses the lower available stage score (`recommendation_stage1`, `recommendation_stage2`), or the LLM score when there is no stage rating. Generic pickers in Demo and the Instruction editor use the shared rating. A model without a rating shows “N/A” (the author, 2026-12-05; formerly “—”). Long model names wrap without overlapping the stars (the author's decision of 2026-10-14).

Drawing uses one model for both stages; two stage rows are not required in every picker and do not imply separate stage selections. The Vision picker uses the same Fast & cheap stars and order, and omits Drawing quality.

Administrators can save non-negative RPM (requests per minute), TPM (input tokens per minute), and RPD (requests per day) values for each service in model settings. Zero disables that cap. The fields carry no explanatory tooltip (the author, 2026-11-12). Gemini starts at the recorded allowance of 30 / 16,000 / 14,400; other services start at zero. Administrators enter their current contractual limits.

The Server's shared pipeline totals sketch-from-life prose, the sends that write the instructions, catalog selection, hole completion, and retries across all users and batches using the same service. It reserves capacity at send start, using 90% of RPM/TPM over the last 62 seconds (at least one slot for a small positive cap). **A single request over that share of TPM is sent by itself instead of being refused** (the author, 2026-12-26, I-797). TPM paces the sends and is not necessarily the provider's own limit, so the request waits until no send with counted input remains in the last 62 seconds, and the provider decides. Waiting requests go in the order they came: an oversized one waits for everyone before it, and the others only for an oversized one before them. A request that stops waiting gives its turn back and does not hold up those that come after it; those already waiting still wait until the time they were given. A request that overlaps an oversized one may wait one to two minutes, and longer when several oversized ones overlap. If the provider still answers 429, the failure is `input_over_budget` and the same request is not sent again. Gemini reserves its `countTokens` result, including system instructions, text, and function schema, with 10% headroom. Other connections conservatively reserve the outgoing JSON's UTF-8 byte length plus 128. Successful replies reconcile the reservation to actual input usage. With TPM enabled, Gemini does not send a generation request without an input count, and missing usage or an uncertain send retains the reservation and imposes a 62-second wait. With TPM disabled, missing usage alone causes no wait.

Usage, reservations, and the 429 cooldown are persisted in the DB and survive restart. Concurrent admissions are serialized in the DB. RPD includes retries and known 429s, resetting at midnight Pacific time for Gemini and midnight UTC otherwise. An exhausted day returns a rate-limit failure without sending a generation request. After 429, the wait is the maximum of 62 seconds, `Retry-After`, and Gemini `RetryInfo`, capped at 86,400 seconds (24 hours; 2026-11-06, so that a host converting the seconds to an integer cannot overflow. Before, a value such as `Retry-After: 1e300` became the wait as given). Transport inserts no retry, and admission waits remain inside the finite request deadline. This Server's pipeline and text requests, including Vision and demo instructions, share the provider's accounting; external applications and servers using another DB are excluded.

The shared core calculates these limits, admission, reconciliation, cooldown and day boundaries. The Server supplies time and persists each transition with compare-and-set; arithmetic overflow is refused as corrupt accounting state.

The shared core also estimates input tokens from the UTF-8 request byte count or, for Gemini with TPM enabled, validates the `countTokens` answer and adds ten percent headroom.

A non-object `countTokens` answer is a malformed payload; an object without a valid non-negative integer count is a rate-limit refusal.

Speed is diagnostic information showing observed measurements at the time of benchmarking, never a permanent performance guarantee or an acceptance gate for drawing quality. **A provider can specify that speed is shown only in developer mode (v2.9.5, v2.9.8)**—for connections whose timing depends on a single machine's observation and cannot be promised by a release. This hiding happens strictly in the presentation layer without altering stored data or model execution.

Model lists are ordered with end-of-life (EOL) models last, then by descending recommendation for the current stage, with ties broken by ascending label (v1.98). Drawing-model selection uses the lower of the two stage ratings. EOL models remain in the catalog marked unselectable rather than being deleted, preserving model references on past works.

**The only reason a model is unselectable is end-of-life (the author, 2026-12-05; since v2.9.8 paid-plan-only models were unselectable too, then a badge, and on 2026-12-05 the paid-plan-only label was dropped: every measured model is paid, so it told nothing apart, and the catalog is 4.1.0).** A stored `requires_subscription` is dropped when settings are normalized. **Because Ollama Cloud serves its list and model info to anyone without a key, each list fetch asks `/api/show` once per offered model, two at a time (2026-09-28):** 410 marks EOL (recording the date in `eol_date`), and any other response (busy, timeout) leaves the previous mark unchanged. No model is called: the one-token chat call of the paid-plan label is gone, and a 402 or 403 from a real call is an ordinary failure, not a label. An EOL mark reflects the listing and is cleared on refresh. **EOL models cannot be published**—saving settings excludes them from published models, and the administration UI disables their checkbox with the reason. The server does not itself reject requests targeting EOL models; instead it classifies provider-side failures (model EOL, authentication, rate limit, other) and explains them.

In addition to single drawing, non-image batch mode displays the current drawing model and opens a model-selection dialog without the Vision tab. Demo selects its instruction-writing LLM and drawing model separately, and Colophon picks from Vision models grouped by provider card. None of these pickers show floating tooltips or evaluation cards (the author, 2026-11-12).

The `⋯` button at the top right of a lineage card opens the §7.8 work-editing menu (headed "Work editing", with the same group and item order as §7.8) targeting that card's work; the "Refine" button in the lineage toolbar opens the same menu for the displayed work. Moving works to trash stays outside this menu and is done via card checkboxes and "Move checked works to trash". Editing a description or DDL opens a modal initialized from the selected work and saves its result as a `description_edit` or `ddl_edit` child, returning to the lineage view focused on the newest child and its ancestors. Comparison actions (color, layout, model, and the like) open the existing refinement views in a modal dialog targeting the selected card without duplicating comparison logic, titled after each action ("Change the placement", "Change the model", etc.), and return to the lineage view when closed. No entry point to the retired manual refinement modal is provided.

---

## 9. The Design of the First Stroke

### 9.1 Requirements

- an inspiration can become the first stroke
- that stroke produces feedback satisfying enough to continue
- chance is not too high, completion does not go too far, and yet it is not mere
  tracing

### 9.2 Output Balance

The balance between completion and error correction at each Stage matters.

```text
chance too high      ->  the author's intent is invisible  ->  motivation goes
completing too much  ->  it does not feel self-made        ->  no meaning in it
mere tracing         ->  DDL was not needed for this       ->  no meaning in it
```

The balance is right when **the words the author wrote are realized a little
more intelligently than expected**.  That "a little" is what makes the next line
worth writing.

To support a tanka-like brevity, the writing surface carries only a non-blocking
length hint (the box displays the count, but does not enforce the guide).
Japanese input is counted in sounds and names a verse form only when it is
close to one, as "Sounds 17/17 (haiku or senryū)".  The forms are haiku or
senryū 5-7-5 (17; the sounds do not tell them apart), katauta 5-7-7 (19),
dodoitsu 7-7-7-5 (26), tanka 5-7-5-7-7 (31), sedōka 5-7-7-5-7-7 and
bussokuseki-ka 5-7-5-7-7-7 (both 38), and chōka (5-7 at least three times,
closed by 7; 12n + 7).  A description set out in phrases (line breaks, spaces,
、) is judged by them: each phrase, and the total, within two sounds of the
form's.  Otherwise the total decides, within two sounds; at 38 without phrases
both forms are named.  Near no form, the count stands alone ("Sounds 52").  The
Server counts the sounds (`POST /api/description/mora`) from SudachiPy's
readings: a small ャュョ joins the kana before it, and ッ, ン and ー count one
each.  A character the dictionary cannot read is estimated and the count is
marked approximate; until the Server answers, the total character count is
judged.  English input is counted in lines and names a form only when it is
close to one, as "Lines 3/3 (haiku)": one line is no form; 2 lines a couplet;
3 lines a haiku at 17 syllables or fewer, a tercet above; 4 a quatrain; 5 a
cinquain when each line is within one syllable of 2-4-6-8-2; 14, 19 and 39
lines, each within one, a sonnet, villanelle and sestina.  The Server counts
syllables (`POST /api/description/syllables`) from the pronunciations in the
bundled CMU Pronouncing Dictionary (BSD-style licence) and estimates a word it
lacks from its vowel groups.  Settings > Other (server) switches each
language's judgement off separately (both on by default); a language switched
off shows its count (characters or lines) alone and does not ask the Server.
The description box and the work-editing menu's Change the description show
the same meter.  Input is never blocked.  The UI shows no copy that
denies a long description and no evaluative display — only a numeric counter and
a faint change in density, so the form is quietly present without scolding the
writer.

### 9.3 The First Line

Not "what to draw" but "what has stayed in your mind."  From that, the LLM draws
out the DDL.

---

## 10. Quality and Error Handling

### 10.1 The Errors That Actually Happen

1. the tokens run too long (a problem of the input)
2. the generated JSON has errors (a problem of the conversion)
3. no drawing behavior can be generated for the instruction (a problem of
   expression)

All three come from **the distance between the description and the schema**.
The further the description sits from the schema, the more interpretation the
LLM has to supply, and the higher the chance of failure.

### 10.2 The Layers of Constraint

| Layer | What it does |
|---|---|
| Layer 1: input constraint | limit the vocabulary, grammar and length of the description |
| Layer 2: conversion constraint | require schema adherence in the system prompt; few-shot examples |
| Layer 3: output constraint | repair JSON errors automatically in the sanitizer |

### 10.3 What Constraint Design Really Is

Tighten the constraints and errors go down, but so does the freedom of
expression.  Loosen them and expression grows richer while errors multiply.
Designing DDL's constraints is **drawing the line between what the system
guarantees and what is left to the LLM's sway**.

### 10.4 Repair and No Invention

Coerce is a narrow delivery and safety boundary for carrying content explicit in
the description and typed meaning into Score. It invents no accent, proximity
reaction, disappearance trace, visual event, composition anchor, relation,
color, or shape.

An invalid value or unresolvable relation is handled distinctly as a warned
drop, an explicit failure, or a read-compatibility path; its meaning is not
guessed and repaired. Repair is neither a quality floor nor a minimum firing
rate and must not create a recurring stock part.

The shared boundary from the lock-verified intermediate filter's result to an actual Score still accepts legacy Stop and OmitAndContinue inputs, but both use the same shared local recovery: a recoverable relation, appearance, or execution-unit failure records a diagnostic, omits only that minimum unit, and continues with the remaining Score. Both stop when no drawable unit remains or when owner joins or host context fail integrity. Neither uses an LLM, guesses values, clamps them, or resolves previous-one / two relations against compressed post-omission indices.

---

## 11. Testing Strategy

### 11.1 Separating the Axes of Evaluation

| Judged by machine | Judged by a human (or an LLM) |
|---|---|
| is the JSON valid | does it reflect the intent |
| is every primitive implemented | is it artistically interesting |
| is the token length in range | is the sway appropriate |
| does the rendering complete | — |

The CLI judge metrics (`visual_event`, `negative_space_pressure`,
`motion_energy` and the like) are diagnostic values for catching a sudden
collapse in quality or an implementation regression.  Build 448 confirmed cases
such as JP #23 where a low `visual_event` and a high human evaluation diverge,
so these metrics are not retuned into a final evaluation of the work or into an
acceptance gate.  The final judgment of quality belongs to the afterwards
choice of §8 -- the human act of picking among the works laid out.

### 11.2 The Layers of Evaluation

The project evaluates quality through several layers:

- backend tests for API, DB, schema, composer, interpreter, renderer, and
  deterministic fallback behavior
- frontend Svelte check and production build
- CLI-based benchmark generation
- saved benchmark summaries and contact sheets
- visual review of generated SVG/PNG output
- stress tests using invalid, ambiguous, emotional, conversational, and
  contradictory instructions

### 11.3 What the Benchmarks Watch

Benchmarks focus on:

- whether the sends that write the instructions preserve the whole input context
- whether the intermediate filter preserves explicit meaning and invents nothing
- whether the shared compiler/lowerer preserves explicit DDL and omits only failures locally with diagnostics
- whether deterministic fallback keeps enough DDL content to be reviewable
- whether the renderer makes DDL features visible
- whether the output has enough negative space, sway, and artistic focus

Current render-core tuning records explicit quality metrics for the work in CLI benchmark summaries: `constraint_adherence`, `negative_space_pressure`, `motion_energy`, `color_resonance`, `visual_event`, and `figurative_risk`. These judge metrics are regression sensors, not final acceptance gates or substitutes for human selection. Build 448 confirmed divergence between machine scoring and human review, especially JP #23, so the metrics should not be retuned merely to raise preferred works. Fallback use, server hard timeouts, motif hints, presence counts, color traces, and compositional markers are recorded separately. Queue or retry duration is diagnostic only and is not treated as a primary quality metric, because free inference endpoints can be dominated by external queue behavior.

For NVIDIA free API testing, elapsed time is treated as operational metadata,
not as an artistic quality signal.  Queue delays can indicate service pressure,
but they do not exclude a successful work from aesthetic or structural review.

**The inventory of what is currently implemented moved to
[current implementation status](docs/spec/implementation-status.md) on 2026-07-28**
(kept as a Japanese/English pair since 2026-08-02, with Japanese canonical).

### 11.4 Test-plan History

Completed PoC work, the initial automated-test plan, model names, and build
order live in [CHANGELOG.md](CHANGELOG.md) and the [public history
archive](docs/history/changelog-v0.1-v1.71.md). Sections 11.1–11.3 are the
authority for current check layers and acceptance boundaries.


---

## 12. The Two-Phase Architecture

The shared authoring state machine manages the current pipeline: the stages that write the instructions (visible DDL) from a description, visible-DDL persistence and typed compilation, known-hole completion when needed, the deterministic intermediate filter and lowering, and the shared renderer. New work does not use old Stage 0.5. This chapter states each authority and saved-compatibility boundary.

Each route passes these stages:

| Route | Stages, in order |
|---|---|
| In words (default) | [sketch from life (reading), on by default] → [composition reading, laws] → writing → [review] → [colors] → compile → drawing |
| With a plan | [sketch from life] → fill the plan → composition reading → laws → colors → (when holes remain) completion → compile → drawing |
| From a picture | [picture color catalog] → writing from a picture → picture review → compile → drawing |

[ ] marks a stage that a switch or setting decides. The review in In words is attempted with every drawing model. The picture review is skipped when the host cannot draw the written instructions. When the color catalog is chosen from the description, every route first passes the color catalog. Plugin writing-down, the intermediate filter (formerly Stage 1.5) and the lowerer use no model and run inside compile. Whatever the route, the model sends that make the instructions are together called writing the instructions.

Identifiers: the fields `stage1_model`, `stage2_model` and other `stage1_*` fields of the API, the database and saved works, and the CLI's `--stage1-model`, keep their names. `stage1_*` holds the settings of every send other than completion (sketch from life, fill the plan, composition reading, laws, colors, writing, review and so on); `stage2_*` holds those of completion. Some sends keep their own answer limit or budget (the `image_*` fields for writing and review, for example). On the Web one drawing model is used for every send.

### 12.1 Two Stages Separated by Visible DDL

Producing visible DDL from a description is separate from validating DDL and lowering it to Score. These are not two LLMs independently inferring drawing intent. Direct DDL bypasses the first phase.

```text
the user's description
    | writing the instructions (fill the plan, writing, writing from a picture): produce visible DDL
visible DDL (core vocabulary and locked Macro calls) <- directly writable and editable
    | shared compiler: known holes may request a patch, author approval, and CAS save
    | eligible phrases: validate placer numbers and CAS save without approval
    | deterministic intermediate filter and lowerer
JSON Score
    | shared renderer
SVG
```

### 12.2 Why Visible DDL and Score Production Are Separate

The placer returns only numbers for targets in visible DDL. Shared core validates and writes them without the author approval required for completion (§12.17).

Visible DDL is the meaning boundary. Ambiguous nuances in the original description cannot enter Score through a hidden route. Authors can read DDL, assess the intent, and edit it.

An LLM produces a DDL candidate from description or proposes a patch for compiler-reported holes. Shared Rust owns syntax validation, preservation of explicit attributes, counts, resources, and Score structuring. A completion candidate also passes through visible-DDL approval and persistence; it never overwrites Score directly.

### 12.3 How It Fits the DDL Concept

The two stages match the philosophy of DDL structurally.

Fitted into the three-layer pipeline of §5:

```text
description (the author's own language, free words)
  | stage one: interpretation
normalized DDL (core vocabulary only)   <- where "the fog lifts"
  | shared compiler, intermediate filter, and lowerer
score (JSON Score)
  |
performance (SVG)
```

The step from description to normalized DDL is the scene where authors are
made to see their own intent.  A vague word — 「佇ませる」, *let it stand
there* — is broken down into core vocabulary: *place it near the center, with
a thin line, given a slight sway*.  Feeding that breakdown back to authors is
what lets them see, for the first time, what they wrote.

In tanka terms it is close to the feeling of having someone else read the poem
you wrote.  The gap between their reading and your own intent is what produces
the next description.

### 12.4 The Form of Normalized DDL

A position phrase (DDL 33, DDL engine 81) is one lexeme. In Japanese it begins a sentence or follows a comma or を and ends in に. In English it follows a separate `at`, `in` or `on`. Read only the forms of the instruction language.

| Form | Japanese | English |
| --- | --- | --- |
| Point | `「月の下」（横0.5、縦0.7）に` | `at "below the moon" (horizontal 0.5, vertical 0.7)` |
| Range | `「空」（横0〜1、縦0〜1/3）に` | `in "sky" (horizontal 0 to 1, vertical 0 to 1/3)` |
| Segment | `「斜め」（横0、縦1から横1、縦0まで）に` | `on "diagonal" (from horizontal 0, vertical 1 to horizontal 1, vertical 0)` |
| Unplaced | `「岸」（）に` | `at "shore" ()` |

Read 「」, `"…"` or `“…”` up to the first matching close, with 1–200 Unicode scalar values and no newline inside. Punctuation, prepositions, numbers, parentheses and words inside are opaque. Use 『』 for names. Space may precede the parentheses. Japanese parentheses and separators follow the range rules in §18. English keywords ignore case.

Protect title-only lines and try quoted forms with parentheses before bare segments and ranges. If the left boundary, closing quote within the limit, following parentheses or Japanese final に is missing, consume nothing and resume the existing grammar so later sentences remain visible. A nonempty body must start with 横 in Japanese or with `horizontal` or `from` in English. Otherwise fall back in the same way. For malformed numeric bodies with these starts, use §12.17. Classify から or `from` as a segment first, then a range marker such as 〜 or `to` as a range, otherwise a point. Exclude titles and quoted contents from automatic language detection. An explicit language wins. Skip titles and phrases when splitting sentences and detecting canvas ratios. Quoted contents never enter `unread_words`.

The form of the normalized DDL that stage one emits is decided by this policy.

**Policy: keep the rhythm of natural sentences, and limit the vocabulary to
the core.**

```text
normalized DDL (example, in the form the corpus uses):

  「中心」（横1/3〜2/3、縦1/3〜2/3）に鉛筆の細い線をひとつ置く。線は小さく揺れる。
  (Place one thin pencil line at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3).  The line sways narrowly.)
```

In the typed DDL compiler, the second sentence in this example does not create a second drawable entity. When a canonical head marked by `は` / `が`, or by the meaning-equivalent English determiner topology, reintroduces exactly one prior entity, a source-preserving continuation edge attaches the following predicate to that same entity and instruction. Zero or multiple target candidates, an unclear clause boundary, or an unknown or conflict fails closed as a typed issue; the compiler does not guess by first, nearest, or last position.

The continuation retains exact source spans and clause provenance for the reintroduced head, subject marker or determiner, and predicate, while localized surfaces stay out of canonical semantic bytes. The head and marker are delivered exactly once as continuation syntax, and explicit predicate modifiers or actions are delivered exactly once as structured fields on the target. Existing quantity, position, relation, Ground, and MacroInvocation ownership is not rebuilt. Existing relation targets `previous_one` and `previous_two` belong to explicit relation edges; they are separate from this marked-subject continuation target. This is the visible typed semantic graph before JSON Score. JSON Score examples later in this specification are not the graph itself: lowering to Score or Renderer and deciding defaults belong to the shared lowerer, and this rule does not begin either operation.

For example, `赤い円を中心に置く。` and `円を中心に置く。円は赤い。` have the same source-independent canonical meaning when they resolve uniquely to the same subject and explicit instructions. The first form's inline record and the second form's continuation source spans, rhythm, continuation edge / target, bindings, and provenance remain distinct, so their full compiler-lock attestations need not match.

English grammar words are ASCII case-insensitive in both lexical recognition and downstream grammar matching. For example, background markers `the / background / with` and the fill connector `with` have the same grammatical meaning when written with uppercase letters. This does not lowercase the source: the author's bytes, spans, and provenance are preserved. Matching rules for separate identities, such as Macro names, are unchanged.

Existing grammar markers are recognized by a bundled constant table in shared Rust, which passes typed identities and occurrence-specific source spans downstream. Its scope is Japanese `を / に / で / の / は / が / へ / と / 背景 / 組 / して / 繰り返して / 段々に移して` and English `with / in / at / on / to / of / a / an / the / and / background / group of / repeating / shifting through`. Multiple grammatical roles of one marker use capabilities and existing phrase structure rather than reclassifying surface strings downstream. Saijiki owns semantic vocabulary; existing compiler rules own attachment and owner selection. The layout-bearing forms `重ねて / 並べて / overlapping / side by side` stay outside this table in their existing layout grammar. The table does not introduce new words, aliases, or drawing meanings, load external dictionaries, or add a registry version to saved formats.

Filling the plan, camera projection, and hole completion use the existing shared grammar helper, referring by identity only to markers required by those finite forms. They do not enumerate the whole table in prompts. Centralizing marker recognition does not change recommended forms, Score, the renderer, or the meaning of saved works.

Initial generation and camera projection also share the existing standalone-shape grammar for pre-head modifiers, quantity, action, and line-up direction. Patch-only constraints on adding unspecified attributes, confirmed bindings, and local patch responses remain in hole completion and do not constrain the initial visual interpretation of poetry. Existing group and ordered-placement rules, Saijiki vocabulary, macro signatures, response schemas, and compiler acceptance conditions are preserved.

The generation vocabulary projection lists only existing asset surface forms, without appending display/reference default annotations to them. Reference annotations and default values remain intact. Initial generation and camera derive drawing heads from the same projection and distinguish them from tool, continuity, and surface attributes. Ground, background, and macro calls with only declared parameters are distinguished from drawing commands. Required subjects or unbindable explicit specifications must not be deleted merely to obtain formal acceptance.

Shared standalone grammar makes modifier phrases own their connectors but exclude the head, and treats a quantity as one complete count expression. Non-Saijiki thinness, relative size, regularity, and side-count forms use a read-only projection of the existing parser definitions also used for recognition, not a separate prompt vocabulary table. Shape-form modification is a finite regularity constraint, not an open slot for adjectives derived from natural subjects. Existing boundaries, following-head conditions, and accepted combinations remain unchanged.

**Title lines and chunks (DDL 27, DDL engine 72, 2026-10-27, the author).** A line that is only a bracketed name is a title line: `「灯台」` in Japanese, `"lighthouse"` in English (curly quotes, `“lighthouse”`, read the same), the name holding none of its own brackets. A title names the chunk of sentences up to the next title line.

- Blank lines are decoration and mean nothing. The sentences before the first title (the ratio declaration, the ground, the background) belong to no chunk.
- A title without a name (`「」`, `""`) ends a chunk; it is written where sentences of no chunk follow one.
- A title with a name already used goes on with that chunk, so sentences apart can be one thing without changing the drawing order (a later sentence lies above).
- A title is the name of the sentences after it and carries no attribute; it is not a headed form such as 「面: ...」 or 「地: ...」 (rejected below). A quoted phrase inside a sentence (`「赤い円」を中心に置く。`) is no title.
- A title draws nothing. The lexer reads a title line as blank bytes of the same length, so a title makes no instruction, takes no sentence number, adds no diagnostic and is no seed material (`canonical_ast_bytes`); a titled DDL's Score is the Score of the same DDL without its titles.
- The semantic document (`SemanticDocumentAst.chunks`) names each chunk with the instructions whose shape heads stand after its titles. They are no seed material.
- The language of a text is read without its title lines, as a title may quote a name in any script; a description is read by the same rule.
- Titles are written by the commit of a composed read-and-draw run (§12.6.7) and by the author; a saved DDL is not given any.
- The Saijiki migration (v1 to v2) applies only to v1 documents, which hold no titles. A later migration skips title lines (a name is the description's words, not drawing words).

**Options that were rejected:**

| Form | Why it was rejected |
|---|---|
| fully natural sentences ("place a thin line, with a slight sway, near the center") | leaves room for a second *interpretation* in stage two |
| a structured list (YAML-like) | looks like code; it takes the pleasure out of describing, and similar graphical description languages already exist |
| function-call style (`place(subject=line, position=center)`) | too close to code |
| a separate modifier line (an early draft that wrote "sway: small" on a line of its own) | never adopted in the implementation. Motion words are written inline as sentences, as in "the line sways narrowly" (the fixture corpus is canonical). Surface and ground follow the same rule: headed forms such as 「面: ...」 and 「地: ...」 are not adopted (removed from this specification on 2026-09-24). A ground is a sentence of its own such as “washi.”, and a surface is a modifier of its shape. A title line (DDL 27, "Title lines and chunks" above) names the sentences after it and carries no attribute, so this rejection does not reach it |

**What the adopted form does:**

- keeps the rhythm of natural sentences (the readability of tanka)
- limits the vocabulary to the core (place, thin, pencil, and the like)
- writes motion words inline; a surface quality is a modifier of its shape and
  a ground is a sentence of its own such as “washi.”
- keeps the structure of the format common between the Japanese and the
  English version
- **is designed on the assumption that the author will see it** (it is shown
  in the interpretation-feedback UI)
- when the sends that write the instructions interpret a material from the description, writes that choice explicitly into visible normalized DDL; a material the input states explicitly is preserved
- when an author writes direct DDL or edits generated DDL, permits touch and other fields to be omitted and retains typed meaning as `unspecified`; it does not infer or insert hidden values from texture / context, primitive type, word order, or the current Score default
- writes shape size as numeric dimensions (radius, diameter, width and height, side, length, chord and sagitta) while keeping an explicit number distinct from omission. Multiple numeric dimensions remain independent size candidates; multiple candidates produce a typed diagnostic and recover to the smallest reference extent while preserving aspect. The nine size classes and full/half width of Saijiki v4 and earlier are not read in new DDL; the migration rewrites them into numeric dimensions (§3.3). An unknown degree or ambiguous ownership remains a typed issue. A single width that is not paired with a height, with one value above 0 and at most 1, is the **width of the ring** of an empty circle, an empty ellipse or an arc that is not a crescent (`empty circle diameter 0.4, width 0.05`; `empty ellipse width 0.3, height 0.2, width 0.05`; `arc chord 0.5, sagitta 0.1, width 0.05`). An ellipse also needs its width-and-height pair; one width alone keeps its earlier reading. Circles and ellipses are filled unless said to be empty, so they need that word; an arc does not. Shapes with a surface word and width ranges are not read this way. In a Japanese set or alternation the width belongs only to the shape of its own phrase.
- treats tools such as etching as explicit only when visible DDL states them; the few-shot quality policy of filling the plan is not direct-DDL compiler semantics
- applies the shared geometry resolver and resource-aware compact materializer to supported standalone place/draw commands, repeated line-up/scatter/tile/fill commands, groups, and Macro Emits. Normal geometry, relative factors, attribute and position omissions, explicit numeric positions, named regions, numeric ranges, and numeric segments follow §§18–19 rather than a count-one or center-only subset. Either legacy Stop or OmitAndContinue input recovers locally from recoverable unsupported meaning or missing color context, omitting only the affected field or typed execution unit and returning the remaining Score with diagnostics. Original meaning is unchanged. The normal Server, Web, and Android runtimes use this Rust path

### 12.5 Drawing and Vision Models

A single publication choice covers both lists. Users save separate drawing and image selections. If a provider refuses an image request with a 4xx other than 429, review stops without a retry, retains the original DDL and records the reason in `stops`. Web explains that the model may not read images for `provider_rejected` in the Image tab and image folders, except when `chatgpt` or `detail` supplies a more specific cause. Colophons return 502 with `detail.code: provider_rejected` for this refusal and suggest another model.

Server computes `send_target` from current settings for every send and passes only whether keys exist in the database or environment. Model listings follow `model_choices`. For admission, Server retains the administrator exception for trying unpublished ordinary-provider models, while always checking the ChatGPT owner, registration, and publication. Server adds no scheme or network-destination restrictions beyond the shared URL check.

The shared core adds `send_target`, `model_choices`, `initial_model_selection`, and `url_valid` to the existing `model_catalog` entry. For `send_target` and `model_choices`, `host` is `server`, `swift`, or `android`, and `stage` is `stage1`, `stage2`, or `vision`. The `operation` is `pipeline` (with a core provider effect tag in `effect`), `vision_advice`, `okugaki`, `demo`, `camera`, `camera_observation`, or `model_inspection` (with `inspection_kind` `text` or `image`). The core decides the purpose from the operation and effect. Android `camera` draws from a photograph using a published model. `camera_observation` is the separate observation path and cannot use the plan. The plan may serve demo instructions only on Server and image model inspection only on Android. Android has no colophon, and model-comparison drawing is a pipeline operation. A host passes only key presence in `keys`, a boolean map keyed by provider ID, never the key itself.

`providers` is an object keyed by ID. Each row may carry `id` (when present, matching the key), `label`, `kind`, `base_url`, `default_base_url`, `active`, `requires_api_key`, `rate_limits`, `models`, and `enabled_models`. `models` is an array of objects with at least an `id`, optionally including assessments. `enabled_models` maps model IDs to booleans. When key requirements are absent, built-in providers use their definitions and user-added providers use false. Concurrency comes from the same built-in definitions as the existing `provider_concurrency`, or is 0 when undefined. A reference's split recognizes uninstalled and retired prefixes and sign-in names; sign-in is not an owner of a bare name. The stage-specific `*_provider` and `*_model` in `user_settings` supply the fallback for ambiguous or unspecified references. `sign_in` carries the owner's `connected` and `eligible` flags, pinned `owner`, `profile_id`, and `generation`, current `active_owner`, `active_profile_id`, and `active_generation`, and the owner's published `models` (each with `id` and `enabled`). The core checks the pinned values against the current ones. The host owns identity verification and storage.

`rate_limits` has `rpm`, `tpm`, and `rpd` fields. `sign_in.eligible` is the host's result after checking connection mode, scope, and the owner's eligibility; an absent value is unavailable too. `model_choices` accepts `language` `ja` or `en`, defaulting to `en`, for the sign-in group label.

For an ordinary provider, `send_target` with `operation: model_inspection` does not refuse an inspection because the model is unpublished. `offered` still reports publication, and failures of the key, provider, and connection settings still apply. The `model_choices` decision is unchanged.

`send_target` and `model_choices` normalize the supplied provider `models` as they are normalized for storage, ignoring legacy purpose flags.

`send_target` returns provider, model, purpose, connection (id, kind, api_profile, base_url, requires_api_key, rate_limits, max_concurrency), `offered`, `available`, and `reason`; the host decides whether to stop. An invalid URL's base_url is not returned. `model_choices` returns `groups` keyed by provider ID and the priority order of sign-in groups in `sign_in_first`; it does not decide the order of ordinary provider groups. `initial_model_selection` returns the local Android model or the release defaults for Swift and Server, without changing `user_defaults`. `url_valid` only rejects userinfo, query, and fragment as the shared check; URL syntax and each OS's scheme and network restrictions remain with the host.

When joining model-list and send paths, the shared core removes one trailing `/v1` from an Anthropic base URL, or one trailing `/v1beta` or `/v1` from a Gemini base URL; the saved URL is unchanged.

The shared core owns Sign in with ChatGPT's publication, authorization and registration decisions. The host performs HTTP, browser and callback I/O, signature verification, credential storage and locking.

The core also decides callback parsing and single use, concurrent authorization limits, purpose and operation, publication input constraints, and registration deletion. The Server's HTTP input validation continues to reject invalid bodies with 422.

After a successful Server/Web sign-in or reauthorization, Web refreshes that registration's model list once without the cache; a refresh failure is shown as for manual refresh and does not undo sign-in. Opening settings alone still does not fetch the list, and existing publication choices remain.

The shared rules also cover OAuth response and key selection, JWT time and identifier claims, publication's active registration, quota pause and resume, registration conflicts and limits, display fields, refresh catalog invalidation, and sign-out revocation decisions.

At run admission, the Server's Sign in with ChatGPT validates the account, pinned registration ID and generation, and connection state before reading an unexpired model catalog cache without waiting for the communication lock. If a refresh is due and the registration's communication lock is busy (another refresh of the list is under way), admission uses the saved list if one exists. Admission refreshes the list when the lock is free and waits for the lock when no saved list exists (2026-11-21). Inference takes the communication lock to refresh the list when needed, and checks model availability again. The request itself does not hold that lock: up to four requests per registration are in flight at once, and any more wait for a place (2026-12-26 author; one at a time before). Every request that uses the registration (each stage of a drawing, image reading, demo instructions) shares the four. Token refreshes still run one at a time per user. When the usage limit is reached, no new request is sent and those already sent continue until their answer arrives; their drawing stops at its next request. A token refresh under way then saves its new tokens before it stops. A catalog lock timeout, transport failure or temporary provider failure at admission returns HTTP 503 `chatgpt_transport_unavailable`. An absent or unpublished model returns HTTP 403 `model_not_offered`. Connection and quota refusals retain their reasons (2026-10-20).

For Server drawing with Sign in with ChatGPT, the send deadline starts when the request gets one of the registration's places. It covers any necessary catalog and token refreshes, sending the request, and reading the response. Execution cancellation or a failed session check can interrupt the wait. The Server logs the wait in milliseconds and excludes it from the attempt time reported to the core. A failure before the observation request record is created retains its original classification (2026-11-21).

Sign in with ChatGPT settings occupy an independent tab and do not include the existing display or operation settings. On a self-hosted installation without a fixed callback port, Connect with inku ChatGPT opens the dedicated helper on the browser's Mac. Its launch link carries the inku account ID, selected registration ID, explicit consent action, a fixed browser choice (Chrome or Brave) and display language (Japanese or English). Brave is identified through its public `navigator.brave.isBrave()` API, and authorization opens in the same browser. Failure to open it does not switch to another browser. Destination confirmation, completion and failure messages and the callback page follow the display language. Confirm the destination on the Mac, authorize, then transfer one registration through the protected connection. OAuth codes and tokens do not enter LAN HTTP.

After connecting, Open Model settings guides the user to Sign in with ChatGPT in Settings → Models. The same Select models dialog used by other providers fetches the list, selects published models and saves them. Progress, counts, names, empty catalogs and transport or authorization failures are visible. Fetching alone publishes nothing. Published models appear in the personal drawing, image and colophon pickers. Filters are All, Published and Unpublished. Every send uses one explicitly selected drawing model. Publication preferences are encrypted per owner and registration, and retained when the same verified identity is reauthorized or imported again. Ordinary users can manage their own models; shared provider API keys, connections and rate settings remain administrator-only. Personal models do not enter the shared registry or bare-name ownership. Reads and saves check owner, active registration and generation. Opening settings never fetches an external list. Unpublished or retired saved choices remain unavailable.

The shared core names the Sign in with ChatGPT service (Japanese and English labels and the abbreviation "SIWC") and places its group, in `core/crates/inku-pipeline/data/sign-in-services.json`, returned by the model_catalog actions `sign_in_services` and `provider_groups`. For a signed-in user, the Web model settings, model selection and model picker put this group first (before Ollama and every other group); the other groups keep their order. `GET /api/models` also returns the group first in `drawing_catalog` and `vision_catalog`, with `labels` (`ja`, `en`) and `abbreviation` (`"SIWC"`), and the Web shows the label in the screen language. `POST /api/model-references` accepts an optional `language` (`"ja"` or `"en"`), and the core's `resolve_display` returns the label in that language and `provider_abbreviation`. The history strip abbreviates these models as `SIWC GPT6.1So` (formerly `Ch GPT6.1So`). The input panel's link next to the selected model reads "Manage usage" and opens https://chatgpt.com/settings/usage. The not-connected failure reads "Sign in with ChatGPT." (the author, 2026-11-14).

What the Sign in with ChatGPT settings show (the status line, the actions above and those of an attempt in progress, unfinished registrations, each profile's status and actions, whether each can be pressed, and the connected guide) and the rules of choosing the published models (which rows can be chosen, selecting all eligible models, whether the draft changed and the list can be fetched again, the save body, and the shared assessments an administrator changed) are answered by the shared core's `sign_in_connection_view` and `sign_in_publication_draft` (the author, 2026-11-14: keep the common parts in the core). The Web posts the state the screen holds (the connection state, the attempt, busy, the last code, and the last sign-out or delete with whether its revocation was confirmed) to `POST /api/me/chatgpt/view`, and the publication settings, the draft, one edit, whether the caller is an administrator and the assessment drafts to `POST /api/me/chatgpt/models/draft`; the Server adds the service and returns the core's answer as it is. Neither reads or writes anything; a save sends the answer's `save` to `PUT /api/me/chatgpt/models/settings`. Until the answer matches the current state, the settings' actions cannot be pressed. Sign-out and delete follow the answer's `confirm` and run after the same two-step confirmation as delete (the author, 2026-11-14: confirm in every host). The wording tables and the shape of the confirmation stay with the hosts.

Android is a local personal single-user host. Settings → Sign in with ChatGPT authorizes directly through Chrome on the phone and a loopback callback. It uses neither Mac credential transfer nor Server credentials, verifying personal scopes and the registration's published catalog before using Responses. Tokens and publications are Keystore-encrypted in app storage excluded from backups. Independent settings, the first-use usage notice, personal model publication, pinned registration ID/generation and stopping on disconnect have the same semantics. See [ANDROID_SPEC.md](android/ANDROID_SPEC.md) for native details.

Sign in with ChatGPT model assessments are held in the shared model settings, in the same keys as every other provider's (the author's decision of 2026-10-13; they were each person's encrypted `model_metadata` before). The catalog keeps them under `chatgpt` in the same format as every other provider: per model ID, the recommendations, the labels, the estimated cost, the mean seconds, the speed label and Japanese/English comments, and no purposes. An administrator's edits are saved through `providers.chatgpt.models` in `PUT /api/settings/models` (the older `chatgpt_models` is still accepted); each entry replaces that model's assessment and leaves the others. The labels are worked out from the shared assessment. Which offered models a person publishes stays in the person's registration: `PUT /api/me/chatgpt/models/settings` uses `profile_id`, `generation`, and `published_models`. Saving legacy `model_purposes` or `model_metadata`, or sending a `toggle_purpose` draft edit, returns 422. Reload any Web page left open during the update. Old `model_metadata` in a registration is ignored. Personal catalogs and pickers overlay the shared assessments; unsupported models cannot be published. Publication selection shows the assessment fields to administrators only. Other owners, another selected registration and stale generations are refused. macOS and Android read the same assessments from the catalog they bundle.

Responses/SSE distinguishes supplementary assistant messages and reasoning from the one required `submit_pipeline_response` call in the `inku` namespace. Only its completed arguments become pipeline data. Text-only responses, refusals, unknown tools, multiple calls and partial responses remain failures. Format mismatches request diagnostics rather than reconnection. Shape diagnostics log only type/name/namespace, without text or arguments. An `error` event in the middle of a stream is read by the `code` and `param` at the event's top level (2026-10-13); HTTP error bodies and `response.failed` are read as before. The shared core's `provider_wire` (`inku.provider-wire.v1`) holds the request bodies, the reading of the SSE stream, the failure classification and the reading of the personal model list (2026-10-17). A drawing request body ends with the digest of its system prompt and response schema as `prompt_cache_key` (`inku-` and 16 hex digits), so that requests sharing a system prompt and schema are routed to the same cache (2026-10-25; in the laws and colors stages, the works of one language share it). For the writing and review stages (`write_description_ddl`, `review_description_ddl`, `write_image_ddl`, `review_image_ddl`) the digest is of the system prompt up to the end of the line after its first `\n# response_schema\n` (the response schema on one line on 2026-12-08, one short fixed line since 2026-12-09) and of the schema, so that a work's writing request, its review and the requests asked again share one key (2026-12-08, prompt optimisation BI; a first writing request without plugins keeps the key it had). The system prompt goes whole as the first message of `input`, with the role `developer`, rather than as a top-level `instructions`, and the request carries a `session-id` header with the same value as `prompt_cache_key` (2026-12-10): without the header the plan read nothing from its cache, and gpt-6.2 and later place a top-level `instructions` after the input, where it is not cached. A Vision request is sent the same way and ends with its own `prompt_cache_key`, the digest of its system prompt with `null` in place of a schema, under the same header. The other headers are the service table's. The host receives the whole stream, holding it to the stream limit, and the core reads it once; after an `error` event mid-stream the host keeps receiving until the stream closes, and the answers and failure codes are those the earlier incremental reading gave. One table in the core (`chatgpt_failure`) gives each failure code its pipeline failure and next action (`usage`, `retry`, `consent`, `settings`, `models`, `edit`, `reconnect`, `diagnose`), and the codes Server, Android and Swift raise themselves read the same table (2026-10-17); a code the table does not name asks for diagnosis. The stream checks the `response.id` a response names (a non-empty string of at most 160 bytes, the same throughout the stream), the function call's `id` (the same bounds) and that one call keeps one `call_id`, and is `chatgpt_response_invalid` otherwise. The personal model list drops a row that cannot be published (not an object, an empty `slug` or `display_name`, a `slug` over 256 or a `display_name` over 512 UTF-8 bytes) and any later row with a slug already listed, rather than losing the whole list. The rows for the table and the rules are in the shared cases `server/tests/data/provider-wire-cases.json`.

When terminal output is empty, null or absent, the decoder uses the one function finalized by an earlier `response.output_item.done`. Deltas alone are insufficient; successful `response.completed`, matching arguments and size limits remain required. Diagnostics also include streamed and finalized function counts. Starting another drawing clears the preceding failure display and uses the current model selection, preserving the shared pipeline parent and authority.

The reserved `chatgpt` provider (Sign in with ChatGPT) is authorized by account OAuth, scope and a personal catalog. It requires explicit enablement, `developer_mode || single_user_mode || (INKU_CHATGPT_SELF_HOSTED=1 && verified_self_hosted_startup)` and validated local/self-hosted startup; administrator privilege does not bypass these checks. `chatgpt:<slug>` does not enter shared API-key connections or bare-name ownership, and unavailable saved references remain. Drawing, sketch text, catalog choice, composition reading, the laws stage, the color stage and visible-hole completion use Responses/SSE while Rust prompts, schemas, retry authority and Score/SVG remain unchanged. Composition, laws and colors observations are recorded under `composition`, `laws` and `colors`, separately from filling the plan; shared Rust owns the default fallback when a reading, the laws or the colors are unavailable. Executions pin owner/profile/generation; quota, cancel, sign-out and mode changes stop further traffic and late results. Server/Web Vision refinement and colophons also pin owner/profile/generation at the start and send user `input_text` and image data URLs as `input_image` to Responses. They send no tools, temperature or output-token limit and concatenate `output_text` from the completed response. The personal list and publication are checked before sending; violations are `chatgpt_model_not_offered`. Colophon caches separate registration/generation and check eligibility even on cache hits. Demo instruction generation also pins the caller's owner, registration and generation and sends the seed phrase over Responses/SSE to a published model. Model inspection remains excluded. See [connection, transfer and recovery](docs/guide/chatgpt-plan.md).

Released containers with ordinary account sign-in explicitly set `INKU_CHATGPT_PLAN_ENABLED=1` and `INKU_CHATGPT_SELF_HOSTED=1`; `inku-server` then uses verified self-hosted startup with one worker and no reload. Developer mode and skipping sign-in are not required. Direct uvicorn startup remains unavailable, and recipient/import CLI calls do not verify a running API. UID 10001 independently owns `/data/chatgpt` (0700 directory, 0600 files); the volume retains the host ID and dedicated key across container recreation. Authorize anew on the Mac and securely transfer one registration; only the container owns refresh. Only the fixed `helper_target=container` setting becomes `target=container` in the launch URI; the source default omits the target.

When the container publishes a fixed callback port, the Server receives the browser's return itself. `INKU_CHATGPT_CALLBACK_PORT` (1–65535) fixes the sign-in's callback port and `INKU_CHATGPT_CALLBACK_BIND` (an IP address, default `127.0.0.1`, read only with the port) its listening address; a wrong value stops the start, naming the variable. Docker Desktop's two compose files (`deploy/docker-desktop/compose.yaml` and the source-build `compose.yaml`) set the port to `${INKU_CHATGPT_CALLBACK_PORT:-18455}` with bind `0.0.0.0`, and publish it on the PC's `127.0.0.1` only, with the same number on both sides, so the redirect URI stays `http://127.0.0.1:<port>/auth/callback` and the browser's Host matches it as the core requires. With the port set, a self-hosted Server does not answer `local_helper`: `POST /api/me/chatgpt/authorize` starts the attempt as off a self-hosted Server, and `GET /api/me/chatgpt` reports `local_helper: false` while `self_hosted` stays true. The Web shows Sign in to ChatGPT without the helper's guidance, opens the authorization URL and polls the attempt. One sign-in holds the port at a time; a start that still finds it held after retrying for about a second is refused with `chatgpt_attempt_busy`. The LAN server's `deploy/compose.yaml` sets no fixed port, and its browsers keep the Mac helper. The callback page's words, shared with the Android and Apple hosts, still mention the Mac transfer for a remote host.

Register an MLX `mlx-vlm` server with service kind `mlx` ("MLX (mlx-vlm)" in administration). Its endpoint, key and model list use the OpenAI-compatible API. Drawing sends the shared core's JSON Schema unchanged through `response_format`, omits function tools and explicitly sets `enable_thinking: false`. The core retains response validation and retry authority. An existing service can change kind while retaining its key, URL and offered models.

Gemma 4 on MLX explicitly receives the [model's recommended sampling settings](https://ai.google.dev/gemma/docs/core/model_card_4): `temperature: 1.0`, `top_p: 0.95`, and `top_k: 64`. This addresses repeated layers at a low temperature that leave JSON unfinished at the output limit. The prompt, response schema, and output limit remain as supplied.

**Reasoning, temperature and output room per provider (the author's decision of 2026-10-13).** Thinking and reasoning tokens count against a provider's output limit, so the server sends the following. The shared core's `provider_wire` (`inku.provider-wire.v1`) builds the request bodies and reads the answers (2026-10-17). The core writes each body byte for byte as the Server used to, and names the header the key goes under; the Server adds the key, sends, and passes the status and body back to the core. Demo instructions also send the same body, without an SDK.

- Drawing on the OpenAI API (`api.openai.com`) uses the Responses API (`/v1/responses`) instead of Chat Completions. It asks for one function with `tool_choice: "required"`, sends `store: false`, `max_output_tokens` and `reasoning.effort`, and reads the `arguments` of the `function_call`. Drawing on other OpenAI-compatible providers, and Vision, colophon and demo instructions, which use no function, stay on Chat Completions.
- OpenAI reasoning settings are shared by drawing, Vision, colophons and demos. GPT-5, GPT-6 and o-series models receive no temperature. Models that can turn reasoning off (gpt-5.1 and later, GPT-6 Sol and Luna) receive `none`. Models that cannot (GPT-6 Astra, GPT-6.1 Sol, gpt-5, o-series) receive `low` and 25,000 more output tokens. gpt-4.1 and the like are unchanged.
- Gemma 4 on NVIDIA NIM (connection `id` `nvidia`) receives `chat_template_kwargs: {"enable_thinking": false}` for drawing, Vision and demo instructions. Other NIM models do not.
- gpt-oss on Ollama (local and Cloud) receives `reasoning_effort: "low"` and 8,192 more output tokens (drawing 2,048 → 10,240); other models receive `none`. This applies to drawing, Vision (refinement advice and colophons) and demo instructions alike.
- Gemini receives the thinking level `minimal` only for models confirmed to accept it and for Gemma, and `low` otherwise; `gemini-2.5-flash-lite`, `gemini-2.5-flash-image` and `antigravity-` receive none. A model sent a thinking level gets 8,192 more output tokens (drawing 2,048 → 10,240, Vision advice 320 → 8,512). Drawing, Vision and demo instructions send no temperature, and demo instructions leave out Gemma's thinking part.
- Claude 5 models and Mythos Preview get 8,192 more output tokens for thinking (drawing 2,048 → 10,240, advice 320 → 8,512). Thinking stays on. Claude 4.x is unchanged. Demo instructions also send no temperature and get the same room.
- A response cut at the output limit (OpenAI `status: "incomplete"`, OpenAI-compatible `finish_reason: "length"`, Gemini `finishReason: "MAX_TOKENS"`, Claude `stop_reason: "max_tokens"`) is not used as a drawing answer: it is treated as an unreadable response (§12.8), and a `provider_output_limit` line records the limit, the output tokens, whether there was thinking, and whether text and a function call were present. Vision returns the response and records the same line.

**How each provider is asked for the answer, and whether its shape is held (recorded 2026-12-07).** The shared core's `provider_wire` asks each provider for a drawing answer as follows. Every response schema comes from the same `ordered_schema` (each object's property order named in `propertyOrdering`); only Gemini receives it reshaped into the form it accepts. For Anthropic, the color catalog stage (`select_description_catalog`) sent to a model whose name starts with `claude-sonnet` goes without the `propertyOrdering` key, nested ones too (a strict tool refuses that key with a 400; the order is already written into `properties`). "Forces the call" means the answer function must be called. "Holds the shape" means the provider guarantees that the arguments match the schema.

| Provider | How the answer comes | Forces the call | Holds the shape |
|---|---|---|---|
| ChatGPT (Sign in with ChatGPT) | One function inside a Responses namespace | Yes (`tool_choice: "required"`) | No (`strict: false`) |
| OpenAI API (`api.openai.com`) | One Responses function | Yes (`tool_choice: "required"`) | No (`strict: false`) |
| Other OpenAI-compatible (NVIDIA NIM and the like) | One Chat Completions function | Yes (a `tool_choice` naming the function) | No |
| Ollama and MLX | Chat Completions `response_format: json_schema` | No function is used | Yes (`strict: true`; Gemma 4 on mlx-vlm looped on thought-channel markers when the function was forced, 2026-10-02) |
| Gemini | One function in `functionDeclarations` | Yes (`toolConfig.functionCallingConfig.mode: "ANY"`) | Yes (constrained generation; the schema is reshaped into the form Gemini accepts) |
| Anthropic | One tool through tool use | No (`tool_choice: {"type":"auto"}`; claude-opus-5-5 refused a forced tool, 2026-09-28; an answer given as text is read too) | No (no `strict` is sent), except the color catalog stage (`select_description_catalog`: the color reading and the choice) for a model whose name starts with `claude-sonnet`, which is held (`strict: true` after the tool's `input_schema`; the author's decision of 2026-12-07, I-730) |

For every provider the core checks the answer against the response schema, and an answer that does not match is a `schema_violation` asked again within the retry budget. Anthropic is not forced to call, and its shape is held only for Sonnet in the color catalog stage. Without the hold, Claude Sonnet 5.5 broke the color reading's nested items (the brightness, vividness and warmth objects and the color list) into strings, and the automatic color catalog selection fell back to the default (I-730: 7 of 9 runs on 5173, and all 14 sends made locally). With `strict`, every send of Sonnet 5.5 for 7 works' readings and 1 choice came back in shape (2026-12-07). Opus 5.5, Haiku 5.5 and Fable 5.2 kept the shape without the hold and are sent as before (the author's decision). Other stages and other providers are sent as before. The Android, macOS and iPhone apps send this way only once they ship a rebuilt core.

**A work's tokens (the author, 2026-10-26).** A work drawn by the Server keeps the tokens every send that drew it used. Since 2026-12-07 a work drawn by the Android app (I-762) or by the macOS and iPhone app (I-761) keeps them the same way: the same reading, the same stages through the core's `usage_add`, and each send's `thinking_sent`. Works those apps drew before keep no stage record: the Android app shows "- / -" for them, and the macOS and iPhone app keeps their earlier total with an empty record. The shared core's `provider_wire` `usage` reads one send's counts from its response and returns `input_tokens`, `output_tokens` and `cached_input_tokens` (null when not reported). Input includes cache reads and writes; output includes thinking and reasoning.

| Dialect | Input | Output | Cached input |
|---|---|---|---|
| Claude | `input_tokens` + `cache_read_input_tokens` + `cache_creation_input_tokens` | `output_tokens` | `cache_read_input_tokens` |
| OpenAI Responses and Sign in with ChatGPT (the stream's terminal response) | `input_tokens` | `output_tokens` | `input_tokens_details.cached_tokens` |
| OpenAI-compatible Chat Completions | `prompt_tokens` | `completion_tokens` | `prompt_tokens_details.cached_tokens` |
| Gemini | `promptTokenCount` | `candidatesTokenCount` + `thoughtsTokenCount` | `cachedContentTokenCount` |

- What counts: every send of the run that drew the work. Retries, answers cut at the output limit and malformed answers count when they report usage. Gemini's `countTokens` before a send, the colophon, Vision advice and the demo instruction do not.
- How they add up: under the name the send is timed under (`provider_stage_record`: `stage1`, `sketch`, `catalog`, `title`, `composition`, `laws`, `colors`, `stage2`, `image`, `read_and_draw`), each stage adds its sends, the sends whose response reported no count, and the input, output and cached input tokens.
- Saved: the total in the work's `tokens_in` and `tokens_out`, and the stages in `provider_usage` in the work's saved context, returned when the work is read and in the drawing response. In the drawing response, `tokens_in_stage2` and `tokens_out_stage2` are `stage2` and `tokens_in_stage1` and `tokens_out_stage1` everything else. A paint sent again with its `Idempotency-Key` returns the saved work with the same four columns, read from its `provider_usage`; for a work saved without a stage record all four are null. A work that sent nothing records 0, a count no send reported is null, and works drawn before 2026-10-26 are null (not recorded). Since 2026-11-27 a stage also counts `output_limit_cuts`, the sends whose answer was cut at the output limit, and `reduced_sends`, the sends the core marked for reduced thinking after one; a stage without them carries neither key. The generation information shows a stage with a cut in an "Output limit" row whatever the token detail choice. Since 2026-12-10 a stage also holds `actions`, the same counts by the action that sent (the send's tag, such as `compose_description`, `write_description_ddl` and `review_description_ddl` within `read_and_draw`): each action has `sends`, `unreported_sends`, `input_tokens`, `output_tokens` and `cached_input_tokens` by the stage's rules (null when none of its sends reported the count), and each count adds up to the stage's own. The cut, reduced and thinking records stay on the stage only. The core's `usage_add` counts a send under its stage and its action at once; a work saved before carries no `actions`. The totals and the generation information do not read them.
- A paint sent again (2026-12-10): the drawing response's `elapsed_stage1_ms` (Stage 1, with the sketch and the catalog choice, as the core sums them) and `elapsed_stage2_ms` (hole completion) are kept in the work's saved context as `elapsed_stage` (`stage1_ms`, `stage2_ms`), copied from the core's row, and the work's reading returns them as `elapsed_stage1_ms` and `elapsed_stage2_ms`. A paint sent again with its `Idempotency-Key` returns these same two values. For a work saved without them (drawn before 2026-12-10, imported from a Work pack, or saved from its parent without a run, which does not take its parent's times while it keeps its `provider_usage`) both are null: `/api/paint` leaves them out and the stream's `done` carries null. The Web shows no time it does not know. Such a resend draws nothing and counts nothing, so it returns no `pipeline_execution_id` and no `user_generation_count`. A work read from the history also carries these two and the drawing response's four token columns (`tokens_in_stage1`, `tokens_out_stage1`, `tokens_in_stage2`, `tokens_out_stage2`, read from its `provider_usage` as a resend reads them, all four null without it), and the Web's result log shows the numbers of the work it opens, never those of the drawing before it.
- Shown: the Web's provenance drawer shows the total in "tokens in / out". When the account setting `generation_info_token_detail` ("Provenance tokens" in the display settings, "Total only" by default) is "Detail", a row for each stage that sent follows with its input, output and sends. The macOS and iPad app and the Android app show the same rows, each keeping its choice as a setting on the device (2026-12-07).

**Every send of a drawing, the sends that write the instructions and completion alike, uses the same drawing model (the author's decision, 2026-09-30).** Every send uses the request's `stage1_model`, otherwise its `stage2_model`, otherwise the account's drawing model. Normalizing account settings aligns `stage2_provider` and `stage2_model` with the `stage1_*` values. Vision has a separate model setting (§8.4 and the LLM/Vision catalogs of `/api/models`). The API's `stage1_model` / `stage2_model` keys and old works' model records remain. New drawings record the same actual model under both keys.

For Server demo instructions and colophon generation, a normal provider's transport, HTTP or malformed-response failure returns 502; a timeout returns 504; rate admission or accounting failure returns 503; rejected input or configuration returns 422; and an unexpected Server failure returns 500. ChatGPT refusals and connection failures retain their existing 403 and 503 responses. A colophon save failure is not classified as a provider failure.

**The models the server calls with its own credentials are the ones the
administrators offer (2026-09-26).**  For members outside `admins`, drawing, the
demo instruction, colophons and Vision refinement advice call only a model that
an active provider lists and that the administrators have not
switched off; a request naming any other is refused with 403 (`model_not_offered`
for drawing).  Switching a model off used to hide it from the lists only, and a
request that named it still reached the provider on the server's key.  Developer
mode is not consulted: it changes what is shown, and the built-in Stage
defaults sit with a provider that only developer mode shows.  `admins` may call
any configured model, to try one before offering it.  A model marked retired
cannot be offered (2026-09-28): saving the settings leaves it off, and
the administration screen disables its checkbox and says why.  Ollama Cloud
hands its list and model details to anyone, so every fetch of its list asks each
listed model in turn, two at a time: 410 from `/api/show` is retirement (its
date becomes `eol_date`); any other answer (a busy service, a timeout) settles
nothing and the model keeps its mark.  No model is called: the plan-only label
and its one-token call were dropped on 2026-12-05.

Writing the instructions (filling the plan, writing, or writing from a picture, with the composition reading, laws and colors around them) produces visible DDL from a description or a picture. Completion produces only visible patch candidates for known holes reported by the compiler. All of them use the same model, while each send retains its bounded input, prompt and required result. The deterministic shared Rust lowerer structures Score; this is not delegated to an LLM.

### 12.6 The Design of the First Phase (Writing the Instructions)

A work records the plugin words offered to AI in its own run, the reasons and words omitted by the limit, and shows them in generation information. A resent stage keeps its last offer; a new run does not inherit its parent's offers.

Filling the plan maps free description finitely into normalized DDL that the writer can
inspect and edit. It preserves explicit elements, quantity, color, material,
and relations, and does not add hidden visual content or a "beautiful"
interpretation. Vocabulary, the closed schema, limits, and source facts are
passed as a prompt lock, and output stays inside that lock. This is the finite
typed-normalization contract synchronized in I-640; no particular model name or
model class is canonical.

**Underdrawing (the fill-the-plan prompt `inku.typed-stage1-work-plan-prompt.v3`, in which the underdrawing gives the places in the description as words and numbers (the `place` field of §12.6.2); the implementation identifier is `work_plan`, and documents before 2026-09-25 call it the work plan).** The
initial-generation LLM does not write visible DDL text; it returns a closed,
typed underdrawing as JSON. An underdrawing holds standalone-shape layers (their
number is not fixed, and one layer draws 1 to 240 marks; until the author's
decision of 2026-10-21, at most eight layers and 60 marks)
plus optional ground and background, and every value is an enum projected from
the Saijiki asset, the parser's finite modifier forms, the fluctuation
classifier, and the Score intensity values. A value is its word's English as
written (spaces and hyphens become `_`), and field names say their meaning
(`place`, `handling`, `motion_spacing`, and so on; currently Saijiki v5). A layer with a named texture (sweep,
brushmarks, grain, stipple, hatch, crosshatch, mezzotint) may carry the optional
fields `fineness` (`fine_grained`, `coarse_grained`), `density` (`packed`,
`sparse`), and `underlayer` (`underpainted`) (DDL 24; `density` split from
`fineness` in `inku.work-plan-capabilities.v4` so size and packing can be
combined independently). In the capability matrix only the
closed-shape rows take their values, and validation removes those fields from a
layer without a named texture (`requires_texture`). The surface value
`brushmarks` (刷毛目, DDL 25) is also taken only by the closed-shape rows. Rule 4
of the fill-the-plan system prompt states what the fineness, density, and underlayer words
mean, and how sweep and brushmarks differ (a film of merged bands, and streaks
that darken where they overlap; brushmarks only on closed shapes), in Japanese
and English. The values each form accepts come from the capability matrix `inku.work-plan-capabilities.v5`, generated by compiling one sentence per value,
and shared-Rust validation is authoritative rather than provider-side decoding.
Under Saijiki v4 a tall shape did not take the angle `vertical`, because the angle turned the shape 90° and a tall shape would have lain down (I-710). The v5 underdrawing has no angle field (a direction is a numeric `turn` or two points, §12.6.2), so the rule no longer exists.
An out-of-range value becomes unspecified for that field, a layer without a
shape is removed alone, and nothing stops the drawing. The normalized underdrawing is
printed deterministically as visible DDL in the request language, and only that
text reaches the existing compiler. The capability matrix and bilingual
property tests guarantee that every printed layer compiles without a
diagnostic, so initial generation no longer drops clauses. The response schema
uses only object, array, string enums, and bounded integers, which every
existing provider transport carries unchanged. A saved response that already
carries `normalized_ddl` is read unchanged so recorded executions replay. The
underdrawing is transient; visible DDL and the Score remain authoritative. Direct
and edited author DDL is still parsed with the full grammar and is never limited
to the underdrawing subset. Offered scene words occupy the optional `plugins` list, with a bracketed primary name and count (0 if unstated, at most four); object words occupy layer `shape`. Scene words print before layers with a count and counter if stated. Object words print in the place of a shape. With no offer neither the field nor the rule is added. Core vocabulary is primary and Macros are an optional extension.

When an underdrawing's marks are lost in what the canvas shows under them (on a
support that shows the background, a layer drawn only in the background's color;
on a support that covers the background, the charcoal ground or the mezzotint, a
layer drawn only in colors within OKLab color difference 0.08 of what the support
shows over the background), filling the plan keeps the candidate and returns it to the
reader once (`background_feedback`). The request's background choices leave out
the candidate's mark colors. Under a covering support, `background_feedback` also
names the ground (`ground`), and the ground choices leave out the supports that
cover the background, so the reader chooses both again. The mark colors the
original description states are kept (DDL engine 61; 0.08 is a little nearer than
the nearest two of the nine colors a catalog sets apart, 0.042 to 0.121).

When printing a Japanese underdrawing, a modifier already ending in `な`, `い`,
or `の` attaches directly to its shape; other forms receive `の`. The printer
does not add another `の` to `特大の` and produce `特大のの` (I-709). The fineness
and underlayer words stand before the texture word, and on such a layer the
Japanese print puts the handling word after the texture (「赤のペンの下塗りの細かい
点描の薄い円」), so that two adjectives do not stand in a row (「薄い細かい点描の」)
and the handling is not read as the underlayer's alone. English puts handling,
underlayer, and fineness before the texture, in that order (`faint underpainted
fine-grained stipple circle`).

Initial interpretation condenses the whole description's roles, contrasts,
repetition, density, empty space, and texture into a short visual composition.
Brevity does not mean collapsing necessary roles into one central element or
assigning one shape to every noun. Explicit quantities take priority. For
repetition without an explicit quantity, choose a count from the context and
state it in visible DDL. Do not use word-to-count bands, fixed minimums, or
uniform increases, and do not treat more marks or sentences as a quality goal.

The underdrawing prompt does not limit the layers, the size of shapes, the
tools, or the colors by number (the author's decision of 2026-10-21). The number
of layers is decided by the idea of the picture and the description, the size of
shapes and the colors are chosen to fit the description and the idea, and the
tool is chosen for each layer to fit the quality of its marks. The earlier rules
are gone: prefer removing to adding and most works need two or three layers;
make shapes large and scatter many small marks only for a crowd, grains or a
texture; one tool per work and at most two; two or three colors with the
background; a dark background for night and dusk and a light one for a bright
day; one to eight layers; and the open areas of the composition's principle 8.
The author judged that the layers of computer graphics are not the layers of a
painting's materials, and that their number should not be limited.

Placements, tools, and other choices interpreted from the description are
written into visible DDL while explicit specifications are preserved. Do not
impose a central or edge placement, a fixed tool, or ground or background on
every work. Do not change explicit colors for visibility or substitute ground
or background for necessary drawing subjects. There are no subject-to-shape,
material, or composition tables or subject-specific steering examples. This
initial-generation policy is shared by Japanese and English; it changes
neither the existing finite vocabulary, grammar, and response schema nor
camera projection, hole completion, the compiler, or saved works' meaning.

The initial prompt uses a short order: preserve explicit specifications, choose
unspecified parts from the whole description, write accepted grammar, then check
preservation and ownership. It does not require every attribute to be filled or
invite the LLM to silently delete unsupported explicit meaning. "Random" is read
as an observable static state in context, not mapped to a fixed placement. The
example distinguishes a directly specified shape angle from arrangement
direction; it supplies no subject mapping or default center, color, or support.

Tools in the shared Saijiki asset carry short bilingual `physical_description`
notes grounded in §13.5. Only initial generation reads these notes for existing
`prompt=true` tools in Saijiki order. There is no subject- or emotion-dependent
selection or recommendation, fixed quantity, numeric default, or new synonym.
Notes remain separate from accepted vocabulary and are not DDL words, parser
aliases, or Score values. Editing notes changes the asset's byte-provenance
digest without changing accepted words or drawing semantics.

Initial usage guidance distinguishes tool from thinness and continuity, count
from size and placement, shape angle from line-up direction, and surface from
ground and background, with the current typed DDL applicability limits. A listed
word does not authorize every head combination. Explicit independent points,
lines, and marks must not be absorbed into surface attributes. Neither this guide
nor the tool notes are added to camera or hole-completion system text.

### 12.6.1 Sketch from Life (Supplementing Place and Light, draw-system03)

Only when the author chooses it, a **sketch** runs once before the underdrawing. It never rewrites the description: it supplements the **extent of place** and the **seasonal or time-of-day light** the description implies, in one to three sentences of plain words for things. Filling the plan receives both the description and the sketch; from the sketch it only adds scene or back layers and the background color, while subjects, movement, direction, counts, and placement follow the description. The sketch never takes the description's place, and the description remains the work's provenance in storage and display (§12.16).

The sketch is chosen per drawing. A request (API, CLI) that omits it runs without the sketch (**off** when omitted); the Web input tabs start from the shipped defaults (`release-defaults.json`), which have it on for Describe and Batch (descriptions) and off for Image and Batch (images), and the user can change them under `Drawing defaults`. Choosing on runs it. The per-work "redraw with or without the sketch" saves the result as a child of the chosen work (derivation kind `sketch_grain_change`, metadata `from_sketch_state` and `to_sketch_mode`). A sketch the author edited, or a saved one, is used as it stands without a request.

There is no automatic mode that decides per description whether to sketch. In a blind comparison on 70 development descriptions the sketch was even (32 with, 30 without); no general criterion such as the amount of cues picked the works it helped, and the rule checked on 110 unused descriptions in Japanese and English made the pictures no better (43 with, 50 without) (2026-09-25, author decision).

The sketch **never waits for a confirmation**: nothing asks the author between pressing draw and seeing the picture. A failed sketch request goes on to the underdrawing with the description alone, and the drawing completes (`fallback`). A response with nothing to supplement is recorded as `not_needed` and the description alone is drawn. The sketch can be read and edited after drawing; editing it draws again.

In the shared pipeline the sketch is the optional effect `generate_sketch` before filling the plan (result `sketch_generated`, prompt `inku.sketch-supplement-prompt.v1`, whose response is only the `sketch` string). The start input and a regeneration from the description may carry `sketch` (`off`, `on`, or `supplied`). The snapshot's `sketch` record (`pending`, `supplemented`, `not_needed`, `fallback`, `supplied`) states what the sketch did, and the saved `sketch_state` becomes `supplemented` (with the sketch text and an empty `sketch_grain`), `not_needed`, `fallback`, or `off`. The retry budget is `sketch_retry`, or the catalog-selection budget when absent. The retired layer's `fine` and `coarse` grains (§12.15) remain only for displaying saved works and are not used by the new sketch.

### 12.6.2 Composition (Placing the Layers After the Underdrawing, draw-system05)

When drawing with a plan, the underdrawing gives the words and numbers for places in the description. Composition chooses the remaining places and writes joints as points or pairs of endpoints.

The fallback candidates of filling the plan belong only to its response wait. When filling the plan
settles, both its candidate document and underdrawing are cleared; neither
survives into the following composition-reading wait.

Only layers that need placement take `place`. It has a `kind`, quoted `words` and an array of numeric strings called `numbers`. New replies omit `position`, `angle` and `line_up_direction`. Ask for ASCII decimals in the unit interval for coordinates. Existing fractions are also readable. Points give horizontal then vertical, ranges give left, right, top, bottom, and segments for lines or rows give both endpoints in order. For an unspecified corner the prompt asks the planner to choose one of the four corners and supply its numeric range. The solver does not infer a corner from words. Eligible shapes other than lines take one numeric `turn` in degrees. Angles are at least 0 and below 360 degrees. Use two endpoints for a line or free line without adding a rotation. Scenes take neither placement nor rotation. Leave the array empty for unknown numbers. Keep valid words and other layers when the correction budget runs out. Use numeric dimensions in short-side units in `size` and the existing `count`. New responses omit size and proportion words.
- `read_composition` (`inku.composition-reading-prompt.v5`) marks fixed layers without sending coordinates. It reads roles, relations, tension and joints without asking for places again. It also returns a one-sentence thesis. Since v4 the focal role means what the eye goes to first. The author removed the single-focus requirement and the instruction to count white as ink on 2026-10-21. The reading's response schema names each object's property order in `propertyOrdering` (the joints last, so that they are written once the other values are) and is not appended to the system prompt. It travels only as the transport's structured output. The core's JSON keeps no key order, so besides Gemini's projection the Server writes `properties` in that order, nested ones too, for every other sender (OpenAI Responses and Chat Completions, Ollama and mlx response_format, Anthropic, Sign in with ChatGPT) (2026-10-13). Every other key and `propertyOrdering` stay, and a schema that names no order goes out as it came (the one exception: for Anthropic, the color catalog stage sent to a model whose name starts with `claude-sonnet` drops `propertyOrdering`, which its strict tool does not accept, per the author's decision of 2026-12-07, I-730). The reading is sent with the model and limits of filling the plan. Its retry budget is `composition_retry` (the catalog selection budget when absent).
- Checking preserves fixed boxes. Solve positions given only in words and leave unknown rotations open. Rewording and equivalent numbers leave the selection unchanged. Check the reading against the plan and drop values the canvas cannot show. The `composition_read` event carries only finding codes. Missing or non-array joints mean no joints.
- Check joints in response order. Drop unknown types and invalid or identical layer indices (`joint_layer`), missing or unmatched quotations (`joint_unquoted`), fixed attaching layers (`joint_stated`) and incompatible shapes (`joint_not_writable`). Only lines, arcs, free lines and points can continue from another shape, and that partner cannot be a cloudform. The other four joints exclude free lines on either side. Drop a second use of a partner (`joint_partner_taken`) or attaching layer (`joint_layer_taken`) and any link closing a cycle (`joint_cycle`).
- Solving: every combination of the layers' ranges is searched when there are 3,000,000 or fewer, and scored against the reading and the author's defaults (dynamic balance, left and right alike). There is no default of empty space (the author's decision of 2026-10-21; before, generous empty space was a default); when the reading reads empty space from the description (strong or medium), its term counts. Every layer the reading calls focal is solved as focal, however many there are (the author's decision of 2026-10-21; before, when two or more came back, the most prominent stayed and the others became secondary, finding `one_focal`). Among the answers within 1.03 times the best score plus 0.02, the work's `composition_seed` (1 when absent) and the digest of the document before composition pick one. A work with more than 3,000,000 combinations is placed layer by layer (2026-10-21; before, it had no composition). Its layers are ordered as the layers whose place is fixed (a place the description states, and the layers a recomposition does not move), the field, the focal layers, the secondary layers and the accents, then the scattered layers (heavier first within a role, then by number); every combination of the first layers that stays within 200,000 is searched, and each of the other layers takes, one by one, its best range scored with the layers placed before it. Then every layer is looked at again in the same order and changes to a range that scores better while the others stay, until none changes or after eight rounds. The answers to choose from are the last placement and the placements that change one of its layers within 1.03 times the best score plus 0.02, chosen from as in the exhaustive search. The best of every placement is not sought, but the same underdrawing, reading and seed give the same answer on every host. The number of combinations stops at the 64-bit limit. The solver keeps the numeric range the underdrawing chose for a corner as it would any other explicit range. The next two findings apply only when resuming a pending v4 reading. A corner the description names (the bottom right corner and so on) is returned by the reading as the place value `top_left_corner`, `top_right_corner`, `bottom_left_corner` or `bottom_right_corner`; when the quoted words occur in the description and hold a word of position, and the underdrawing has no place for the layer, says "corner", or names a side the corner lies on (top, top edge or left edge for the top left corner), it is placed on that corner's range instead of the underdrawing's place, which cannot say which corner (finding `stated_corner_from_reading`, I-712). When the underdrawing names another place (the center and so on), that place stays, since a reader may tie the words to the wrong layer (finding `stated_corner_conflict`). A fill layer whose place the description does not state takes only the whole canvas, whatever its role and proportion (wide, tall or full width) (the author's decision of 2026-10-19): a fill cuts its marks at the edge of its range, so a chosen range would cut its shapes off. A fill on either side of a joint that rests on or crosses, the joined layer or its partner, still takes a range as before: the partner's edge is the line the resting layer stands on and the crossing layer crosses, and a joined layer the size of the canvas would not stay on the paper. A fill in a joint inside, overlapping or connected takes the whole canvas. Tile layers and the other actions are unchanged. A layer lining up two or more marks diagonally, rising or falling is run by the compiler on the chord that the line through its range's center at 45 degrees cuts across the canvas (the layout-direction paragraph), so the solver weighs it by that chord instead of its range (the author's decision of 2026-10-19): the chord's bounding box for where it sits and how far it spreads (the center of weight, balance, the focal place, up and down, concentration, size), and the squares a sixth of the canvas wide that the chord crosses corner to corner (as thick as a horizontal row's band) for where its marks are (empty cells, the drawn area, the mirror, overlapping, and the relations overlapping, near, isolated and straying and the room ahead), on a square canvas. A row that says only diagonally takes its direction in the compiler from the printed instructions, which the composition cannot know, so it is scored both ways: each term, the center of weight and the empty cells are the mean of the two, and the score is the sum of the mean terms. A work with seven or more such rows is not scored over every combination of their ways (two to the power of the rows), but over the way every row falls and the ways where one row alone rises (one per row). A work whose combinations times the ways one combination is scored over pass 24,000,000 (eight times 3,000,000) is also placed layer by layer (2026-11-28; the author decided that works past the limit may change their answer: the scorings doubled with every such row and could use up a device's memory; saved works had at most three such rows on 2026-11-26, and their answers do not change). Ranges with one center run a diagonal row on the same chord, so it keeps only the first range of each center, in the order cells, horizontal bands, vertical bands, halves, two thirds, quarters, whole canvas (13 for the field, 13 for the focal layer, 21 otherwise). A diagonal row in a joint is still weighed by its range's box and keeps every range.
- Print a range name and numbers for a free layer, using the underdrawing's words when available.
- For resting on, inside, overlapping, crossing and connected layers, measure the performed geometry, write a point or two endpoints and verify the result. Keep the previous placement on failure.
- DDL engine 60 (I-715 B2) introduced directions from the first motion the reading gives a free line. Explicit endpoints now take precedence. Otherwise a rising, falling or flowing free line joins two ends of the chosen range. Its angle can differ from the earlier direction word.
- When the reading is unavailable: when the reading request uses up its budget, when unreadable replies exhaust the retries, or when the request cannot be built, the default reading (no relations, the author's defaults, every underdrawing place kept) is used (event `composition_fallback`). When no range fits or the composed document does not compile, the document filling the plan printed is committed without composition (event `composition_skipped`; until 2026-10-21 also when the combinations exceeded the limit, reason `combinations`). The residual path (`stage1_residual_execution`) and the replay of a saved response that carries `normalized_ddl` are not composed.
- Setting: `PipelineConfig.composition` (`{read}`). Without it there is no composition. `read: false` sends no reading and uses the default reading. The default manifests for Server and Apple clients (macOS / iOS) set `{read: true}`; a work redrawn under its saved settings keeps them. New Android configurations set `read: true` for cloud models and `read: false` for on-device LiteRT Gemma 4 E2B.
- The Server times the reading apart from filling the plan in `metrics.composition` (no new history column; it enters only the total) and records the reading's failures under the stage `composition`. The prompt tab shows the reading's system prompt and the message it sent (the author's instruction, 2026-10-13; the prompt-tab paragraph of §12.7.1).
- Composition leaves saved works unchanged. A work saves the composed visible DDL and its Score, not the composition reading. Redrawing reads the saved DDL, and "another composition" chooses again the numeric ranges in it (§12.6.3).

### 12.6.3 Another Composition (Choosing the Marked Ranges Again, draw-system05)

“Change the placement” matches visible DDL to the placement record and moves only layers placed by composition. Scene words do not count as layers. Explicit places, layers placed by laws, manual edits and both sides of each joint stay fixed. Only phrase-based works with a missing record or no eligible layer stop before drawing. If there is no other answer (`no_other_answer`) or no position changes (`same_ranges`), the same instructions are drawn with a different composition seed. Older works, including works with only unnamed numeric ranges, are also drawn again when no range can be changed.

The following range rules apply to the older format.

"Change the placement" (the refinement "Change the placement") chooses again the ranges written as numbers in the saved visible DDL (the author's decision, 2026-10-04). "Change the layout" explicitly asks for the places of the shapes to be rewritten, so every numeric range moves, whether the user or the composition wrote it (the author's decision, 2026-10-05). From 2026-10-19 a fill whose place the description does not state takes only the whole canvas (§12.6.2, solving), so a fill written with a numeric range moves to the whole canvas either way, unless it is on either side of a joint that rests on or crosses. For each option the author chooses one of two ways:

- By principle: solve from what the instructions alone tell. Each sentence is read back as the work-plan layer it was printed from (shape, proportion, action, count, place, size, color, surface, and line-up direction); roles follow the default reading's rules from how each layer is drawn, there are no relations, and the tension is the author's defaults. The composition reading is not used. Among the solver's near-best answers, one other than the current ranges is chosen by the option's `composition_seed` and the work's identity (the same choice as the solver of §12.6.2). When the near-best holds no other answer, the next answer by score is used. For a work with more than 3,000,000 combinations (one the solver of §12.6.2 places layer by layer), the next answer is not searched among all combinations: it is the best-scoring placement that changes exactly one layer from the current one, with ties going to the earlier range keys (2026-11-06; before, every combination was scored, and a work with many layers did not finish).
- By chance (automatism): each moving sentence takes one of the ranges its layer's kind allows, by a hash of the seed, the work's identity, and the sentence's order. The ranges allowed are the solver's own constraints (a small range for a bundle, a full-width range for a horizontal row or a full-width line, a full-height range for a vertical row, the whole canvas for a fill except one on either side of a joint that rests on or crosses (§12.6.2, solving), one range per center for a diagonal, rising or falling row that is not a joint's partner (§12.6.2, solving), any of the 28 otherwise), and the principles' score is not used.
- Joint phrases (kept for saved DDL of Saijiki v4 and earlier; the v5 composition writes joints as points or two points and writes no such phrase; I-711 stage C, C6; the author's decision, 2026-10-13): a sentence that ends with a joint phrase in the form the composition writes (one of the five, resting on, inside, overlapping, crossing and connected, to the previous shape itself, with no end or path of it, after a sentence read as an underdrawing layer) is read as its layer without the phrase, joined to the layer before (the joints of §12.6.2). The joined sentence does not move: the text of its range and its phrase stay as they are (the range sets how far the layer spreads, and the joint sets where it goes). The other layers are chosen again without the joined layer, as the composition places them. By principle, a partner weighs with the layers joined to it, takes only the ranges where its group lies on the canvas (all of them when none does), and is scored as the group. By chance, a partner takes one of the ranges where its group lies on the canvas (all of them when none does), and the hash of the seed, the work's identity and the sentence's order is the same as without joints. A joint the composition does not write (a joined layer on a place the description states or in a corner, a connection from a layer that is not a line, an arc, a free line or a point, or to a cloudform, or a free line resting on, inside, overlapping or crossing) fails the joint check of §12.6.2, so, like a relation, the ranges are not chosen again. Instructions without a joint phrase get the same answer as before.
- Laws layers (the author's decision, 2026-10-20): the laws stage (§12.6.4) leaves the work a record of its laws (schema `inku.laws-layers.v1`). For each layer it keeps the sentences as printed: of a layer a law placed or arranged (B1 to B5, B7 to B10, B12, C1 to C6) or the laws wrote with a numeric point, ends or angle, and of the base layer of a subordination B6 and the partner layer of a balance B7 (from 2026-10-21; before, of the answer's main layer for both). A layer whose size, hand or color alone changed is not recorded and moves with its range. “Change the placement” reads each recorded layer whose sentences are all still in the instructions as written as a layer that stays (its shape, action and size read without the numbers, and its place the box of its numeric range, or of its numeric point or ends grown by the size of a mark), and chooses the other layers again with the staying layers weighed and overlapped as they are. A layer joined to a staying layer stays too. The sentences of a staying layer keep every byte. A layer whose sentence the author rewrote no longer matches the record and is read as before. A work without a record (one from before 2026-10-20) is still not chosen again (`unsupported_sentence`). When no layer is left to move, the answer is `laws_placed`. The Server keeps the record and the laws basis (§12.6.4, from 2026-10-20) in the work's fork context and carries them into a direct-DDL fork and into “Change the placement”. A child drawn from its parent without a run (a change of color arrangement, support or touches, and a redraw of one) keeps its parent's record and basis on its lineage edge, and a redraw of a work with a fork context keeps them in its fork context (2026-10-20; before, such a child had no record, and its “Change the placement” answered `unsupported_sentence`). A child of “Change the placement” is saved as the screen drew it and keeps its parent's record and basis on its lineage edge, so its layout can change again (2026-10-20; before, it had no record, and the second change answered `unsupported_sentence`). A child of “Change the color catalog” draws its parent's Score in another catalog and is saved as the screen drew it, with its parent's instructions, so it keeps its parent's record and basis on its lineage edge too (2026-10-21; before, it had no record, and its “Change the placement” and the laws move answered `unsupported_sentence`). When a touch change rewrites the tool word of a recorded sentence, the shared core rewrites the record's sentence the same way. The basis is not rewritten and keeps its parent's committed digest. The Server writes the record and the basis; a record or basis named in a save request is not read.
- Color clauses and fades (DDL 23; the author's decision, 2026-10-20): a color-only sequence (「AとBを交互にして、」, 「A・B・Cの順に繰り返して、」, 「A・B・Cの順に段々に移して、」 and their English forms) and a fade (「左から右へ薄れさせて、」, `fading from left to right` and the others, §18) decide the marks' colors and darkness, not where they go. A sentence with them is read as its layer without them, only its range's text is chosen again, and the clauses stay as written, so a work the color stage printed can be recomposed too.
- What stays: a place the description states, that is, a place written as a word and a corner range (a range whose numbers are a corner's). The composition places a layer in a corner only when the description names a corner, and the instructions alone cannot tell a corner the description names from one the composition chose, so corners do not move. A range whose words disagree with its numbers (`右下（横0.9〜1、縦0.1〜0.2）`) is judged by its numbers.
- Rewriting: only the range's text (in Japanese from the start of its words to the closing parenthesis, in English from after the preposition) is rewritten with the new range's name and numbers (`左上（横0〜1/3、縦0〜1/3）`, `the top left (horizontal 0 to 1/3, vertical 0 to 1/3)`). Words and numbers are written together, so a rewritten range never disagrees with itself. An old work's mark lies inside the range's text: it goes when the range moves and stays as an unread word otherwise. Every other character stays. The rewritten document is used only when it compiles without diagnostics.
- When the ranges cannot be chosen again: with no numeric range to move (works from before composition, works from the on-device model, instructions that give places only as words), with a sentence a plan does not write (a range on a Macro word, a group, a relation other than a joint phrase, a joint the composition does not write, a sequence of shapes, groups, tools or the like), or when the result does not compile, the instructions stay as they are and are recomposed as before, and the option says that the composition does not move, with the reason.
- After that, as before, the rechosen DDL (or the saved one) is recomposed with the option's `composition_seed`, which also rechooses the placement of groups. The concrete angle of a tilt word and the four candidates of `corner`, which works of Saijiki v4 and earlier carried, are rewritten into numbers by the migration to v5, so new works have nothing of them to rechoose.
- The shared core function is `recompose` (response schema `inku.composition-recompose.v1`). The request carries the pipeline configuration, the source, the mode (`principled` or `chance`), the seed (a decimal string), and the work's identity. The work's identity is `sha256:` followed by the hexadecimal SHA-256 of the source's (the visible DDL's) UTF-8, and the seed is `composition_seed`, else `render_seed`, on Server and Android alike. The answer is the rechosen source with each sentence's move (how the current and the new range are written; the current range has no key when it is none of the 28), or the reason the instructions stay (`nothing_to_move`, `laws_placed`, `not_canonical`, `unsupported_sentence`, `unplaced_sentence`, `no_other_answer`, `same_ranges`, `unsolved`, `not_canonical_after`). The request may carry the work's laws record (`laws_layers`). `author_range` (an unmarked numeric range) is no longer returned from 2026-10-05 (hosts may keep its text for compatibility). An unreadable request answers `invalid_request`. No LLM is called.
- The table of ranges: the shared core's `composition_ranges` (schema `inku.composition-ranges.v1`, `pipeline_composition_ranges` in Python) returns the key, the Japanese and English names, the numbers (left, top, right, bottom as fractions) and whether it is a corner, for the 28 ranges and the four corners. Hosts use it to tell whether a range is written as the composition writes it (name and numbers agree) and to find the name for numbers. Hosts do not copy the table by hand. The Server's authenticated `GET /api/composition/ranges` returns that table. An older wheel without the function or an unreadable table returns an empty table, and Web displays the full numbers without folding them.
- Displaying the instructions (Web, the author's decision of 2026-10-05): a range written as the composition writes it is shown with its numbers folded and a dotted underline on its name. Hovering or tapping shows the range as a frame over the drawing; tapping opens the numbers for editing. The frame follows the edited numbers; when they are one of the table's ranges the name is rewritten to that name, otherwise the range is the user's own and is shown unfolded with its numbers. When they are not, and the range's words are a table name (corners included, in the instructions' language) or the neutral words, the words become 「指定の範囲」 (English `the chosen place`) (the author's decision of 2026-10-06: the drawing reads only the numbers, so a table name left in place would seem to contradict where the shape is drawn). Words the user wrote that are not a table name are kept; if typing in the reading view passes through table numbers and renames the range, the words return to those present when it was opened once the numbers stop matching. Invalid numbers do not change the words, and ranges that were not edited keep their words. A range whose words disagree with its numbers, and a range the user wrote, are not folded. The drawing is redrawn once with "Paint from instructions". The saved DDL, the editor and copying keep the original text with its numbers. An old work's mark is folded away with the range's name in the display. From 2026-10-06 the instructions box on the Web's Describe tab folds and edits ranges with the same editor as the Instruction editor (the instructions box item below).
- In Android review, tap a dotted phrase in the instructions to reveal its numbers. Tap again to collapse them. The numbers are read-only.
- The Web's Instruction editor (formerly "Edit instructions"; the author's decision, 2026-10-05): the editor is rebuilt with CodeMirror 6. The reading view's range parser and the core's table fold the parentheses and old marks inside the editor only when the name and exact numbers match. Clicking a name or moving the caret into it opens ordinary editable text. Edited numbers move a frame over a small image of the chosen work in the dialog. Invalid numbers retain the last valid frame and show the writing example; drawing is blocked. The name follows, including the rewrite to the neutral words for bounds absent from the table (the instruction display in §12.6.3), only when the caret leaves the range. Typing and IME composition do not rename or refold the text. Bounds absent from the table stay unfolded. Highlighting, line numbers, Saijiki and Macro completions in the DDL's language, word insertion, unknown Macro guidance, read-only drawing, external value synchronization and scrolling use the same editor. Copying and drawing receive the complete source, including numbers, marks and line endings. Caret movement and edits alone do not redraw the work.
- The Web's instructions box (the author's decision, 2026-10-06): the "Edit instructions" button, the work-editing menu item and the dialog title become "Instruction editor" (Japanese 「指示書エディタ」). The instructions box on the Describe tab replaces the reading view with the same editor as the Instruction editor (CodeMirror 6 with the same extensions), so the whole text can be edited there. It behaves as the Instruction editor does: folding and opening ranges, following names and the chosen place when the caret leaves a range, highlighting, Saijiki and Macro completions, IME composition, copying, and read-only while drawing. Line numbers appear only in the Instruction editor. Text typed in the box goes into the same DDL draft as today's range edits and is redrawn once with "Paint from instructions"; typing alone never draws. Range frames still appear over the drawing. When the displayed work cannot be edited (the same conditions as today), the box shows the same editor read-only. When the box is visible and editable, pressing a word in the Saijiki drawer inserts it at the box's caret and shows its preview, as the Instruction editor's vocabulary does. If the box has not had a caret yet, the word goes at the end. When the box is hidden or cannot be edited, the drawer shows only the preview, as today.
- The Web's Discard edits (the author's decision, 2026-10-06): the instructions box on the Describe tab and the Instruction editor have a "Discard edits" button (Japanese 「編集を破棄」). It returns to the instructions the target work was drawn from (its saved DDL): the displayed work for the box, and the work the editor was opened for in the Instruction editor (also when opened from the Describe tab, where it is the displayed work, not the box's draft). It can be pressed only when the text differs from that; it cannot be pressed when they match, when read-only, or while drawing. It is not shown in New instructions. Pressing it asks in an in-page confirmation dialog, "This returns to the instructions this work was drawn from. Your edits will be lost."; "Discard" returns and "Cancel" does nothing. In the box the returned text becomes the current draft and the range frames follow it. In the Instruction editor only the dialog's text returns; the box's draft is unchanged. Returning never draws. Afterwards ⌘Z (Ctrl+Z) in that editor undoes the return and restores the edited text.
- On the Server, optional `recompose_mode` on `/api/compose` calls the function with the same prepared configuration and context as the direct-DDL run, prepared once. When the request carries a saved work's `work_id` (its history id), the run forks from that work: a work drawn by the shared pipeline forks from its variation and inherits the saved config, host options (`render_seed`, `composition_seed`, catalog), Macro catalog and resource limits; an older work forks from its history row and inherits the seeds and limits in its metadata. Values the request states (such as a new `composition_seed`) take precedence. Without `work_id` (the CLI, an unsaved result) the run starts without a parent under today's settings. Response `recomposition` carries the mode and moves or unchanged reason. Omission, a compatible wheel without the function, a core error or an invalid reply keeps the previous rebuild of the original source.
- The Web places `By principle` / `By chance` under `Change the placement`. The default is `By principle`. Options show layer numbers starting at one, their moves and unchanged reasons. Saving a chosen option records `composition_seed` and `recompose_mode` on its `layout_change` edge. Options for a saved work send its `work_id`. Works with instructions but no description can use it too.
- Places for a thing (2026-11-13, the thesis-handle work's step 3): when the displayed work's instructions have a chunk some place can take (a `places` entry of `ok` or `clamped` in `GET /api/history/{item_id}/composition-boxes`), “Change the placement” opens the places for a thing instead of By principle / By chance. Choosing a thing (number, role, what it is, its current place) and pressing one of nine places (the four golden section crossings, the four lines of thirds, the center) adds one option drawn with the thing there (each press adds one; nothing is sent). A place it cannot take gives its reason when pointed at; its current place is marked and cannot be pressed. The shared core's `chunk_moves` action `place` rewrites only the numbers of the chunk's sentences, by one move, and never its size (a chunk larger than the canvas is refused `too_large` rather than shrunk, as the AI refinement's turn shrank it). A chunk that stops short of the place to stay on the canvas is `clamped`. The reasons are `no_chunk`, `scene_word`, `no_numeric_place`, `too_large`, `leaves_canvas` and `unchanged`; the Server refuses a work fitted onto its paper as `fitted`. A moved sentence the compiler would not draw (and the parent has no such finding for) is refused `undrawable`; this is checked only for `place`, not for each place in `boxes` (the measure found an arc stopped at the canvas edge left undrawn without a word). `POST /api/history/{item_id}/chunk-place` (`chunk`, `at`) answers the titled child instructions and the move (`title`, `thing`, `at`, `at_from` — the place within 0.02 of the old center, or null — `from`, `to`, `clamped`), and neither draws nor saves. The Web draws those instructions as a `direct_ddl` fork of the work (its seed, catalog and paper, `count_generation: false`) and saves the chosen option through `POST /api/pipeline/executions/{execution_id}/save` (`derivation_kind: layout_change`, metadata `place: {title, thing, at_from, at}`). The child was drawn from instructions, so its description is held; a held parent may still take it. One refinement moves one thing. The lineage detail reads "〈thing〉: 〈old place〉 → 〈place〉". The section "Composition and laws" on the left also offers “Change the placement”. "Stays" reads "The other things' drawing (not one character changes), and this thing's shape and size", and on a work that draws free lines (`free_lines` in `composition-boxes`; the core tells them by the sentence's shape `free_line`) "The other things' drawing (free lines may be drawn again), …" (the measure found 59 of 60 children with the other things' drawing unchanged, and one where an unchanged free line was drawn again; the author's choice, 2026-11-13).

### 12.6.4 The Laws Stage (Laws After the Composition, Stage B)

When a law moves a layer, remove only a name supplied by composition and keep the underdrawing's words. Reattach a joint when its partner moves without another model request.

An object word may change place, size, count, arrangement, and angle like a square of the same aspect ratio; a law cannot change its shape. Its color stays fixed without a color parameter. Laws do not act on scene words.

In a run with laws, a **laws stage** runs once after the composition (§12.6.2) places the layers and before the commit. A reader chooses, from laws of painting, design and music, the laws the work uses and each law's values; it returns no coordinates or sizes. The core applies the laws to a copy of the composed document's Score and writes again in numbers (§18) only the layers the laws changed; every other layer keeps the bytes the composition printed. The laws are written in numbers, come after the composition, and stay off until every law is in (the author's decisions of 2026-10-19). The stage holds 19 laws: 13 laws and 6 cards. Runs with `composition_read: true` take this stage by default through the shared `pipeline_manifest` across Server, macOS, and Android cloud models (stage B-5, 2026-10-20, once all 19 were in; on-device Android local models omit it).

- Laws: the placement laws are B1 golden section (the lines dividing the sides 0.382 : 0.618 and their four crossings), B2 silver section (1 : √2, 0.414 and 0.586), B3 rule of thirds (1/3 and 2/3), B4 harmonic ratio (2:3 at 0.4 and 0.6, 3:4 at 0.429 and 0.571), B5 armature (the two diagonals and the central vertical and horizontal lines), B7 steelyard balance and B8 symmetrical balance; the size law is B6 subordination; the arrangement laws are B9 equal repetition, B10 progression and B12 beat groups; and there are B15 aerial perspective and B21 unity and variety, which sets the hand. The cards are C1 sparse and dense, C2 patterns, C3 polyrhythm, C4 motif and variation, C5 jo-ha-kyū and C6 shin-gyō-sō; they rebuild a layer's place and arrangement. A layer takes one placement law and one arrangement law at most, and a layer that takes a card takes no other placement or arrangement law and no other card. The laws that change size (B6, B10, B12, B15, C4) multiply. There is one main law, never B21, and the number of laws is not fixed (the author's decision of 2026-10-21; before, two or three with the main law). No main layer is chosen (the author's decision of 2026-10-21; before, the answer chose one): B6 names the layer it sizes by (its base, `main`) and B7 the layer it balances against (its partner, `against`) in their values.
- Reading: the shared pipeline effect `choose_laws` (result `laws_chosen`, prompt `inku.laws-prompt.v2`). The system prompt holds the rules and everything that is the same for every work (how to read the table of the Score's layers and the table of colors, the list of laws with each law's rule, what to choose and an example of its values (since 2026-12-09 without the sources, and without the example for the laws whose values take B1's targets frame, B2, B3, B5, B8, B9, B10, B12 and B21, one line saying that values chosen for each layer go in targets, one item a layer), a whole answer for another description, and the rule of this answer: one main law and the laws that support it, their number not fixed), and states in numbers the marks and instructions a work holds at most (the limits under the answers that cannot be applied below; 400 marks and 64 instructions with the default settings). The message sends only the work: the description, a table of the composed document's Score's layers (each layer's number, shape, tool, count, color, fill, arrangement, the rectangle its marks cover, and the width and height of one mark, one layer a line), the ground's color, a table of the nine colors' lightness, chroma and hue from the run's color observations (left out for a run without observations), the layers each law can take in this work (a law no layer can take, or one the refinement leaves out, says so) and the range of C4's repeats. v2 (2026-10-25) moved what is the same for every work from the message to the system prompt and the tables from one JSON object a line to tables, so that a provider's cache can keep the same system prompt and response schema. The answer holds the main law, only the layers whose count the description itself writes (each a layer number with the part of the description that writes the count, quoted short and verbatim; an empty list when there is none), each law's values and the reason for choosing the main law, with values from fixed choices only (no coordinates or numbers). A plugged-in shape and a shape filled inside another take no placement, size or arrangement law; B5 takes only a line layer or a layer of two or more, B6 a layer of closed shapes or arcs, B9, B10 and B12 a layer of two or more, C5 a layer of six or more, and C6 a row or a grid of three or more that is not points (a point cannot sway). C4's repeats run from 3 to the larger of 9 and the largest count of a layer that can move. The response schema it sends is one for every work: every law, with layers as integers, each object's property order named in `propertyOrdering` (2026-10-25; before, it was narrowed for each work). The core reads the answer against the work's narrowed schema (the choices narrowed to the work's layer numbers and to the layers each law can take, without the laws no layer can take). A work where no law but the hand's can take a layer gets no request. The shared core's `provider_wire` sends it with the handling of temperature of filling the plan and the composition reading (0.3 for a provider that receives one), and marks the system prompt for Anthropic's cache (`cache_control`, five minutes; 2026-10-25). Its retry budget is `laws_retry` (the catalog selection budget when absent).
- Check: the answer is checked against the response schema and the rules of the laws. It is refused for a law not in the list, a law no layer can take, empty `laws`, a main law missing from `laws`, B21 as the main law, a law naming a layer twice, a layer the Score does not have, two placement laws or two arrangement laws on one layer, B6 naming its base layer as secondary or accent or naming neither, B7 balancing a layer against itself, another placement or arrangement law or another card on a layer a card takes (`rebuild_shared`), B21 on C6's layer (`hand_on_c6`), a pattern (C2) or voices (C3) made of a layer whose count the description writes (`counted_layer`), C1 changing such a count or going past six times a layer's count (`count_kept`, `count_six_times`), and a counted layer whose words the description does not hold (words not found with the white space at both ends removed, each run of it made one space and the quote marks around them taken off; `counts_unquoted`) or a layer counted twice (`counts_twice`). An item with empty words reads as a layer whose count the description does not write: it is not refused and keeps no count. The layers whose count stays are those the answer names with words and those an answer the same run refused before named with the description's words, and every count rule of C1 to C4 reads them. A law a layer cannot hold is refused with the way out (drop it or change its layer) before the answer is checked against the response schema: B6 led by a base that is not a movable layer of closed shapes or arcs (`subordination_main`), B6 when no layer besides its base is a closed shape or an arc it could size (`subordination_none`), B6 naming a secondary or accent that is not one of those (`subordination_layers`, which names the layers it may take), and C4 on a layer whose count of one or two the description writes, since C4 repeats three times at least (`repeats_cannot_keep`). A refused answer is asked again as a new action within the same budget, with the answer as it was written and the reason (its code and its Japanese or English text) after the original request (the latest answer and reason; from the third request on, also the reasons the answers before it were refused with, each once and leaving out the latest; an answer too long to read, `too_long`, is not repeated). An answer that does not read as JSON or does not fit the shape (an integer outside its choices' range included, `out_of_range`) counts as a schema violation; one that breaks the rules counts as a semantic violation.
- Applying: the prototype's computation is ported function by function in its order: proportion (B1 to B4), armature, symmetry, balance, size (B6 and the balance's size), repetition, progression, beat groups, the fit to spacing, the cards (C1 to C6 in turn), aerial perspective and the hand. Places are canvas fractions, and lengths compared with mark sizes are taken in short-edge units (the prototype measured on square canvases only; on a square canvas the values are the prototype's).
  - Placement: a single line or a layer of two or more marks follows its proportion guide (B1–B4). For `span`, choose `edge` to run a single line from 0 to 1, `full` to leave a margin of 0.118 at each end, or `current` to keep the present length up to the space between the margins. For a non-line or several marks, `edge` acts like `full`. One closed shape placed on a line moves its center onto it, and a layer placed on a crossing moves its center there. The armature's lines keep the same 0.118 margin. Symmetry puts the layer's center on the axis and opens a layer of two into a pair on either side of it (at 0.382 and 0.618). Balance places the layer opposite its partner, 2.618 times as far from the center; it cannot be applied when the partner lies within 0.05 of the center. A moved center stays 0.06 inside the canvas's edge (a grid stops where its range lies on the canvas).
  - Size: subordination makes the secondary marks 0.618 of its base layer's and the accent marks 0.382 (the base keeps its size). Balance makes the layer it balances 0.382 of its partner, as subordination left the partner, when both are closed shapes or arcs (a layer subordination names keeps subordination's ratio, and subordination's base keeps its size).
  - Arrangement: repetition's row runs at equal spacing along the line a placement law laid the layer on (or along its current long side). Its grid fills a range, the current extent with each side widened to at least 0.382 of the long side (of 0.3 when the long side is shorter) and kept 0.06 inside the canvas's edge, with the columns and rows the core tiles that range with (so it is the grid the printed tile draws). Progression opens the marks one by one and changes their size or their spacing toward the chosen side by one ratio between neighbours (0.618 or 0.382 from end to end; a progression of spacing takes three or more). Beat groups open the marks into groups of two to four with twice the spacing between groups (with a strong beat, the marks after a group's first are 0.618). An opened run is cut to its part 0.06 inside the canvas's edge.
  - The fit to spacing: an arrangement law's layer keeps its marks apart, its mark width within 0.8 of the spacing. The row, grid or opened run is first stretched toward the inner frame (0.118 to 0.882), and what is still missing is shrunk. A layer that would need a shrink below 0.25 keeps its size (the dense layer; the author's decision of 2026-10-19). A row a placement law set is allowed its original overlap and is shrunk no further than 0.25. Lines keep their length.
  - The cards (stage B-4b): a card rebuilds its layer. C1 sparse and dense scatters one or two layers in a square of the chosen width (a ratio of the short side) at the chosen place (a crossing of the golden section or the thirds, or the center; a second layer 0.02 off) and takes their counts to 1 to 6 times (a count the description writes stays; past the marks limit the raise shrinks by one ratio). C2 patterns draws a layer again as a lattice of the unit over the top, middle or bottom band (vertical 0 to 0.382, 0.309 to 0.691, 0.618 to 1), the whole canvas, or the layer's current extent widened by one and a half units: seigaiha three concentric semicircles (radii 0.5, 0.33 and 0.165 of the cell, unfilled), shippo circles (unfilled), ichimatsu squares and uroko triangles (filled, alternating two colors; with an even count of columns they are written as one-row tiles, every second row beginning with the other color), kikko hexagons (unfilled). The columns and rows are counted as the prototype counted them, and the cell is an exact square on the canvas's micro-lattice (a millionth of its integer ratio) so that the core tiles the printed range with the same columns and rows, centered in the range. Seigaiha's two grids, half a cell apart, stay inside the range, its rows moved down half a row and one row fewer. Kikko is written as one-row tiles (a row's marks take the brush's member sway, a tile's do not): as many rows as fit inside the range, no more than the prototype's, centered in it, the odd rows half a cell along and one fewer. When the marks would pass the limit or one grid would pass 240 (one instruction's marks at most), the unit widens by 1.15 at a time. Ichimatsu and uroko are drawn if either tile color in the selected paints differs from the ground by at least 0.15 in lightness (CIELAB L* divided by 100) or at least 30 in CIE76 color difference. If neither color qualifies, the board is refused (`invisible_color`). Asked for in one color, they take the ground as the second. Seigaiha, shippo and kikko require the first color, the only one they draw, to differ from the ground by at least 0.15 in lightness. C3 polyrhythm lines up two voices of the base times each term of the ratio at equal spacing, 0.05 on either side of a band on the axis (horizontal, vertical or diagonal), sizing each voice separately by the rule below for C5, and splits one layer into the two voices; each voice is drawn where its layer is drawn, and voices past the marks limit are refused. C4 motif and variation places the layer one repeat at a time along its path (a horizontal row, a diagonal, the golden spiral) and applies the variations in turn (grow and shrink by φ^0.5, rotate 30 degrees, mirror 180 degrees, a staggered echo), each turn added to the one before; repeats that crowd more than the origin drew them first lengthen the path and then shrink (no further than 0.25). The repeats keep a count the description writes, and otherwise run from the layer's count to the larger of it and 9; others are refused. C5 jo-ha-kyū divides six or more marks into jo, ha and kyu. Counts follow length times density, with kyu 2 to 4 times as dense as jo. Ha turns 25 degrees, grows 1.45 times or changes color. If a turn is chosen for points or circles, ha scales them by 1.45 instead. The stages follow the line between the original end centers, mapping cell centers so the first and last marks land on those ends. Direction selects the first end, keeping written order on ties. A row without specified ends crosses the paper through its center in the chosen direction. Ends outside the paper stop at the edge. Scatters and grids split their field into three bands after clipping it to the paper. A stage of one sits at its cell or band center. A bundle at one point becomes a row centered there and shifted onto the paper, of length count × 1.6 × longest mark dimension, capped at 0.764 of the axis length. Rows following paths are refused. C3 and C5 divide the width through the center along the row by the spacing. Measure before turning ha, treating circles, ellipses and points as ellipses, arcs as chord-by-rise rectangles and other shapes as width-by-height rectangles. Let O be the original ratio and W the new ratio (the maximum across C5 stages including ha enlargement). When W exceeds max(1, O), scale by max(0.8, O) / W with a floor of 0.25. Scatters and grids use the original and band densities. Lines and bundles at one point do not shrink. C6 shin-gyō-sō opens a row or a grid of 3 to 54 one mark each and draws them, by three bands along the long side or along their order, strict (shin, no sway), half loosened (gyo, fine and slow waves, 8 degrees) and free (so, fine, medium or broad sway, 14, 24 or 36 degrees), the turn's sense and size set by the order; a layer of 55 or more is refused (`c6_unopenable`). A card's marks are not moved inside the canvas's edge.
  - Aerial perspective and the hand: aerial perspective makes a distant layer 0.786 times as large and turns it to the cool color or gray (blue, green, purple, gray) closest to the ground in lightness among those that differ from it by 0.2 or more, by the lightness of the run's color observations (without observations the color stays). The hand `still` removes the sway, `fine` makes its amplitude fine and its spacing slow, and `keep` leaves it.
  - Answers that cannot be applied: a layer whose colors changed and differ from the ground by less than 0.15 in lightness (ichimatsu and uroko use the board rule above, `invisible_color`), a Score left with more instructions or marks than the limits (`too_many_instructions`, `too_many_marks`; the limits are the lesser of the run's host resource policy and budget for instructions, the `max_instructions` setting, and marks, `max_expanded_primitives`, the same as the read-and-draw requests' `limits`: 64 instructions and 400 marks with the default settings, the constants 60 and 380 until 2026-12-08; cards applied on the read-and-draw route take them too), and a layer that cannot take its law (a balance with the partner at the center, beat groups too few for two groups, a progression of spacing with fewer than three, a progression toward a side its row does not run toward, and so on) are asked again with the reason, as the check's refusals are. Notes on how the laws were applied (a row stretched, marks shrunk, a dense layer kept at its size, a grid's last row short, a dense place's counts lowered, a pattern's unit widened, a motif's path lengthened, and so on) go to the event.
- Printing: only the layers the laws changed are printed again in numbers. A shape or a bundle at one spot is written with a numeric point; a row of two or more and an unturned pair with numeric ends (a pair as a row of two); a single line or free line with numeric ends where the canvas shows it; a grid as a sentence tiling a numeric range; a scatter with a numeric range. A pair B8 opens whose marks turn is written as two sentences, each with a numeric point and a numeric angle (a line by its ends), the second turned the mirrored way. A layer whose size changed is written with the numeric size its shape reads (radius, width and height, side length, chord and sagitta, length), without its size and proportion words. Numbers have six decimals at most. An arc's sagitta is written at most half its written chord: when a semicircle's sagitta, rounded apart from its chord, would pass that half, the half is written cut to six decimals. An English sentence that ends in the whole number of its numeric point, ends or range writes that number with one decimal (`vertical 1.0.`) for a host's older core: until DDL engine 71 the numeric range reader took a period right after a whole number for a decimal point. A layer progression or beat groups opened is printed one sentence per mark (a sentence placing one). A layer a card rebuilt is printed one sentence per instruction, each with its count, its shape (C2's; a hexagon by its noun), a numeric size when its size or shape changed, its color (two alternating colors as 「AとBを交互にして、」 / `, alternating A and B`), C2's surface (empty for an unfilled pattern, the layer's fill or flat for a filled one; a surface made empty or flat leaves out the fineness and underlayer words, and a textured surface kept keeps them) and the hand the Score's sway draws (narrowly or broadly, loosely or tightly, swaying or undulating; a medium value is not written). In a layer whose marks a card turned, every sentence but a line written by its ends drops its angle word and writes a numeric angle (§18; none at 0), and an arc written with a numeric angle takes its chord and sagitta without its waxing or waning word. A layer whose hand changed loses its sway words or takes fine and slow ones, and a layer whose color changed has its color word rewritten. A pair, an opened layer and a layer whose relation was dropped are printed without a joint phrase.
- Confirming: the printed document is compiled as the run's commit compiles it. The canvas clips overflow at numeric points and after resolving relations. Overflow alone never triggers a retry. A document that does not read canonically, compiles to no Score, or has more diagnostics or omissions than the composed document is not used. A document that passes is committed with the reason of filling the plan.
- When the laws are unavailable: when the request cannot be built (no description, a Score that does not read as one layer per sentence, no law but the hand's that a layer can take), when the budget is used up, when refused answers exhaust the retries, or when the printed document fails the confirmation, the composed document is committed without laws (event `laws_fallback`; its `failure` is `prompt`, `context`, `compile` or the kind of the sending failure, and when the retries ran out it carries the refusal code in `detail`).
- Setting: `PipelineConfig.laws` (`LawsConfig`, with no fields yet: `{}`). Without it there is no laws stage. It runs only when the composed document was built: not in a run without composition, nor in one committed without composition (`composition_skipped`). A run that sends no composition reading (`read: false`) applies the laws to the layers the default reading placed. The Server's default configuration carries `laws: {}` and sets `laws_retry` to the Stage 1 timeout budget (300 seconds per attempt / 540 seconds total by default, §12.8). The Server sends the laws stage with the model and limits of filling the plan and records its time and observations as `laws` (counted in `elapsed_total_ms`, not in `elapsed_stage1_ms`).
- The `laws_chosen` event carries the laws chosen (in the list's order), the main law, the main layer (empty, `null`, from 2026-10-21; the field stays for the hosts that read it by name), the notes on applying them (a code, a layer and a value) and the reader's reason (from 2026-10-20).
- The laws stage leaves saved works unchanged. A work saves the visible DDL the laws printed and its Score, and keeps the record of the layers the laws placed (§12.6.3, Laws layers) and the laws basis (below).
- Laws basis (`laws_basis`, schema `inku.laws-basis.v1`, 2026-10-20): a run that applied its laws and committed keeps in its snapshot the composed document before the laws (`composed`), the digest of the document the run committed (`committed_digest`: the SHA-256 of the visible DDL source in UTF-8, in hex, after the color stage when it ran), and the main layer (empty, `null`, for a work from 2026-10-21; a work saved before reads with the answer's number), the main law, each law of the answer with its values (`laws`) and the reason (`reason`). A run whose laws fell back keeps none. A host saves it with the work beside the laws layers record and gives it to a run from the saved work. A direct DDL run gives back the basis it was given in its snapshot unchanged.
- The start `saved_laws`, which takes the laws stage again on a saved work (it carries the refinement's direction `direction`; the author's choice, 2026-10-20), was there for the laws move of the AI refinement. The AI refinement was removed on 2026-11-13, so no host starts a run this way.
- "Change the placement" (§12.6.3) keeps the recorded layers where they are and chooses the other layers again (the author's decision, 2026-10-20; before, a work with a sentence written with a numeric point, numeric ends or a numeric angle was not chosen again).

### 12.6.5 The Color Stage (Colors After the Laws)

An object word can be recolored only when its definition has a color parameter. The invisible box's placeholder black is not counted as a drawn color. Scene word colors stay fixed.

In a run with colors, a **color stage** runs once after the laws stage (§12.6.4) and before the commit, also when the laws fell back or the run has no laws; like the laws stage, it runs only when the composed document was built. A reader chooses the color laws for the work (their number is not fixed; the author's decision of 2026-10-21, before one or two with the main law) and each law's values; it returns no lightness, coordinates or sizes. The core applies them to a copy of the Score of the document the laws left and prints again only the layers the colors changed. Where the description does not state the ground's color, the answer may choose the ground too (the author's decision of 2026-10-21; before, the ground stayed). The color stage is a default of description runs with `composition_read: true` through the shared `pipeline_manifest` across Server, macOS, and Android cloud models (2026-10-20, the author; before, a run took it only when a request in developer mode asked for it with `developer_colors_stage`, §12.7.1; on-device Android local models omit it). A run from a saved work follows the configuration the work was saved with, so a child of a work saved before the default does not take it.

- Laws (18): the color laws moved from the laws stage, B11 alternation, B13 gradation in one direction, B14 gradation from the center, B16 color shift, B17 dominant, subordinate and accent, B18 contrast of extension, B19 light-dark contrast, B20 warm-cool contrast and the cards C7 kasane no irome, C8 color chord and C9 area of the strong color, and the new D1 contrast of hue, D2 contrast of saturation, D3 complementary and simultaneous contrast, D4 harmony of shades, D5 harmony of analogous colors, D6 optical mixing and D7 masses of light and dark (Dow's notan). There is one main law, and the number of laws that support it is not fixed (the author's decision of 2026-10-21; before, one at most). A law that works on a layer names it in its values: C9, D1, D2 and D5 `layer`, B19 `layers` (one or more), and B20 the base `layer` for an achromatic ground (the author's decision of 2026-10-21; before, they took the main layer the laws stage decided).
- The drawn appearance: the core draws the Score's editable SVG with the renderer (the run's canvas and the render seed the host draws the work with) and reads each layer's marks, their covers, widths and opacities, to estimate how the layer looks when drawn: its share of the canvas, its lightness difference from the ground and its chroma as drawn, and the layers it touches. It draws the Score again in each of the nine colors to know how each layer would look in each. No picture is rasterized (the author's decision, "by an estimate"). For word layers, textured surfaces and fills made with watercolor, painting knife, etching or computer (including dots), the estimate samples scattered points and composites the elements within their clips in drawing order. It applies group opacity once after combining the group's contents. Grain and mezzotint use the renderer's noise coverage, spread and cutoff. Samples at least ΔE76 12 from the ground count as ink. The color at the median ink lightness represents the layer. The grain filter estimates how much paint remains. For chalk this includes the constant added to the mix, two passes over the same paper grain and a thin film beneath them. Pencil estimates use the grain distribution even for faint fills and ignore the extra spread from dilation. The hand-drawn outline is outside the grain filter. Half its area overlaps the fill and half extends beyond it, with the same pixel coverage as the fill.
- Reading: the shared pipeline effect `choose_colors` (result `colors_chosen`, prompt `inku.colors-prompt.v3`), in the work's language. The system prompt holds the rules and everything that is the same for every work (how to read the table of layers and the color table, the wheel's relations, the 18 laws, a whole answer for another description and the rule of this answer: one main color law and the laws that support it, their number not fixed). The message sends only the work: the description, the colors the description states, the share of the canvas the marks cover, a table of the layers (number, shape, tool, count, color, fill, arrangement, the rectangle its marks cover, the size of one mark, handling, area, the drawn contrast and chroma of its current color, the colors in which it would not be seen, and whether its color is stated or fixed by the laws stage, one layer a line; from 2026-12-08 there is no column of the layers it touches, and the layers whose color cannot change (a stated color, a scene word, an object word without a color) are in a table of their own, with its heading and column names, showing only the number, shape, color, area, contrast, chroma and the reason, `stated` or `plugin`), the ground, the work's color table (each name's paint as the catalog names it, how it looks, its hue among Itten's twelve and its place on the wheel in degrees, lightness, chroma, difference from the ground, and the names drawing the same paint), the laws this work can take and their values (a law the work cannot take says so, and so does a law that already holds in the picture, which cannot be the main law; B19, D2 and B20 hold when some layer makes them hold, from 2026-10-21, before by the main layer), whether the ground may be chosen, and the layers whose colors the answer may give. v2 (2026-10-25) moved what is the same for every work from the message to the system prompt and the tables from one JSON object a line to tables, so that a provider's cache can keep the same system prompt and response schema. From 2026-10-21 it sends no main layer (before, the main layer the laws stage decided, without laws the plan's first layer). The answer holds the main law, the laws' values, the ground (only for a work whose description does not state it, from 2026-10-21), the layers' colors for B17 to B20 and the reason. The values the work allows are the layers each law can take: for D1 and D5 the hues the tool can realize on some layer and the layers that take them, for D7 the levels it can realize, and for D2 each layer's vivid colors the tool can realize with D2 alone (a layer whose color the description states, only that color; from 2026-10-25 a pair under which another layer turned neutral would not be seen, the aerial order would break, or D2 would not hold is not offered: in the prototype's records about half of the refused color answers took such a D2). A law that names a layer's color (C8, B20's accent layer, D4, C7, the layers' colors) offers only the layers seen in at least one color. B20's accent needs a color the answer may name that looks chromatic when drawn. B19 keeps every layer seen against the ground, so it says it cannot be taken in a work with a layer seen in no color, and otherwise offers only the layers that can stand 0.35 from the ground; B11, B16 and D6 only those seen in two or more; C9 offers each layer large enough with the ranges it reaches and the strong colors seen against the ground. D3's pairs (strong layer-neighbour) are shown grouped by the strong layer (from 2026-12-08; the set of pairs is the check's), and the answer still names one pair. The list also gives the colors the answer may name for each layer and identifies layers seen in no color (2026-10-25: in a send of 32 works to two ChatGPT models, every color refused as unseen was among the table's unseen colors). The response schema it sends is one for every work: every law, the ground and the layers' colors, with layers as integers (2026-10-25; before, it was narrowed to the work's values). The core reads the answer against the schema narrowed to the work's values. An answer putting a hue on a layer it does not fit is refused with the layers it fits (`hue_layer`), and one giving a layer a vivid color it cannot take with the colors it can (`d2_layer`). The shared core's `provider_wire` sends it with the handling of temperature of filling the plan (0.3 for a provider that receives one), and marks the system prompt for Anthropic's cache (`cache_control`, five minutes; 2026-10-25). Its retry budget is `colors_retry` (the catalog selection budget when absent).
- Kept colors: a layer whose color the description states (a color word naming all its colors), the ground the description states and a plugged-in shape are not offered for recoloring, and the tool does not recolor them. The core matches 130 Japanese terms within the text and 93 English terms as whole words regardless of case (widened on 2027-01-02 to the range the author chose). These include 浅葱, 山吹, 菫, 琥珀, 若草, 檸檬 and 錆 (the forms ending in 色 are read by the same term), 杏色, 蜜柑色, 卵色, 胡粉, 縹, 葡萄鼠, 桜色, 褐色, ブルー, グリーン, セピア, rose, slate, moss, sepia and whites. The word 杏 alone does not count. 山吹 and 菫 do not count when の花 follows: 山吹色 protects yellow and orange layers and grounds, while 山吹の花 names no color. Katakana color words such as ブルー, グリーン and ホワイト are not read when a katakana or ー follows (ブルーベリー, グレープ, ホワイトハウス; スカイブルー is read). 墨, 藤, 葡萄, 珊瑚, sand and midnight also name things and are not color words. Turquoise protects both blue and green, and ivory protects both white and yellow. A ground the description does not state may be chosen by the answer (the author's decision of 2026-10-21; before, it stayed as it was, the author's V1). An answer that changes the ground is checked, applied and confirmed on the estimates of the Score drawn again on the new ground. The core refuses a new ground that would hide a previously visible protected layer or an unnamed C2 pattern layer (`ground_hides`). This check skips layers resting on earlier marks as defined below. Changing a ground named in the description is always refused (`ground_stated`). A layer whose color the laws stage decided (B15 aerial perspective, C2 patterns) may be recolored in colors that keep its law (the author's decision, 2026-10-20): where the colors change a distant layer of B15 or the drawn difference of the layer, among the ones not distant, farthest from the ground (every distant layer when the ground changes), the distant layer stays 0.2 or more from the ground in drawn lightness and less far than that layer (from 2026-10-21; before, the main layer), and a C2 pattern must remain visible. Even a single row of ichimatsu or uroko avoids automatic recoloring for visibility when either color differs from the ground by at least 0.15 in lightness or 30 in CIE76 color difference. A board of two or more layers, one row each (one of an even number of columns), alternates across its rows, so no answer and no tool recolors a row (the request lists them among the layers whose color cannot change, with the reason `board`); a row differs from the ground by the farther of its two colors. A row visible by color difference alone meets the 0.15 visibility threshold but falls short of the 0.35 required for a B19 main layer. The request table retains the actual lightness difference. When no layer may be recolored, the request is not sent, even when the description does not state the ground (the author's decision of 2026-12-07).
- Parts of the picture (2027-01-01; widened on 2027-01-02 to layers that mix colors by overlapping). Protect four kinds of single-color layers without a stated color. Decide on the original ground even when the answer changes it. Exclude layers colored by B15 or C2, object words and scene words from this test. The fixed table marks these layers as `part` and explains the reason only in works that have them. All laws keep their colors and leave out new fades and kasane copies.
  - A continuation of the ground shares its color and is one of the following (widened on 2027-01-02): a line, or a shape drawn as an outline with no fill or texture, whatever lies under it; a closed area, textured surfaces included, resting on no other layer, with an estimated area of at least 10% of the canvas or reaching the edge of the paper (any size; a cell its marks cover is in the first or last row or column); or a face resting on a differently colored layer that is faint throughout, watercolor throughout, or has every shape’s shorter side at most 0.03 of the canvas. Other faces on another color (the large heart of a flower, a square of a grid) may change.
  - A veil, of any color, is a closed area with a fill or a texture that is faint throughout, is watercolor throughout, or covers at least half the canvas and fades within itself. It covers at least half the canvas or rests on a differently colored layer with at least 80% of that layer’s area (a fade alone needs half the canvas). Marks fading one after another along a row do not count.
  - A line beneath is the one drawn first of two single-color layers of lines of different colors on the same path; the upper line may change. The same path means as many marks and as many copies laid out the same way, strokes (with their rotation) no farther apart than 1% of the shorter canvas side at 17 points along them (either may be written from the other end), and lengths within a ratio of 0.8 to 1.25. For several copies, the stroke and the places of the copies are each compared within that 1%. Scattered lines have no path to share.
  - Small points are white, black or gray fills resting on a differently colored layer, at most four in total, each spanning at most 4.5% of the shorter canvas side.
- Colors over earlier marks (2026-12-30). A layer rests on earlier marks if they occupy at least half of its marked cells. Count the cells used for adjacency before expanding them to their neighbors. Even a faint wash across the entire canvas counts, regardless of its contrast with the ground. When the answer leaves such a layer unnamed, a lightness difference below 0.15 from the ground alone does not trigger recoloring. C9's `others: keep` also keeps such a layer's color. Neither exception applies to answers that use C8, B17 or B19, or to the distant layers of B15. D1, D2, D5 and D7 may recolor eligible supported layers. C9's `others: neutral` keeps the original color if the neutral would hide a layer resting on earlier marks or a layer seen in no color.
- In D1, D5 and D7 the tool considers colors visible against the ground or the support. It avoids combinations that would merge a distinguishable layer into its support. It first keeps visible white, black and gray on other layers and frees them only if no combination satisfies the law. With B17, B19 or C8 it compares against the ground alone. Matching the color underneath is not by itself grounds for rejecting an explicit assignment.
- In the v3 color request (2026-12-31), a color can also be seen against the layer below. Count the last earlier layer in each marked cell and take the most frequent, breaking ties in favor of the later layer. Use its drawn color, the ground if it leaves no ink, and the paint if unreadable or for the second color of a layer that cannot be recolored. Draw the upper layer in the paint farthest from the ground to estimate the fraction of the color difference it retains (0 to 1). Scale the difference between the upper paint and the lower color by that fraction. A lightness difference of at least 0.15 or a CIE76 difference of at least 30 suffices. Both colors of a two-color support must pass. Layers fixed by B15 or C2, layers on object words and answers using B19 use the ground alone.
- The table's `unseen` lists colors seen against neither the ground nor the current color below. A layer compared with its support may also keep its present color by name. A layer seen in no color keeps its color without an assignment. The list identifies the support by number for colors that may be named despite lacking ground contrast. B19 excludes these colors. Runs saved with v1 or v2 requests can resume.
- For an unnamed multicolor row, keep the row if even one color differs from the ground by at least 0.15 in lightness or 30 in CIE76 after scaling by paint strength. B19 still checks every color for lightness.
- Check and applying: the answer is checked against the schema and the laws' rules, then applied in the prototype's order: the fades (B13, B14), the source of colors (the layers' colors or C8), B11, B16, C9, C7, B18, D2, D3, D4, D6, then D1, D5 and D7, what is seen, and the limits. The laws of lightness (B19: its layers 0.35 or more from the ground and every other layer 0.15 or more; D7's three levels) are checked by the drawn lightness with the board exception above, and whether a color is chromatic (C* 15 or more) by the drawn chroma. Named colors pass at a lightness difference of 0.15 or more from the ground. Otherwise the table rule uses the color below after applying the answer. The exception for keeping a present color applies per color. For layers redrawn by D4 or C9, measure color and strength again and check even a retained color. A thin line's fading chroma enters the hue relations. A fade (B13, B14) takes only a layer of three marks or more (the response schema offers only those). C9 offers colors and checks answers using the surface the printed instruction will draw. An unfilled layer loses its texture and receives a flat fill. An underpainted layer keeps its texture. The table’s `unseen` uses the current surface and can therefore differ from the C9 choices. The three strong colors are evaluated on the current ground. An answer that changes the ground is checked on the new ground. If the estimate cannot read the fill, it uses the lightness difference between the paint and the ground. C9 takes only a layer whose area as it is (estimated as for B18) is the least of a range or more (15% or 30% of the canvas), and the tool changes no layer's size or place (2026-12-26; before, it enlarged a layer that fell short). A layer may take only the ranges it reaches (one past the upper end may too; an answer with a range it does not reach is refused, `c9_area`), and a work with no such layer says C9 cannot be taken. D2 is checked once every law is applied: its layer's drawn chroma is at least twice every other layer's, a kept one included. B18 chooses colors that fit the layers' areas as they are (a mark's width by its height by the count, by the shape's factor), and the tool resizes nothing (2026-12-26; before, it scaled the layers toward the inverse of the light values). It takes two or more colored layers of closed shapes or arcs, and an answer is refused when the layers in the color of the highest light value are on average larger than those in the color of the lowest (not when the answer may recolor neither). An answer that changes nothing in the picture is refused (a new ground changes it; one whose main law is B18 and whose present colors fit the areas is taken as it is). Where a law leaves the colors to the tool (D1, D5 and D7, D2's neutrals, a layer that would not be seen), the tool takes the most harmonious combination (the harmony estimated from the drawn colors), and then the one that changes the most layers (from 2026-10-21; before, the combinations that recolor the main layer came first); past 20,000 combinations it chooses layer by layer. The trials that make the choices (D1's, D5's and D7's values) stop at the first combination that keeps the rules. A Score left with more instructions or marks than the laws stage's limits (the run's host settings; 64 instructions and 400 marks by default) is refused, and C7's layering is decided by the same marks limit. A refused answer is asked again as a new action within the same budget with the latest reason only after the original request (unlike the laws stage, the answer is not repeated); as in the laws stage, one that does not read as JSON or fit the shape counts as a schema violation, one that breaks the rules as a semantic violation.
  - Kasane (C7) excludes scattered layers and layers with joints. At the small offset, each mark must cover more than half its lower copy. Measure the actual shift in short-side units, including any reversal at the paper’s edge. Account for rotation when calculating overlap, approximating polygons and cloudforms by ellipses of the same dimensions. For lines, free lines and arcs, divide the larger absolute shift along either axis by the drawn width, including the width of a swept band. If the medium offset exposes half or more, use the small offset for that layer without asking again. Shift the middle color half as far as the bottom color.
    - Exclude layers containing a hollow circle, ellipse, square, triangle, polygon or cloudform with a stroke narrower than 0.005 times the canvas’s shorter side. Shapes filled with a surface texture such as grain, brushmarks, sweep or hatching do not count as hollow.
    - Classify a layer as small once, before recoloring, if each mark covers less than 3% of the canvas and the layer differs in color from the layer it rests on (`rests_on`). Marks directly on the ground do not qualify. Use this classification both when listing candidates and when applying the colors.
    - On small layers, the inner color and the optional middle color must each be at least 0.09 lower in `lightness` than the outer color. Omit a layer from the list if none of its available outer colors allows such an inner color. When applying Kasane, drop only the small layers that fail this rule and record each layer number with `c7_light_under`. If no targets remain, identify the layers and the overly light colors and ask again.
    - Where the outer color would be the one a broad neighbor has, the layer keeps its own color on top, takes only the lower colors, and records its layer number with `c7_own_outer` (the author’s decision of 2027-01-02). This applies when the layer covers at least 10% of the canvas, its color differs from the outer color, and an adjacent layer that covers at least 10%, was of a different color from it, and before the layering is in the outer color alone. Such a layer is not refused with `invisible_color`, and the tool does not recolor it.
- Printing: preserve polygon side counts and retain cycles and shifts when colors stay the same. Print and read the original sentence first. If it cannot be read as a layer or loses the layer, numbers, regularity, waypoints, relation, process, additional dimensions or non-color sequences, change only the color word in place. A named placement phrase can restore its original waypoints. As with multiple instructions on one line, exclude these sentences from choices requiring a rewrite, including fades, kasane, handling and cycles. Each layer the colors changed is printed again with its color word, colors in turn (「AとBを交互にして、」 and three or more in order), a shift run once through the marks, a fade (§18), a handling word, or a numeric size. A layer C9 fills is written with the flat surface and without the fineness and underlayer words (an underpainted layer already has its fill, so it keeps its surface and words; DDL 24). C7's lower colors are printed before the layer, as copies at numeric places, so that they are drawn under it. A copy is shifted right and down from the mark's place, whether that is a range, a line, a row or a point written in numbers; a side where the widest shift would leave the paper is shifted inward. The numbers the laws stage wrote stay. An answer that changes the ground prints the background sentence with the new ground (added where the plan had none). The printed document is compiled as the run compiles it; a document that does not compile to the colors and the ground chosen, or has more diagnostics or omissions than the document the laws left, is not used. The record of the laws layers (§12.6.3) follows the sentences the colors printed again.
- When the colors are unavailable: when the request cannot be built (no description, a Score that does not read as one layer per sentence, no law that can be the main one), when the budget is used up, when refused answers exhaust the retries, or when the printed document fails the confirmation, the document the laws left is committed as it is (event `colors_fallback`; its `failure` is `nothing_to_choose`, `prompt`, `context`, `compile` or the kind of the sending failure, and when the retries ran out it carries the refusal code in `detail`). `nothing_to_choose` is when no law can be the main one (the description states every layer's color, for one; from 2026-12-07, before which it was `prompt`). `prompt` is when the request cannot be built otherwise, and the event carries the kind in `cause` (the variant name of the request's failure, such as `empty_field`, `limit_exceeded` or `serialization`; `no_description` when there is no description; `context` when the Score does not read as layers; from 2026-12-07). From 2026-12-30, a `compile` failure carries `not_compiled` in `detail` if compilation fails or yields no Score, `colors_differ` if the colors, fade or ground differ, or `more_shortfalls` if the total number of diagnostics and omissions increases. The recorded reason prefers `detail`. Older records still read as `compile`.
- Setting: `PipelineConfig.colors` (`ColorsConfig`, whose optional `render_seed` is the seed the host draws the work with, so that the estimate lays a scatter's marks where the picture does). Without it there is no color stage. The host's resolved `palette` may carry `paints`, the color catalog's names of the nine observed paints in their order, which only the color stage reads. The Server's default configuration has `colors`, to which it adds the run's render seed and the paints' names in the work's language. In developer mode, a request with `developer_colors_stage` adds `colors` the same way to a run whose configuration has none (such as a child of a work saved before the default). The Server sends the color stage with the model and limits of filling the plan and records its time and observations as `colors` (counted in `elapsed_total_ms`, not in `elapsed_stage1_ms`).
- The `colors_chosen` event carries the laws chosen (in the list's order), the main law, the main layer (empty, `null`, from 2026-10-21), the ground chosen (from 2026-10-21; `null` when the ground stays) and the notes on applying them (a code, a layer and a color).

### 12.6.6 A Work Written From an Image (the Image Tab, 2026-10-24)

Image and Vision camera routes keep the color catalog, writing and review calls and write numeric positions without phrases. The auxiliary Android on-device route produces a description and follows drawing from a work plan.

A run may start from an image instead of a description (`AuthoringInput::Image`; the author's request of 2026-10-24 for "a function that generates DDL directly from an image file", an image tab to the right of the description tab). A Vision model sees the image and writes visible DDL directly in the grammar the compiler reads. The run passes no sketch, work plan, composition, laws or colors, and has no description. It is offered only when the host's configuration carries `image` (`ImageConfig`, field `review`). Writing and reviewing take the budget `image_retry` (the budget of filling the plan, `stage1_retry`, when absent); choosing the catalog from the image takes the catalog budget.

- The image never enters the core. The host shrinks it (the core's policy `inku.image-input-policy.v1`: the long side at most 1568 pixels, JPEG quality 90, at most 4 MiB, JPEG or PNG) and gives its reference (media type, sent size, SHA-256 and length) with the original's pixel size (`ImageInput`). A request names the images it sends, in order, in `images`; a request without images does not write the field, so its bytes and digest are unchanged. The prompt digest covers the images' references.
- Sending: `pipeline_request` and `chatgpt_request` take as many `data:` URLs in `images` as the prompt names and refuse any whose type, length or SHA-256 differs from the prompt's (`images do not match the prompt`). The images go in each dialect's Vision parts: Anthropic `image` blocks before the text, OpenAI Responses and Sign in with ChatGPT `input_image` after it, OpenAI-compatible chat `image_url`, Gemini `inlineData` (also counted by countTokens).
- Paper: the DDL's first sentence declares the image's ratio (DDL 26): the original's pixel size in lowest terms, or the sent size's when a term exceeds 10,000. A declaration the model wrote is replaced. The run fits the DDL into its paper (`canvas_fit: contain`, set again after a catalog chosen from the image). A host offering "use the image's ratio" takes the registered paper nearest the ratio from the core (`inku.image-canvas.v1`: the least difference of the ratios' logarithms, the first registered on a tie).
- Steps: (1) With `auto_catalog`, `select_image_catalog` (result `image_catalog_selected`, prompt `inku.image-catalog-selection-prompt.v1`) chooses a catalog from the candidates' actual nine colours; failing that, the default (`catalog_fallback`; the saved context's `catalog_mode` becomes `auto_fallback_default`, the strip says "(auto failed, default)" and the work information "inku Default — automatic selection from the image failed, so the default was used"). (2) `write_image_ddl` (result `image_ddl_written`, prompt `inku.image-ddl-prompt.v1`) gives the model the image, the DDL guide, the paper's short-side units, the work's limits and the catalog's colours; it answers `{"ddl": ...}`. The core compiles it as the run does and names each line not drawn as written (an unread clause, a shape off the paper, a sentence over the resources, and the like). When there are any, it asks once more within the budget with the rejected DDL and each line's reason and hint (`compiler_feedback`; `asked_again` in `provider_attempt`); the answer to that request is not asked about again. The image tab's items hold the line, reason and hint only, without the unread words (the description route names them; §12.6.7). A sentence without a shape is named and left out by the compile itself (DDL engine 71, §12.7). A sentence that alone still stops the whole work, an incompleteness the compiler cannot name, is named by compiling each line alone, and is left out when asking again does not mend it (`dropped` in the record). (3) With `review`, the host draws the written DDL (effect `draw_image_review`, with the document, the paper and the drawing's size, long side 1024 pixels; the SVG comes from the core's `image_review_svg` given the options the host draws the work with, and the host makes it a PNG). It answers `image_review_drawn` with the PNG's reference, or `image_review_undrawn`, which commits the DDL as written. (4) `review_image_ddl` (result `image_ddl_reviewed`, prompt `inku.image-ddl-review-prompt.v1`) shows the image, the drawing and the DDL; the answer is compiled and asked about once, as the written one. A review with no drawable answer or no attempts left keeps the DDL shown beside the image (`image_review_fallback`).
- Choosing a retry (images and descriptions): Compare answers within writing or within review. If only the first draws, keep it before removing any lines and record `undrawable` in `stops`. If both draw, keep the first only if it has fewer problems and at least half as many instructions as the second. Record `more_problems` in that case. Ties favor the second. Problems include both undrawn sentences and missed composition targets.
  - During writing and review, including retries, the tool removes only the words 濃い or `dense` that the compiler flagged as unsupported for the technical pen in an AI answer. It leaves sentences that cycle through tools or intensities intact and corrects those that cycle through colors or shapes alone. Human-written instructions still receive the warning.
  - The tool checks the edited text again. It accepts it if the remaining kinds of problems are unchanged, their counts do not increase and a drawable answer still draws. Any retry for other problems uses this edited text. A plugin word may take another form when the text changes, so this check allows the mark count to change. With composition enabled, the original and edited lines keep the same thing number.
- Tool words (2026-11-04, I-728): the writing and review requests carry the Saijiki's physical descriptions of the touches (`tool_marks`, as in the stages route), and rule 11 asks for one touches word in every sentence that uses a forms word (pen is written for a sentence drawn with the pen, too).
- Word meanings and fineness (author's choice, 2026-11-18): the tail shared by the writing and review requests adds `# saijiki_word_meanings`, the Saijiki's explanations of surface, handling, fineness and movement words, without sentences referring to diagrams on screen. Writing rule 11 shows that a closed texture may combine a fineness size, packing and underpainting, with fine-grained packed stipple and coarse-grained sparse brushmarks as examples. It also states that fineness changes the width and spacing of sweep and brushmarks bands. A sentence several words of one category share word for word is written once, on a line naming those words, unless that line would be longer; the asset is unchanged (2026-12-09, BIII ②-1).
- Commit: the DDL the run is left with is committed as a DDL edit (reason `image_ddl`), so the variation is DDL-authoritative from its first commit; there is no description to draw again from. Lines left unread are not completed after the commit: a completion that does not see the image would guess (the author can complete them from the instruction editor). A run whose model answered nothing readable fails (`image_ddl_failed`), and a run whose DDL still draws nothing after asking again and leaving out such sentences stops (`image_ddl_undrawable`) rather than save an empty work.
- Record: the snapshot's `image_ddl` (the image's reference and original size, the declared ratio, the nearest paper, each answer's stage, prompt ID and digest, whether it answered a request asked again, its counts of lines not drawn and instructions drawn, the DDL shown beside the image, the drawing's reference, the lines left out and `stops`, requests whose answers went unused) is saved by the host with the work. It holds no image and no SVG.
- Server and Web: the tab beside Description offers a source note, file, thumbnail, Vision model, color catalog, canvas, Paint button and the existing instruction editor. Drawing, Steps and Lift the stroke limit are not shown (Lift the stroke limit is off). Pillow reads JPEG, PNG, GIF and TIFF, applies EXIF orientation, takes the first GIF frame and converts to RGB. Source files are limited to 32 MiB. JPEG size and quality follow the core's policy; a JPEG exceeding its byte limit is refused. Server also supplies TIFF thumbnails. Since 2026-11-04, image instructions use an explicit `ja` or `en` request, or the UI language for `auto` or omission, falling back to Japanese if the UI language is unsupported. The source note is not a language hint. Earlier image works used Japanese. The Web defaults the canvas to "Use image aspect ratio". Opening a work written from an image switches the input tab to Image and shows its source note and instructions (the image is not held, so painting anew asks for the file again). While a run waits it names each step ("Choosing colors from the image…", "Writing instructions from the image…", "Revising the instructions…" for an answer asked again, "Comparing the image with the drawing…"), and it states the reasons `image_missing`, `image_invalid`, `image_too_large`, `image_model_not_vision`, `image_ddl_failed` and `image_ddl_undrawable` in Japanese and English. Choosing an image fills the source note with the file name and the Exif shooting facts (time taken, camera, lens, f-number, shutter speed, ISO, focal length), read in the browser from JPEG APP1, PNG `eXIf` or TIFF; the GPS directory is never read, so the location never enters the note. A note the author typed is kept; a filled one is replaced by the next image. The browser-only `Image` settings tab turns the file name and the Exif on or off (both on by default, kept in localStorage, not written back as the account's settings tab).
- After painting, the Image tab shows a collapsed "Instructions before review" section only when the work records `image_ddl.before_review`. "Paint a child from these instructions" sends that text through the existing DDL edit path, retaining the current work as its parent. After `Start a new origin` it has no parent, and the button reads "Paint a new work from these instructions" (2026-12-24). Identical text still takes the DDL edit path; the original remains unchanged. An unfinished current DDL uses the existing overwrite confirmation, which is ignored if the selected work or draft changes. Works without the record show no section.
- A folder of pictures (Web, requested by the author on 2026-10-25): a switch in the Batch tab chooses `Descriptions` (unchanged) or `Pictures`. On the picture side a folder is picked in the browser's dialog (`<input webkitdirectory>`; a browser cannot read a typed path, and `showDirectoryPicker` is unavailable in non-HTTPS environments; the author's choice). Its JPEG, PNG, GIF and TIFF files, leaving out names starting with `.`, are painted one by one in natural order of their paths inside the folder. Each goes the Image tab's way (`POST /api/pipeline/images`, `kind=image`, the Vision model, color catalog and canvas, `instruction_lang: auto`, the UI language, and the source note the Image tab writes for that picture) and is saved. A failed picture is recorded and the run goes on; a cut connection or a 502–504 stops it. Progress is kept per user and folder name in the browser's localStorage, keyed per picture by path inside the folder, size and modification time, for the ten most recent folders; choosing the same folder again offers `Continue` from the unpainted pictures, failures included. `Paint from the start` drops that folder's progress. The Server is unchanged.
- Picture upload warning (requested by the author on 2026-10-25): before the Image tab's `Paint` and before the picture side of the Batch tab starts, the Web shows, once after each sign-in, a confirmation dialog with the author's warning (the picture data is uploaded to the AI and handled under the terms of the chosen model and its provider; do not upload sensitive data). `Understood, paint` paints and leaves a per-account mark in this browser, which a sign-in (`completeAuthentication('login')`) clears. `Cancel` does not paint. An administrator switches it for everyone in `Other (server)` (`PUT /api/settings/image-upload-notice`, app setting `image_upload_notice_settings`, on by default); every page reads it as `image_upload_notice` from `/api/client-config`, and a failed read errs toward warning.
- The authenticated `POST /api/pipeline/images` takes a binary body and returns an owner-scoped temporary `image_id`, thumbnail, dimensions and nearest paper. Start through `POST /api/pipeline/variations` with `kind: image`, `image_id`, `text` (the source note) and `canvas_format_id: image` (or a registered paper). Pending uploads expire after 15 minutes and a successful start consumes the ID. To paint the same image again, the Web sends the file it holds in browser memory once more (a page reload drops it, so the file is asked for again). Source and review pixels are released when the run ends. A replacement worker cancels a run whose images are missing with `image_missing`.
- Storage and sending: `image_provenance` holds the source note and `image_ddl` the core record; `input`, `source_text` and the drawable description remain empty. DDL and appearance descendants retain the note. Image runs check publication just like description runs. A non-admin requesting an unpublished model gets 403 `model_not_offered`. Administrators can try ordinary models before publication. Only a missing image model yields `image_model_not_vision`. Here, the three provider stages are timed and recorded as `image`. Writing and reviewing default to 16384 output tokens (raised from 8192 on 2026-11-27), configurable through `INKU_IMAGE_DDL_MAX_TOKENS` or the host manifest's `provider.image_max_tokens`; the same limit covers all six stages: `write_image_ddl`, `review_image_ddl`, `read_description`, `compose_description`, `write_description_ddl`, and `review_description_ddl`. The shared core names each effect's answer class and default budget (`provider_wire` `answer_budget`), which every host reads. An answer cut at the output limit (2026-11-27): the host relays the core's reading of it (`read` on `provider_failed`, with the failure `malformed_payload`); the core names the failure `output_limit_reached` and marks the retry, and every later request of that stage's budget (asking again with the compiler's problems included), with `thinking: "reduced"`, outside the payload, so the action keeps its identity. The host relays the mark to `pipeline_request`, which adds `output_config.effort: "low"` for the Claude 5 models (Mythos Preview excepted) and changes no other body. The stage's last timeout after a cut also carries `output_limit_reached`; a timeout between them does not. Developer request and response captures keep SHA-256 and byte counts, without bodies.

For Gemini `compose_description`, the function schema omits only the large bounds: a collection whose `maxItems` is above 8 loses `minItems` and `maxItems`, and a number whose `maximum - minimum` is above 8 loses `minimum` and `maximum`. Small bounds and a bound that stands alone are kept. The core checks the answer against the original schema and composition rules, including counts and bounds. Other providers and other Gemini stages are unchanged. A host may include `http_status` and a credential-sanitized `http_message` on `provider_failed`; fallback run facts retain the supplied status and at most the first 1,000 characters of the message. Omitting the fields keeps the existing behavior.
- Versions: the protocol (1.0.0), the binding version and the core API version are unchanged. The Server's Python binding adds `pipeline_image_input_policy`, `pipeline_image_canvas` and `pipeline_image_review_svg` (the UniFFI and JNI calls are unchanged).

### 12.6.7 A Work Read and Drawn From Its Description (Writing DDL Directly, 2026-10-25)

In words and From image share “How words are drawn” in writing, review and retry requests. It distinguishes a free line with joints from an undulating line, gives thick and very thick widths for each tool in short-side units, describes the cells, scan lines and tint of digital fills, and explains position anchors and the fades available for rows and scatters. For a regular triangle inscribed in a circle of diameter D, use a side length of about 0.866D and place the bounding box center 0.125D divided by the canvas height above the circle center. Measure the height in short-side units.

The size rules specify a side length for a regular triangle. The hint for incompatible dimensions distinguishes regular triangles, regular squares and polygons with five to eight sides. Only when plugin words are offered does the request tell the writer to avoid full-canvas scene words for a view confined to a vessel, glass ball, window or frame, and to skip names used only to locate something else.

For a graph or geometric diagram whose intersections, endpoints, spacing or color distinctions matter, the writing request recommends the technical pen. It honors an explicitly requested medium or treatment and chooses a fitting tool when a formula is a motif or metaphor. The image route applies the same guidance when the image is such a diagram.

New In words runs record `description_ddl.placement` as `words` (Words and coordinates) or `numbers` (Coordinates only), with or without composition. Position notation is selectable only in Drawing defaults, separately for Describe and description batches. Missing settings default to `words` even for existing users. A child drawn from the input panel uses the current tab. A batch keeps its starting choice. Work information and lineage conditions show only recorded `draw_options.placement` values. Migrated phrases and coordinates do not establish the choice. API and CLI runs default to `words` independently of account settings. The CLI accepts `--placement words` and `--placement numbers`. Reading, optional composition and laws, writing, optional review and coloring keep their call counts. Drawing from a work plan adds no calls either. In `words`, writing supplies words and ASCII numbers together for positions and visual review may revise both. The same rule covers full `ddl`, `sentences` and corrective `edits`. No additional call places, checks agreement or rewrites words.

The single composition and laws response selects a proposition, pattern, objects and roles, law symbols and permitted choices, and quotations, without coordinates or dimensions. Core uses closed choices and numbers without interpreting phrase words as laws or positions and excludes partially readable objects from whole-object fitting. Distinguish guarantees, measurements, estimates and unavailable measures. A range alone cannot establish zero spacing error. For phrases and sentences with fractions or full-width numbers, laws change only moved components. In other sentences they reprint all position numbers as before. Card and color printing preserve phrases, with coloring preserving every phrase byte.

Handle malformed phrases as ordinary compilation failures and retry empty parentheses within the same budget. Stop if removing problem lines and falling back to earlier drawable candidates leave no drawable sentence. Draw remaining empty phrases at defaults. Failed review keeps writing and accepted fits. Track moves, splits and deletions to credit the last numeric writer. Record `by: law` at fitting time and switch to `review` only for numbers changed from the review input. A subsequent fit restores `law`.

The Server accepts `composition_form` and `composition_main_law` (the main law: one of the 18 law codes other than B21, 2026-11-13) only for In words with composition enabled, and does not inherit them into a child. They reach the core's input field `composition` as `form` and `main_law`. A composition request with a fixed main law adds `composition_main_law` to the message, narrows the answer schema's `main_law` to that one value, and replaces rule 3 (the main law) and rule 9 (what the reason says); without it the request is unchanged. An answer with another main law is asked for once more, then the work is drawn without its composition. The record keeps `requested_main_law`. A main-law option is saved as `composition_form_change` with the metadata `{"main_law_from", "main_law_to", "form"}` (a form-only option keeps `{"form_from", "form_to"}`). `composition_thesis` (the composition's thesis: 1 to 400 characters once trimmed, 2026-11-14) is accepted on the same terms, is not inherited, and is not taken with a form or a main law (one refinement changes one thing). It reaches the core's `composition` as `thesis`. A composition request with a fixed thesis adds `composition_thesis` to the message and replaces rule 1 (the thesis) and rule 9 (what the reason says). The schema is unchanged: an answer whose `thesis` differs is not asked again but has the fixed sentence put in its place, and the record keeps the composer's sentence as `answered_thesis`. The record keeps `requested_thesis`. The writing request's system (and so the review's, which carries it) gains, after its "Composition and laws" section, "The thesis in composition was fixed by the author. Even if it says not to draw a thing, draw every thing in things." A run that fixes no thesis sends the request it sent before. `composition_thesis_source` is `author` (the author wrote it) or `proposed` (the AI proposed it); `proposed` needs `composition_thesis_prompt_digest` (the digest of the request that proposed it). A thesis option is saved as `composition_form_change` with the metadata `{"thesis_from", "thesis_to", "thesis_source"}` (and `thesis_prompt_digest` when proposed). `POST /api/composition/theses` (a work id and a model) sends the request the shared core builds from the description, its reading and the work's thesis (`composition_theses_json`, prompt ID `inku.description-theses-prompt.v1`) to that model under the work's connection, and returns four theses, different from each other and from the work's, with the request's digest. An answer the core refuses is asked once more with its problems. Nothing is drawn or saved. A work whose description is fixed returns 409. An owner can save a selected completed execution with its reading and composition record. Repeated saves return the same work without counting the generation twice.

Where the composition rules live (2026-11-15): the shared core holds the choice of record for the thing boxes and the `fitted` places of a work fitted onto a paper, the inherited-composition walk (the edge kinds it follows and the places of children that moved a thing), the grouping by description (works drawn from an image left out, group order, `anchor_id`, `min_items`), the derivation metadata saved for a place or a composition option and its refusals, and the single retry and the request digest of the thesis proposals. Its entries are `chunk_moves` action `work_boxes`, `composition_rules` (actions `walk` and `metadata`, schema `inku.composition-rules.v1`), `description_groups` (action `group`, schema `inku.description-groups.v1`), `composition_theses` actions `retry` and `digest`, and `composition_names` for the name table, callable from UniFFI and Python (under the `pipeline_` names). Reading storage, choosing the visible works, paging and sending stay with the host. The shared data `server/tests/data/composition-rules-server-cases.json` fixes by example that the core answers as the Server does today.

`chunk_moves` action `grab_map` (2026-12-24, still schema `inku.chunk-moves.v1`) answers which thing of a drawn work is at `point` and what moves when it is held. A thing is a chunk, or one sentence in a work without chunks, and it is hit by the shapes of its marks, worked out without painting (a filled or textured shape anywhere inside, an empty one on its line): the smallest of the things touched directly that cover at most half the paper, else the nearest one within `reach` (a share of the short edge), else a larger one touched directly. When the marks cannot be read, the sentences' boxes are used. `alone` is the thing itself and `together` adds what moves with it (sentences of at most 0.25 of the paper with at least 0.6 of their box inside the held one, and smaller than it, or up to 1.3 times it when their centers are near; a thing over half the paper takes nothing along); each has its lines (from 0, not counting title and blank lines), its instruction numbers in the saved Score, its box, and how far it can go on each axis. Sentences tied by a mirror, a relation or a group are not separated. A thing that cannot be held has a `reason` (`background`, `scene_word`, `too_large`, `no_numeric_place`, `not_drawn`), and a fitted work is refused as `fitted`.

Action `shift` moves the sentences in `lines` by `to` (`{"dx","dy"}`, or `at`, a place name of `place`, to which the center of the box of the lines in `about` is taken). It answers the rewritten `ddl`, the child's saved Score `score`, the chunks moved and the amount as `move`, and `clamped`, whether the paper's edge stopped it. The child's Score is not compiled again: the amount is added to the places of the held instructions in the parent's saved Score (`from`, `to`, `center`, `position`, `at.region`, the `arrangement` center, the anchor's point or region, and a polyline's points), and to those of the `placement_groups`, `fill_groups` and `anchors` that only held instructions use. Other instructions stay as the parent's. A free line bends around what is near it, so its curve can change when something moves even though its instruction does not. A sentence with no numeric place moves only when it is tied to one that has one. Refusals are `no_numeric_place`, `unknown_place`, `unchanged`, `undrawable` and `fitted`. An inherited composition range is not used for a thing that a version in between moved by hand (`moves`).

A child whose things were moved by hand has a `layout_change` edge with the metadata `{"moves": [{"titles", "things", "dx", "dy"}]}` (the work pages of the iPhone and Android, 2026-12-24). It lists the `move` of each `shift` answer in the order they were made, and every move before the save goes into one child. `titles` and `things` are the titles and thing numbers of the chunks whose sentences all moved, and are empty in a work without chunks; `dx` and `dy` are shares of the paper's width and height; `place` is not written. The child is `ddl_authoritative`, so its description is held, and it has no composition record. A child of a work drawn from an image stays an image work.

The Server's routes are `POST /api/history/{item_id}/grab` and `POST /api/history/{item_id}/grab/save` (2026-12-25). The Server keeps no draft. The caller sends the list of `moves` each time (each has `lines` with `dx` and `dy`; in `/grab` the last one alone may have `at` and `about` instead; up to 32), and the Server makes them again in order from the saved work; it takes no Score or SVG. `/grab` answers the corrected `moves`, the `units`, `picked` (the thing at `point`) and the picture `draw` asks for (`"whole"` for one `svg`, `{"layers": [instruction numbers]}` for `below`, `held` and `above` in `layers`), and saves nothing. `/grab/save` needs an `Idempotency-Key`, draws the same picture as `/grab`'s whole one, and writes the row, the lineage, the authority and the saved conditions in one transaction. The child is held by its instructions and does not take the parent's composition record (a work written from an image and one already held keep the parent's origin of authority). A child of a parent without saved conditions (such as one whose colors or support were changed) has only its row and an edge with `moves` and the parent's laws records. No model is asked and the drawing is not counted. Only one's own works can be moved: someone else's answers 404, also to an administrator. A refusal is 422 `grab_refused`: `reason` has the core's reason or `trashed`, `no_ddl`, `no_seed`, `old_score` (a Score before 0.10), `invalid_request`, `invalid_layers`, `linked_history_context_unavailable`, `unknown_color_catalog`, `saved_trashed` (the work the same `Idempotency-Key` saved is in the trash) and the like, and `move` says which move it was. When the parent is permanently deleted during `/grab/save`, the answer is 404 and nothing is written. A fault of the Server while drawing is 500, not a refusal of the work.

How a work whose things were moved is shown (the Web, 2026-12-25). "Derived by" in the lineage details and the provenance names the thing and its direction from the entries of the edge's `moves` that have `dx` and `dy`, as in “Placement (camellia: to the right)”. The moves of one thing are added up, and a thing back where it was is left out. Two or more read “camellia and 2 more”, and a thing without a name gives its direction alone. Things of the same title with different numbers count as different things. A long title is cut at 16 characters, with the whole in the row's title. The direction is that of the larger share of the paper; when the smaller is at least half of it, both are said, as in “to the upper right”. The reason a description is held is said only when it is certain. A work painted from a picture, and one without a description (painted from instructions), say so from their own record. For the rest the lineage is followed from child to parent, up to an edge of a kind that reads the description again: an edge with `moves` says that things in the picture were moved; a `ddl_edit` edge, or a held work whose parent is not held, says that the instructions were edited; both say both. Where neither can be told (a work without a parent, or with an unreadable work or the edge of the lineage window above it), the words fit both. In “Composition and laws”, a thing listed in `things` on the edges up to the ancestor with the composition record is shown as “Moved by hand” and not where a law put it; a thing taken elsewhere later by “Change the placement” shows that place. After a permanent deletion, a work that is left keeps the `moves` on its own edge and is shown the same. Of the deleted work's own edge only the kind stays, so a child below it made by changing the color and the like says that the instructions were edited only when a `ddl_edit` edge is met, and otherwise shows the words that fit both.

The work's definitions and locks let the reader measure an object word's numeric position, range, and size like a square. A scene word with no numeric place is outside that measurement.

Composition, writing and review offer words as in §4.5. Review also selects words from the current DDL. Reading receives no offers. Writing and review explain how to count sentences only when a word’s line shows a sentence cost.

A description run may be drawn by "read and draw" instead of the stages (filling the plan through the colors): the field `route: read_and_draw` of `AuthoringInput::Description` and `generate_from_description`. The default is `stages`, whose bytes are unchanged. This is prototype B2 of evocation-20261025 made a product. A reader reads the description, down to what rises beyond its few words, from the eye of the speaker (the one who sees and speaks in it). A drawer writes what that eye sees as visible DDL directly, in the grammar the compiler reads, and corrects it once after seeing its drawing. The run passes no work plan, composition, laws or colors (a run by the composition and laws passes the color request before its commit when its host asks; see "The colors after the composition and laws" below). It is offered only when the host's configuration carries `description_ddl` (`DescriptionDdlConfig`, field `review`, which a host sets when the model that writes reads images; the field `colors` is below); otherwise it is refused (`invalid_policy`). The reading takes the sketch's budget (the catalog's when absent); writing and reviewing take `image_retry` (the budget of filling the plan, `stage1_retry`, when absent).

- The sketch field chooses the reading: `sketch: on` asks for a reading, and `off` writes from the description alone (the writing request then reads the rules that name the reading as reading the description). A `supplied` text is the author's reading, and no reading is asked for. It is read back by the head of each line ("読み:", "視点:", "核の像:", "- ", or in English "Reading:", "Viewpoint:", "Core images:"); a line it cannot read joins the reading's text. The words are the author's, so the anchor check below does not apply.
- Source labels: the host gives the contents of the source labels cut from the description (the text inside the brackets, the `comment` ranges of `description_label_spans`) in `source_labels`. Only the reading reads them, as `source_label` (several joined by line breaks); the writing and review requests do not. The stages route does not use them.
- Steps: (1) With `auto_catalog`, `select_description_catalog`, as in the stages route, first reads light and colors from the description with quotes and checks those quotes against the description, dropping unanchored colors and clearing unanchored axes. A second request under the same stage chooses from shuffled anonymous IDs and the candidates' nine resolved colors, without catalog names or descriptions. When the reading is empty and `catalog_seed` is supplied, a deterministic seed selects without the second request; without a seed, the second request is sent. Each request has its own retry budget, and exhaustion falls back to the default catalog (the saved context's `config.compiler.host.catalog_mode` becomes `auto_fallback_default`, and the strip says "(auto failed, default)" and the work information "inku Default — automatic selection from the description failed, so the default was used"; see the drawing options record). The snapshot records the kept reading, drop counts, display text, selection method and the candidate order and chosen position. The Server passes the run's render seed as the catalog seed, saves the reading record with the work, and returns it through the API. Web shows the selection method, reading and drop counts in work information. (2) The reading `read_description` (result `description_read`, prompt `inku.description-reading-prompt.v1`; the JSON Schema is not added to the system text but sent as structured output) answers `viewpoint` (`speaker`, `speaker_quote`, `eye`, `addressee_quote`, `speaker_seen_quote`), `core`, `items` (`kind` one of scene, context, association, correlative, absence, texture, with `quote` and `image`) and `reading`. The core checks its anchors: each item's `quote` and the viewpoint's three quotes are looked for as one run of the description or a label, with NFKC, without whitespace or "/", without quote marks at either end, and in lower case. An item not found is dropped (`dropped_items` in the record), and a quote not found is emptied (`dropped_quotes`). At most three core images and eight items are kept. An answer without a core image is asked for again within the budget as a `schema_violation`; when the budget is spent the run writes without a reading (`description_reading_fallback`). (3) The writing request `write_description_ddl` (result `description_ddl_written`, prompt `inku.description-ddl-prompt.v1`) gives the description, the reading, the paper's short-side units, the work's limits and the actual colours of the catalog's nine words. It answers `{"ddl": ..., "figures": [{"who", "what"}]}` (the human figures it drew; `who` one of speaker, speaker_part, addressee, third). The DDL's first sentence declares the paper's ratio (a declaration the model wrote is replaced; no fit is added). The check, the one request asked again and the salvage of stopping sentences are §12.6.6's, and the hints add how to write a count ("1個", not "1.0個"). A work's request asked again (with a composition, too) gives each item of reason `unresolved_clause` or `upstream_unknown` the words the compiler could not read on that line (`unread`: found by the walk of the hole completion, each word once, in source order), and the system's feedback section describes the field (the prompt optimisation S2: a Japanese work since 2026-12-08, an English work too since 2026-12-10). The line, reason and hint, and each answer's recorded count of lines to mend, are unchanged. A Japanese work without a composition is asked again after the writing (`write_description_ddl`) for the lines to change only (2026-12-08, the line keeping). `compiler_feedback` holds the rejected DDL not as the string `rejected_ddl` but as all its lines with numbers, `rejected_lines` (`[{"line_no", "text"}]`; the number is the count of line breaks before the line, and the ratio declaration (0) and blank lines are included, so the texts joined by line breaks in number order are the rejected DDL to the byte; the DDL is not sent twice), and each item of `problems` holds the numbers of its lines, `line_no` (the lines a compile position named; of several lines of the same words only those with the problem; none for an item about the whole work); an item with `line_no` has no `line` text (the line is the text of that number in `rejected_lines`; an item about the whole work keeps its empty `line`). The DDL with the named lines (the lines of the items with `line_no`) made empty is compiled once more, and only once, on the terms the rejected DDL was (the work's definitions, color catalog, resource limits and language); each problem it finds on a line not named is added after the named items, in the same form (`line_no`, `kind`, the hint, and `unread` when it has unread words) (2026-12-10, I-775: the problem of a sentence without a head was named only when nothing else was wrong, so bad lines behind the named ones went unnamed and stayed unmended; since DDL engine 89 the first compile names those sentences too, and no line is added twice). The lines are made empty so that every other line keeps its number. An item about the whole work, and a problem found only on a named line, are not added. When the added items would take `compiler_feedback` over its limit they are not added. A round's recorded `problems` count and the `problems` of `retry_scheduled` stay the first compile's. The answer is `{"edits": [{"line_no", "text"}], "delete": [numbers], "add": [lines], "figures": ...}`; the core applies it to the rejected DDL (edits replace, delete removes, add appends at the end) and checks the whole result. Lines not named stay as they were. The system text has the request's answer schema section replaced, matched to the byte, by this answer's (since 2026-12-09 the section holds no schema, so the two sections are the same text and the system text does not change), and the feedback section says to answer with the lines to change in place of the answer rules above; to mend or remove every problem line that has a `line_no`, never returning it with its own text, and not to list lines it does not change; to name other lines only when mending needs them (resource_limit and the like); and, when a work is over its limits of marks or sentences, to fold repeated or similar lines by deleting them and adding lines that gather them, so that the work has fewer lines. When that section is not found, the request asks for the whole DDL (a run made and saved before 2026-12-09 holds the old section, so after the deployment it asks once for the whole DDL). An answer of the whole DDL is read too. An answer naming a line that has no number, the declaration, a blank line, one number twice, a blank text, nothing at all, or holding both forms is refused, and the same request is sent again within the budget. The review's request asked again (`review_description_ddl`), a work with a composition, an English work and every first request keep the whole DDL (asked for the lines to change, production gemma's review returned its problem lines unchanged). The prompt IDs do not change. The shared core's `provider_wire` cuts the system prompt of the writing and review requests (the image tab's too) at the end of the line after its first `\n# response_schema\n`; to Anthropic the front goes as a first text block marked with `cache_control` (five minutes), and the rest (the review section, the section of a request asked again, the plugin rule), when there is any, as a second block without the mark (2026-12-08, prompt optimisation BI; the two blocks joined are the system prompt, character for character; before, it went unmarked as one string). The review and the requests asked again read the front the work's earlier request wrote. A system prompt without `# response_schema` is sent as one string, as before. The answer schema section at the end of the writing and review requests' system prompt (`inku.description-ddl-prompt.v1`, `inku.description-ddl-review-prompt.v1`, `inku.image-ddl-prompt.v1`, `inku.image-ddl-review-prompt.v1`) holds no JSON of the response schema (2026-12-09, prompt optimisation BIII): it is a sentence saying to return exactly one JSON object matching the response schema attached to the request, to preserve each value's type and to add no Markdown fences or explanations, the head `# response_schema`, and one fixed line saying the schema itself is given separately as the definition of the request's answer. Every transport sends the response schema outside the system prompt (a tool's parameters, `response_format`, Gemini's `parametersJsonSchema`), unchanged to the byte. Before, the line after the head was the response schema's JSON on one line. The front is cut at the same place, and a Japanese plain request asked again holds the writing request's system prompt whole at its start (the tool's schema differs, so the two share no cache). The sketch, typed Stage 1 and the image catalog choice keep the schema's JSON in their section. The prompt IDs do not change. (4) With `review`, the drawing is made through §12.6.6's `draw_image_review`, `image_review_drawn`, `image_review_undrawn` and `image_review_svg`. (5) The review `review_description_ddl` (result `description_ddl_reviewed`, prompt `inku.description-ddl-review-prompt.v1`) shows the one drawing and the DDL, and has the model correct it so the core images rise as what the speaker's eye sees and the speaker's figure is not in the picture.
- Texts: prototype B2's (the reading, the writing request's head and answer section, the review, the feedback) with the rule on numbers of 2026-10-25's step 0b (positions, ranges, two points, sizes and rotations as decimals; counts as whole numbers). Without a reading, the writing, review and feedback texts read the description where they named the reading. The writing request's latter part (the numeric examples and the DDL guide) is shared with §12.6.6. Its standalone shape grammar is, since 2026-12-09 (BIII ②-1), a shorter wording for the writing requests; hole completion keeps reading the earlier one. The three stages are sent with the sampling of filling the plan, as the prototype sent them under `generate_normalized_ddl` (as the composition, laws and colors are).
- Position writing and the texts (2026-12-19): for a run whose position writing is words and numbers (`placement: words`), the writing, review and feedback requests carry rules 13 (position) and 17 (rotation) of the writing request in words-and-numbers form, in place of the numbers-only rules. Before, a section saying "this one first" was added after the numbers-only rules, so one request held two rules for a position. The replacing rules say that a position is written with words and ASCII decimals together; that the words are 1 to 200 characters on one line and that empty parentheses are not returned; that card motifs carry words and numbers too; that a path of 3 to 16 points is allowed only for a standalone row; that a tilt is read from the description, a round point is not rotated, and a line or free line gives both its ends; and that edited lines follow the same rules and keep the phrases that do not change. The requests of a numbers run (`numbers`, or an API that gives no position writing) are unchanged, and so are their digests; so are the requests that carry no position writing (the composition, the reading, the colors). The texts are named sections in the core's `description_ddl.rs`; the machine holds no text.
- When a prompt id is raised (2026-12-19, the author's ruling): a request's `prompt_id` is raised only when the shape of its answer (the schema) changes or when an earlier edition's answer is read differently. A change of text alone does not raise it; the `prompt_digest` of the request actually sent tells the two apart (a host's record keeps the digest; §2.1). The writing and review requests, which have two texts by position writing, keep `inku.description-ddl-prompt.v1` and `inku.description-ddl-review-prompt.v1` for both, with different digests. The paths that take an earlier edition's answer (the completion's `PREVIOUS_HOLE_COMPLETION_PROMPT_IDS`, the plan filling's `TYPED_STAGE1_WITHOUT_PLACE_REPAIR_PROMPT_IDS`, the composition reading's `COMPOSITION_READING_WITH_STATED_PLACES_PROMPT_IDS`, and the laws' and colors' `PREVIOUS_*_PROMPT_IDS`) stay only for a run saved mid-way that waits for an earlier edition's answer.
- Intent beneath the words (2026-11-02; trial E′ made the product): The reading's correlative items name visible things and their states that carry the description's feelings, relationships, and underlying intent, such as contrasts, words with two meanings, overlapping times, or absence. Absence items name things unwritten or called up by negation or absence, as a trace they left or a faint image (a faint see-through outline). Neither is written as empty space or a place with nothing, and the viewpoint does not show feeling through emptiness. With a reading, the composition brings out its core images and the underlying intent named in its note (rule 7), and includes the things its correlative and absence items name (rule 11). With or without a reading, the drawer does not show feelings by an undrawn surface or a stretch of bare paper (rule 3); it puts underlying intent into the picture through the choice and pairing of things, overlays with one faint and see-through, and color and light and dark (rule 6). Absence items, or unwritten and absent things without a reading, are neither left empty nor filled with a surface: they are drawn as traces or faint images. Places without things use a background color suited to the time, light, and place of the description and reading, or the description alone without a reading, and are not covered with rectangles (rule 9). Prompt IDs remain unchanged.
- Tool words (2026-11-04, I-728): the writing and review requests carry the Saijiki's physical descriptions of the touches (`tool_marks`, as in the stages route), and rule 22 asks for one touches word in every sentence that uses a forms word (pen is written for a sentence drawn with the pen, too).
- Words about how a thing is painted (2027-01-02): brushwork, medium, brush marks and the unevenness of a surface are not counted as things in the composition stage; they go into the description of the thing they belong to (short strokes that themselves make the picture are a thing). Brush marks left in the ground are not a thing either. The reading writes such words as how a face looks. Rule 22 of the writing and review requests asks to show them with brushmarks and the tool in that face's own sentence without adding lines for streaks, to write overlapping short brush strokes as very thick short lines, and to draw a line along the edge of a painted face only when the description speaks of an outline. The same rule also leaves underpainting out of those brushmarks, since it keeps the face from showing its named color.
- Word meanings and fineness (author's choice, 2026-11-18): the tail shared by the writing and review requests adds `# saijiki_word_meanings`, the Saijiki's explanations of surface, handling, fineness and movement words, without sentences referring to diagrams on screen. Writing rule 22 shows that a closed texture may combine a fineness size, packing and underpainting, with fine-grained packed stipple and coarse-grained sparse brushmarks as examples, with or without a reading. It also states that fineness changes the width and spacing of sweep and brushmarks bands. A sentence several words of one category share word for word is written once, on a line naming those words, unless that line would be longer; the asset is unchanged (2026-12-09, BIII ②-1).
- Commit: the DDL the run is left with is committed with reason `description_ddl`. Authority stays the description's, as for the result of filling the plan (`propose_stage1_result_commit`), so the same work can be drawn again from its description or an edited reading; editing the DDL locks the description, as for any described work. Lines left unread are not completed after the commit (as in §12.6.6). A run whose model answered nothing readable fails (`description_ddl_failed`), and a run whose DDL draws nothing stops (`description_ddl_undrawable`). Its events are `description_reading_ready`, `description_ddl_fallback`, `description_review_fallback` and `description_review_skipped`.
- Record: the snapshot's `description_ddl` (the description with its labels cut, the labels, `reading_state` (`off`, `pending`, `read`, `supplied`, `fallback`), the reading (`core`, `items`, `note`, `viewpoint`), the reading's text `reading_text` that the author reads, what the anchor check dropped, each answer's record (§12.6.6's, with `figures`), the DDL before the review, the drawing's reference, the lines left out and `stops`, the requests the run went on without) is saved by the host with the work. It holds no image and no SVG. `stops` (2026-12-26, I-797) keeps each writing or review request whose answer went unused while the run went on with the DDL it had: its stage, whether it was asked again, and the reason (the provider failure's name, `more_problems` for a worse retry, `undrawable` for an answer that draws nothing, or `undrawn` or `prompt` for a review that could not be asked for). A work pack leaves it out, because an older app that does not know the field would refuse the work's whole refinement context. Turning review off adds no review entry. Web's work information reads from it why a review is missing. Drawing again in the same execution drops the record of the run before.
- Versions: the protocol (1.0.0), the binding version and the core API version are unchanged. The Server's Python binding gets no new entry point (the UniFFI and JNI calls are unchanged). Both Android and macOS now implement route selection, display, and storage for read-and-draw.
- Server (2026-10-26): the run option `route` (`stages` or `read_and_draw`; `POST /api/pipeline/variations`, the description forks, `/api/paint` and `inku-cli --route`). Left out, it takes the parent work's way from its `host_options` (a new work takes `stages`), so a child drawn from a parent is drawn as its parent was. A `read_and_draw` description run adds `description_ddl: {"review": true}` and passes `route` and `source_labels` in `authoring` and `generate_from_description`. Its three requests get the shared 16384-token answer limit (raised from 8192 on 2026-11-27, §12.6.6), and are recorded under the stage `read_and_draw`, apart from filling the plan and the image tab. Only `review_description_ddl` attaches the drawing; it is sent with the Vision purpose and its observation keeps only the body's digest. The prompt tab's stages are `reading` (which keeps the message it sent), `description_ddl` and `description_review`. The record `description_ddl` is shown in the variation view (beside the field `route`) and in the saved work (kept in the work's saved context). A work whose reading is `read` or `supplied` saves `reading_text` as its sketch text (`sketch_state: supplemented`), and Web shows that reading without editing it.
- Web (2026-10-26; the display changed 2026-10-27): `Conditions for the next work` in the Describe and Batch tabs holds `Drawing` (`In words` for `read_and_draw`, `With a plan` for `stages`; the author renamed them from 2026-10-26's `Current stages` and `Read and draw`. From 2026-10-27 the Web starts on `In words`, placed first, with the sketch lit; the Server's and CLI's request default remains `stages`; a work without a recorded route uses the tab default), `Steps` (the chips `Sketch from life` and `Composition, laws, colors`, named the same on both drawings; the colors come with the composition and laws, and no switch leaves them out alone; With a plan always passes all three, so that chip stays lit with a lock) and `Flow` (the steps the current choices pass, in their order, on one line). The current choice is not saved; opening a work sets it to the recorded route, and each tab's default is stored in user settings. Choosing `In words` lights the sketch (With a plan keeps its default, off). The reading appears under `Sketch from life (reading)` in the description panel. Progress reads "Reading the description" → "Writing the instructions" ("Revising the instructions" when asked again) → "Correcting the instructions beside the drawing" → "Saving the work". Generation Info shows the way, the reading, the items dropped, each round and the DDL before the review, and the prompt tab shows the three stages.
- Composition and laws (2026-10-26; the prototype read-draw-laws-20261026 made the product's; the Server and Web in "The composition and laws in the Server and Web" below; Android offers it since 2026-10-27 through the drawing conditions (In words / With a plan, and the Composition, laws, colors switch); macOS offers it too): a read-and-draw run decides its composition and laws before it draws with the input field `composition` (`{"mode": "on"}`; the default `off` is not written, and the run is the current read and draw byte for byte). `on` with `route: stages` is `invalid_policy`. After the reading (on, off or the author's), the composition stage `compose_description` (result `description_composed`, prompt `inku.description-composition-prompt.v1`; no JSON Schema text in its system text; the laws stage's budget, `laws_retry` or else the catalog's; sent at the temperature of filling the plan, with Anthropic's cache mark) returns the composition's proposition, the form (seven; the screen shows the short names One corner, All over, Bands, Dividing line, Grid, Flock and stray and Unequal triangle, the names settled on the short ones on 2026-11-13, and the longer wording stays in each form's one-line description), the things (number, what it is, role, kind, and the words of the description or the reading that call it up), the main law, the laws' values (naming things by number) and the reason. The composition theory is shared with the composition reading (§12.6.2), and the 19 laws' names, families and examples with the laws stage (§12.6.4; the sources are not sent since 2026-12-09); the laws' and choices' sentences are written for things. The number of things is not limited (up to the DDL's 64 sentences). The core checks the answer (its schema, the things' numbers, the quoted words in the description or the reading, the main law among the laws, one placement law and one row law at most for a thing, no other placement, row or card law on a card's thing, C4's repeats of nine at most, B6's and B7's rules; C4, motif and variation, repeats the shape of one written sentence up to nine times, so the request asks not to choose it for a thing whose count the description writes as 10 or more, and an answer that only lowers the repeats of such a thing is refused too); one it refuses is asked for once more with the reasons, and without a usable answer the DDL is written as without a composition (`description_composition_fallback`). A used answer gives `description_composition_ready`. The tool resets C4 positions and sizes. The request limits motifs to single shapes and excludes nested things, individually specified positions or sizes, and shapes fitted to another thing’s corners, edges or interior. If the author fixes C4 as the main law and nothing fits, it asks for the closest match, still excluding counts of ten or more.
- Writing by the composition: the writing and review requests keep their prompt IDs, add rules 25 to 29 (build by the composition and laws, mark each sentence with its thing, keep the targets' numbers, write a card's thing in one sentence, keep a thing's details) and the message's `composition`, `laws_text` and `targets` (the numbers the core computes from the laws, in words), and answer `{"sentences": [{"thing", "text"}], "figures"}`. For C5, give the actual row ends or scatter range in one sentence. The core joins the sentences into the DDL. After each answer it measures every thing against its laws on the box its sentences' numbers take (a place within 0.02 of the short side and a ratio of size within 5% are right). A thing a little off is fitted by rewriting only its numbers, each at the place in the sentence the parser read it from (a move up to 0.15, a size up to 1.5 times; a bundle of lines stacked across a law's line is placed by its center). For B1–B4, a line thing continuing beyond both edges takes `span: edge`. A single straight line runs along the guide from 0 to 1 in its original direction. For overlaid or connected straight segments, the tool scales all coordinates along the guide together so the whole thing reaches both edges, then shifts the entire thing perpendicular to the guide to align its center. If the thing includes an arc, another shape or a row sentence, only its center moves. The fit is too far if the perpendicular move exceeds 0.15 of the short side or the stretch exceeds a factor of 1.5. Rows and other non-line things treat `edge` as `full`. Only for a line thing on a B5 diagonal, the target gives both corner coordinates for lines extending beyond both ends of the canvas. B5 still measures the center. For a single sentence placing one triangle, B8 uses whichever of the box center, centroid and circumcenter lies closest to the requested axes after rotation in physical paper units, preferring the box center in a tie. A thing of two parts that already stand symmetric about B8's axis (their distances from it and their places along it each less than 0.04 apart), or both on it (within 0.02), measures as right and is not moved (2026-12-26). Once every thing of a law is fitted, the contacts of the sentences' boxes are read (2026-12-26): a thing is put back as it was and recorded as `held` when sentences that met (within 0.01) came more than 0.015 apart, or sentences that stood apart or only touched came to overlap by more than 0.01. Things that moved together and kept their contact stay fitted. A sentence whose box covers a quarter of the canvas or more is not counted, except within the one thing B8 moves. For changes in contact, `held` appears only in the fit's record (`fit`). Older apps refuse a record with a state they do not know, so a work pack writes it as `off` with `held` as its `detail`. The DDL editor's refit to the law follows the same rule. A thing far off, a thing no sentence draws and a card's thing not written in one sentence are asked about once with the lines that did not draw (`composition_feedback`). A fitted DDL is used only when it compiles with no more problems. A card (C1 to C6) is built from the drawer's one sentence, read as a plan layer without its numbers, by the laws stage's builders (the dense scatter, the pattern's grid with ichimatsu and uroko on an odd number of columns, polyrhythm, motif and variations, jo-ha-kyu, shin-gyo-so), printed in numbers in place of the sentence; a failed card keeps its reason and, except for C2 as described below, its sentence. Review shows the drawer’s sentences. The core measures, fits and rebuilds after review. For failed cards (except `unchanged`), `unarranged` lists all affected thing numbers. The drawer writes the entire arrangement with the original `targets`. The core skips rebuilding and keeps the original reason. For a built C4, even when the author chose it as the main law, review asks the drawer to rewrite the whole arrangement under the same number in two or more sentences if it conflicts with the description's count, places, heights, or sizes. Otherwise the drawer keeps it to one sentence. Two or more sentences for a previously built C4 skip rebuilding and record `rewritten_in_review`. If the provider fails on a review retry, the core still measures and fits the first drawable review and builds its cards. If the first review drew nothing, it keeps the assembled drawing and records from writing.
- For C1, if nine or fewer marks have a combined area greater than half the square of the extent, the core reports `crowded_marks` before checking for `unchanged`. It counts circles for radii or diameters and ellipses for widths and heights, excluding lines and other shapes without area. Review asks the writer to place small rejected sets one by one. For ten or more marks, the suggested diameter (or mean of width and height) for distinct marks is 0.8 times the extent divided by the square root of the count.
- For C2, when the instruction limit alone is exceeded, the core also retries tiling in the usual steps up to 1.25 times the initial unit, still capped at 0.5. If it still exceeds the limit the reason is `too_many_instructions`. When the selected pass rejected a unit consisting of one sentence placing one shape, the core removes that sentence at final selection and records `unit_removed: true` on the card. This includes skipped reviews and fallback to the original after review failure. It keeps `unchanged` units, arrangements entrusted to the reviewer and the last drawing sentence.
- For B9, B10 and B12, the core preserves a row of at least four parts in axis order if the greatest distance of a center from the line through the two end centers exceeds 0.02 of the short side and every turn is at most 30 degrees. It leaves the row in place even on refit and skips retries for that deviation. The measure is `ok` within tolerance and otherwise `held` with `curved row` in `detail`.
- Titles (DDL 27, 2026-10-27): at the commit the core prints a title line (§12.4) before each thing's sentences. The name is the thing's words from the description (`quote`, else `what`) without the bracket characters 「」 and `"`; a name two things share is numbered from the second (「月」, 「月2」). A blank line and the title come where the thing changes, and a blank line and the empty title where sentences of no thing follow a thing. A DDL the titles would carry past the source limit is committed without them. The writing, the review, the measures and the colors go on with the untitled sentences, so their requests do not change.
- The composition's record: `description_ddl.composition` holds the `state` (`pending`, `used` or `fallback`) and the fallback's reason, the answer, the targets' words, each answer of the composition stage, the measures after the writing and the review (`written`, `fit`, `fit_kept`, `after`; states `ok`, `off`, `far`, `fitted`, `clamped`, `off_canvas`, `held`, `unmeasurable`, `not_measured`), the cards (law, things, the drawer's sentences, built or not, the reason), the answers' sentences with their things, the sentences the review was shown, and each committed sentence's thing (each sentence after the ratio sentence; title and blank lines are not counted).
- The colors after the composition and laws (2026-10-26; arm B of the colors in the prototype read-draw-laws-20261026 made the product's; the Server and Web in "The composition and laws in the Server and Web" below): when the host sets the field `colors` of `description_ddl` to true (the default false is not written, and the bytes are as before) and the run's configuration has the color stage (`colors`, with the seed the estimate of the drawing draws with), a run by the composition and laws passes the color request `choose_colors` before its commit (after the review; after the writing when the run does not review). The request (`inku.colors-prompt.v3`), the answer's shape, the checks, the budget, the asking again and the events (`colors_chosen`, `colors_fallback`) are those of §12.6.5. Each instruction of the DDL is read as one layer, as a plan layer without its numbers (its place, two points, range, turn, sizes, cycle and fade left out), and given its numbers as the stage writes them (a point, a range, two points, a size, a turn, a fade), which make the printed plan the stage reads. The Score is the run's compile. A sentence the run's compile left out (such as one left out downstream) is no layer and stays as written, word for word (2026-10-26: on Build 1344 a live work with such a sentence could not build the colors' context and went without them; fixed). The layers are the instructions drawn, numbered from 0 in order, and the colors' estimate and checks read a copy of the Score numbered so (the work is drawn from the run's compile). The reason is `context` when the context cannot be built, `nothing_to_choose` when no law can be the main one (the description states every layer's color, for one; from 2026-12-07, before which it was `prompt`), and `prompt` when the request cannot be built otherwise. A `prompt` event carries the kind of the failure in `cause` (the variant name of the request's failure; `layer_things` when the table of the layers' things cannot be added; from 2026-12-07); the saved reason stays `prompt`. After the request's message comes a table of the things, one line a thing with its number, its name and the layers that draw it (from 2026-12-08; before, one line a layer with the thing's number and name; "## 層の物（読んで描くの構図と法則）"; in English "## The things of the layers (read and draw's composition and laws)"), and the reply to a refused answer follows it. The colors are written sentence by sentence. When several layers share a line, including groups, alternation and ordered repeats, only the color words of the affected shapes change. A missing color goes before the shape name. The line is read again to check the shape count, every color and all other meanings. If any check fails or a change beyond color is needed, the original line stays. D4 excludes layers sharing a line and requires at least two remaining candidates. Layers related across separate sentences remain eligible. On a single-layer line, a sentence whose color alone changes has its color word rewritten where the parser read it (a Japanese adjective in い becomes the noun with の; an English word keeps its capital and a preceding a or an agrees with the new color on both single-layer and shared lines; a sentence that does not then read that color is printed again). A sentence otherwise changed (a cycle, a shift, a fade, a kasane, a size) is printed again with its numbers (a kasane's lower colors first). A ground prints the background sentence again, or adds one after the ratio sentence when there is none. A sentence the colors keep is not touched. The written DDL is committed only when it compiles to the chosen ground and each layer's colors and fade with no more problems; otherwise the DDL before the colors is committed. If the answer changes layers but none of those changes can be written and the ground stays the same, the original document is committed with `state: fallback` and `fallback: not_written`. An answer that needs no changes, a change of ground alone or a partial rewrite still counts as `used` when verification succeeds. The record is `description_ddl.composition.colors` (`state` `used` or `fallback`, the fallback's reason, the main law, the laws, the ground, and the lines written: `line`, `how` (`color_word`, `printed`, `ground`, `ground_added`), `before`, `after`). A rewritten sentence keeps the thing of the sentence it was. From 2026-12-30, placement and repetition group members use the same numbering as the drawn sentences. The check collects the colors of every mark a scene word draws. For an object word it compares template colors, replacing only the original primary color read from the argument or definition. Only a change of ground calls for another compile with just the background sentence changed. That Score supplies the expected colors and fades of untouched layers. A layer keeps its original fade unless the colors specify one. Each lower copy in a kasane takes the same fade as the top.
- The composition and laws in the Server and Web (2026-10-26): the run option `composition` (`off` or `on`; `POST /api/pipeline/variations`, the description fork, `/api/paint`, `inku-cli --composition`). Only with the route `read_and_draw` and `on` does the host add `composition: {"mode": "on"}` to `authoring` and `generate_from_description`; with `off` and on the stages it writes no field. Left out, it takes the parent work's `host_options`, so a child drawn from a parent draws with its parent's switch. `compose_description` is sent with the drawing model (`stage1_model`) and no picture, with the shared 16384-token answer limit (raised from 8192 on 2026-11-27, §12.6.6), and recorded under the stage `read_and_draw`. The prompt tab shows it as `description_composition`, with what it was sent. The record `description_ddl.composition` goes into the work's saved context as it is. In the Web UI, the `Composition, laws, colors` chip sits under `Steps` beside `Sketch from life` as described above (`on` by default in `release-defaults.json`, toggleable when `In words` is selected, and locked on for `With a plan`). The tab default is saved in user settings; opening a work uses the recorded request, and a resumed batch takes it too. The progress reads "Deciding the composition and laws…" after the reading ("Deciding the composition and laws again…" when asked again). The generation info's "Composition and laws" section shows the state, thesis, form, main law and laws, the last measure's states counted, the reason, the things, the targets the laws set, the pairs that did not fit, the cards, and the thing each sentence draws (folded). The Server always writes `colors: true` in read and draw's `description_ddl`, so a run by the composition and laws chooses its colors before its commit (the author chose "always inside On"; there is no switch, and runs without a composition, the stages, pictures and DDL are unchanged). A child drawn from a parent draws with the same configuration. `choose_colors` is sent with the drawing model (`stage1_model`) as the stages' colors are, and is recorded, and shown in the prompt tab, under the same stage `colors`. The progress reads "Choosing the colors…". The "Colors" part of the generation info's "Composition and laws" section shows the state (with the reason when the colors could not be used), the main law and laws (the same symbols as the current colors), the ground, the lines changed counted by how, and each changed line before and after (folded).

### 12.7 The Second Phase (Completion) and Deterministic Structuring

Approval covers both words and numbers in completion proposals. Quoted words are not checked against their numbers. Resolve holes by completion, approval and CAS save, then select targets anew, place and draw. Rejection or no proposal returns to editing without placement. Placer numbers require no approval.

The completion LLM returns a span-bounded patch candidate only for known holes explicitly reported by the compiler in saved visible DDL. The shared pipeline creates the request automatically; adoption requires author approval and a visible-DDL CAS save. The LLM does not output Score. The shared lowerer structures lock-verified typed meaning into Score once, preserving color, material, quantity, movement, arrangement path, rotation, canvas, and explicit relations.

A recoverable failure omits the smallest affected field or execution unit with a diagnostic and continues independent drawing, for either legacy Stop or OmitAndContinue input. It does not correct undeliverable meaning into a different Score field, and retains original owners and order. An entirely omitted drawing or an integrity failure stops. Results distinguish complete, complete with omissions, and stopped. A sentence without a shape (no forms word as its head, such as a surface, tool or sway word written as a shape, or an action, place or direction that belongs to no shape) is such a unit when no hole, conflict or blocking diagnostic in that sentence holds it, whatever is wrong in the others (DDL engine 89; until then one problem anywhere in the work left it unnamed): the compiler names it once by a blocking diagnostic with its span (`missing_entity_head`, before the `missing_action_entity`, `missing_position_entity` or `missing_layout_direction_entity` of an action, place or direction without a shape), and the sentence is left out while the rest draws (DDL engine 71). Until then, with no hole, conflict or other blocking diagnostic, the whole document stopped with `missing_canonical_semantic_identity`, which carries no span; that stop is kept only for an incompleteness the compiler cannot name.

An angle explicitly authored as a tilt word in a work of Saijiki v4 or earlier (v5 rewrites it into a numeric angle) reaches `Score.rotation` exactly once through one shared resolver for direct instructions and flat Macro Emits. Its selection is bound to original meaning, tagged `composition_seed`, logical occurrence, and angle identity; render seed and source spelling are excluded.

### 12.7.1 Shared Authoring State Machine

Placement (§12.17) handles ranges with words, with or without quotation marks. Neither `words_changed` nor `placement_unplaced` is a completion hole.

Shared Rust treats authoring as deterministic commands over a versioned snapshot. The normal Server, Web, and Android paths connect to that snapshot and host. Core returns the next snapshot, progress events, and at most one `EffectAction`; the host performs only the LLM call or visible-normalized-DDL save and returns a typed `EffectResult` that echoes the action identity. Provider transport is attempted once per action; core decides whether another action is required. A stale sequence, changed digest, or late result cannot change state. Core never claims host success before the host reports it.

Only with `INKU_DEVELOPER_MODE`, an authoring request may independently set the strict booleans `developer_disable_llm_retries`, `developer_capture_provider_io` and `developer_colors_stage`. The first limits catalog, fill-the-plan, and hole-completion core policies to `max_attempts: 1`, including compiler-rejection feedback requests. The second sends only after a private durable owner/execution/action record is created, then records the exact sent JSON body, provider ID/model/action tag, HTTP status, received raw body, timeout, usage, elapsed time, and outcome. A cut or size-limited body is explicitly partial/incomplete; failed pre-send recording prevents transmission, and a post-send recording failure is never shown as complete. Raw data is excluded from normal history, public views, and logs, and is readable only by the same owner in developer mode at `/api/pipeline/executions/{execution_id}/provider-observations`. URLs, headers, credentials, connection configuration, and exception text are not recorded. The third gives the color stage (§12.6.5), with the seed the work is drawn with and the names of its paints, also to a run whose configuration has none (the stage is a default, so this serves a child of a work saved without it). Enabling any of these options outside developer mode is rejected; normal retries, prompts, and drawing semantics do not change.

Each failed ChatGPT send records the core diagnostic code, a safe provider-reported code, HTTP status, parameter, request ID, the number of parsed SSE events and the last event type, regardless of body capture. Unexpected tool diagnostics also include safe tool shapes. The diagnostic is available through `provider-observations` and the corresponding work state. Reading the bodies requires body capture. Failure classification and next actions follow the existing rules.

Outside developer mode as well, the Server keeps in the execution's context the system prompts that 16 stages sent to the provider—sketch from life, filling the plan (the work plan), composition reading, laws stage, color stage, hole completion, the four read-and-draw stages (`reading`, `description_composition`, `description_ddl`, `description_review`), work title generation (`title`), catalog reading (`catalog_reading`), color-catalog selection (`catalog`), and the three image-to-DDL stages (`image_catalog`, `image_ddl`, `image_review`)—keeping the last send of each stage (on a retry, the last send with the compiler's feedback), with its prompt ID, digest, language, and attempt number. The sketch from life, composition reading, laws stage, and color stage (the author's instruction, 2026-10-13; laws and color stages from 2026-10-20), catalog reading and selection (`catalog_reading`, `catalog`), work title generation (`title`), read-and-draw reading and composition (`reading`, `description_composition`), and the three image-to-DDL stages (from 2026-10-26, §12.6.6; text only, without images) keep the message they sent as well. Only the owner reads them at `/api/pipeline/variations/{variation_id}/system-prompts`, and the Web provenance drawer's Prompts tab shows them for the displayed work in the order `catalog_reading`, `catalog`, `title`, `image_catalog`, `image_ddl`, `image_review`, `sketch`, `reading`, `description_composition`, `description_ddl`, `description_review`, `stage1`, `composition`, `laws`, `colors`, `stage2`. The catalog choice shows for a work whose catalog was chosen from its description, and the picture's three for a work written from a picture, so an earlier one of those reads as not recorded. The response's `stages` lists the stages the execution kept: a listed stage that called no model is null, and an unlisted one (the sketch and the reading of an execution from before 2026-10-13, the laws stage and the color stage of one from before 2026-10-20) reads as drawn before its record began. An execution saved before this record reads `recorded: false`. A prompt rebuilt from the current code is never shown as the one sent. The record changes no drawing semantics, retries, or prompts.

While an execution waits on a model call (sketch from life, color-catalog selection, filling the plan, the composition reading, the laws stage, the color stage, or hole completion), its view carries `provider_attempt`. The shared core reports from the saved snapshot the effect (`action`), the one-based attempt (`attempt`), the most attempts the stage's retry policy allows (`max_attempts`), and the attempt's wait and time limit (`delay_ms`, `timeout_ms`, as decimal strings). The host does not copy the mapping from stage to policy. The core keeps no clock, so only when the Server began the attempt itself does it add the deadline `deadline_at` (epoch ms): the start time plus the wait and the time limit. An attempt begun before a restart has none. `timeout_ms` is the host's deadline for the attempt: an answer the host does deliver is read while the run's total time budget holds, even when the time the host measured is a little past `timeout_ms` (2026-11-07, I-733; before, such an answer was discarded and asked again). The Web running indicator shows the first attempt as awaiting a reply (1/4) and any later one as retrying (2/4), so a first attempt that timed out no longer reads as a slow answer. While the composition reading's attempt runs (`action` `read_composition`), it names the stage "Reading the composition…" (2026-10-13; the reading runs after filling the plan and before the DDL is committed and has no layer event of its own, so it used to wait under the previous stage's name). While the laws stage's attempt runs (`action` `choose_laws`, after the composition and before the commit), it names the stage "Choosing the laws…", and while the color stage's attempt runs (`action` `choose_colors`, after the laws stage), "Choosing the colors…" (2026-10-20). Other attempts leave the stage name as it is.

The `run_progress` snapshot reader (`pipeline_run_progress` in Python) returns the current provider or host effect as `current` and completed stages in order as `finished`. Each stage has an action, an outcome (`ready`, `fallback`, or `retried`), and structured facts, without prose or token counts. `current` is null when the run has ended or awaits the author; an unreadable snapshot returns `invalid_snapshot`. Older snapshots without completion records do not infer unrecorded earlier stages. The final drawing is a synchronous `Render` input and has no saved waiting effect. The output of each step (the `step_result` payload) also carries `run_progress` and `provider_attempt` for the snapshot that step sealed (2026-11-07, I-732), so a host does not read the snapshot back through two more calls. The separate `run_progress` / `pipeline_run_progress` and `provider_attempt` / `pipeline_provider_attempt` calls remain for stored snapshots and return the same values.

The `step_result` payload carries `view`, `next`, and `render_invalidated` alongside the existing `result`, `run_progress`, and `provider_attempt`. `view` returns the phase, running, cancellation, log and resumption state, stop reason and cause, approval proposal, unsuccessful holes, and the sketch result. `next` distinguishes sending, cancellation of an interrupted send, commit, image-review drawing, performance, waiting for the author, completion, and stopping; it identifies the needed image SHA-256 values and commit content. `render_invalidated` says whether the step invalidates the previous performance, including when the work fails. Hole source is returned in full; Server applies its own limit only when saving it. For `image_ddl_failed` and `image_ddl_undrawable`, `message_key` is `imageDdlFailed` and `show_provider_cause` is false. The provider failure fact may be retained but is not added to that dedicated message.

`view.sketch.state` is `pending` before and during a sketch request. `supplemented`, `not_needed`, `fallback`, and `off` are settled results; an undecided sketch is not reported as `fallback`. `text` is present only when sketch text is settled.

The new `step_svg_limited_v2` action on the shared `saved_work` JSON entry accepts `snapshot` (null for start, otherwise a snapshot object or JSON string), `input` (the ordinary input envelope as an object or JSON string), and `max_svg_bytes` (an integer from 1 through 33,554,432), and returns `{outcome, envelope, svg}`. `envelope` is the ordinary step output; `svg` is the SVG string on success or null. The new payload also has `svg_refusal`, null unless refused. When the final SVG UTF-8 length exceeds the requested limit, the refusal is `{reason: "svg_output_too_large", limit_bytes: requested_limit, measured: "final"}`; exhausting the renderer's intermediate output budget returns the same reason and requested limit with `measured: "intermediate"`. A refusal returns the original snapshot unchanged, no events or SVG, and `view` and `next` reflect the refusal. Other failures remain error envelopes. Other limited drawing entries, including saved-work replay and image review, also check the final SVG UTF-8 length in core. Equality is accepted; a final or intermediate budget overrun returns no SVG and reports `error: "svg_output_too_large"`, the supplied `limit_bytes`, `measured: "final"` or `"intermediate"`, and `message`. Entries without a limit are unchanged. On restore, `pipeline_view` also reads the old reason `svg_too_large`.

With optional `row_input`, `saved_work` `build` returns history `row_facts`. The input supplies `host_options`, `performance_options`, `render_metadata`, the description and input kind, stage timings and provider usage, enabled and disabled plugin names, image provenance, parent and seed facts. When omitted, `row_facts` is null. The facts include DDL, sketch, language and models, colors, canvas, seeds and resource limits, stage timings and usage, diagnostics, work plugins, variation and revision, render and description hashes, and derivation kind. The host retains wall-clock elapsed time and `ddl_source_origin`. Work-local plugin names reach diagnostics in their original spelling. An image work has empty input and source text.

`read` accepts saved `plugin_diagnostics` as an array or as an object with schema `inku.plugin-diagnostics.v1` and a `plugins` array, and returns an array in `diagnostics`. The context bytes are not rewritten. The host supplies its own stored diagnostics in `diagnostics`.

`saved_work` `read` accepts an optional `derivation_kind` and parent `history` and returns `inherit`: saved records, config, render and the parent's choices, seeds, languages, colors, and title. Children that read the description again do not inherit image DDL or provenance; other children do. A title newly chosen by the child takes precedence. When kind is omitted, `inherit` is null. `edit_decision` compares the entire rebuilt config and core-defined runtime options for an active execution: it commits on the same variation if those match and either the source changed or all options match; otherwise it forks. It is not used for edits from saved works.

The existing `saved_work` JSON entry reads a saved snapshot with the `pipeline_view` action. Its `snapshot` is a snapshot JSON object or a JSON string, and `host_facts` is an object with the fields below. Omission or null means unknown, distinct from false when the host knows a fact is absent. For `svg_refusal` and `provider_failure`, false means known absent, an object means present, and omission or null means unknown. A refusal object retains host information such as its limit. A failure object contains `stage`, `failure`, and optional facts such as `attempt` and `detail`; it explains a normal stop only when its stage matches the stopped stage.

| `host_facts` field and type | Host mapping |
|---|---|
| `send_mark`: boolean | Whether sending began: Swift's `pendingProviderAction`, or the Android and Server persisted marks after migration. A mark requires cancellation |
| `svg_refusal`: false or object | Swift's `svgFailure` and limit, Android's `svg_output_failure` and limit, or Server's `svg_refusal`. Read old `svg_too_large` as `svg_output_too_large` |
| `has_rendered`: boolean | Whether a valid performance of the current snapshot is present: Swift's `rendered`, Android's `rendered_json`, or Server's saved rendered result |
| `image_sha256_present`: string array | SHA-256 values of needed images held by the host. Omission means unknown; an empty array means none. The host cancels when an image is missing |
| `saved_revision`: boolean | Whether the current execution and revision are saved as a work |
| `provider_failure`: false or object | The execution's failed event and observation on Swift, or Android and Server `provider_failure`. False means known absent |

A step does not take host facts as input. When a host fact is unknown, `view.needs` or `next.needs` names it. If the next action depends on an unknown fact, `next.kind` is `host_facts_required`. When the next action is already determined despite another unknown field, it is returned and the unknown field remains in `needs`. In particular, an unknown send mark never permits sending. When restoring or displaying a run, and when deciding the safe performance before hole completion, the host supplies its facts to `pipeline_view`. For the same snapshot and facts, the fields determined in both outputs agree.

Before sending to a provider, the Server atomically records a send mark in the execution's saved context. The step applying the response clears the mark with the new snapshot. If the Server stops in between, reopening asks for cancellation instead of sending again. Older executions without a mark are read as unmarked. The Server execution API also returns core's `view` and `next`; Web uses them for interruptions, approvals, the next rendering and uncompleted gaps. The full original gap text is displayed; only the context copy is limited to 8,192 characters.

Android connects its Kotlin host directly to the provider and shared Rust JNI without an inku server. Description input, refinement, and camera output use the same shared pipeline. Image preparation and the on-device local LLM remain host responsibilities; the resulting description enters the regular pipeline (the "DDL direct" mode, in which the describing model wrote DDL, was removed on 2026-09-25). Non-image camera provenance survives completion approval and resumption. The sketch from life runs only when the author chooses it, through the shared pipeline's `generate_sketch`, and legacy sketch prose never replaces the original description. The review sheet lets the user approve proposed changes. Apple clients (`macOS` and `iOS / iPadOS` `InkuIOS`, `apple/`, [`apple/SWIFT_SPEC.md`](apple/SWIFT_SPEC.md)) connect directly to the same shared pipeline and Rust core over UniFFI.

Android's Room migration from v10 to v11 retained existing works while adding atomic origin/authority/source saves, action acknowledgments, opaque executions, and immutable context for each history revision (see §22 for subsequent migrations up to the current v18). Resuming a save for the same execution does not duplicate that performance in history. Replaying a saved Score also retains its original short DDL and that revision's authority, validated against independently saved resource budgets. The shared Rust registry supplies the 11 new-paper IDs and integer ratios. Android's former `pixel9_landscape_safe` option becomes device display margins; old works retain their 9:5 ratio and saved images. Migrating that old device preference selects the default `square` paper for new works and never aliases 9:5 to 16:9.

A variation preserves its origin as either `stage1_generated` or `user_authored_ddl`, while authoring authority advances monotonically through `description_authoritative`, `ddl_authoritative`, or `legacy_unknown`. On a description-generated variation, the first user-confirmed DDL commit whose exact source bytes changed locks authority to DDL. Committing identical bytes does not lock it, and restoring earlier bytes after a committed edit does not restore description authority. Direct DDL starts under DDL authority. Every mutation is a compare-and-set proposal with a decimal-string revision; active authority and source change only after the host acknowledges the matching atomic save. Existing history remains `legacy_unknown` without inferring origin from its text, and retains its display and saved-SVG replay. Editing legacy DDL forks a new `user_authored_ddl` / `ddl_authoritative` variation; regenerating from a legacy description forks a new `stage1_generated` / `description_authoritative` variation. The parent relation is saved and the original history row is unchanged. Selecting an older performance saved by the shared pipeline also keeps that history's source, revision, seed, catalog, resource limits, and definition locks; it is never replaced by the latest state of the same variation. A new performance links its raw compact Score and authority revision to history and stores the config and host context from that point in a fork sidecar. A fork stops if the sidecar revision or source digest does not match the history link and never infers these values from the latest snapshot. Core snapshot config remains immutable within one variation. The normal UI therefore regenerates a description from an existing variation as a new variation and edition, passing the currently selected options.

Lineage editing identifies the history-row owner and selects its linked fork, without updating or replacing the old fork. When a description fork (`/variations/{id}/fork-description`) starts from a variation stopped before its first save, it names that variation's own parent instead (or that parent's, while each is unsaved), and with no parent it starts a new variation without one (2026-10-13). A stopped variation has no saved authority, so naming it refused the fork's own first save, and the drawing stopped after its Stage 1 call. Active `/executions/{id}/author-ddl` receives source, revision, and options. With unchanged settings and changed source it saves record metadata while preserving CAS, origin, and the DDL-authority lock. A changed canvas, wild setting, or other option creates a parent-linked direct-DDL variation under DDL authority without changing the original source, config, or authority. An unchanged source with changed record metadata also saves a new edition instead of discarding the existing result. History sidecar v2 immutably records the four core diagnostics, renderer diagnostics, and `resource_execution` for the matching revision and source, and normal history display restores them. V1 has no diagnostic record. A corrupt sidecar warns only for that work while saved DDL, Score, and SVG remain visible; it neither infers latest state nor recompiles.

A work is description-locked when its variation is DDL-authoritative, when it was saved as `ddl_edit`, when the things in its picture were moved by hand (a `layout_change` whose edge has `moves`; this holds a work without saved conditions too, and `moves` stay when the parent is permanently deleted), when it was written from an image (it carries `image_ddl`: it has no description and its DDL defines it, §12.6.6), or when it was derived from such a work without reading the description again (touch, layout, color, replay, fit, retired variation and the like); history items and lineage nodes carry `description_locked`. A permanent deletion does not change the lock of the works that are left: where it would, the metadata of the edge of the nearest such work below the deleted one keeps the mark `description_locked`, whether that work was locked, and the mark is read only while the edge's parent is deleted (2026-12-25, the Server, Android and Apple). For a work whose lock Apple cannot tell for want of saved conditions, and shows as locked, the Server's answer is the one kept. Besides it, an edge to a work that is left keeps only the `moves` that made that work and its own laws records (`laws_layers`, `laws_basis`), on the Server, Android and Apple alike. On the Server and Android, the deleted work's variation is deleted with the records of the runs that drew it, unless another work or a run uses it or it was written on after the save; while a variation forked from it remains, its row stays with the description and DDL emptied (2026-12-25, the author). Android does the same at startup for what earlier deletions left. Apple keeps no variation row: a work's text goes with the work, and the text held by the records of a run goes with the last work that run saved. On Android and Apple the order in which the works of one run are deleted does not matter. On Apple, a run whose completion failed, was declined or waits for approval after its picture was saved goes too. So does a run cancelled after a save (stopped, cancelled at the next start after the app ended, or refused by the check before a send), when its description and DDL are those of a work it saved. A run whose description or DDL was written on after the save, or that holds a picture not saved yet, stays. Apple, too, clears at startup what earlier deletions left, by the same rules, and empties the text from the save records of deleted works in the runs that stay. A work derived by reading the description again (`reinterpretation`, `description_edit`, `composition_form_change`, `sketch_grain_change`, `model_comparison`, `language_comparison`, `canvas_aspect_change`) is not locked. A `replay` is judged by its DDL, not by its kind: one whose DDL differs from its parent's read the description again (the Describe tab saved an unchanged description drawn again as `replay`) and is not locked, and one whose DDL is its parent's was drawn again without an edit and is locked only when its parent is, even though its own variation is DDL-authoritative. A redraw from the description whose parent is locked is refused 409 `description_locked` on `/api/paint`, `/api/paint/stream`, a `POST /api/history` of a description-reading derivation, and a pipeline fork with changed words or a changed composition form; a fork to a new variation from the description as it stands remains the way back. The Web shows the Describe tab as held and replaces its draw with the explicit fork, and shows description-reading actions as not offered with the reason. The children of the removed autonomous refinement's laws moves (`laws_change`) and chunk moves (`chunk_move`) were drawn from the saved DDL, so they stay locked (Records of the Removed Autonomous Refinement).

A typed fill-the-plan request carries the finite vocabulary derived from the Saijiki, resolved catalog and canvas identities, and short descriptions of the words selected in §4.5. Its response schema permits only the underdrawing of §12.6; the LLM never writes visible DDL text directly. When parsing committed visible DDL identifies completable known holes, the shared pipeline automatically creates the completion request without a separate user operation. With no holes it does not call the completion LLM. The residual-adoption path for a fill-the-plan candidate in §12.8 is an exception: after its save acknowledgment it delivers the deterministic remainder without another LLM request. A clause containing words outside the finite grammar may become a known hole only when the compiler can establish its exact clause boundary and an exact drawing head, ground, or background anchor; unknowns without that exact boundary, conflicts, and integrity errors are not completion targets. When a following continuation clause is unresolved only because of a patchable upstream hole, its continuation diagnostic is deferred until recompilation after the patch; the following clause does not become an additional rewrite target.

A hole-completion request carries the original target text, established typed facts, finite Saijiki vocabulary, and accepted grammar. Unrecognized expressions remain in that original text. A reference target or other compiler-confirmed dependency may supply the smallest necessary read-only context. Reading scope and editing scope are distinct; the request excludes descriptions, unrelated clauses, Score, renderer instructions, and chain of thought. Multiple colors or tools alone do not justify inventing alternation, order, or a quantity split, and an unrepresentable meaning is not changed to a nearby different meaning.

Completion normalizes variations in word order, term position, combinations, and natural paraphrases into existing grammar; it does not freeze every surface word or its position. A place gap (bottom right, toward the right, the lower part, and so on) keeps the author's words exactly inside quotes and gets a numeric point, range or pair of points (§18) in parentheses right after them, for example `at "the riverbank" (horizontal 0 to 1, vertical 2/3 to 1)` (hole completion prompt v7, DDL 33, the author's decision of 2026-10-06, A1). The numbers are fractions of the canvas, guided by thirds on each axis, with no table from words to numbers. A range always carries both axes (one axis alone cannot be read), with 0 to 1 for an axis the place does not narrow. A line or a row takes two points, any other rotation takes degrees, dimensions take numbers, and a relation word counts as part of the quoted placement except mirroring, which is still written as a relation. Each hole in the request names the words the compiler could not read (`unread`). Words inside the quotes are not read, so they are not rewritten even when listed in `unread`; the numbers are added beside them. The prompt shows no table of position-word ranges, and the quoted words are not checked against the numbers (up to Saijiki v4, a position word with a range was checked against the numeric range and a proposal outside it was refused with `numeric_range_outside_words`; v5 has no position words, so there is no such check). Removing or moving a range the original clause already had (the same words and numbers) is refused as before. Only completion proposals are checked; ranges written by the author or the composition, and the compiler's reading, are unchanged. An arrangement relative to the previous shape (around it, surrounding it, evenly spaced around it) cannot be written and is returned as `unresolved/unsupported`. When the check refuses any proposal, the core asks once more for all the same holes, attaching each hole's previous result as `completion_feedback` (the proposal that passed, the refused proposal with its reason code and the words the compiler could not read once it was inserted in its hole (`unread`), or the reason it could not be written). A proposal that passed the first time is used whatever the second answer says. The second request uses the stage's attempt budget (attempts and time); without budget the first result stands. The second result is final, and an answer that only says it cannot be written is not asked again. A persisted request's response of v3 to v6 is read as v7.

Completion reasons on screen (Web and Android, the author's decision of 2026-10-06, A1): when completion stops (`hole_completion_failed`, `hole_completion_context_limit`), and on the approval screen when some gaps were not completed, each gap shows its own source text (the check's `source`, the author's instructions, never model text) and why it was not completed, in plain words. The reasons are (Japanese / English): `established_fact_changed` 「元の文で読めた語（位置・個数・色・形・動作など）が案で消えた」 / "The proposal lost a word read in the original sentence (a place, count, colour, shape, action, …).", `owner_association_changed` 「語と形の結びつきが案で変わった」 / "The proposal changed which shape a word belongs to.", `target_unresolved` 「案にも読めない語が残り、描ける文にならなかった」 / "The proposal still had words that could not be read, so it could not be drawn.", `new_diagnostic` 「案に新しい読めない語句が入った」 / "The proposal added a phrase that could not be read.", `numeric_range_outside_words` 「数の範囲が、括弧の前の位置の語の範囲から外れた」 / "The numeric range fell outside the place word before the parenthesis.", `range_words_not_kept` 「言葉を直した範囲の、括弧の前の言葉か範囲の形が案で変わった」 / "The proposal changed the edited words before the parenthesis, or the form of the range." (the core no longer emits these two; they remain for displaying records of Saijiki v4 and earlier), `dependency_rejected` and `dependency_unresolved` 「一緒に直す別の文が補えなかった」 / "Another sentence that has to be fixed with it could not be completed.", `outside_explicit_changed` 「案が穴の外の書いた内容を変えた」 / "The proposal changed what is written outside the gap.", `schema_violation` 「モデルの答えが読めなかった」 / "The model's answer could not be read.", and for answers that it cannot be written, `unsupported` 「今の文法では書けないと答えた」 / "The model answered that the current grammar cannot write it.", `ambiguous` 「意味を一つに決められないと答えた」 / "The model answered that the meaning cannot be decided.", `context_limit` 「文脈が長すぎて補えなかった」 / "The context was too long to complete.". Other codes show 「検査で断られた（code）」 / "Refused by the check (code)." with the code. Completed gaps show no reason. An attempt that asks again (`asked_again` in `provider_attempt`) is shown apart from a retry after a failure: 「断られた案を理由を添えて問い直し中（2/4回目）」 / "Asking again with the reasons the proposal was refused (2/4)". The Server passes the check's `source` as the author's text, and no screen shows model text (a refused proposal is kept only as data in the run record; see the candidate check below). Meaning that existing features cannot draw remains an explicit displayed and logged diagnostic while as much of the remaining drawing as possible is retained. Completion does not require adding grammar, Score types, or rendering features.

Words not kept as written (Web, macOS and Android, the author's choice of 2026-11-04 "tell at approval", I-695): the shared core adds the field `unread_words_not_kept` (`[{"hole_id", "words"}]`) to the completion's approval phase (`awaiting_patch_approval`) and to the event `visible_patch_proposed`. For each edit it lists, in source order, the words the original compile could not read inside that edit's span (`unread_words`) that do not appear in the same characters in the edit's replacement. Edits with no such word are left out, and the field is omitted when empty. A correct paraphrase is also listed. Each app shows, at the approval (below the original DDL and the proposal side by side, above the approve and reject buttons), the heading "Words not kept as written" (Japanese 「案にそのまま残らない語」), an explanation and the words joined with ", " (Japanese 「、」). Approval, rejection and the approval check are unchanged; the field never refuses a proposal.

Ranges with words. Matching in §12.17 also reads legacy `completion_ranges`. Changing only the words requests `place_words` once from the drawing model. It rewrites only the bounds without asking for approval. If ordinary holes are present, complete only those holes first and request placement after approval. Draw edited numbers and unrecorded ranges as written. Completion uses prompt v7 and can still read v6 responses. Display `range_words_not_kept` only for past records.

Completion requests containing a drawing head or relation include concise guidance for existing modifier, count, action, and position attachment, distinguishing lexical categories from established owner roles. The role of unbound vocabulary is interpreted from the original context; absence of a confirmed binding alone does not justify removing or guessing explicit meaning. An unpositioned scatter has a canvas-sized distribution domain by default, so wording that only repeats that extent can be consolidated into accepted syntax, without equating an explicit region or position with the default. Fixed reference literals are projected from the existing Saijiki asset in the request language. Their guidance does not depend only on an already recognized relation fact, because unknown reference wording may not have one yet. No alias, grammar, or response field is added; established fact, owner, quantity, and diagnostic validation remains unchanged.

A provisional primitive head without any attributes, count, action, or other bindings in an unresolved clause with ambiguous action ownership need not denote another drawable. When there are no groups, sequences, continuations, fill targets, or existing references, its vocabulary may be retained as a reference target only if the candidate's typed PreviousOne reference resolves to a preceding object with the same primitive outside the edit. One reference cannot preserve multiple heads. Established owners, quantities, outside meaning and diagnostics, and approval/CAS remain validated. This does not permit exchanging an existing valid angle and layout_direction.

A standalone ground or background clause with no drawable head, quantity, relation, or modifier owner may be checked separately from unresolved drawing clauses. Support clauses of the same kind remain one unit. Its candidate must retain only the same support owner and cannot introduce a drawable, so source-ordered reference ordinals remain unchanged. Established facts, outside diagnostics, and whole-candidate recompilation remain required. This exception does not split unknown drawing clauses from one another.

A clause with one established primitive head and action may also be checked individually when its count is explicitly bound or remains unspecified with no recognized numeric occurrence or recognized unresolved diagnostic, in a simple reference namespace without groups, sequences, continuations, or fill targets. Recompilation must preserve every instruction's source-ordered head identity, count including its unspecified state, and action, and the repaired owner must have no outgoing reference dependency. An unbound number or qualitative-quantity diagnostic is not treated as count omission, and no default count is inferred for the proposal. An unresolved later reference alone does not reject repair of an earlier owner. Uncertain dependency units remain coupled; existing fact, owner, and outside-diagnostic validation and whole-candidate recompilation remain mandatory.

The new response returns exactly one proposal or unresolved reason for each short request-local target ID. Shared Rust checks the complete ID set for missing, duplicate, or unknown entries, then restores the actual hole ID, allowed span, range digest, and base-source digest from the saved request and compiler lock. An allowed span stops before its sentence end (`。` `.` `！` `!` `？` `?`), so when the source has a sentence end right after the span, shared Rust drops the candidate's own trailing sentence end before applying it (2026-10-13; a candidate that also closed the sentence left the end twice, as in 「…散らす。。」). A candidate that would be left blank is validated as it is. The provider does not regenerate hashes or byte positions, and Python or Kotlin hosts do not repair meaning. Action identity, revision, compiler-lock validation, and compare-and-set checks still bind asynchronous responses.

A provider patch remains a candidate. On recompilation, the shared compiler checks that established facts retain their associated targets and that edited targets are resolved. This does not mechanically prove the semantic equivalence of every previously unrecognized expression; the interpretation remains visible DDL for author review. Only units with proven independence may be proposed for partial adoption. Units sharing a total, group, reference relation, or uncertain dependency are not split by inference. The combined candidate is also fully recompiled to compare meaning and diagnostics outside the edited ranges. Explicit author approval revalidates it against the base and sends source plus next authority to the host as one CAS save action. Only the matching save acknowledgment allows the saved visible bytes to be parsed again; remaining holes are not automatically resubmitted. Unresolved and rejected targets retain safe reason codes and the model's proposal text (the author's decision of 2026-12-07; before, only the safe codes were kept, so a refused proposal could not be told apart from a hole that could not be written). Each hole's result in the check (`hole_completion_check.results[i]` and the `hole_completion_checked` event) keeps `replacement`, the proposal that was checked, and in the request that asks again, `earlier_replacement` and `earlier_reason`, the first proposal and the reason it was refused; a hole without a proposal has neither. The proposals are kept as data and never sent again. The view's `hole_completion_issues` carries them for rejected and unresolved holes; the Server's `hole_completion_check` keeps each text up to 8,192 characters, keeps `earlier_reason` only as a safe code, drops every other field, and leaves the proposals out of its log. The work's owner reads them through the run record API (`GET /api/pipeline/variations/{id}`); no screen shows them. The whole provider exchange stays only in the developer-mode provider observations. The current safe Score and SVG remain available, and partial adoption is not reported as completion of every hole.

Transcript replay reconstructs the same snapshots and outputs from command envelopes and final effect-result envelopes alone; output-only progress events and host effects are never replay inputs. The two-owned-buffer entry point accepts UTF-8 JSON bytes for an empty or previous snapshot and for one input envelope, then returns JSON bytes for either output or a stable error. Shared bindings expose this `Vec<u8>, Vec<u8> -> Vec<u8>` operation, binding/protocol versions, and shared operations for the canvas registry, resolved colors, Macro catalog, the vocabulary projection of filling the plan, and saved-Score replay. Python and JNI adapters do not duplicate semantic decisions. A panic is contained as a stable `internal_invariant` error envelope rather than platform exception text. The other entry points, which return no envelope, also never let a panic inside the core stop the host process (2026-11-06). Every Python wheel function raises a panic as `RuntimeError`, and JNI does not throw over a Java exception already pending. The UniFFI string functions `description_hash`, `description_without_labels`, `description_label_spans`, `ddl_title_lines`, `without_ddl_title_lines`, and `description_source_labels` throw a panic as `CoreCallFailure.internalInvariant` (`throws` in Swift), and the five functions whose answer may be absent (`render_hash`, `canonical_json`, and others) return a panic as no answer (nil). Normal answers do not change. When the shared core reads JSON from a provider answer or host input, a document whose arrays and objects nest deeper than 128 levels is refused as unreadable (2026-11-06; before, deep nesting crashed the process with a stack overflow). The saved-Score replay operation refuses a drawing with `{"error": code, "message": reason}`, where the code is `invalid_saved_performance` (input it cannot read or authorize), `resource_authority`, `performance_stopped`, `invalid_score`, `mark_too_large`, `output_too_large`, or `non_finite_value`, and a panic becomes `internal_invariant`. The message carries the core's reason for logs and is not part of the protocol.

The normal Web and `/api/interpret`, `/api/compose`, `/api/paint`, and `/api/paint/stream` paths use the same shared pipeline service, and the shared registry is authoritative for all 11 canvas formats. The normal Android UI reaches the same shared Rust through `InkuRepository`, `AndroidWorkPipeline`, and JNI. Camera photos reach the normal stages that write the instructions through a description. When history does not contain the sent prompt, display must not reconstruct an old prompt and present it as a record of what was sent.

After selecting ordinary history, description generation and DDL drawing wait for that same history to be identified before taking its corresponding fork, preserving the original description, saved settings, and parent relation. A pending or failed lookup, or an invalidated selection, never means a new work. An operation cancelled while waiting or belonging to an earlier selection must not start later.

### 12.8 Error Recovery

In the Server pipeline, sketch from life, composition, laws, colors and fill-the-plan retries default to 300 seconds per attempt and 540 seconds in total, configurable with `INKU_LLM_STAGE1_ATTEMPT_TIMEOUT_SECONDS` and `INKU_LLM_STAGE1_TOTAL_TIMEOUT_SECONDS`. Catalog and hole-filling retries default to 120 seconds both per attempt and in total, using `INKU_LLM_REQUEST_TIMEOUT_SECONDS`. Waiting to send to the provider counts against the stage deadline. Demo instruction and Vision requests use the same overall deadline, including admission and response receipt, and limit response bodies to 32 MB.

Each LLM stage makes retry decisions only within its caller-supplied
`max_attempts` and `total_timeout_ms`. Transport failures and empty, too-short,
or schema-invalid responses may consume another attempt within that finite
budget; provider rejection and generic semantic failure remain terminal. A
drawing response cut at the provider's output limit is not used as an answer,
even when its shape looks complete, and fails as unreadable (§12.5). On
exhaustion it does not switch models: it either completes finitely through the
deterministic fallback or fails explicitly. A fallback is a compatibility
delivery path for explicit DDL, not a way to add new content.

When the shared compiler cannot fully accept a core-generated fill-the-plan candidate before its
visible commit, the core may spend the remaining `max_attempts` and
`total_timeout_ms` of the fill-the-plan budget (`stage1_retry`) on corrective normalization. It sends the original
description, the unadopted DDL, and a bounded projection of compiler reasons,
source spans, and their exact source excerpts when present to the same fill-the-plan send
under the same response schema, and requests a complete replacement DDL. Because
this feedback changes the payload, the
correction is a new logical action with a new request digest; transport retries
and corrective actions consume the same finite fill-the-plan budget. Candidates under correction remain in the request context retained for durable execution replay. Only ordinary full acceptance or the conditional residual adoption below may enter a visible-DDL commit.

After corrective-normalization budget is exhausted, a candidate may propose its
entire unchanged DDL through the ordinary authority-revision and source-digest
CAS save only if the existing compiler's sealed execution projection, lowering,
and resource checks establish drawable content. This is not full semantic
acceptance and does not change the original lock to `CanonicalReady`. A missing
canonical semantic identity stays None; the remainder's execution identity and
the original omission owners, spans, and reasons remain separate. Omitting an
unknown span can retain an established head in the same clause: this is neither
sentence slicing nor proof of equivalence for unknown meaning.

Pre-save evaluation determines eligibility only. Only Score recompiled from
the entire source after the host's matching save acknowledgment is delivered.
Residual adoption does not open another known-hole LLM request, and ordinary
delivery and persistence retain `complete_with_omissions` and the original
diagnostics. Integrity failure, no drawable content, total omission, or failure
after acknowledgment stops execution; an empty work containing only background
is not success. The existing rule that valid ground is drawable content remains.
This never rewrites the original description or candidate, adds unspecified
meaning, disables guards, or admits fill-the-plan candidates unconditionally.

This correction applies only to compiler rejection of an uncommitted
core-generated fill-the-plan candidate. It never rewrites direct or already accepted
author DDL, and it ends once the source has canonical pre-expansion meaning;
later Macro expansion budget or integrity failures are terminal.
Provider-reported generic semantic failure and hole-patch semantic validation
also remain terminal, and the host neither repairs meaning nor retries on its
own. The correction returns DDL through filling the plan rather than reducing counts,
relaxing the compiler, patching Score, or asking a later LLM to alter hidden
meaning.

A request sent again (re-normalization with the compiler's reasons, background feedback, hole-completion feedback, and the ground-color resend) keeps the field order of the first request and puts the added fields last, so the description stays first. The color-catalog selection also sends the description first (2026-11-07, I-733; they used to be sorted by name through a JSON value, which moved the description to the back).

Responses and saved history retain the fallback reason per stage, the models
used, and provider-failure classification; the UI identifies the affected
layer. When filling the plan or hole completion stops after using its attempts, the Web
adds to that stage's reason the last model-call failure of the same stage (a
timeout, an unreachable model, an unusable answer) and, above one, the number
of attempts. `interpret_fallback` and `compose_fallback` distinguish a reason,
`"none"`, and absence from records created before the field. Refining from a
marked parent asks once before execution, and existing works are not backfilled.

In the shared compiler consumer, Stop and OmitAndContinue are deterministic execution policies over the same verified input rather than LLM fallbacks. Continue omits an appearance field when the existing default can resolve it, and omits an unbound Macro caller action or unsupported instruction layout direction as a field while retaining its body. Other invalid instructions, Emits, invocations, or structural subtrees, and unsupported Ground, groups, or relations are omitted as their typed units. Integrity failures stop both modes, and omitting every unit is not reported as a successful empty work.

### 12.9 Where Implementation History Lives

The back-to-front implementation order, initial prompts, and completed phases
live in [CHANGELOG.md](CHANGELOG.md) and the [public history
archive](docs/history/changelog-v0.1-v1.71.md). This section starts no new
implementation order.

### 12.10 Handling Latency

`POST /api/paint/stream` reports finite progress as `sketch` (when the sketch
layer ran), `stage1`, `score`, and `done`. It also sends `attempt` whenever a
model-call attempt begins and once the last one has ended; its
`provider_attempt` holds `action`, `attempt`, and `max_attempts`, and is null
at the end. While progress is unchanged, including the wait for a render turn or slot, it sends `wait`, with the elapsed time
only, every 10 seconds: a proxy in front may drop a silent body, and a reader's
leaving is noticed only when a line is written.
When a reader leaves, the server cancels work still in progress.
The plain `/api/paint`, `/api/interpret`, and `/api/compose` ask every second
while they wait whether their reader is still there, and cancel the run of one
that has gone (answering 499). In both modes, if only the final render is waiting, the server stops waiting and keeps the execution for a later `perform`. The Web's proxy aborts its API request once the
browser's connection closes. It sets no limit on how long it waits for an answer
(2026-12-26; Node's `fetch` gave up after 300 seconds without one, so a
`/api/paint`, which answers only when the work is drawn, ended in HTTP 500).
`stage1` can expose normalized DDL and diagnostic metadata before drawing
completes; `done` carries the normal response. "Change the placement" and "Paint
from DDL" resume from saved DDL without calling the sends that write the
instructions again. A separate cache of those sends and future parallelism are
not part of the current contract.

`POST /api/paint/stream` also emits `progress` when its content changes: core `run_progress` (current work and finished stages), `stage_tokens` (input and output counts and unreported sends by action, including retries), token totals and the number of unreported sends in `total`, and `received_bytes` only while receiving a Sign in with ChatGPT response. Pipeline views use the same projection. The Web displays finished stages in order, followed by the current stage and a total on the last line. Final rendering is reported as local work before it begins; final saving has no separate event. This display does not change the usage columns saved with a work.

Pipeline JSON views include the same payload in `progress`. While Web waits for the final `perform` response, it shows rendering as local work.

`GET /api/pipeline/activity` reports the caller's pipeline drawings and registered batches, including their planned and completed counts. A `perform` appears once per execution with action `render` and state `waiting` for a turn or slot, then `rendering` during drawing. Only an administrator may use `all_users=true` to see all users' entries and this process's active render-slot count. A batch obtains a lease on start, reports liveness every 15 seconds, and reports completion, an explicit stop, or interruption. A lease without a heartbeat for 90 seconds expires; a matching drawing still running makes the state uncertain. Expiration does not prove the client stopped. Resumption issues a new lease and refuses new drawings with the old one. Observed drawings belong to the responding server process; older unregistered clients and other processes remain outside this observation.

Signing out stops the running work that the same login (one session) started, by the same cancellation as a `tag=cancel` command (2026-12-25). This covers `/api/pipeline` work (single drawings, pictures, the running lines of picture folders and batches, instructions, refinement options, repositioning) and `/api/paint`, `/api/paint/stream`, `/api/interpret`, `/api/compose` and `/api/composition/theses`. A send that is out is ended, no further stage or retry begins, and no work is saved. A request received before the sign-out is also stopped when it goes on to start a drawing or its next stage. A final drawing already under way finishes and saves its whole work. An execution waiting for its author is not running and is not cancelled. The sign-out answers without waiting for the work to stop. Work of the same user's other logins (another browser, device or CLI) goes on, except work that sends through Sign in with ChatGPT, which stops whichever login started it. A session that expires stops nothing. Which login owns the work is remembered only inside the Server process, and is written neither to the database nor to the log. Work read back and resumed after a Server restart belongs to the login that first reads it. In single-user mode, requests without a Bearer token all act as one user and have no session to end, so signing out does not stop their work, except work that sends through Sign in with ChatGPT.

A batch that reaches the end with unsaved lines is `finished_with_failures`. On reopening, Web offers to draw the failed lines; `interrupted` and `lease_expired` retain the interrupted-batch resume notice. When a failure report offers to retry the same run, the duplicate notice is hidden.

The response carries no autonomous refinement runs (`autonomous_runs`, `executions[].autonomous_run_id`); the feature was removed on 2026-11-13.

Description-batch resumption checks the registered original plan and settings against saved works with the same batch ID and does not resend saved lines. Resume is not offered while a drawing is active or uncertain. An image folder must be picked again; its submitted order, kept in the browser's localStorage, is reconciled with saved works before resumption. Losing localStorage loses that reconciliation. Older unregistered batches retain the history-based fallback.

With `batch_run_id`, `GET /api/history` returns only the caller's own works from that batch. Without it, the readable scope is unchanged.

The library filters description language as All, Japanese or English. `GET /api/history` and the lineage and description group listings and their members accept `instruction_lang=ja|en`, matching `instruction_lang_resolved` together with the other filters; omission does not filter and other values return 422. Anchor positions use the same condition. A one-time migration fills old NULL values: explicit ja/en requests are retained, and other requests are resolved from `source_text` by the shared core's language rule. Existing values and timestamps are unchanged.

Rendering, history redraws, and account administration retain their 4xx responses for invalid input or conflicts. Unexpected internal failures return 500 (or 502 for model calls and similar operations). Exception types, contents and tracebacks are omitted from responses and checked in the logs, regardless of `INKU_ENV`.

When the shared pipeline refuses a run, the refusal is not an internal failure: `/api/paint` and the pipeline command routes answer 422, and `/api/paint/stream` sends an `error` event with `status` 422 once the stream has started. Their `detail` is `{code, message}`, plus `reason` when the render core named one for a refused render: `code` stays `semantic_violation` and `reason` is one of the saved-render refusal codes (for example `mark_too_large` or `non_finite_value`). The Server logs each refused step as `pipeline_step_refused` with identifiers and codes only, never the description, DDL, user name or model answer.

### 12.11 The Intermediate Filter (Formerly Stage 1.5)

The intermediate filter is a deterministic typed transformation that uses no LLM. Its input
is lock-verified `CanonicalReady` typed meaning, never free prose. Its output
is the effective DDL / typed meaning consumed by the shared lowerer. On
2026-09-27 the focus reinterpretation of `place:center` and the variation axis
were removed, and explicit variation was retired on 2026-10-04; the intermediate filter now
only verifies its input and fixes the identity of effective meaning.

- source text, normalized DDL, original typed meaning, effective meaning, and
  source / generated provenance remain distinct; original meaning and explicit
  attributes are not overwritten
- it invents no sentence, entity, relation, technique, color, touch, primitive,
  or content
- every place and explicit attribute passes through. `place:center` is not
  reinterpreted as a focus; the shared lowerer resolves it to the central
  region in §18
- when the verified view lowers to an actual Score, a direct
  `Instruction { instruction_index }` owns only the instruction with the same
  source index. A direct coordinated group retains that rule and delivers its
  members through a separate `placement_groups` range. `GroupPredicate` and
  `MacroEmit` are not treated as same-index owners
- effective-meaning identity is bound to lock-verified pre-expansion meaning and
  expanded-meaning digests plus an attested optional `composition_seed`; absent
  seed and present `Some(0)` differ, and the full compiler-lock digest is a
  source-integrity attestation rather than identity material
- the shared lowerer resolves an explicit place to the regions in §18. Corner selection belongs to composition, using original meaning, attested optional seed, and original logical occurrence
- an explicit angle passes through as original typed meaning. The shared
  lowerer selects its concrete
  angle from the same verified pre- and expanded-meaning digests, tagged
  optional `composition_seed`, and either the direct original logical ordinal
  or the Macro semantic ordinal, expansion path, and generated ordinal
- before detaching the intermediate filter's input, admission checks the actual visible
  DDL UTF-8 bytes, language evidence retained by semantic source occurrences,
  every macro-sidecar triple including unused entries, and each executed
  macro's resolved, binding, and semantic-head identity against the compiler
  lock. An input with no `SourceOccurrence` gains no language condition, and
  an unused sidecar need not resolve or execute. Source and provenance are
  admission-integrity evidence, not meaning material
- explicit variation was retired on 2026-10-04. A `stage15_variation` that a
  saved configuration or an older host still carries, null or an amplitude and
  seed pair, is read and ignored, and it is never written
- output canonical bytes, schema identity, digest, and provenance reproduce the
  same meaning and never present bytes from another schema under the same
  identity

The sealed Rust intermediate filter v5 typed foundation, R1 / R2 / D1, direct normal and
explicit geometry, finite flat Macro Emits, and the shared local recoverable-error
policy are implemented through an actual Score and used by the normal Server and
Web pipeline. The shared entrance is `compile_ddl_to_score_with_resources`, which takes resource limits; the `compile_ddl_to_score` facade, its flat path without them, was removed (2026-12-19; the tests also compile through the former). Both compile the original `NormalizedDdlDocument` exactly once and retains its source, state, lock, and issues.
Legacy Stop and Continue inputs use the same compilation's typed owners and dependencies
to build a sealed projection. Recoverable upstream holes or conflicts omit their established
local unit and deliver independent instructions; omitting every drawing unit is stopped.
Canonical pre-meaning reuses the exact subset of successful macro output with its
original binding, source and semantic ordinals, seed, and provenance, without
reseeding or re-expansion. A noncanonical pre-expansion projection finalizes its
omissions before one seed derivation and expansion and never retries a draw after a
local failure. Global budgets and source, lock, owner, definition, or provenance
integrity failures stop both modes. The intermediate filter's public API remains
`CanonicalReady`-only and cannot recover an arbitrary mutable compilation. D1
meaning, seed, source-ordinal gaps, and generated provenance are preserved.
The added sizing rules update the geometry policy digest, and Score 0.2.0 carries
the new moon descriptor. The normal Server, Web, and Android paths use this
shared pipeline while keeping their existing public entry points, and saved
compact Score replay has passed on Linux.

This shared-compiler subset delivers direct and flat-Macro angles for
circle, ellipse, cloudform, square, triangle, and polygon through the shared lowerer to actual
`Score.rotation`. Square uses the same angle resolver for direct and flat Macro
Emit input. Rotated rectangles may extend beyond the canvas.


The same shared-compiler subset delivers finite four-step thinness (`extra_fine` / `fine` / `thick` / `extra_thick`, §13.4) from direct and flat
Macro Emit input to actual `Instruction.thinness`, and binds explicitly declared thinness and size
parameters through §4.6.


In Saijiki v4 and earlier, full-width and half-width used 100% and 50% of the canvas width before rotation (a description of saved works; v5 ordinary DDL does not read them and writes `length 1` or `length 0.5`). Their reference dimension is line length, open-arc chord length, the base outline width of a closed shape, or declared cloudform width. Uniform scaling preserves the shape and aspect ratio. Rotation and stroke variation do not trigger another width measurement or force edge contact or repositioning. Ordinary DDL and declared flat Macro Emit `proportion_width_extent` fields use the same size resolver.

Semicircle is an upward open semicircle, and crescent is the thin closed filled moon shown in the Saijiki, never a single open arc (in Saijiki v4 both belong to `forms`; v3's `waxing` bulging right and `waning` bulging left were retired in v4 and are handled as rotated semicircles for saved compatibility and migration). Score 0.2.0 represents crescent with `primitive: arc`, `arc_form: crescent`, `center`, and `size`. Its reference is the Saijiki's three cubic Bezier curves, sized by their actual bounds. An absent `arc_form` retains legacy open-arc meaning and canonical bytes, and saved Score 0.1.0 remains readable. Position, rotation, and bounds use the shared renderer. Endpoint-only connected/touching relations reject the closed crescent with a diagnostic.

For legacy arc-form modifiers that lived under `proportions` before Saijiki v4, the shared grammar projection retains a compatibility rule attaching them as noun modifiers immediately before an arc head (in Saijiki v4, `proportions` held only `tall`, `wide`, `full_width`, and `half_width`, a category v5 removed, while `semicircle` and `crescent` belong to `forms`).

Overlapping size specifications retain all original candidates. The resolver independently computes their physical reference dimensions and chooses the smaller extent, scaling the original shape once without multiplying relative size into explicit size a second time. Equal duplicates also produce an error. `ConflictingSizeSpecifications` records candidate and effective extents; its `Recovered` disposition draws the shape under both Stop and Continue. This exception applies only to size overlaps, not shape incompatibility, unsupported attributes, or source/lock integrity failures. The normal Server, Web, and Android paths use this shared compiler-to-Score-and-diagnostics route; Python and Kotlin are host bindings and own no separate meaning branch.

### 12.12 Staffage and Compatibility Records

Current generation has no staffage level. The shared compiler and lowerer do not add
elements absent from the description; recovery is limited to delivering explicit
content. Resolving an explicit angle does not add staffage or visual content;
it delivers an existing typed identity into `rotation`. Historical
`history.tenkei` and API `tenkei` remain readable for
compatibility but do not affect the generation contract for new works. The
introduction, retirement, and historical counts live in
[CHANGELOG.md](CHANGELOG.md) and the [public history
archive](docs/history/changelog-v1.72-v2.4.md).

### 12.13 Composition Identity and the Retirement of Variation

Lock-verified pre-expansion meaning, expanded meaning, and an attested optional
`composition_seed` carry composition identity. The full compiler-lock digest
attests source integrity and does not require equivalent expressions to have
the same lock. "Change the placement" reuses saved normalized DDL (for works of Saijiki v4 and earlier, the concrete angle was reselected when an explicit angle identity was present, or the corner when corner was explicit; v5 rewrites both into numbers). There is no current `vary_seed`
input.

Explicit variation (the pair of amplitude small, medium, or large and
`variation_seed`) and variation as a refine element were retired on 2026-10-04
by the author's decision: after the focus was removed on 2026-09-27 it had no
axis to move, and the word was confusing next to refinement. Saved records of
works (lineage edges of kind `variation`, and the variation seed, amplitude, and
focus in history) are not rewritten and are kept only for reading. Their lineage
edge label is "Variation (retired)", and only old works show the variation seed
and amplitude in their provenance. New works do not write them. The core reads
and ignores a `stage15_variation` that a saved configuration or an older host
still carries, and never writes it. The pipeline variation that names a work's
edition (`variation_id` and the like) and the Score `variation` (sway) are
different things from this word.

The current Score and render identity domain is `rh3`. `rh2` is a legacy
domain for reading saved works and is not the current identity for new
generation. The history of reducing seven variation axes to one lives in
[CHANGELOG.md](CHANGELOG.md).

### 12.14 What the Renderer Owns

The Renderer performs a validated JSON Score into SVG. It realizes coordinates,
materials, sway, primitives, texture, and canvas ratio without inventing visual
content absent from Score. The current authority is the platform-independent
Rust `core/crates/inku-render` core; Python, Apple, and Android are hosts that
pass resolved options into the same core. The thin `render_engines/default/adapter.py`
bundles a validated Score and resolved options into one canonical JSON request,
calls the `inku-render-python` CPython wheel once, and receives SVG and metadata
together; `renderer.py` is a compatibility facade for existing Server callers
that need SVG only, not a second renderer. Android resolves Score, canvas, color
map, profile, and seed in its Kotlin host and calls the thin `inku-render-android`
JNI with the same coarse request (only `renderWithSvgLimit` remains of the JNI render calls; the unlimited `render` was removed, as were the Python wheel's `render_with_resources` and `pipeline_render_saved`). Inside the Rust core, dependencies flow in one
direction from host-neutral request/output types and the coarse `render` boundary
through deterministic seeds, performance planning, arrangement/placement/relation,
pure geometry, mark/stroke/surface/support, ground/presence layer/color resolution,
and SVG output—with no host SDK or Python runtime dependencies. There is no
Engine 40 Python implementation or runtime fallback (past Engine 40 corpora are
retained only as historical evidence), and Android has been integrated since
Engine 42 with no fallback to a Kotlin renderer. Native rasterization belongs to the
separate `inku-svg-raster` boundary; on Android it draws history thumbnails,
PNG export and images for the LLM. Android shows the drawing screen, full
screen, instruction editor and refinement/comparison candidates through the
display-only `core/crates/inku-display` (Skia), falling back to
`inku-svg-raster` only for works outside the shared support classes
(2026-10-06). The macOS work area, zoomed view included,
is rasterized for display by the separate `core/crates/inku-display` (Skia): it
rewrites compatibility points in memory just before display. That rewrite also ends a
mask around what it masks, when that is small
(2026-12-25; it only shortens drawing, and a mask whose content it cannot bound
stays as written). Neighbouring strokes of one paint under
one touch filter are filtered once as a group, and a filter that computes far more than it can
paint is drawn inside a clip around that (the author's decision, the same day; only the soft
edges where strokes overlap are not strictly what filtering each alone gives). A work outside
its support table, or one Skia cannot draw, is not drawn another way: the
display stops and records the cause (the author's ruling, 2026-10-06). On Apple
silicon, only the zoomed windows are drawn by Skia's Graphite (GPU) in a separate
process (`core/crates/inku-display-gpu`); when that process ends, the window is not
drawn and the cause is recorded (the author's decision, 2026-10-11). Neither changes the Render
Engine version, saved SVG, or the meaning of `rh3`. The resvg the core bundles (`core/vendor/resvg`,
used by the Android and macOS raster and by the Server and CLI PNGs of §2.1) carries the upstream
fix (#1157) that applies `feDisplacementMap`'s `scale` once and reads the displacement map
unpremultiplied (the author's decision, 2026-10-31). Before it, resvg applied `scale` twice, and a
PNG's displacement was `scale` times the screen's (Chrome, Skia). It also cuts the layers of the
groups inside a mask to the area the mask lands on, except where a filter is involved
(since `0.50.0+inku.2`), which speeds up the PNG of a work with many faint gouache or brush fills,
and cuts the layer of a plain blur in a clipped group to the clip and the blur's reach
(`0.50.0+inku.3`), which speeds up the PNG of a work with many digital (`computer`) fills. Since
`0.50.0+inku.4` it reads `feTurbulence` at the same place and with the same seed as the screens, so the
grain of a PNG is the grain on the screen. Since `0.50.0+inku.5` it also draws a filter in a turned or
skewed group on the same pixel grid as the screens, so the grain there is the same too. Since `0.50.0+inku.6`, a texture filter that displaces by a noise map, with or without a weak blur, is computed only in the cells around the mark, which makes the PNG faster without changing any pixel. Since `0.50.0+inku.7` it translates the drawing bounds to each nested layer’s origin and computes separate bounds from the size of each pattern tile. The SVG and the Render Engine version do not change.
The renderer writes `feTurbulence` seeds below 2^24 (render engine 116): browsers, Skia and resvg read a
seed as an `f32`, so larger seeds near each other become one, and past 2^31 all of them do.

The settings for reading an SVG (default font Liberation Serif at size 16, dpi 0, no languages, an empty style sheet) live in one place, `inku_svg_raster::svg_options`, and the Server's and CLI's PNG and the apps' rasters all use it (2026-11-07, the author's choice). They matter only for text an SVG leaves unstyled; the Server's PNG does not change.

Shared Rust owns Score structure and meaning. Python retains saved-format read compatibility, including finite actions such as a warned drop of an invalid legacy relation. Hosts must not add a visual event, composition anchor, density floor, or accent shape.
Compatibility exceptions for replaying old works are limited to those needed to keep them drawable (the author's decision, 2026-10-06). Retire host-side clamping of Score `at.region` to 0–1 and reordering of its bounds to preserve the old Server's appearance. Saved bounds reach the shared Renderer unchanged, including versionless Scores and editions before 0.10. Stored Scores below 0.10 are normalized once, retaining the original in an empty score_pre_coerce field; stored SVG remains unchanged. Replay does not promise byte-identical SVG or an identical appearance to the old Server's replay. Keep ordinary DDL numeric-range validation and the shared Renderer's performance-time coordinate resolution.
Renderer sway is bound to `render_seed` and does not alter canonical Score.

**Legacy `Score.presence` is retained as a storage format.** The renderer can still perform presence kind, strength, center of gravity, symmetry, gaze pressure, flock behavior, and contour density converted from human figures, faces, animals, or flocks by the legacy Stage 2 / coerce path. New works do not implicitly add presence from descriptions. When present, the renderer materializes presence as faint arcs, edge-shifted focus, asymmetric spacing, and contour-density pressure, avoiding fixed silhouettes such as stick figures, head-and-torso pairs, wing/tail marks, or identical oval rings.

The primitive vocabulary includes `polygon` for polygonal forms. Separate pentagon or hexagon primitives are not added—polygonal intent is represented by `polygon` with `sides=5-8`. Motion energy is expressed through paths, rotation, diagonal placement, wave trajectories, and asymmetry rather than simply multiplying count or density.

SVG export has four profiles:

- `display`: the default server-rendered SVG used for web display, history,
  PNG generation, and artifact rebuilds.
- `editable`: generated on demand from JSON Score and server-owned color catalog
  metadata, with stable ASCII IDs and layer-like groups for SVG-native editors.
  Non-digital solid fills retain a real base fill and standard SVG filter mottle.
- `compat`: generated on demand in the same way and restricted to a defined
  portable subset: a filter-free flat vector fallback without filters or
  clip-paths, which may simplify some effects for broad compatibility. Digital
  retains the lattice field, five dithered colors, and white scanlines;
  Oil retains shape and intensity through its existing filter-free paint passes
  without clipped width expansion. Pixel equality with Display or Editable is not
  promised. Marks inside a fill scope are fitted to it by cutting their shapes
  rather than with a clip-path. The cut splits the paint into horizontal
  trapezoids under a budget per scope (10 million of work, 200,000 output
  vertices and others). When the trapezoids run out of that budget and the
  scope is a convex polygon, the scope is done again from the full budget by
  cutting each outline of the marks by the scope's edges in turn and writing
  the outlines as they are (Sutherland-Hodgman; render engine 108, I-765). An
  outline cut by a convex region keeps its winding inside it, so the fill rule
  (nonzero or evenodd) is written unchanged. The new path uses only the four
  arithmetic operations and has its own work and output-vertex budget. Scopes
  the trapezoids fit are written as before. A scope that is not convex, or that
  the new path cannot fit either, still omits its instructions with
  `fill_clip_limit_exceeded`. When a cut fragment is painted with a
  `linearGradient` or `radialGradient`, the copy written for it turns
  objectBoundingBox units into userSpaceOnUse with the bounding box of the
  whole original shape, not of the fragment (following `href` templates and
  copying `cx`, `cy`, `r`, `fx`, `fy`, `fr`, `gradientTransform` and
  `spreadMethod`; up to render engine 107 a `radialGradient` could not be copied
  and its scope was omitted with `fill_clip_unsupported`).
- `live`: generated on demand in the same way, with editable's IDs and groups
  and display's texture filters and touch. It serves hosts that perform a work
  in time (drawing it instruction by instruction, moving groups): so that such a
  host can draw each instruction group (`instruction_NNN_*`) on its own and
  composite the groups in document order, the touch is applied to each
  instruction group (and to the plate tone where display touches it) rather
  than to the content group, over the canvas plus 2% on each side in absolute
  user-space units. Display's touch covers the same region (from render engine
  71; before, it was the content's bounding box plus 2%, which cut displaced
  pixels in a work of one thin line, say), so live's pixels differ from
  display's only by the small effect of touching each group apart. It is
  available from the render
  APIs (`svg_profile="live"`, `/api/history/{id}/svg?profile=live`), the CLI,
  and the Web's and Android's export menus.

The database stores only the `display` SVG in `history.svg`. Editable,
compatible and live SVG are **regenerated at download time** rather than stored as
additional database payloads. Sections 13.8 and 13.11 define performance and
render identity, while history lives in the
[render-engine version history](docs/spec/render-engine-history.md).

### 12.15 Saved Compatibility for the Old Sketch Layer (Stage 0.5, v2.9.38)

The following is historical context for reading old works. The normal pipeline does not rewrite a new description into sketch prose; it retains only previously saved sketch information.

An **optional layer** between the description and Stage 1.  A description as dense as a tanka is
more than Stage 1 can chew at once, so this layer rewrites it as **plain prose naming things** --
a sketch from life -- before anything downstream reads it.

The prose **stands in for the description at three consumers**: Stage 1, the plugin expansion
(deciding whether a plugin fires), and Stage 1.5.  **It does not reach Stage 2 or coerce**
(v2.9.41): **those two read the DDL alone**, because showing prose to a layer that runs after the
plan exists makes an addition traceable to something the author wrote indistinguishable from a
delivery of the DDL.  **The plugin's seed** -- what decides how many leaves, how many lines -- **is
the description**, not the prose: the same description resolves the same numbers however the prose
changes.  **The description itself is kept for saving and display.**  The work is what the author
wrote, not what the layer wrote.

This paragraph is limited to the pre-cutover legacy runtime and its historical
description. The typed pipeline's macro-meaning rule and seed source are
defined by §§4.5 and 12.11; source text or sketch prose does not return as a
typed macro seed source.

**One background guard was withdrawn** (v2.9.41).  It recognised "the user pasted a
machine-generated plan into the description box", and what it judged was the *provenance of a
string*; once the description no longer reaches coerce there is no provenance left to judge, and
keeping it misfires on the ordinary shape of a production DDL -- **54 of 604 dark-background works
fell to white with it, 1 without**.

**The granularity (`sketch_grain`) has two values**, `fine` (many short sentences, the default)
and `coarse` (fewer, longer ones), chosen per draw.  What differs is the cutting, not the total.
Redrawing with a different grain writes a `sketch_grain_change` edge into the genealogy; the same
grain stays a replay.

**When the layer fails the description goes to Stage 1 unchanged and the paint still completes.**
A failed attempt is not recorded as prose.  A saved work redraws from its stored prose without
calling the layer again.

**What the layer did is recorded on the work** (`sketch_state`, v2.9.43).  Absent prose can mean
**four different things**, so the state is written down separately: `fine` / `coarse` (the layer
ran and produced prose at that grain), **`fallback` (it ran and fell over)**, `off` (it was
available and the caller chose not to route through it), and `not_applicable` (this route never
calls the layer).  **`NULL` marks only a work drawn before this record existed; it is not a
synonym for "off".**  The column carries no default and is never backfilled -- filling it would
destroy the one fact it holds, that the work predates the layer's record.  **A single function
names the state, and every save path and every response goes through it.**

The layer must not emit words of feeling (design principles 3 and 7, section 13.3).  Its prose
names things, their placement and their state.  **It follows that meaning words absent from the
normalized DDL are the design, not a carriage failure** -- "night" travels as "fill the background
with black".  A gate that measures carriage by matching tokens reads that translation as loss.

### 12.16 The Description Is Where the Work Comes From (v2.9.44)

A description is not a record.  **It decides whether a plugin fires, what Stage 1.5 reads as
context, what seeds the plugin expansion, and which language the instruction is written in --
four things.**  A string that did not author the DDL is therefore never seated in the
description's chair: the description is the text the author typed, and no entry point offers a
way to paste a different one over it afterwards.  Redrawing an existing work with a rewritten
description (refinement) is a different operation, not a change of origin.

The prose-driven plugin firing, description seed, and Stage 1.5 context here
are limited to the pre-cutover legacy runtime. §§4.5 and 12.11 define the
typed pipeline's meaning and seed rule; this explanation does not restore
source text or sketch prose as a typed macro seed source.

**A description the cut empties is not accepted.**  Leading numbers and bracketed notes belong
to the author rather than to the drawing (v2.9.40), but **a description that is nothing but
those** would leave the layers below inventing a subject from an empty string.  The three
drawing routes (`/api/interpret`, `/api/paint`, `/api/paint/stream`) refuse it with 400, and
**a description that is only whitespace with 422**.  **The judgement takes two conditions**: an
empty raw description is already refused by another check, and judging the cut alone would
answer "only labels" to a text that carried no label at all.

**The route that draws an instruction sheet (`/api/compose`) carries no such guard.**  A work
authored straight in DDL has no description, and drawing a sheet without one is that route's
purpose.  **The description key is absent there rather than empty.**

**The gate at the entrance reads what the drawing reads.**  The length guidance on the
description field blocks no input (section 7.1), but **sending is judged on the text after the
cut**: a description that is labels from end to end cannot be sent.  This is not a second rule;
it is the drawing's own rule, moved to the door.

---

The shared Rust `plan_verified_stage15[_with_policy]` API takes the verified intermediate filter's result and the existing host canvas / color catalog context. Ordinary instructions and declared flat Macro Emits share one object-size / placement resolver. Omitted quantity resolves to eight for `line-up`, `scatter`, and `tile`, and remains one for `place`; source meaning stays omitted. Explicit positive integers through u32::MAX are preserved. Zero, out-of-range, unknown, conflicting, or qualitative quantities and missing required Macro arguments do not become eight.

Object size uses the canvas short edge independently of count, cells, or density. Delivered plans support all ten primitives: line, circle, ellipse, square, triangle, polygon, arc, cloudform, point, and free_line. Normal width or diameter is 6/25, a free line's length 11/20; ellipse / cloudform height is 3/5 of width, arc sagitta is 3/50, and point diameter is 3/250. Existing size factors and shape-specific anchors remain, and thinness does not change outer size. A large circle keeps diameter 9/25 at both four and eight objects, allowing overlap. Numeric geometry retains its exact decimal / Rational, basis, dimension, and provenance.

Shape constraints are optional meaning separate from primitive identity. Equilateral triangle remains triangle; regular square remains square; pentagon through octagon remain polygon. Core-head continuations preserve these constraints and their source ownership. Absent constraints add no null field to old canonical or source bytes. The ordinary triangle is an isosceles triangle with its apex above the base and normal width = height = 6/25. An equilateral triangle retains exact side s and the fixed height rule s√3/2 in the plan; only the final geometry boundary evaluates the irrational height. Ordinary square retains its 1:1 default but accepts independent WidthHeight through the existing square wire. A regular square requires equal sides. Polygons are regular, default to five sides, accept five through eight, and interpret Radius / Diameter as the circumcircle. Side count is distinct from object count.

The tall / wide constraints of Saijiki v4 and earlier (a description of saved works; v5 ordinary DDL does not read them) reach the same triangle / square / ellipse / cloudform consumer. Without numeric dimensions the long extent is 6/25 times the size factor and the short extent is half that. Explicit WidthHeight is preserved and checked for the requested ordering. Conflicts, regular plus aspect, and out-of-range sides stop or omit the original instruction / Emit with a diagnostic. Finite Japanese and English grammar includes 横に長い四角形, 一辺0.24の正三角形, 六角形, wide rectangle, and equilateral triangle. Triangle and square use the physical bounding-box center as semantic anchor and convert to Score top-left plus size. Polygon uses center / radius / sides. Numeric rotated vertices are checked at the final geometry boundary; named positions retain the existing regions and clipping policy. Ordinary DDL and declared flat Emits share the resolver: place / count one reaches actual Score, while repetition reaches a Ready plan without creating instances.

A scatter at a named position (up to Saijiki v4; in v5 a quoted position phrase or a numeric range is treated as the same range; including an omitted one) uses the range's physical axes as its domain and places the group centroid at the range's center (§18). A line-up of more than one mark runs on the chord that the line through the range's center, in its direction, cuts across the canvas (§18): a horizontal or vertical row uses the physical canvas axes as its domain and places the row's centroid at the chord's middle, and a diagonal row's domain is the physical canvas axes scaled by the chord's share of the short side. At a numeric position, non-Grid domains use the physical canvas axes and place the group centroid at the numeric anchor. A row between the two points of a numeric segment places its centroid midway between them, and its cell or step is the physical distance between the points over the count minus one (§18). Direction-omitted line-up is one vertical column when the named range is taller than wide in canvas fractions, and otherwise one horizontal row at equal-width cell centers. Tile uses columns=min(n,max(1,ceil(sqrt(n*W/H)))) and rows=ceil(n/columns) when W>=H; when H>W, the same rule starts with rows on the long axis, then columns=ceil(n/rows). It fills n cells in row-major order and resolves rows, columns, cell dimensions, and filled count. Numeric anchors translate the exact filled-prefix centroid; named Grid stays in its region without centroid correction. Scatter retains a uniform X/Y rectangle-sampling recipe followed by centroid translation, requiring the existing performance seed and original owner / instance ordinal at materialization. It does not substitute composition seed, run RNG, resize to fit, change count, or add repulsion or minimum spacing. For example, on 1200×800 / 800×1200 canvases normal circle diameter is 192 in both cases, four-object line-up spacing is 300 / 200, and eight-object tile is four columns by two rows / two columns by four rows.

Optional instruction / Emit `layout_direction` owns arrangement direction independently of entity `angle`. Japanese examples such as “中心に、横線を縦に三本並べる。” and “中心に、斜めの線を横に三本並べる。” share the typed entrance with “arrange three horizontal lines vertically at center.” and “line up three diagonal lines horizontally at center.” (these are the forms of Saijiki v4 and earlier; v5 ordinary DDL does not read row-direction words, and a row's direction is written with two points) Japanese particle evidence and English angle-row adverb forms separate the roles. Compiler-only parser aliases leave prompt, display, and legacy markers unchanged. Single-head continuation merges direction into the original entity; conflicting directions stop. Absent-field canonical and provenance bytes remain unchanged; a present field includes its meaning and complete source evidence.

Only line-up delivers direction into placement. Omission gives a vertical column when the named range is taller than wide in canvas fractions and otherwise retains the horizontal row; explicit horizontal uses the same formula while preserving its explicit identity. With t=(i+1/2)/n-1/2, offsets from the anchor are horizontal=(tW,0), vertical=(0,tH), rising=(ts,-ts), and falling=(ts,ts), where s is the horizontal extent of the diagonal's chord across the canvas (min(W,H) for a chord through the canvas center). Diagonals are physical 45-degree axes with downward-positive Y, never stretched to the canvas diagonal. Bare diagonal chooses one of the two axes using the attested optional composition seed (distinguishing None from Some(0)), original pre / expanded meaning, and original logical occurrence framed with a dedicated layout-direction role. Shape-angle selection, size, and count are unchanged. Variation / render seeds and source spelling do not select direction. Point accepts layout direction while still rejecting its own angle. Unsupported layout direction on Place / Scatter / Tile, or an unsupported identity such as rotated, is omitted as a field with its original owner, spans, and reason, retaining an instruction or Emit whose body, explicit count, action, and position remain valid without it. Direction is not repurposed as entity angle. Unsupported group / relation structures and other failures retain their existing omission units; an entirely omitted result stops in both modes. The existing Score entrance likewise never silently discards an unsupported field and reports complete success.

One plan per instruction / Emit retains exact count, resolved dimensions, appearance, angle, position, layout recipe, and source / generated origin. There are no count-proportional arrays, instance geometry, or duplicated Score instructions. For either legacy Stop or Continue input, recoverable blocking preserves typed owners, spans, reasons, and actual omissions at the smallest affected field or execution unit, returning the remaining plan. An entirely omitted result is never marked Ready. Unsupported fields, relations, and coordination are not silently discarded. The resource-aware materializer maps this plan to replayable recipes with Score 0.10 as the compact baseline, selects the minimum later version required by added fields, and checks demand before instance allocation against both hard policy and a caller-authorized operational budget. Current shipping limits are 400 total primitive marks, 240 primitive marks per expanded Score template, resolved count 2000, and 64 drawable templates, plus 4096 `logical_objects`, 128 `template_nodes`, 4096 `anchor_instances`, 4096 `transform_instances`, 64 `placement_instances`, and 64 `fill_instances`. Administrator control of the existing four limits and budgets saved by older works remain intact. When an explicit count on a standalone primitive exceeds the budget, the original Plan and source retain the requested value, while the Score receives the largest safe source-ordered prefix and resource diagnostics carry the requested count, executed count, and reason to display, persistence, and structured logging. Only a unit for which no instance can run safely, or a coordinated placement / Macro whose structure cannot be partially executed, is omitted at its typed boundary; independent later work continues. A saved Score snapshots the authorized policies but stores no self-reported demand; replay recomputes demand from its recipes. Existing Score wire, lowering outcomes, compiler execution success, and Score 0.9 default / legacy compatibility remain. The same `inku.geometry-resolution-policy.v1` attests this resolution. The normal Server, Web, and Android paths and saved compact Score replay use this shared materializer and local-recovery contract.

Render engine 97 checks transforms on non-square canvases and object boxes in short-side units and assigns omitted body diagnostics to the object instruction. An object counts once in `object_templates`; its contents count toward `template_nodes`, `primitive_marks`, and other resources. Redrawing saved works can reveal previously omitted transforms or objects.

Render engine 98 excludes clauses matching known machine-note templates when reading color from a legacy Score's color hint, using the remaining nuance and instruction color. Saved SVGs do not change; a redraw can correct a color previously taken from a machine note.

Render engine 99 checks an open arc's extent (a mark spanning more than eight times the canvas's short side is refused) against the stroke's sweep, using its endpoints and the quarter-turn points between them, rather than the whole circle. Works with shallow arcs, whose sagitta is very small compared to the chord and whose radius is large, can now draw. SVGs of works already drawable do not change.

Render engine 100 reduces the width-direction wobble of oil fills' bristle and mixed-color streaks before the width is stretched. Saved SVGs do not change; redrawing an oil fill gives somewhat calmer streaks.

### 12.17 Phrases and the Placement Record

The plan records `by: placer` with `stage: work_plan`, composition records `by: composition`, and laws record `by: law`. `refs` identifies the joint partner and `words_by: core` identifies a name supplied by composition.

**Orientation.** Write rotation in clockwise degrees, e.g. `rotated 30 degrees`. Use endpoints for lines and free lines. Legacy `with orientation` and `「右へ傾けて」（回転30度）の` remain readable. Empty parentheses omit rotation. Neither form creates placement requests or records.

**Meaning.** Points, ranges and segments in §12.4 inherit the acceptance, conflicts and meaning of numeric positions, ranges and endpoints in §18. Point placements allow clipping. For a single mark in a range, performance chooses within the region scaled to two thirds about its center. Segments retain order. Words survive only as `annotation` without delimiters. Equal numbers give identical `canonical_ast_bytes`, meaning digests and Score bytes under equal conditions, with or without words. Previously readable quoted ranges change provenance spans by the delimiters. Verify an old compiler lock against its original provenance separately from a new compilation. Quotes formerly interrupted by commas or を can acquire meaning. Point records and manual moves accept 1/3 and match it to 2/6. The placer may offer a range for an unplaced scene only when a trial compilation consumes that range.

Malformed points, ranges and segments (including paths) produce `invalid_numeric_position`, `invalid_numeric_range` and `invalid_numeric_segment`, respectively. All three block drawing of the sentence. Distinguish malformed points from legacy missing axes (`incomplete_numeric_position`). Empty parentheses mean omitted position. Core emits recoverable `placement_unplaced`. Placing marks and drawing lines use the central region. Lining up, scattering and tiling use the whole canvas. This creates no compiler hole. Host range readers must allow drawing point, segment and empty phrases without range errors. Retyping numbers in a quoted phrase bypasses range renaming (§12.6.3) and preserves every character inside the quotes. Changing the arrangement (§12.6.3) keeps quoted phrases fixed like places named in the description and leaves their range lexemes intact.

**Storage.** Core produces `inku.placement-record.v1` with `schema` and a `placements` array. The compiler ignores it, leaving the lock, compilation state and Score unchanged. Hosts supply `authoring.placement_record` for direct DDL and round-trip snapshot `placement_record` through saved context and work packs without new columns. Edited and newly placed children copy the parent’s composition and laws answers.

- `kind` is `point`, `range`, `segment`, `path` (alternating x,y pairs in vertex order). `words` holds the quote contents or words before a legacy range. `numbers` holds reduced fraction strings reread from print in x,y order, x start/end then y start/end, or start x,y then end x,y. `sentence` replaces the opening quote through the closing parenthesis with one U+FFFC in the original sentence. Omit unplaced and purely numeric positions.
- `by` is `placer` (optional `stage` of `write`, `review`, `place` or `work_plan`), `completion`, `author`, `composition` or `law`. Only records with `by: placer` or `by: completion` carry the reading provider and model in `reader`. Optional `words_by` is `core` only for core names. Optional `refs` stores the sentences and then-current numbers of figures used by the placer, without line numbers.
- Prefer `placement_record` over `completion_ranges`. Read `inku.completion-ranges.v1` as `range`, `completion`, no model, stripping just one pair around the entire words. Write new records only to `placement_record`. A legacy-only round trip loses other records but keeps numbers. Preserve unknown top-level fields and records with unknown kinds, writers or `stage` values. Treat unreadable records as absent and never infer records for old works. The legacy `completion_range_states` entry (the core's, the Server's `POST /api/pipeline/completion-range-states` and the JNI and UniFFI exports) was removed: no host called it, and a record's states are read through `placement_record`. Do not regenerate saved Scores, SVGs or frozen references. Older devices may miss new phrases, so Apple and Android must read them before Web selection opens.

**Matching.** Given settings, source, record and optional composition and laws, `placement_states` (`inku.placement-states.v1`) scans even unbuildable sentences and returns phrase, word and number spans in UTF-8 bytes and UTF-16 units, kind, current and recorded values, sentence number, overlay geometry, state and flags. Empty means `unplaced`. Match the rest one to one in these passes. Use source order each time, preferring the same sentence then record order for ties. Kind changes count as numeric changes.

1. Same words and numbers give `placed`.
2. Same sentence gives `words_changed` for equal numbers and `numbers_changed` otherwise.
3. Numbers alone matching give `words_changed`.
4. Words alone matching give `numbers_changed`.

Refresh matched sentences and drop unused known entries. Unmatched phrases are `unrecorded`. Draw changed numbers and unrecorded phrases as written. On `placed`, flag law records as `law_fitted` and changed reference numbers as `reference_moved`. Given a phrase index, `placement_rewrite` (`inku.placement-rewrite.v1`) uses `move` to edit only the numbers of quoted phrases or return `invalid_request`, and `bind` to record the current pair as `by: author` and restore `placed`. Hosts handle storage, calls, display and gestures without duplicating lexing, matching or geometry. `move` also accepts the start and end pointer locations and paper dimensions so core can compute translation. When the user drags a numeric rotation handle, core computes the angle in degrees about the object’s center and returns the rotated mark in the `overlay` field of the `move` response. `placement_states` returns current and recorded marks as fractions of each paper axis. `refit` takes a phrase index (all if omitted) and returns source and record. After lines change, only offer the law label and action when the text outside the phrase uniquely identifies the saved thing and changing position alone yields a stable fit. When moving an unrecorded phrase, keep its original values as an editor-only `drag_origin` and discard them at commit. Only explicit binding records an author decision. `pending` counts eligible targets with an allowed form under the supplied configuration. The Web client carries the unsaved record on each request.

The separate `ranges` list provides `body_span`, `valid`, `overlay` and `matches_name` for editing. An incomplete range without a phrase index has a null `index`. An unquoted named range has a non-null `fold_from` only when both name and bounds match the table. On a change of bounds, `move` follows the matching table name. Outside the table it replaces a table name with “the chosen place” or restores the author's original words. For text edits, supply the full text at focus as `opened_source` and the edited `source` and omit `numbers` and `drag`. Like execution, `pending` excludes consumed empty phrases by occurrence using `migration_placement`. Count unquoted ranges with words under the same conditions. The `name_span` excludes the legacy marker and the English article. Hide `marker_span` when folding. Preserve an edited name if it differs from the original and is neither a table name nor “the chosen place”. Otherwise restoring the original bounds restores the original name. For unrecorded phrases, typed edits take the `drag_origin` words and numbers from the source at focus. A phrase matched to `drag_origin` is `numbers_changed` while displaced and `unrecorded` at its original numbers even if its words have changed. Neither counts toward automatic placement. Supply `opened_source` for text and drag edits of range bounds. Do not call `move` for a name-only edit.

A law entry stores the law code `law` and thing number `thing`. Line deviation is the larger endpoint displacement in short-side units. Cards apply to layers with placement words. Each resulting sentence keeps the original words with its own numbers and law flag. Editing words repositions only that sentence. Discard a color change if the exact phrase cannot be restored. The derivation property `copies_composition_record` copies the parent’s composition and laws answer without rereading its description. History treats this saved copy as neither the child’s own composition nor a source of inheritance. DDL edits and repositioning stop display inheritance. The placer numbers sentences from one, excluding titles, canvas ratio declarations and blank lines. A missing reference sentence also sets `reference_moved`. Never reconnect by numbers alone. New completions record the completing model as `reader` and clear the previous writer’s fields.

**Placement.** Hosts supporting placement include `supports_place_words: true` in the `visible_normalized_ddl_committed` acknowledgment. The Server does so for Web actions too. When absent or false, the core requests no placement call. It draws unplaced phrases at the default position with `placement_unplaced` and keeps the current numbers when words change. Neither the automatic attempt nor the one after migration is consumed. The declaration is not saved in the work. `inku.placement-prompt.v1` uses structured output, the drawing model and the writing temperature. Use `placement_retry` or fall back to `stage1_retry`. The stage is `placement`. The effect `place_words` returns `words_placed`. Its events are `words_placed`, `placement_fallback` and `placement_skipped`. Direct DDL automatically sends only `words_changed` and `unplaced` with an allowed form. Explicit placement accepts any state. Skip calls without targets. One `place_words` call carries aspect ratio, full instructions with numbered placeholders replacing target parentheses, targets in source order with core `allowed_placement_kinds`, and `placed` geometry of other settled sentences. Omit target-derived geometry, description, reading, composition and laws, Score and image. Supply box, center, angle and circle radius for single marks, endpoints for lines, arcs and free lines, only boxes for groups and single-mark ranges. Omit sentences without numbers. State the units in the prompt. Express `box`, `center` and `ends` as fractions of each canvas axis, `radius` as a fraction of the shorter side and `angle` in clockwise degrees.

A path can consist of coordinates alone. For two points or a path, an unquoted name may precede the parenthesized coordinates, just as for a range. Add `path` to the placement prompt and schema only when a target permits a standalone row of two or more marks. Other actions give `unsupported_numeric_segment`. Include intermediate points `via` for lines, arcs and free lines in axis fractions only when performance conditions are known and the stroke is independent of the targets. In `words` writing and review, retry a path with over 16 points once within budget. If still over, empty the parentheses and keep the wording and sentence. The placer rejects excess points with `too_many_points` and adjacent duplicates with `same_point`.

Match `placements` reply IDs (`id`) exactly and validate permitted `kind`, `numbers` arity, values, ordering and nondegeneracy before and after rounding. Allow `unplaceable: no_place` only for words specifying no position. `refs` uses one-based sentence numbers excluding titles and points to another settled sentence or earlier resolved target. A reference to a sentence without a position, such as the paper or the ground, is dropped without rejecting the answer and is not recorded. For a sentence whose shape cannot be measured, such as a word call, the reference stays when the record can follow a position phrase or numbers in it and is dropped otherwise. References to the target's own sentence, a sentence with a phrase still waiting for a position or a nonexistent sentence are rejected with `reference_not_placed`. Link dependencies and recompile after each tentative acceptance. Reject new blocking diagnostics on targets and new global problems such as resource overflow. Exclude dependents of revoked answers, retain successes and retry rejected targets alone once within budget with reasons in `placement_feedback`. Rejection codes are `too_many_points`, `kind_not_allowed`, `out_of_canvas`, `empty_range`, `same_point`, `reference_not_placed`, `new_diagnostic` and `schema_violation`.

For direct drawing, call failure or rejection records `placement_fallback`, keeps numbers or emptiness and draws. For each such event the Server logs one `placement_refused` line with only the execution id, the refused target numbers with their reason codes and the number of targets, never any text or answer. Preserve state and try again next time. For explicit placement, return reasons without a child on call failure or total rejection. Success creates a `placement_change` child with target indices and previous and new models. Placement, fitting and manual moves write only changed components inside target parentheses, preserving words, surrounding bytes and untouched components exactly. Save by CAS against the original version and update records only after acknowledgement.

## 13. The Design of Sway

Sway is intentional.  DDL does not attempt to eliminate all model or
renderer sway.  It uses sway as part of the medium, while keeping the
score, schema, and renderer boundaries explicit.

### 13.1 Sway Is Not Randomness

Sway is not simply randomness.

- **Randomness**: disorder. What happens cannot be predicted.
- **Sway**: fine movement inside order. The core intent holds still while the surface moves.

The bend of a bonsai branch is sway. It is not a tree that grew at random: a
gardener decided the basic form, and nature moves the detail from there. Reciting
a tanka is sway too. The 5-7-5-7-7 form does not change, but the pitch, the
pauses, and the breath differ every time.

DDL's sway is sway in this sense.

### 13.2 The Three Roles Sway Plays

**Role 1: it minimizes the author's intervention.**
Sway made only of numbers and motion words carries no feeling and no intent.
"Chance" makes the final decision in the author's place — the same structure as
LeWitt writing the instructions and then leaving them to the draftsman's hand.

**Role 2: it guarantees that the output happens once.**
The same description yields something different every time. The description
remains; the output disappears. This structure is what makes the metaphor of
performance real rather than decorative.

**Role 3: it makes room for the viewer.**
A perfectly mechanical output is finished. With sway, there is room for the
viewer to read the sway as meaningful — the way a Rothko color field is not
perfectly flat but holds a faint movement.

### 13.3 Motion Words and Emotion Words

In anything written about sway, **motion words and emotion words are kept
strictly apart**.

**Motion words (allowed):**

```
swaying narrowly, undulating loosely, swaying tightly, bleeding
```

These describe physical movement. They are behavior observable from outside.
They describe how the work behaves, not what the work is worth.

**Emotion words (excluded):**

```
swaying beautifully, swaying delicately, swaying gracefully, swaying boldly, swaying violently
```

These are the writer's subjective judgment — an intervention in the work. They
run against DDL's principle of excluding emotional vocabulary.

**The boundary (left to the LLM's reading):**

```
slightly, a little (degree expressions, but leaning toward feeling)
```

In tanka too, "a beautiful flower" is judgment while "a flower swaying in the
wind" is observation. DDL judges by the same distinction, and the finite typed normalization of filling
the plan is what decides the boundary case.

### 13.4 The Three Layers of Sway

Sway arises from three layers. Priority runs **plugin > motion word > material**.

```
[sway inherent to the material]  (always present; the writer does not think about it)
  the natural sway of pencil, brush, chalk and the rest

  ↓ overridden when the writer specifies

[sway named by a motion word]  (the writer can write this)
  swaying narrowly, undulating loosely, swaying tightly, bleeding

  ↓ overridden again when a plugin is named

[sway caused by a phenomenon, via the Nature plugin]  (called explicitly)
  Nature.風 (wind), Nature.うねり (swell)
```

The three layers match the way bonsai is thought about:

- the **material** (the species) has its own nature
- the **gardener's hand** enters (motion words)
- **the environment** (wind, season) is laid over it (plugins)

**Thinness is a dimension, not a sway** (engine 16, v2.9.3). It does not belong to the layer where `weight` carries the sway inherent to a material. A tool has a thinness as its default, but thinness itself is a dimension the writer states independently, and it falls **outside the three layers** (material, motion word, Nature plugin). It has two steps on the thin side and two on the thick side. `Instruction.thinness` (`fine` / `extra_fine` / `thick` / `extra_thick`) carries it. **The principle gains no exception; thinness is placed outside the three layers instead.**

The thin side scales the tool's default width (`fine` 0.6, `extra_fine` 0.35, with a floor of 0.5).
The thick side is not a ratio but a width per tool, since how wide a tool can go is a property of the
tool. Widths are thousandths of the short side; reading the short side as an A3 sheet (one unit about
0.3 mm), the default widths of the fine tools match the physical tools. `extra_thick` is the broadest
mark the tool makes on that scale, and `thick` is the geometric mean of the default and `extra_thick`.

| Tool | Default | `thick` | `extra_thick` |
|---|---|---|---|
| silverpoint | 0.5 | 0.9 | 1.5 |
| pencil | 1.5 | 3.5 | 8 |
| pen, digital, technical pen | 2 | 3.5 | 6 |
| chalk | 3 | 9 | 25 |
| oil pastel | 7 | 14 | 30 |
| gouache | 3 | 8 | 22 |
| watercolor | 5 | 15 | 45 |
| oil paint, painting knife | 12 | 27 | 60 |
| etching | 2.6 | 3.9 | 6 |
| rotring (saved Scores only) | 1 | 2.6 | 6.7 |
| crayon (saved Scores only) | 4 | 9 | 20 |
| fine brush (saved Scores only) | 3 | 6.7 | 15 |
| thick brush (saved Scores only) | 8 | 20 | 50 |
| burin (saved Scores only) | 3.2 | 4.7 | 7 |
| drypoint (saved Scores only) | 2.6 | 3.9 | 6 |

A Score with the thick side is Score version 0.16.0. Gouache is drawn as the fine brush, with only its thick side widened to the thick brush's default (8) and beyond (22). Etching has drypoint's widths (Saijiki v3, render engine 95).

The finite visible DDL forms are Japanese `細い` / English `thin` for Fine,
Japanese `ごく細い` / English `very thin` for ExtraFine, Japanese `太い` /
English `thick` for Thick, and Japanese `ごく太い` / English `very thick` for
ExtraThick. The shared compiler keeps all four as typed identities independent of source spelling and carries them from supported direct
instructions and flat Macro Emits through the common lowerer into the existing
`Instruction.thinness`. Omission remains `None`; no open-ended degree synonym is inferred.

Saijiki v4 displays four width words in the widths category (author's ruling, 2026-11-17, replacing the 2026-07-29 ruling).

#### Wild (engine 12; its reach in engine 14)

Opening a work takes the stroke limit from the tab default, or off if it has no value. The work's recorded value appears only in its information (the conditions strip).

The Web keeps a default for Lift the stroke limit for each tab in the user's drawing settings, using off when no value is set. Changing the input choice does not change the saved default. Refinement, lineage and instruction edits use the work's recorded value, or off if it was not recorded. Instruction editing and “Change the placement” offer no switch (the author, 2026-11-19). New drawings from images use off. For new Server runs, color arrangements, ground changes, touch changes and repositioning, omitted or null `wild` means off and explicit true means on. Replaying or fitting a saved work as it stands uses its recorded `render_wild`.

**Separate from the three layers, one switch lifts the ceiling on the performance itself.** The UI calls it 筆致制限を外す — Lift the stroke limit (lit, the limit is lifted; the author renamed it from 暴れる, Wild, on 2026-10-27; the Web's next-work conditions put it on the `Options` line; Android and macOS use the same name). This document still calls it wild below.

- **One switch for the whole work**, not per stroke and not per tool. **In engine 12 it reached only the line primitive** (circles, ellipses, triangles, squares, polygons, arcs, fills and hatches came out byte-identical with it on). **Engine 14 extends it to contours, arcs, fills and hatches**, so the implementation now matches the description
- **It removes only the amplitude ceiling and the ban on self-intersection.** Endpoint pinning and determinism hold when it is on: the same Score, the same seed, and the same state render the same SVG every time
- **It is recorded and replayed.** Stored as `render_wild` beside `render_seed`, and included in the edition identity (`rh3`). **The same Score performed wild and performed plainly are different works**
- **It is a multiplier on a tool's habit, not a source of one.** A tool whose wobble terms are zero (a saved Score's `rotring`) does not move when it is on. **A machine has nothing to unleash**

This sits in a different layer from the score. The compiler and the intermediate filter fix the score deterministically; wild leaves the score alone and widens the performance. (Layer responsibilities are in §12, and version rules are in §2.1.)

### 13.5 Weight Decides the Quality of Sway

The technical pen takes no hand stroke or paper displacement and does not mix the resolved color. Hatch and crosshatch have constant width and spacing, with a 75-degree crossing angle. A faint fill has opacity 0.30, leaving the paper visible. Explicit sway and waves can be drawn while keeping endpoints fixed. In a mixed Display work without fill scopes, each contiguous run of older marks on either side of a technical pen receives a shared displacement (render engine 112).

Sway has quality, not only quantity. In DDL the weight — the material — decides
that quality implicitly:

| weight | quality of sway | character |
|---|---|---|
| silverpoint | almost_none | almost no sway (exact). The thinnest line a hand can draw (0.5px) and the one that wavers least. Pruned from the vocabulary in v1.92 under the name `hair`, and returned in v2.7.9 renamed silverpoint. A one-time Server migration changes `hair` in saved old Scores to `silverpoint` |
| pencil | perlin_fine | Perlin-leaning (the continuity of a hand), faint secondary lines, fine grain |
| pen | perlin_minimal | slight Perlin. The standard reference line |
| technical_pen | none | Constant-width lines preserve resolved position and color, stop at butt ends, and retain dash gaps. Flat fills use the chosen color. |
| chalk | perlin_plus_noise | Perlin plus powdery scratchiness, blur |
| oil_pastel | (a medium's own drawing) | thick, opaque waxy and oily rubbing. A line of edge and core, a face of short strokes ("The media of Saijiki v3" below) |
| gouache | perlin_strong | drawn as the fine brush (brush_thin); only its thick side is wider (§13.4) |
| watercolor | (a medium's own drawing) | translucent overlaps, pooled edges, granulation and blooms ("The media of Saijiki v3" below) |
| oil_paint | viscous_ridges | oil paint: loaded broad strokes, sparse bristle marks that keep the selected color's hue, and overlapping paint strokes across filled surfaces suggest impasto. A streak of another color in 12% of its passes (render engine 95) |
| painting_knife | (a medium's own drawing) | each pull one mark, piled and spread, with ridges, edges and dry streaks ("The media of Saijiki v3" below) |
| etching | (a medium's own drawing) | bitten lines of even width, round ends, shading by layered lines ("The media of Saijiki v3" below) |
| computer | periodic_quantized | it sways, but **it repeats without error**. Integer-period sine and rounding to a lattice. The material is what sampling leaves behind (see "engine 13" in the [version history](docs/spec/render-engine-history.md)); lines, arcs and contours are drawn by its cells alone, without a body (render engine 84, see the paragraph below) |
| rotring (saved Scores only) | almost_none | uniform width, square ends, a hard drafting line |
| crayon (saved Scores only) | rubbed_noise | rubbing, short breaks, granular gaps |
| brush_thin (saved Scores only) | perlin_strong | thin brush track, secondary lines, density variation |
| brush_thick (saved Scores only) | pressure_blur | thick pressure, rubbed secondary lines, light blur |
| burin (saved Scores only) | almost_none | a hard, certain engraved line. Round ends, no texture filter |
| drypoint (saved Scores only) | burr_noise | bleeding and scratchiness from the burr. Its own burr treatment |

The six values Saijiki v3 (§3.3) retired remain only to replay saved Scores, and their drawing is unchanged. DDL does not reach them.

Reference §6 is the source of truth for the numeric characteristics (stroke
width, opacity, dasharray, presence of a filter).

A dotted, dashed or dash-dot line of a hand tool is the solid stroke, performed with the same seed, cut along its length (render engine 114). Its place, sway, width and random draws are those of the solid line, and no band, secondary line, ridge, pooled rim or grain stays in a gap. No thin geometric line is added. Contours of closed shapes and arcs are cut the same way; fills and surfaces are not cut. The lengths follow the stroke's width w (on a short side of 1000): a dot is max(4+0.7w, w), the gap after a dot max(12+0.5w, 1.4w), a dash max(26+w, 3.5w), the gap after a dash max(16+0.6w, 1.6w), and dash-dot repeats a dash, a dot's gap, a dot and a dot's gap. The pattern is stretched or shrunk as a whole so that an open line begins and ends with paint and a closed one carries whole periods. A line so short that the pattern would shrink below 0.4 is drawn uncut. The shapes themselves are cut, with no mask or clip added, so the gaps lie at the same places in every SVG profile, on every screen and in 3D. The technical pen and the rotring keep their own dash patterns, and a point, being a dot already, is not cut.

A digital line, arc, free line, closed-shape contour or point draws no body: it is drawn by cells of the canvas's one lattice alone (the short side times 0.018, an 18px cell on 1000px; render engine 84 brings back engine 13–40's material, the remainder of sampling, and drops the body). Each point of the drawn path is rounded onto the lattice, and a cell in the mark's color is laid in the cell it is rounded into. The drawn path's points are the stroke's own points for a line or contour without variation or connection, and, for a varied or connected line, its centerline taken again along its length at the same number of points, both ends included. A cell's tone is in proportion to how far the rounding moved the point (0.45 at half a cell, the most), with a floor of 0.15; a point the rounding does not move, such as an end or a corner, is toned by its own distance from the cell it is rounded into, by the same rule. Where two consecutive cells leave a cell or more between them, the cells on the straight run between them are laid at the mean of the two tones, and a closed shape also joins its last cell to its first. The cells do not take the stroke's opacity, so neither intensity (`faint`, `dense`) nor an arrangement's fade reaches a digital line, arc or contour. Thinness only changes how far the mark sways, not the cell size. The thin line of a dotted, dashed or dash-dot style is drawn as before, and the digital fill uses the same lattice (render engine 96). The values are in the reference's `weight_properties.computer_cells`.

#### Tool-specific fills and intensity

Closed fills carry the selected tool's texture. From Score 0.3.0 onward, `surface_intensity` is `normal` (the default), `dense`, or `faint`; the normal value is omitted from serialized output. Intensity also reaches marks other than flat fills (lines, arcs and textured surfaces): `faint` multiplies the tool's opacity by 0.55 and `dense` by 1.35 (up to opaque). A Score carrying intensity on a mark other than a flat fill is 0.17.0 (render engine 72). Intensity does not reach a digital line, arc or contour, which is drawn by lattice cells alone that do not take the tool's opacity (render engine 84). Saved Score 0.1.0 / 0.2.0 / 0.3.0 keep their original version when read and written. Direct DDL and Macro use the same lowerer, and repeated plans retain intensity in their appearance before materialization. Changing intensity does not change the selected color identity or the seed that determines shape and stroke geometry.

| Tool | Fill appearance |
|---|---|
| Silverpoint / pencil | Fine, quiet silver traces; broad side-of-lead pencil rubbing. Dense pencil reduces gaps, while faint pencil suppresses dark overlaps |
| Pen / rotring | Slight ink variation for pen; even, hard drafting ink for rotring (saved Scores only) |
| Chalk / crayon | Chalk is powder caught on the paper's tooth over a thin film of powder, so the ground never shows through bare (render engine 85; the paragraph below); wax rubbing with greater coverage for crayon (saved Scores only) |
| Gouache / thick / fine brush | Slightly bowed brush bands. Follow the streak direction below, otherwise choose a direction within ±60° of horizontal by seed. The gaps between bands are still painted at 0.92 in normal, so at most 8% of the ground shows through; dense uses 0.96 and faint scales the whole deposit by 0.55 (render engine 68). Over them lie darker bands of the same colour, turned 6° from aligned bands or 35° otherwise (render engine 88; see below). Gouache uses the fine brush's tile. The thick and fine brushes are in saved Scores only |
| Etching / burin / drypoint | Etching is fine parallel lines whose direction and spacing change face by face, their width shifting towards one side, crossed only on the heavy side of a dark face ("The media of Saijiki v3" below). Sharp, controlled engraved lines for burin; soft, furry black lines for drypoint. Irregular placement breaks the visible repetition. Burin and drypoint are in saved Scores only |
| Watercolor / oil pastel / painting knife | Watercolor is a pale wash with granulation and blooms, its colour pooled inside the edge. Oil pastel lays short, slightly bent strokes along a flow whose direction turns slowly. The painting knife lays slightly bent flat planes, the larger first ("The media of Saijiki v3" below) |
| Oil paint | Broad paint tracks following the streak direction below with sparse bristle marks in the pigment's own hue. Dense adds and strengthens marks and simplifies them; faint makes deposited paint translucent. A faint fill of a closed shape or a point multiplies the whole face's opacity by 0.55 so the paper shows through, and leaves the edge as dark as it was (render engine 115) |
| Digital | Lattice cells use five dithered colors turned toward cyan above and pink below, with white scanlines and a soft glow. Dense lowers brightness; faint raises it |

A chalk fill (closed shapes and points) is drawn as powder that catches on the peaks of the paper's tooth and skips its valleys (render engine 85). The tooth is a fine, even field set by the work's render seed alone, so every chalk fill of a work reads the same tooth. Its weight is 0.6 times the support's roughness (`tooth`: paper 1.0, drawing paper 1.4, canvas 2.4, and so on). The hand lays the fill in two crossing passes whose pressure runs in bands (weight 0.2). The powder of each pass follows a straight line of the weighted tooth and pressure (slope 9; intercept −4.05 normal, −3.6 dense, −4.6 faint), and the two passes pile up (1−(1−a₀)(1−a₁)). A thin film of powder (0.35 normal, 0.45 dense, 0.20 faint) lies under the piled powder, so the ground never shows through bare. The tooth and the pressure are mixed as alpha-only images, because SVG's arithmetic works on premultiplied colour. Chalk lines and contours are unchanged. The values are the reference's `weight_properties.chalk_fill`.

A faint flat fill of a closed shape (circle, ellipse, square, triangle, polygon, cloudform, crescent) applies its *sabaki* to the face only (render engine 83). The face sits inside the tool's density (the rotring's opacity; the grain filter for pen, pencil, silverpoint, crayon and chalk; the mask for gouache, the fine and thick brush, burin and drypoint; opacity in Compat), and the edge is drawn after the face, outside that density, in its usual shape and at the opacity of the same tool's faint empty shape (the tool's line opacity × 0.55). A faint rotring or technical pen face is at opacity 0.30 (formerly 0.55). The face is clear and see-through with an edge standing over it, so the flat *omote* with the faint *sabaki* draws a transparent or translucent, glass-like shape. With the edge inside the density it was grained, masked or dimmed together with the face, and no edge darker than the face came out. Points, oil paint and digital, and flat fills at normal or dense intensity, keep the edge inside.

**Streak direction.** Sweep, brushmarks, saved washes and hand-applied flat fills such as gouache, thick and fine brush and oil paint use the shape on paper after instruction rotation and group transforms. Measure the principal axes of the entire face, including any part outside the paper. At a length-to-width ratio of at least 1.5, follow the long axis. Otherwise, if the visible area exceeds 30% of the paper, follow the horizontal. Vary either direction by ±6° using the `fill-angle` seed. Other faces keep their previous seeded directions. From Render 131, a turned square, triangle or polygon that shows more than 30% of the paper, has a side ratio below 1.5 and has two or more sides lying inside the paper for half their length or more follows its side nearest the horizontal instead of the horizontal (it stays horizontal when the two sides on either side of the horizontal differ by a degree or less). Also from Render 131, the streaks of a curved band with width (gouache, the thick and fine brushes, oil paint) take no single direction and bend along the road. This applies to bands and rings whose road turns more than 20 degrees from its mean axis somewhere; on a closed road each row of streaks starts at a different place.

Each brush defines one seamless band tile per document (320 for the fine brush and 512 for the thick brush, per 1000 of the short side; gouache uses the fine brush's), and every fill refers to it rotated and offset about its own center, so a further fill adds only two small pattern and mask pairs (the light and the dark bands). The faces of lines with their own width refer to the same tile, and the tile is defined even when a picture has no other fill (render engine 129). The brush direction comes from band geometry rather than noise: when this was chosen (render engine 68), resvg 0.48 did not carry a group rotation into feTurbulence. Since 0.50.0 it does. Compact shared patterns, masks, and filters carry grain and line textures; oil paint uses filter-free paths. Oil fill width and spacing are three times the baseline. One oil interior fill lays down at most 24 loaded passes, and all oil interior fills of a work share a budget of 120 passes (at least 3 each), widening the passes of a work with many large oil fills so its SVG stays bounded (render engine 67). Bristle marks are the selected color moved in OKLCH, never darkened towards black or mixed with white: a dark mark steps lightness by −0.045, scales chroma by 1.06 and turns the hue up to 4° towards cool (250°); a light mark steps +0.030, ×0.94, up to 4° towards warm (75°); dense, lines and arcs use −0.070, ×1.08, 5° and +0.045, ×0.92, 5°. A color sRGB cannot hold keeps its hue and lightness and gives up chroma, and a pigment below chroma 0.025 gets a faint cool or warm tint (chroma 0.008). Pass-to-pass variation uses the same space: lightness ±0.008, chroma ±4%, hue ±1.5°. Each pass carries 2–4 marks (dense 3–5) at seeded places and widths (0.012–0.03 of the pass width, 0.024–0.05 on lines and arcs), starting and ending within the pass and thinning away at both ends. Marks are not paired, except that dense adds at most one light partner per pass on the side facing an upper-left light. Where a pass narrows below 35% of its median width the marks thin away. An outline carries at most two marks, besides a dense partner (render engine 75). An oil fill pass takes none of the hand line's single-sample events (a catch, a fade or a correction): a fill lays its passes side by side and widens them threefold, so one event pinched a pass into an X or kinked its marks into a Z. Oil lines and outlines keep their events as a habit of the hand (render engine 78). An oil fill pass draws its wander (the noise behind its sideways and width variation) against the brush's size rather than its own length: the noise spans eight pass widths, a shorter pass uses only part of it, and a longer pass keeps drawing it along its own length. Measured by its own length, a short pass packed the wave into a few samples and kicked sideways at each one, so once the fill widened it threefold its marks turned into a jagged line (render engine 79). Dense simplifies the mark banks within 0.25 per 1000 short-edge units before widening; faint applies opacity 0.54 to each paint stroke. The base and outline are not widened. Compat preserves its filter-free, clip-free approximation: Digital retains the lattice field, five dithered colors, and white scanlines, while Oil retains shape and intensity through its existing paint passes without clipped width expansion. Compat does not promise pixel equality with Display.

The drawing hand no longer draws one shape as one even face and one band (render engine 88; the four parts the author chose on the prototype sheets).
- **Brush fills in light and dark**: a gouache, thick or fine brush fill (outside Compat) keeps its 0.92 floor and lays darker bands of the same colour over it. They use the same tile, turned 6° from aligned light bands or 35° otherwise and offset by their own seed, with no floor, at opacity 0.6. The darkening follows the colour's relative luminance Y: 0.72 at 0.45 or below, 0.94 at 0.95 or above, and a straight line between, so a white face stays white and still shows its bands.
- **A thin wash under a texture**: a closed shape with a texture word (sweep, brushmarks, grain, stipple, hatch, crosshatch, mezzotint and the like) and no fill lays a thin wash of its own colour under its texture marks (0.12 normal, 0.18 dense, 0.072 faint).

**Grain, stipple and aquatint (render engine 104).** Grain is directional strokes broken by paper tooth: SVG feTurbulence is cut at a quantile for the coverage, at 0.6 of the tool's line opacity. Editable and Compat use a flat tone without a filter. The face named aquatint draws a mezzotint: fine light specks of paper in a deep tone, with light burnished toward the upper left. Stipple thins a jittered grid of equal round dots, 0.8 mm in diameter on a 30 cm sheet (half for fine, twice for coarse). Coverage slopes from 0.35 times the mean at upper left to 1.65 at lower right; the mean is 0.22 times the square root of the packing factor. Display and Editable lay tiles from the canvas origin, 6 cm times the fineness size factor on each side, shared by faces of the same colour, fineness and packing. Eight layers divided by dot rank make eight tone steps. Faces with fewer direct dots than a quarter of a tile and Compat use direct dots; above 24,000 per face the dots grow to preserve coverage. Noise periods have a 0.33 mm minimum because renderers calculate noise in canvas units. This paragraph supersedes the historical descriptions of these three faces under engines 89 and 90 below.
- **Irregularities follow length**: stroke events (catch, fade, correction) and paper responses (bleed swell, tooth skip) arrive at their rate per 40 samples (about 0.8 of the short side), not per stroke. Their caps are 1/12 (at least 2) and 1/8 (at least 3) of the sample count, so a long line has more of them and a short one fewer. A stroke keeps at most 257 samples (129 before). From render engine 117, a fade on a line or outline depends on the sample width just before the fade, measured with the shorter side of the paper set to 1000. It retains 4% of the width through 4, rises smoothly to 100% at 16, and keeps the full width thereafter. Fades on fill and surface strokes still retain 4%. From Render 130, broad lines and rings hold back the swell of a catch and the sideways kick of a catch or correction: unchanged up to a width of 0.4% of the paper's short side, none from 1.6%, and smoothly less between.
- **Fine brush and pen edges**: the fine brush and the pen also have a texture filter that roughens the edge (displacement 0.6 and 0.35, `baseFrequency` 0.45 and 0.8). Gouache uses the fine brush's filter. Reference §6 `texture_filter` is authoritative for which tools have one.

**How a texture is laid (render engine 89, DDL 24).** A named texture (sweep, brushmarks, grain, stipple, hatch, crosshatch, aquatint) reads the Score's `surface.density` and `surface.scale` as their distance Δ from the default, 0.35 for both. The density multiplies its marks: 4 times at 0.85 and a quarter at 0.05, exponential between (4^(Δ/0.5) above the default, 4^(Δ/0.30) below). The scale sizes one mark: twice at 0.90 and half at 0.05 (2^(Δ/0.55), 2^(Δ/0.30)), and divides the count by that factor squared, so the area covered stays the same. In a sweep and in brushmarks the density lays the bands closer without changing their width (never under 6 px), and the scale widens the bands and their spacing. In hatching and crosshatching the scale grows the lines thicker and wider apart, and the density lays them closer (never closer than 2.2 line widths). A texture with `filled` (the underlayer word underpainted) lays the tool's fill under it instead of the thin wash, and lays its marks over the fill 45% toward white when the fill's relative luminance is under 0.45 and ×0.62 darker otherwise, twice as strong (up to 0.75). The marks' seed reads the instruction with the density and scale at their defaults and without the fill, so a fineness or underlayer word does not move the marks or turn the bands. Wash, bleed and paper grain, which only saved Scores hold, read their fields and seed as before. A texture at the default fields draws as in render engine 88. Old Scores (DDL engine 45 and before, and works without a recorded engine) draw differently when redrawn where they hold a named texture together with a fill (now underpainted) or at a density or scale off the default (now at the new factors); the saved SVGs do not change.

**Grain and sweep faces (render engine 90).** Grain lays, over one tile as large as the face, the same count of marks per area as the fixed tile did, uniformly at random, and keeps those inside the contour or within the marks' reach of it (marks keep their size of 0.55 to 1.65 and opacity of 0.45 to 1). The 0.08-unit tile before repeated the same arrangement, and the marks lined up in a lattice (the author's remark, 2026-10-22). Each of the two sweep passes on a closed shape varies by ±8° around the streak direction above. A sweep draws the bands of one pass opaque in one group (the streaks after the bodies) and applies the opacity (the surface opacity × 0.5 × 1.2) and a filter, the tool's displacement with a blur of 3 for the thick brush, 1.5 for the fine brush (and gouache) and 2 for the other tools per 1,000 units of the short side, once to that group. Bands of one pass no longer darken where they overlap; only the overlap with the second, turned pass does. A mask of the face's contour, roughened by the tool's filter, cuts the passes, so they stay inside the outline (Compat adds no mask). Before, each band's opacity built up in steps wherever bands overlapped, the steps' edges read as kelp-like stripes, and the bands' ends and corners and the filter's displacement crossed the outline (the author's remark, 2026-10-22). The factor 1.2 was calibrated on the author's Build 1309 batch to keep the mean tone inside the faces. Saved Scores' wash and paper grain, stipple, hatching, crosshatching and aquatint do not change. The bleed word still wraps the outline and the face and spreads beyond them. Saved SVGs do not change.

**Brushmarks faces (render engine 91, DDL 25).** Brushmarks follows the same streak direction and lays the bands a sweep lays (their shape, spacing, width and direction, two passes at slightly different angles, the flat brush for gouache, watercolor, and the fine and thick brushes), each band with its own opacity (the surface opacity × handling × underpainting × 0.5), so that they darken step by step where they overlap: render engine 89's way of drawing a closed shape's sweep. The same contour mask as a sweep's cuts its bands (Compat adds no mask), and the sweep film's blur is not applied. The face's seed reads the instruction with the texture set to sweep, so writing brushmarks for a sweep in the same sentence keeps the bands' directions, places and widths and changes only how they overlap (the author's decision, 2026-10-22). In the SVG the bands (`surface-stroke-v1 surface-brushmarks`) are drawn in a `surface-brushmarks-inside-v1` group inside the face group `surface_<instruction>_<mark>_brushmarks`. Only works with brushmarks use Score 0.22.0; every other work keeps its Score and its picture.

**Thick bands (render engine 92).** In four works the author named (2026-10-23), thick and extra-thick sweep lines and arcs were drawn as rough thick lines with striped marks that broke the scale of the whole work. The band's width (a sixth of the short side and more for extra-thick) and the sway and streaks that followed that width made a thick band a thin stroke enlarged. Five things changed (the author chose each part on the prototype's sheet). (1) A thick or extra-thick line's or arc's band adds to three default widths only what the thinness word adds to a round mark (thick brush 60→36 and 150→66, fine brush 20.1→12.7 and 45→21, oil paint 81→51 and 180→84; a saved wash the same). The dry end follows this band's width; a closed shape's sweep and brushmarks bands stay at three times. (2) The sideways sway of a sweep or wash line's or arc's centerline, and the sideways kicks of its catches and corrections, follow the round tool's width (the thinness word's width) instead of the band's. A line with a sway quality (a wave and the like) builds its centerline from that quality and does not change. (3) That hand's noise (its sway and the pressure on the width) keeps only the octaves with at least four samples a cycle: octave k, with 2^k cycles a stroke, is added only while the sample count divided by 2^k is at least four (the first octave always). Octaves finer than the samples set every sample's corner into a zigzag, which the band's streaks repeated in parallel as stripes. (4) The streaks become fine streaks in a number that follows the band's width (the flat brush under Streaks below; an oil line or arc carries the larger of its own count and one for every 15 of its width, none wider than 2.5, per 1000 of the short side). (5) The tools' texture filters, the sweep's film filter and the dry fill's burr are computed in sRGB like every other filter (`color-interpolation-filters="sRGB"`). At eight bits of the default linearRGB a near-black colour keeps a few levels, and resvg's blur (the Server's thumbnails and exported pictures) spread a grey stripe from a black band's lighter streak. Saved SVGs do not change.

Typed DDL handling reaches supported fills, textures, lines, and arcs as tool-relative normal/dense/faint appearance. Unsupported surface combinations, including an explicit Point surface or brushmarks on an open mark, are diagnosed independently of handling. Acceptance and retention of an open mark's texture are distinct from its Renderer effect, as specified in §3.1. The normal Server, Web, and Android runtimes use this shared typed meaning.

#### The brushes' sweep (a flat brush)

A sweep (`sweep`) of gouache, watercolor, or the fine or the thick brush is drawn as the mark of a flat brush (render engine 77; its end and its streaks as of render engine 82; gouache and watercolor as of render engine 95). Gouache takes the fine brush's values below (its brush size is the fine brush's 9). Watercolor's brush size is its band width, 15, and its streak count follows the thick brush's rule (the square root times 1.3). This covers sweep lines and arcs, the passes of a closed shape's sweep and the bands of brushmarks (render engine 91); a flat fill, a saved Score's `wash` (the retired pale ink), the sweeps of other tools and outlines stay with the round brush. The flat brush changes only the shape of the mark and the streaks inside it: the centerline runs through the same performed points as the round stroke's (a sweep line's or arc's points are performed with the band's hand of Thick bands above, render engine 92).

- **Width**: nearly even, with neither the entry nor the end tapered. Pressure moves it by ±10%, and the mark takes a quarter of the paper's response (the swell where it bleeds and the dent of its tooth). Taking all of it, as the round brush does, would swell the mark to 1.42–1.7 times its width where the paper bleeds. A brush's mark is never cut by the paper's tooth.
- **Hold**: on a curved line or arc the tip stays square to the direction of travel, so the mark keeps its width round the curve (the author's choice). On a straight line and a closed shape's pass it is square to the whole mark's direction.
- **Entry**: the mark starts from a straight edge across its full width (a square entry).
- **End**: the end runs dry and the mark narrows. The dry end runs a seeded one to two brush sizes, where the size is the width of the band the brush sweeps as a line (9 for the fine brush and 24 for the thick one per 1000 of the short side, scaled by the thinness words; a thick or extra-thick line's or arc's band of Thick bands above, render engine 92), and is the same on lines, arcs and closed shapes' passes. It does not depend on how long the line or pass is (the author's point: the dry end follows the brush's size). Over the dry end the mark narrows evenly on both sides of its centerline, in a straight taper, from its full width to 55–65% of it (seeded per mark), and its end edge stays square. It does not part into bundles of bristles (the author's point: an end that parted read as a fringe or a fork, as a medium other than a brush). A line or pass shorter than twice its dry end lifts before the brush runs dry, and ends square at its full width.
- **Streaks**: two fewer streaks than the square root of the mark's width (per 1000 of the short side) times 0.9 for the fine brush and 1.3 for the thick one, rounded and held to three to eight (so two to five streaks), run along the direction of travel. Six in ten are dark streaks starting at the entry (the loaded entry); the rest are light streaks starting 5–25% along. Both end before the mark starts to dry. Their colour is the selected colour moved in OKLCH lightness alone, by −0.0175 or +0.015, keeping hue and chroma (a colour sRGB cannot hold gives up chroma only). Their widths are 0.025 and 0.02 of the mark's (at least 0.5 per 1000 of the short side), with butt ends. The lightness steps are a quarter of render engine 77's, chosen by the author from a sheet of steps so the streaks do not read as stripes running the length of the mark. The coordinates of the narrowing edges and of the streaks keep hundredths of a pixel. When a line's or an arc's band gives more streaks at one for every four of its width (per 1000 of the short side, rounded, at most 60) than this count, it carries that many fine streaks instead (render engine 92). They spread evenly over 4–96% of the width, each shifted in its slot by the seed, 0.5–1.0 wide for a dark streak and 0.4–0.8 for a light one (per 1000 of the short side), each with its own lightness step of 0.6–1.4 times the steps above (the same on average). Dark ones start 0–8% along, light ones 5–30%, and both end as above. Each wanders sideways by ±0.6 (per 1000 of the short side) over one to two cycles a mark, so that no two run exactly parallel. Each fine streak is its own path (class `flat-brush-streak-fine-v1`). A closed shape's face keeps its two to five streaks.
- **Opacity**: the mark and its streaks are drawn opaque, and the tool's opacity is set once on the element that carries the tool's texture filter (the group of a line's or an arc's mark, or of a closed shape's pass). An opacity group nested inside the filter's group lost pieces of the mark in a cropped, enlarged view.

#### The media of Saijiki v3 (render engine 95)

The tools of Saijiki v3 (§3.3) are drawn as follows. The drawing and its amounts are what the author judged and chose on prototype sheets (2026-10-31).

- **Gouache**: takes every path of the fine brush (the hand's sway, the paper's response, the texture filter, fills, the flat brush's sweep, the build of a free line); only its thick and extra-thick widths differ (§13.4).
- **Etching**: draws its own lines, contours and flat fills; textured faces (parallel lines and the rest) and the plate's ground take drypoint's path. A line is a center line of even width with round ends, a finely bitten edge, and now and then a small dot beside it, each line bitten to its own depth (width 0.72–1.34 times, density 0.82–1 times). A fill is fine parallel lines whose direction (0–180°) and spacing (0.9–1.15 times) change face by face, the line width shifting across the face from 0.45 to 1.45 times towards one side (the side away from the light for a dark colour, the side towards it for a pale colour above lightness 0.6). Cross lines are drawn only on the heavy side when opacity after handling and color effects is 0.7 or more.
- **Watercolor**: lays its marks' groups translucent (opacity 0.65), darker where they overlap, with the colour below showing through. A fill is pale, with granulation and whitish blooms, and colour pooled inside its edge. A sweep is the flat brush's band ("The brushes' sweep" above). The prototype overlapped by multiply (`mix-blend-mode:multiply`), which the display's Skia does not draw, so it is not used (the author, 2026-10-31). Watercolors of different colours that overlap lean to the upper colour rather than mixing subtractively. A fill's edge is roughened by displacing it with a noise map, which is centred on the middle of its range so that the fill as a whole lies on its stated shape (render engine 115; until then it drifted right and down, further in a larger shape). From render engine 121, let s be the shorter side of the contour’s bounding box in pixels. Up to 100 pixels (one tenth of a 1000-pixel page height), the displacement scale remains (0.03 × s)². Above 100 pixels it grows in proportion to s as 9 × (s ÷ 100). The two values meet at 100 pixels, even on a tall page. From Render 131, a narrow watercolor band whose width is written as a number weakens the granular speckle and keeps a slow change of tone that is longer than the band is wide. It applies wholly up to a width of 2% of the short side, not at all from 4%, and passes smoothly between.
  - Watercolor faces and outlines follow the swayed contour of the last matching non-watercolor fill. Require the same shape and group transform, treating circles and ellipses alike and matching polygon side counts. Centers may differ by up to 2% of the short side on each axis, widths and heights by up to 2% of the larger corresponding dimension, and rotations by up to 3°. Exclude carving and reserves. On a match, reduce edge displacement to one quarter and expand the wash by half the underlying stroke width plus half the remaining displacement reach.
- **Oil pastel**: a line is two layers, the edge (34% lost to the paper's tooth) and the core (5% lost, 62% of the width), with a faint sheen along the middle. A fill lays short, slightly bent strokes irregularly along a flow whose direction turns slowly across the shape (each stroke ±5% in lightness).
- **Painting knife**: each pull is one mark. On a line a pull runs about 14 times its width (varying 0.8–1.2 times), bends with the line, and breaks where the line turns more than 45°. Paint is piled where the blade is set down (a short raised ridge on the lit side, a shadow on the other) and spread thinner towards the end (opacity down to 0.9 on a line, 0.8 on a fill). 40% of pulls run dry at the end and break into thin streaks; the others end in a lifted lip and a short tail. A fill lays slightly bent planes 2.4–3.6 times as long as they are wide, the larger first. The one light is at the upper left, as for etching's shading.
- **Handling (render engine 102)**: Moderate or omitted handling keeps the former fill. For watercolor fills, faint, moderate and dense multiply the face and rim opacity by 0.55, 1 and 1.55; denser washes strengthen pooling and overlaps. Oil pastel increases the paper showing through in faint lines and fills. Fill base tooth losses are 0.36, 0.18 and 0.04; stroke tooth losses 0.30, 0.14 and 0.03; and stroke widths 0.75, 1 and 1.3 times. For dense fills, cap the size-based width at 3% of the shorter canvas side, keeping a minimum of 1.5 times the tool width. Then apply the handling multiplier and individual width variation. Draw each mark once. The seed gives each mark a 70% chance of using darker pigment. The rest use the original pigment with slight tone variations. A faint knife line or fill runs dry; dense ones add raised ridges and shadows. Fill tooth losses are 0.43, 0.28 and 0.10, and opacity 0.68, 1 and 1. Dark marks in dense pastel fills and knife ridges keep the pigment's hue and chroma: the dark side lowers OKLCH lightness by at most the smaller of 20% of the original and 0.10; the knife's lit lip rises by at most 0.06. Gamut and 8-bit rounding limit the lightness move rather than adding black or white. Etching fills multiply opacity by 0.55, 1 and 1.3 (at most 1); below 0.7 the parallel lines are farther apart, and at 0.7 or more cross lines cover the heavy side. Dense handling also multiplies spacing by 0.7. Compat paints the fills of watercolor, oil pastel, the painting knife and etching as a plain face and applies faint or dense handling to its opacity (render engine 115). Dense oil paint, oil pastel and pen strokes, including arcs, free lines and outlines, carry a highlight and a shadow. Each band spans 40% of the stroke width and starts 8% inward from its edge. If a band at the widest point exceeds 1.2% of the shorter canvas side, scale both band widths and insets down by the same factor along the whole stroke. The outer shape and pen pooling at ends and bends stay unchanged.
- **Outlines** of closed shapes drawn by hand have a base width of at most half the short side of the centerline's bounding box before rotation. A zero short side imposes no limit.
  - Watercolor, oil pastel, painting knife and etching omit the outline of a textured face without an underpainting, including in Compat. To keep narrow shapes visible, retain the outline if its original width exceeds half the short side, or if the long side is at least eight times the short side and the original width exceeds 15% of the short side. Empty shapes keep their outlines.
  - For consecutive outlined flat fills with matching colour, tool, handling and opacity, hide only the parts of later outlines inside earlier faces. This excludes textured faces, faint fills, carving, copies of the same instruction and Compat. Each object definition has its own sequence. When an instruction places more than 12 copies, none of its faces hide later outlines.
  - For circles and ellipses with N contour samples and half the longer bounding box side r, use closed Catmull–Rom curves through the samples of both banks, fills and clipping paths when `r × (1 − cos(π / N))` exceeds 0.05% of the shorter canvas side. Circles and ellipses drawn with a hand tool, and drafting-pen ones (rotring in saved Scores too) under a transform on the paper, also curve when N is at most 120 and the same test holds with the smaller of N and 17 (render engine 129). For highlights, shadows, raised oil paint and mixed-colour streaks inside the outline, curve each side of the band separately. Repeat the endpoint for a missing neighbour and keep every sample on curved ridges. Cut dashes after curving the outline.
  - On the closed outline of a painted face (other than a circle or ellipse), where the face comes to an outward point with an interior angle below 60 degrees, both banks draw in to that point over at most four stroke widths. They meet fully at 45 degrees or less, and the effect eases off smoothly up to 60 degrees. Inward notches, open lines and unfilled outlines are unchanged. The edges of watercolor, oil pastel, painting knife and etching fills, which draw their own (except in Compat), and of the technical pen (and rotring in saved Scores) are not drawn in (render engine 127).
  - From Render 130, a two-point straight line laid on a side of an earlier face (a painted or textured shape, a painted path face or a line with width) gets no bow from the hand and does not skip on the paper's tooth. Both ends must be within 0.4% of the paper's short side of the side and at most 2% past its ends, with the direction within 1.5 degrees. Lines inside an object definition or under a group transform are not affected.
  - From Render 130, corners of painted and textured faces, painted paths and closed paths with width that reach the paper's edge (within 0.25% of the short side) are drawn 2.5% of the short side past it. Where a side along the edge meets a slanted side, the corner goes out along the slanted side (sliding at most 5% of the short side along the edge); a corner of the paper goes out both ways; a tip that only touches the edge stays. A straight line with width goes on 8% of the short side past an end that leaves the paper. From Render 131, an open path with width keeps, inside the paper, the curve through its written points only; from an end on the paper's edge a straight stretch goes on the way the curve ends there, to 2.5% of the short side past the paper (sliding at most 5% of the short side along the edge; an end in a corner of the paper passes both edges; nothing is added to an end that runs along the edge). Placement, size, fades, colour mixing and 3D keep the stated shape. Shapes inside an object definition, rotated shapes and shapes under a group transform are not affected.
- **Colour mixing** uses only earlier marks, including earlier copies of the same instruction and paint inside object templates. Exclude the background, carving and reserves. Resolved colours must be more than 0.12 apart in RGB with channels from 0 to 1. Watercolor rims and line edges and streaks on knife lines can take colours that overlap or lie within 2% of the shorter paper side. Watercolor blooms and oil paint streaks require earlier fills of that colour to cover at least 15% of the current mark. From engine 128, extend each knife plane half its length beyond each end along the pull and sample 48 positions along its spine and 8 across. For each underlying patch, take points inside its ellipse from a 16×16 grid over its bounds, without extending it. In both cases a colour must cover at least 15% of the points inside the current face on paper. If none qualifies, use lighter or darker tones of the original colour. Count the union of fills of the same colour. For ordinary shapes, measure the transformed, swayed contour on paper with up to 48 points. For bands with a specified width, use all vertices of the painted outlines and treat the band as one face excluding holes. Follow the smoothed centerline for paths without a width. For other faces, sample the interior on a 32×32 grid over its bounding box, or take 16 samples per segment on a line or unfilled outline. Hidden layers still contribute when rendering a selection.
  - With no eligible colour, shift the pigment's lightness by ±0.12. Lighten it if relative luminance is below 0.15 or if it is below 0.8 and the draw is below 0.5. Otherwise darken it. 30% of the painting knife's pulls lean 55–90% towards another colour; watercolor mixes 30% (part of the pooled edge leans to another colour, and a pale patch of another colour lies in the face); 12% of oil paint's passes (a line's stroke, a fill's pass) take a thin streak leaning 35–55% towards another colour. Oil pastel does not mix. Which marks mix is decided by the seed, and DDL needs no word for it. A saved Score's oil paint also takes the mixing when it is replayed (a saved SVG does not change).
- **Filter regions**: watercolor's bleed, etching's bite and the rough edge of oil pastel are made by a filter per mark. A filter's region is the box of the mark's coordinates plus what the filter spreads (half the stroke width, four sigma of a blur, the reach of a displacement). Written as a user-space percentage, the region was the size of the canvas, every mark computed noise over the whole canvas, and in the prototype rasterizing a work to PNG took up to 48 times as long as the same work with the current tools for etching and up to 17 times for oil pastel. A displacement (`feDisplacementMap`) is written with the amount its `scale` gives once, as the specification says, over an opaque map, and the core's bundled resvg draws it so (§12.14).
- **Display and Compat**: the four media stay within the display's (Skia's) check table (`gradientUnits` on `linearGradient` and `stroke-linejoin` on `path` were added to it). Compat, which uses neither filters nor `clip-path`, draws the four media as plain lines and faces and records `texture_degraded`.

**Kinds of sway noise:**

- **White noise**: each point independent, uncorrelated, jagged
- **Perlin noise**: continuous, neighboring points similar, a smooth wave
- **1/f sway (pink noise)**: common in nature, and what people read as "natural"

A drawn line carries continuity from the inertia of the hand, so Perlin-leaning
noise is the natural choice.

#### The making processes (render engine 106)

A Score's `process` (processes, §3.1; Score 0.25.0) changes how a mark is drawn, never where it lies or how large it is. A Score that names no process draws byte for byte as in render engine 105.

- **Scraped (`scraped`)**: the mark is drawn, then a knife takes its paint off in bands. The bands run at one angle per mark, each `unit × (0.022 + 0.03h)` wide but at most a third of the box's shorter side, with narrow ridges between them; a pass may start late or stop short. A line's or free line's box comes from its ends (a free line's is widened by 0.35 of its length). Display, Editable and Live put an alpha mask on the instruction's group: the paper and as much again on every side stays white, the bands, whose edges waver, are cut out, and broken residue lines lie in them. Nothing is added outside the mark. When paint and residue keep less than 5% of the box, the mark is still drawn and `process_scrape_residue_small` is warned.
- **Reserved (`reserved`)**: the instruction draws no mark and no group, so the ids of Live's groups skip it. The shapes of the shown reserves are melted into one union of pieces that do not overlap and written with the paper as one evenodd alpha mask (`process-reserve`). It is the `mask` attribute of each group whose box meets the union (widened by 0.03 canvas units; a group without a box, such as an object type or the fill of an arc pair, counts as meeting). The group depth does not change, and a group that does not meet it is written as in a work without reserves. Display, which has no instruction groups, wraps the meeting marks of a work with reserves in one `<g mask>`. The ground layer is not masked. In the row-by-row animation a frame holds only the reserves of the instructions it has reached. The whole-work scans (colour mixing, oil paint's passes, the print's plate tone and the texture filters) pass over the reserves. Warnings: `process_reserve_unused` when no group meets the reserves; `process_reserve_covers` (with the covered instruction) when they cover more than half of the box of another drawn mark; `process_reserve_too_complex` when a cluster of overlapping reserves would test more than 30 million edge pairs, and those reserves are not drawn.
- **Restated (`restated`)**: three takes at opacity 0.42 each. Later takes lie beside the first on alternate sides, by a fifth of the mark's shorter side, at least 0.006 canvas units and never more than a quarter of the shorter side (render engine 107; engine 106 took the larger of 3% of the shorter side and 0.0045 canvas units). Every take keeps the shape (a cloud's contour, a free line's course, its obstacles); only the hand, the texture and the ids (`-t1`, `-t2`) change. The resource estimate and the limit of marks count the mark three times.
- **A closed arc pair**: when either arc names a process, the pair and both arcs are drawn as without it, and `process_dropped_on_arc_pair` is warned.
- **Compat** writes no mask. The reserves cut the paint of the meeting marks with the fill clip's test inverted, keeping what lies outside them. A scraped mark is cut by the same list of bands, kept to those that meet its box and bundled into 6, 12 or 24 by the mark's longer side (below 64, below 256, or more, at 1000 units to the paper's shorter side); the band edges are straight and no residue line is drawn. An instruction has one budget for its scraping and another for the reserves over it, each shared by its copies and takes: work 10 million and SVG growth 512 KiB. A mark goes through three tiers: (1) it is cut as drawn when the estimate E(E−1)/2 + E×H (E its edges, H the band pieces) and the bytes fit; (2) otherwise its outline (a line's centerline widened by its width) filled in its colour replaces it and is cut, without texture or spread; (3) if that does not fit either, the mark is drawn uncut and `process_scrape_kept` or `process_reserve_kept` is warned once for the instruction, with a `reason` (`work`, `vertices`, `nodes`, `bytes` or `unsupported`). The reserves never leave a group out. A restated mark has its three takes here too.
- **3D geometry** (the optional experiment): a scraped mark keeps its whole paint, a reserve builds nothing, and a restated mark is one solid. Each instruction that names a process adds one display note, `process_approximated:<instruction index>`. An arc of a closed pair drops its word as in 2D.

`texture_degraded` is also true in Compat when a shown instruction is scraped (its bands are coarse and have no residue), or when a mark was cut from its plain outline (tier 2).

### 13.6 The Categories of Motion Vocabulary

The Saijiki carries a category called ゆらぎ (movements).

**Japanese, ゆらぎ:**

| Dimension | Vocabulary |
|---|---|
| amplitude | 小さく, 大きく |
| frequency | 小刻みに, ゆるやかに |
| quality | 揺れる, 波打つ |
| spread (under `さばき` in Saijiki) | にじみ |

**English, movements:**

| Dimension | Vocabulary |
|---|---|
| amplitude | narrowly, broadly |
| frequency | tightly, loosely |
| quality | swaying, undulating |
| spread (under `handling` in Saijiki) | bleeding |

In Saijiki v4, `bleeding` (`にじみ`) lives under `handling` (`さばき`), and is delivered independently as the `spread` dimension (`ink_spread:"bleed"`) inside the compiler and Macro `variation` category.
Display and Editable apply it after combining the contour and surface marks. The filter's region is the paper grown by 12 units, cut (render engine 105) to the painted box of the mark (its strokes, its child filters' regions and its user-space clip-paths included) grown by the halo's reach (9 units at a 1000-unit canvas, plus a small margin); a mark whose box cannot be worked out keeps the paper region. The noise has no `stitchTiles`; its base frequency is written as the number engine 104's stitch gave at one pixel per unit (each axis moved to a whole number of periods over the 104 region's width), so the picture is the 104 one at that size and does not depend on the size it is drawn at.
Compat preserves the marks, omits ink spread, and reports `texture_degraded`.
It combines with Wave, Perlin, and the stipple surface, but does not add Perlin by itself
or introduce an intensity word. v1's `滲む` / `blurring` is rewritten to it by the
Saijiki v2 migration, and v2 does not read it.

Scatter in placement is not ゆらぎ. It is carried by うごき (motions, "scatter")
and by `arrangement` (layout / path / jitter).

In the shared compiler, ordinary DDL and declared flat Macros use one resolver. `narrowly` / `broadly` map to Fine / Broad; `loosely` / `tightly` to Slow / High; `swaying` maps to Perlin; `undulating` maps to Wave; and `bleeding` maps independently to `ink_spread:"bleed"`. v1's words (`fine`, `large`, `slowly`, `quickly`, `trembling`, `blurring`) are rewritten by the Saijiki v2 migration, and v2 does not read them. With all three variation slots absent, `Instruction.variation=None`. When at least one is present, only the missing amplitude, frequency, and quality slots default to Medium, Medium, and Perlin. An amplitude without a quality, though, is left out rather than completed, and the lowerer reports `fluctuation_amplitude_without_quality` (the policy's `amplitude_without_quality: omitted`, DDL engine 68). Ink spread alone does not create variation. Explicit values win and the dimensions are independent: swaying does not imply Fine or High. Defaults do not enter source or typed meaning. The existing geometry-resolution-policy author-resolved omission owner attests this shared definition.

### 13.7 Sway from Phenomena: the Nature Plugin

`Nature.leaves` connects seven bundled MacroDefinition v2 (`inku.plugin-package.v2`) motifs — young leaves,
undergrowth, summer leaves, autumn leaves, fallen leaves, withered grass, and
withered leaves — from the shared catalog through the ordinary lock / expansion
boundary. Definitions emit core meaning from closed typed parameters, bounded
repeat, typed transforms, and deterministic bounded vary; they write neither raw
Score fields nor renderer instructions or noise algorithms. Server, Apple clients, and Android
use the same catalog for resolution and display.

This connection does not provide an external code runtime loader or an official
registry for the whole `Nature` namespace. Data-only plugin packages can be
registered as described in §4.
`Nature.雨` and `Nature.風` remain conceptual examples, not bundled catalog
entries. The v1.70 hard-coded Nature expansion is legacy compatibility, not new
semantic canon or a permanent fallback. Saved Score / expanded artifacts take
precedence, and an absent artifact is not silently rendered as another shape.

### 13.8 Sway Is Generated in the Renderer

The random generation for sway happens in the **renderer**, not in the JSON Score.

**Why the design puts it there:**

| Layer | Role | Determinism |
|---|---|---|
| DDL text | description (native language) | deterministic |
| normalized DDL | instructions (core vocabulary) | deterministic |
| JSON Score | score (structured instructions) | deterministic |
| **Renderer** | **performance (sway realized)** | **non-deterministic** |
| SVG | output (happens once) | generated each time |

The JSON Score is a score; it does not contain the performance. The score holds
the *instruction* for sway — amplitude, frequency, quality — but not the concrete
random values. This gives:

- replaying the same JSON Score produces a different SVG every time (a capability the Android app already had)
- the JSON Score becomes meaningful as an archive
- changing the sway seed produces several performances from one score

**The performance has freedom at two scales (v1.51):**

| Scale | What it is | Written in |
|---|---|---|
| micro | line tremble, blur, grain, rubbing | §13.9 `variation` |
| macro | performance-time resolution of placement written as relation and region | §14.4 sequential resolution |

The score records a relation — "not touching the previous line, at a narrow
interval" — and the performance decides the actual position each time. This is
what makes "a different performance every time from the same score" work at the
level of composition rather than at the level of a few pixels of tremble. The
earlier implementation realized only the micro scale, and macro sway was assigned
to no layer at all. That was the primary cause of the uniformity observed in
Build 436.

**The three layers of a tiling performance (v1.75):** `layout="grid"`, which the
writer states explicitly, is performed in three layers: (1) a small within-cell
displacement from a deterministic hash derived from the performance seed, (2) the
existing `variation`, whose phase differs per element, and (3) the existing
material sway of pencil, brush, chalk and the rest. The same Score with the same
render seed is bit-identical, and when the seed changes the hand differs while the
order holds. Because a full repetition is itself the writer's intent for a grid,
the bias, fade, cluster, preserve-space and count-representation treatments meant
for scatter are not applied to it.

**The support resists (v2.9.16 / render engine 19):** sway does not live on the tool's side alone. **In painting the role of the ground is to resist the hand** — an absorbent sheet lets the ink spread, a toothy one refuses the tool and leaves the paper bare. Until engine 18 the ground and the drawing were composited independently and never met, and since `canvas.ground` appears in 1.7% of stored works and 0% of the frozen SVGs, a condition placed on the ground side reaches nobody. Engine 19 gives **every work a default support**. **The sheet is one constant; whether a tool is drunk (`absorb`) or refused (`tooth`) is a property of the tool** (a brush is drunk and swells; crayon, pencil and chalk are refused; `rotring` and `computer` are machines and never touch paper; of the Saijiki v3 tools, gouache is drunk as a brush is, watercolor is drunk most, oil pastel and etching are refused, and the painting knife's paint barely touches paper, render engine 95). **Where the sheet refuses, no ink is laid down** — narrowing sinks into the antialiasing on exactly the thinnest tools, so being refused is bare paper rather than a thinner line. **The breaks become subpaths of the same `path`, so no element is added** (the three layers in §13.4 are material, motion vocabulary and phenomenon; the support is none of them, but **the thing the tool meets last, at performance time**). From Render 134, pencil, chalk and crayon lines (straight lines, open arcs and free lines) written close together no longer all break at the same place and leave a white band. Neighbouring lines keep their shared hand while their skips fall at different places; lines drawn exactly on one another still break together. Fine lines skip over shorter stretches: with the short side of the paper taken as 1000, a line whose base width is 2 or less leaves a third of the gap, one of 8 or more keeps the clean break, and widths between change smoothly. Other tools and closed outlines are unchanged.


### 13.9 The `variation` Schema in the JSON Score

The JSON Score's `variation` field is structured by dimension.

```json
{
  "variation": {
    "amplitude": "fine",
    "frequency": "high",
    "quality": "perlin",
    "dimensions": ["position_y"]
  }
}
```

| Field | Values | Meaning |
|---|---|---|
| `amplitude` | `fine` / `medium` / `broad` | amplitude (from motion words) |
| `frequency` | `slow` / `medium` / `high` | frequency (from motion words) |
| `quality` | `none` / `white` / `perlin` / `pink` / `wave` | noise quality resolved from explicit motion words; material performance remains independent |
| `dimensions` | `[position_x, position_y, angle, length, rotation, radius]` | which dimensions sway. `thickness` was retired in v2.7.2 (declared but never read by the renderer) |

**The writer never writes this structure directly.** The structuring layer of
the second phase generates it from the combination of motion words, weight, and plugins.

The renderer expresses path sway as a polyline. The stroke-width amplitude is
`fine=0.35` / `medium=0.6` / `broad=2.0` times the mark width and provides a
floor for the path-length amplitude (values retained since render engine 28).

For path-moving sway (`wave`, `perlin`, or `white`), straight lines, arcs, closed
shapes and free lines use `share × length ÷ 6 × (6 ÷ cycles)^0.5` (render engine
103, author decision 2026-11-16). Shares are 0.032 / 0.054 / 0.135 for narrow /
medium / broad, and cycles 2 / 6 / 14 for loose / medium / tight. Loose is about
1.7 times medium and tight about 0.65 times; this replaces the 2026-10-16 k=1
rule. The greater of this and the mark-width amplitude is multiplied by 1.7 for
`perlin` to match waves, then capped at 0.40 of the length. Cloudforms, crescents
and points retain their existing behavior. Straight lines add the hand's sideways
sway and gesture to the varied path. Only the bow of a straight line is capped at 2% of the shorter canvas side before the wild multiplier. Expected breaks and hand events are the same
with or without sway. A connection's centerline has the same hand sway, including
wild, as the drawn line. A technical pen or rotring line (the latter is for saved Scores only) has no hand stroke;
it uses a `<polyline>` with path sway and a `<line>` without it.

Opposite edges of a closed contour can each sway independently by at most 0.15 times the shorter side (the limit introduced in render engine 119 was 0.4). Above this limit, the whole shape bends across its width by the sway of a straight line as long as the longer side multiplied by (1 − limit / original amplitude). Both edges move together at each position along the length, settling to zero at either end. For circles, ellipses, rectangles, triangles and polygons with path variation, textured fills and clips follow the same swaying contour as the centerline of the edge before rotation or transformation. Lengthwise-only sway, cloudforms and crescents are unchanged. A thick tool can bring even a small round shape to the limit. Edges can still cross near tips and corners. Technical pen and rotring circles and ellipses keep the stated shape for both fill and outline without a canvas transform. With a transform, both follow the same swaying contour. Scraping, unpainted gaps and free-line avoidance use the original bounds.

For a single mark whose shorter side is below 3% of the short side of the paper and whose longer side is at most three times its shorter side, let r be the shorter side divided by that threshold. Further cap independent sway at (0.05 + 0.10 × r) times the shorter side and multiply the whole bend by r. Limit the wave count using 1.6% of the short side of the paper per wave, with at least one wave per straight edge or two around a round shape (rounded to the nearest whole cycle), never exceeding the original count. On triangles, taper sway smoothly to zero over the final 16% at either end of each edge. Copies, rows, scatter and repeated groups retain their original sway.

Open lines and arcs keep their start and end where the Score puts them and let the
sway settle to nothing towards both (render engine 76): over the shorter of 0.16 of
the line (the share over which a hand stroke tapers) and half a wave, rising as a
raised cosine. The sway inside is unchanged. The seeded wave phase (v2.0.5) and the
perlin values are rarely zero at the ends, so pinning only the ends made the first
and last segment jump sideways, and on a brush's thin end that jump read as a thin,
whisker-like straight line. Polygon edges keep their full sway up to the corners,
where the contour stroke continues into the next edge.

`quality` is chosen roughly as follows:

- `perlin`: fine, irregular sway of a line — "swaying", "swaying narrowly"
- `wave`: low-period, legible undulation — "swaying loosely", "undulating"
- `pink`: blurring of the boundary; no Saijiki v2 word reaches it, and it stays in saved Scores
- `white`: coarse, noise-like scatter

Explicit sway in the shared compiler always uses `dimensions=["position_x","position_y"]`.
Line uses its existing perpendicular performer; Arc and circle / ellipse / square / cloudform / triangle / polygon
use their existing inward/outward contour consumers. Short-line thresholds, noise, seeds,
geometry, placement, angle, thinness, material, and relation endpoint contracts remain unchanged.
Point and unsupported shapes reject explicit variation.

The schema keeps `variation`, but it is invisible from the DDL text interface.
Only those implementing plugins or materials handle these dimensions.

### 13.10 The `arrangement` Path in the JSON Score

`arrangement` holds not only how many, but how they run and along what trace.

```json
{
  "arrangement": {
    "count": 21,
    "layout": "scatter",
    "path": "wave",
    "margin": 0.12
  }
}
```

| Field | Values | Meaning |
|---|---|---|
| `layout` | `horizontal` / `vertical` / `radial` / `scatter` / `grid` | base placement. `grid` is tiling that was stated |
| `path` | `none` / `diagonal` / `wave` / `top_to_bottom` / `left_to_right` / `right_half` | trace of the placement |
| `rows` / `cols` | 1-64, or omitted | rows and columns for a grid. When both are given, `rows×cols` wins |
| `jitter` | 0.0-1.0 (default 0.12) | deterministic displacement within a grid cell |

Correspondences:

- "along an undulating trace" → `layout="scatter"`, `path="wave"`
- "a diagonal band" → `path="diagonal"`
- "scattered from top to bottom" → `layout="vertical"`, `path="top_to_bottom"`
- "from left to right", "across" → `layout="horizontal"`, `path="left_to_right"`
- "the right half" → `path="right_half"`
- "radial", "concentric" → `layout="radial"`
- "tile it", "lay it out in a lattice" → `layout="grid"` (only when those words are explicit. The ceiling on count is a flat 2000 regardless of layout)

#### Where a group is placed (render engine 20)

**A layout decides the shape of the scatter, not where the group sits.**
An expanded group is placed with **its centroid on the coordinate the instruction
stated (its anchor)**, and whatever overflows the frame **[0.02, 0.98]** is shrunk
back **one axis and one direction at a time, by only what overflows there** — the
group is not scaled down as a whole, and marks are not clamped onto the frame.
`radial`'s `center` is its rotation centre, and **with none stated the ring turns
around the anchor**, not around the middle of the canvas.
**The one exception is a `grid` with an `at.region`**: a grid tiles the region the
description stated, so it stays there instead of moving onto the anchor.
Up to engine 19 every layout decided placement from the seed, and **77.8% of the
expanded marks never consulted a declared coordinate**.

#### Performance inside a typed placement (render engine 67)

A Score 0.10 `arrangement.resolved` recipe, anchor, and domain fix where a group lives and how far it extends. Inside that extent the renderer performs the same arrangement's `density`, `cluster_count`, `rhythm_spacing`, `jitter`, and `fade`. Scatter members gather toward `cluster_count` clusters (a density-dependent number when omitted) by an amount set by density; rows other than polylines follow `rhythm_spacing`; each recipe except a polyline offsets positions by `jitter`; and `fade` attenuates intensity across the group. Several marks placed or drawn at one spot through the `place` recipe form a bounded bundle around it instead of an exact overlay. Performed members also receive the tool's existing member hand for size and rotation. Tiled grids are not disturbed by these fields.

From Render 134, thirty or more marks scattered over a small range form a round flock instead of a square one: they stay inside the ellipse inscribed in the range, and their number does not change. This applies to a range at most half the paper in width and in height whose longer side is at most 1.5 times its shorter side. A range that reaches a paper edge, or that lies on a filled or textured square (unturned and smaller than the paper) and takes at least six tenths of its width and height, is used up to its corners.

On horizontal, vertical and diagonal lines the hand works on whole things (render engines 113, 118, 119 and 120). This includes reversed rows and rows counted from the other end for a fade.

- **A shape at least four times as long as it is wide (a square, triangle, ellipse, or any other shape with a width and a height) sways in neither size nor tilt.** Keys, rungs and pillars keep their length and stand straight. Long shapes that are scattered, bundled, or placed on a polyline sway as before.
- **Two or more rows of one expansion that take the same places along the line are grouped into things at each place.** Project centers and bounding boxes onto the line in units of the shorter canvas side. Two centers are at one place when they differ by at most `max(wider projected extent / 4, min(longer part length / 4, median row spacing / 3))`. A row with fewer members may take only some of the places. First group parts when one contains the other's center with a margin of 0.01, and keep color underlays together. Refine the groups in the following two steps. Each group sways at one scale and tilt about the center of its bounding box. The largest part decides whether the thing tilts. One long shape measured by width and height, or one tool without a member hand, holds the whole set still.
  - Follow chains of shapes of the same kind whose widths and heights each differ by at most 10% of the larger dimension. Lines and arcs must match except for color and position. Consider parts in position order. Split a stack at each similar shape, choosing the largest by area if several sets qualify, and attach remaining parts to the nearest tier. Keep the stack together if each shape contains all the centers, another single part contains them all, or each center lies in some other longer part. Count a chain of color underlays offset by at most 0.0165 per step as one.
  - Join unlike parts in rows of equal count if they meet or overlap across the row (gap at most 0.002) and overlap along it by at least half the wider part. Exclude straight and free lines, arcs, points and mirror followers. If the largest parts by area of any two groups in a connected set are of the same kind, make no joins in that set. Boundary comparisons allow 1e-9.
  - The hand of a thing is parted where the same shape stands again at one place (render engine 129). Things are the same shape when their largest parts are of one kind and neither is more than twice as long as the other. Things of the same shape sway by one hand where one holds the other's center. Otherwise a thing joins a hand that has another shape touching it (gap at most 0.0165) and none of its own shape, or else the first hand with none of its shape. Each later hand takes the first hand's sizes and tilts of the places in another order, arranged so that it does not agree with the hand before it at any place. Rows with a mirror are not parted.
- **Shallow arcs stay aligned.** For a written angle difference of at most 180 degrees in absolute value, an arc is shallow when its chord is at least five times its sagitta (a sweep of about 87.21 degrees or less, with a tolerance of 1e-9 degrees). A set made entirely of shallow arcs keeps its sizes and tilts. The default arc (chord 0.24, sagitta 0.06) still sways. A shallow mouth on a round body sways with the body. Crescents use width and height. Straight lines still vary in length. Deep arcs and arcs scattered, bundled or placed on a polyline still sway.
- **Lines of a stated length keep it.** In a row or a scatter of lines, free lines or bands whose sentence states the length in numbers ("length 0.23"), the hand does not sway each length. The sway of thickness and tilt stays. Where rows are grouped into things, a thing whose lines all have a stated length keeps the scale 1 (its tilt is unchanged). Rows that state no length, a line drawn between two points and a sentence of one line are as before. The lines of a cycled sequence or of a group never had their lengths swayed, and carry no field. The Score keeps this as `arrangement.fixed_length: true`, and omits the field otherwise.
- **Panes filling a frame stay aligned with their parts.** In the same expansion, a single earlier rectangle (filled or outlined) can frame a horizontal or vertical row of at least two rectangles. Both frame and row must be unrotated, including explicit zero degrees. Before sway the row must occupy at least half the frame in both dimensions and fit inside it, allowing overhang of up to 2% of the frame’s shorter side. The whole set then keeps its sizes and tilts.
- **Rows of the same shape in other colors that lie exactly on each other (the bands of a rainbow) sway apart,** so the lower color shows. Pair members in order along the line even when one row runs backwards. The same shape in another color laid under a row within 1.65% of the canvas (layered *kasane* colors) sways with its row however narrow the shape is. Rows a quarter of the spacing or more apart take turns and sway apart.

Consecutive single instances of the same cloudform, arc or straight line at the same place in one expansion use the first statement's hand seed. Their variation settings must match. Rotation and each arc endpoint angle may differ by up to 3 degrees. Center and endpoint coordinates, width and height may each differ by up to 3% of the longest side of either bounding box. Cloudforms may differ in size and omit statement and mark numbers from the contour seed only when sharing a hand. Equal-sized opaque flat fills made with the same tool, crescents and free lines are excluded.

A member whose center moves with its thing carries the anchor a mirror reads by the same step. The 3D export and the export that paints nothing read the same performed positions.

Every choice is bound to `render_seed` and the original owner and reads only Score fields; nothing branches on words, subjects, or source text. `density: none`, `jitter: 0`, `rhythm_spacing: none`, and `fade: none` leave recipe centers unchanged. The compiler writes these explicit defaults when no performance vocabulary is present, so stored Score meaning is unchanged and only its replayed appearance follows this engine.

#### Generated SVG safety ceiling

Server Settings → Limits → SVG output accepts an integer ceiling from 1 to 32 MiB for a newly drawn work. The default and recommendation is 12 MiB. One MiB is 1,048,576 bytes: the default is 12,582,912 bytes and the maximum is 33,554,432 bytes. Administrators save the setting; installations without it use 12 MiB. Out-of-range integers are bounded to 1 or 32, and restoring defaults returns to 12. Fractional, nonnumeric, and boolean updates are not accepted.

Read the current setting once after acquiring render capacity, immediately before SVG generation, and use that value throughout the attempt. The shared pipeline stores and returns a `step_svg_limited_v2` refusal as HTTP 422 with `{reason: "svg_output_too_large", limit_bytes, measured}`. A final SVG equal to the ceiling is accepted; exceeding the final ceiling or the intermediate rendering budget is refused. Other Server rendering paths retain `generated_svg_too_large` with `limit_mib` and `limit_bytes`. Paint streams use the existing error event with the same status and detail. Refused SVGs enter neither success bodies nor done events, transcripts, persisted execution SVGs, or history. That attempt schedules no artifacts or thumbnails and increments no completed-generation count. Keep only safe refusal detail and never present an earlier legal drawing as this attempt's success. Earlier legal history and intermediate drawings remain intact.

This Server output safety setting is independent of mark limits and is absent from a work's `render_limits`, Score, resource policy, and render identity. Request limits and stored works cannot raise it. Normal drawing, batches, legacy/compact Score redraws, and freshly rendered editable/compat/live profiles share the rule. Stored display SVGs and idempotent retrievals are exempt and return their existing bytes. Accepted SVGs, metadata, seeds, and hashes remain unchanged. Do not truncate, compress, split, automatically retry, or silently reduce mark counts.

Server-specific native entries pass the captured ceiling to the intermediate output allowance and carry SVG outside the JSON transport envelope. Independent input, snapshot, non-SVG transport, mark, extent, resource, and clip budgets remain enforced. A native wheel missing these entries fails with 503 `svg_limit_binding_unavailable`, rather than silently falling back. The post-render byte check does not prevent CPU or temporary memory already consumed inside the renderer.

Android and Swift also provide a generated-SVG ceiling under Settings → Limits and read their local setting when drawing. They share the 12 MiB default and recommendation, the 1–32 MiB range, and the UTF-8 byte check; Server settings are not automatically synchronized to devices. An oversized new SVG is not saved as a work. Its failure remains visible without presenting an earlier success as the current attempt's success. Native APIs return SVG separately from JSON so JSON escaping does not exhaust the transport envelope first.

Stored-work display and export do not retroactively apply the generation setting. Shared native raster/display, GPU transport, and the Swift export parser have an absolute 64 MiB ceiling: at most 32 MiB of a generated work plus up to 32 MiB of description/export wrapper allowance. This consumer envelope is separate from the generation ceiling. Derived SVG above 64 MiB is refused, and independent pixel-count, dimension, and geometry protections remain in force.

#### How a stated count is treated (v2.7.6)

In canonical meaning, a stated count remains lossless symbolic intent. The pure
resource-ceiling preflight runs before expansion, allocation, or any other
O(count) materialization. Even a value such as `u32::MAX` is not clamped or
silently rewritten to a representative count. A standalone primitive
materializes only the safe source-ordered prefix and diagnoses the remainder;
only a structurally indivisible rejected unit performs zero allocation and zero
materialization.

The following records compatibility behavior in the existing Score / coerce
path. It does not redefine the symbolic intent above, and legacy runtime
compatibility behavior is not the new semantic canon.

| Request | Treatment |
|---|---|
| **under 240** | **literal. The requested value goes straight into `arrangement.count`** |
| **240 and over** | represented. `count` becomes 80-120, and `density` / `cluster_count` / `fade` / `preserve_space` keep the appearance of the group |

The threshold's default of 240 matches the default of
`max_expanded_per_instruction`. Raising the threshold alone to 300 would create a
band from 241 to 299 that is structurally impossible to honor — declared literal
while coerce cuts at 240 — so **normalization forces the two into agreement**
(v2.10.0). **A number the description states is drawn as stated up to the
threshold of its configuration** — at the defaults, "two hundred thirty-three
lines" draws 233 lines. **The threshold is a limit setting: move it and the band
that is drawn as stated moves with it. Which values a work was drawn under is
recorded on the work** (`history.render_limits`), so the configuration carries
reproducibility on the same footing as the version. **A redraw runs under the
values recorded on the work, and falls back to today's settings only when the row
recorded none; the answer names which of the two it used** (v2.13.30). A request
may lower a limit for a single drawing but never raise one — every element is
bounded against the settings in force.

**A stated count is drawn as stated even when the wording is not "only" or
"alone" (v2.11.20, ddl-engine 11; the band was widened in v2.12.1, ddl-engine
12).** Before that, only the emphatic form held a number; a count written the
ordinary way — "three circles in a row" — was overwritten by downstream
guesswork. **It reaches a group only when exactly one group answers to the
clause**: the group carrying the (figure, colour, weight) triple built from the
clause, or failing that the single group with the same figure. **With several
candidates, or none, nothing happens — forcing an ambiguous pairing would break
the number some other clause stated.** **The band comes from the literal
threshold itself** (239 by default; normalization keeps the threshold aligned
with `max_expanded_per_instruction`, so moving the setting moves the band).
**The same boundary is not given a second name** — written as a separate
constant, one of the two could move without anyone noticing. **At or above the
threshold, crowd representation governs and this branch touches nothing.**
**When the forced count would exceed the per-instruction or whole-work budget, it
is not forced rather than trimmed** — the branch runs after those budgets, so
nothing would remove the excess, and a trimmed count is **neither the number
stated nor the represented one**. **Where the number cannot be reached, leaving
it alone is the honest answer to the description.**

**Every reader counts the same way (v2.13.10, ddl-engine 14).** There is more than one place a count is
read, but only one way of reading it.

- **The language of the description decides.** The exclusion that drops a numeral sitting next to CJK applies
  **only when the body is Japanese**: a `12` written in an English body is twelve even where a plugin word puts
  kanji beside it (before this it was dropped). **All five callers of coerce hand the language over.**
- **The sentence is read only when the phrase naming the plugin states no count.** A count in the phrase is
  never overruled by the sentence.
- **A bare numeral inside a phrase that names a plugin is a count** (`緑のNature.下草を50散らす。` asks for
  fifty). **A bare numeral elsewhere in the same sentence is read too** — with the exclusions below still in
  force at that wider scope.
- **A number beside a word that names an axis is not a count** (direction, orientation, kind, layer, row,
  column, degree, time, fold, part, and their English equivalents): neither the four of "four directions" nor
  the thirty of "30 degrees". **An index is not a count either** — the 2 of `member 2` says which, not how many.
- **Decimals and fractions are not counts** (the 0.11 of "radius 0.11").

**The Android port carries the same rule in the same shape**: its hand-written table of kanji numerals is gone,
and its expectations are generated from what the server actually reads.

**The treatments that reduce density in quiet, membrane, or memory contexts are
not applied to a group whose count was stated.** Quietness is a reading of the
scene; a written number is not a reading. Those treatments act only on groups
with no stated count. Treatments that adjust size (symbolic forms, lone forms,
unintended fills) touch no counts and act as before.

**When the literal totals of several groups exceed 400 (the default of
`max_expanded_primitives`), the groups are tipped into representation starting
with the largest request, stopping as soon as the total is 400 or under. Small
groups are not cut first.** A number that can be counted and a number that
cannot are different things, and proportional shrinking breaks the countable
side first. Only when representing every group still exceeds the ceiling do the
large groups share one limit between them.

**A ceiling that answers to no layout sits at the end of coerce, over both the
total and the number of instructions.** The representation above is a reading of
density, and it deliberately exempts `grid`: a lattice with holes in it is not a
lattice. **That exemption is right for thinning and wrong for a ceiling, so the
ceiling counts grids too** — it counts the marks actually drawn, `rows × cols`
rather than `count`, and drops an oversized lattice to a smaller one that keeps
its proportions. The instruction list is bounded as well, at 64 by default. **Production has
never exceeded 27, so no real work is touched.** What the ceiling bounds is a
request that passed validation and nothing else. **It lives in the deterministic
layer and does not depend on the prompt asking for one to five instructions.**

When `path` is `none`, placement uses `layout` alone as before. When a `path` is
given, the renderer uses a deterministic hash and a sequence number, so the same
JSON Score reproduces the same traced placement.

### 13.11 A Worked Example

The description:

```
細かく揺れるペンシルの破線が3本、画面を横切る
(three finely swaying dashed pencil lines cross the screen)
```

**The first phase (writing the instructions) produces normalized DDL, in the form the corpus uses:**

```
鉛筆の破線の横線を縦に三本並べる。線は小さく揺れる。
(line up three horizontal dashed pencil lines vertically. the lines sway narrowly.)
```

**An excerpt of a legacy Score expressing the same drawing intent. New work uses shared lowering into repetition recipes.**

```json
{
  "instructions": [
    {
      "primitive": "line",
      "style": "dashed",
      "from": [0.0, 0.33],
      "to": [1.0, 0.33],
      "weight": "pencil",
      "variation": {
        "amplitude": "fine",
        "frequency": "medium",
        "quality": "perlin",
        "dimensions": ["position_x", "position_y"]
      }
    }
  ]
}
```

**The renderer:**

It takes the JSON Score and selects Perlin, Fine amplitude, Medium frequency, and the
existing perpendicular line performance from `variation` to generate SVG. The same Score
and render seed reproduce the same performance, on every host: from render engine 101 (2026-11-07, I-733) the core computes sine, cosine, tangent, arcsine, arctangent, hypotenuse, powers, cube roots, exponentials, logarithms and hyperbolic tangents with the pure-Rust libm (`inku_score::math`), and the vendored kurbo and svgtypes the Compat clip uses do the same, instead of the host's C library, whose last bits differed between macOS and Linux. Multiple-line commands also reach repetition materialization through the current shared compiler's resource-aware compact recipes (§12.11).

The bytes that seed a surface come from a dedicated type that names every Instruction field, so adding a field cannot silently change a pattern (2026-11-07, I-733; the bytes are unchanged, so saved SVGs do not change).

The engine bumps that changed this performance are recorded in the [render engine
version history](docs/spec/render-engine-history.md); the prose below states the
reason for each one inline, for the range before the corpus was frozen.

v1.99 extended the objects of sway from lines to arcs and closed forms (circle,
ellipse, triangle, square, polygon). It fires when quality ∈ {perlin, wave, white}
and `dimensions` contains one of position_x / position_y / radius (symmetric with
line; radius is a form's natural axis). Closed forms are performed with periodic
noise whose seam is continuous, polygons are performed edge by edge with the
corners pinned, and arcs pin both endpoints completely so the touching contract
holds. The pink (blurring) path and the quality=none path are unchanged. Because
the performance of the same Score with the same seed changed, the render engine
version went to 5 (past works may look different when replayed, but saved SVGs
are unchanged).

v2.0.5 gave wave-quality sway a phase derived from the performance seed (until
then the sine had a fixed phase, so the waveform was identical even when the seed
changed). The phase is derived deterministically from the seed, and the automatic
closure of closed contours by integer frequency, the pinning of arc endpoints, and
the pinning of polygon corners all hold. Material contours (the contours and
specks of pencil / crayon / chalk and the rest) were made to follow the
performance seed as well. With no performance seed given, output is byte-identical
to before. The render engine version went to 6.

v2.1.0 converted absolute pixels in rendering to a proportional system throughout.
The sway amplitude vocabulary (fine / medium / broad) changed from absolute pixels
against a 1000px canvas (7 / 12 / 30px) to **a ratio against the shape's
representative dimension** (0.025 / 0.08 / 0.18). The representative dimension is
the radius for circle / polygon / arc, the geometric mean of the radii for
ellipse, half the shorter side for square / triangle / cloudform, and the length
for line. Small shapes now sway finely and large shapes broadly. The
`stdDeviation` of blurring (pink) was made proportional the same way (0.009 / 0.03
/ 0.07). Contour subdivision and stroke sampling changed from fixed counts (80 /
49) to length-proportional counts with clamps. The material layer (line width,
dasharray, texture filter, material contour, speck) and the display filter were
made relative to `canvas.unit`, and at `unit=1000` they match the old behavior
(except that speck count follows perimeter and stroke sampling follows length).
Alongside this, the author's calibration raised material contour and speck
strength by a floor method (at strength step s1, floors on contour offset /
opacity and on speck opacity / count; the texture filter was left alone).
Material contours were given `class="material-outline"` so they can be told from
the main line mechanically. The render engine version went to 7.

v2.2.0 made closed forms (circle / ellipse / square / triangle / polygon) draw
their contours with a drawn stroke — the stroke engine. `synthesize_along` was
added to `stroke_engine` to compose a stroke along an arbitrary centerline (the
tool grammar is the same as for line; only the following target is swapped, and
an integrator feeds the intended stride forward so the spring carries only the
residual, removing radial distortion from curvature). The contour is drawn as a
filled band of two subpaths, outer and inner (`class="contour-stroke-v1"`,
fill-rule evenodd). Corners are pinned at their ideal positions and become the
seams of the brush; a closed contour with no corners closes its seam with a linear
ramp. The target weights are every drawn tool except rotring, which keeps a
geometric contour. The band's centerline is the contour after sway is performed,
and material contours and specks coexist with the band. Dashed and dotted styles
keep a thinned geometric contour, because the line style is itself part of the
description. The body element stays geometric (with `stroke="none"` for solid
styles, leaving only the fill), and the bbox and touching contracts are unchanged.
Line and arc output is byte-identical to v2.1. The render engine version went to 8.

v2.3.0 changed the fill of closed forms from a region fill to **a stroke fill that
fills the interior with the material's own touch**, restoring the meaning of
`filled` (`True` = fill the interior with the material's touch, `False` = contour
only; previously closed forms were always filled regardless of `filled`, making it
a dead field). The fill takes intersections of scan lines with the closed contour
in pairs and passes each interior interval through `synthesize_along` as one
stroke (no clipPath is needed; a concave cloudform is handled as intersection
pairs too, and the endpoints move inward by half the line width so the edge aligns
with the contour). The group is `class="fill-stroke-v1"`. The scan angle comes
from the performance seed (uniform over 0-180°) and differs per shape; the
interval is `max(line width × 1.5, canvas.unit × 0.012)` with ±12% jitter.
Complete coverage is not attempted — the grain of the paper is left showing.
rotring keeps a region fill, and shapes too small for three scan lines degrade to
a region fill. When `surface` is given, no material fill is produced (a fill is
the material's default way of filling; `surface` is an explicit printmaking
expression).

**Historical record (render engine 90; superseded by engine 104's `feTurbulence` procedural paper-grain filter in §13.5): `surface.texture="grain"` laid its tool-made marks in one `<pattern>` tile as large as the face's bounding box (widened by the marks' reach) and filled the closed contour itself, the carrier path, with it (before engine 90, a fixed tile of 0.08 units repeated, and its period showed as a lattice).** The tile did not repeat. Logical mark count followed the density, the count per area the fixed tile held (three per 0.08-unit square by default), and the face's size. Each face defined twelve mark shapes and placed them, turned, with `<use>`. Because it added neither a `filter` nor a `clipPath`, all SVG profiles at that time carried the same grain structure (currently there are four profiles including `live`, and `compat` remains filter-free). **⚠ v2.13.20 (ddl engine 18) added one exception**: `surface.texture="solid"`
names the material's default way of filling itself, so it goes to the fill layer
rather than the printmaking layer. All nine *omote* quality words are now values
of `surface.texture`, and the asymmetry where only a fill went to `filled` is
gone (`filled` remains, and a coerce branch derives `solid` and `filled=true`
from each other). Alongside this, the hatch and crosshatch surfaces were replaced with
bands of touch (`class="surface-stroke-v1"`) instead of geometric straight lines
(centerline, angle, interval, and count unchanged; rotring stays geometric), and
sways that are not performed were excluded from the seed key so that the presence
of an inactive sway no longer changes the rendered bytes. The render engine
version went to 9. **In v2.13.24 (render engine 35) the hatch and crosshatch rows became
cut against the contour** — they go through the same intersection machinery the fill uses, so a row
stays inside the shape, a concave form gets one stroke per span and never crosses the void, and a row
that misses the outline draws nothing. No `clipPath` is used, so `compat` keeps the same shape.
**Nothing above the cut moves** — the angle, the pitch, the `spacing_gradient`, and the per-row jitter
are unchanged, and so are the spacing class values (only the count of rows that used to fall outside
the outline goes down).

v2.3.1 made arcs perform as a drawn band too (`class="arc-stroke-v1"`), closing
the last exception left by v2.2.0. The target weights are every drawn tool except
rotring. The band's centerline is the arc after sway is performed, and both ends
are pinned to their intended values. **The geometric arc remains as an invisible
intent element** (`stroke="none"`), and the touching check reads that intent arc
back out of the drawn SVG and guarantees the contract by coordinates (the arc
extractor is unchanged; the band is a filled polygon of `M..L..Z` with no arc
command, so it is not counted twice). **The touching end stays tapered**: the
envelope of stroke synthesis converges to zero at both ends, and since the intent
arc guarantees the contract by coordinates, the band may fade softly at the end
like a free end — the tip and base of a leaf come to look softly extinguished.
Dashed and dotted styles make the intent arc itself visible as a thin dashed or
dotted line. drypoint puts its burr along the performed centerline, and material
contours and specks coexist with the band. The render engine version went to 10.

---

## 14. The Design of Relation

In Saijiki v5 (2026-12-15) mirroring is the only relation word DDL can write. The other ten words (along, not touching, cutting, between, touching, connected, resting on, inside, overlaps, crossing) remain as (a) the relations and performance of saved Scores and (b) the joins that compositions and laws write in numbers (points and two points; §12.6.2, §12.6.3). New DDL cannot write them (§3.3). The wording of the phrases in this chapter is the form of Saijiki v4 and earlier; it explains the meaning and performance of the Score's relations.


### 14.1 Why Relation

The expressive power of tanka comes not from a rich vocabulary but from devices
of relation between words — engo (associated words), kakekotoba (pivot words),
kire (the cut), enjambment.  The infinite holds inside a form of thirty-one
sounds because relation between elements is what carries the meaning.

LeWitt's Wall Drawings are the same.  Their vocabulary is a poorer set than
inku's — lines and a few colors — and yet most of an instruction sheet is a
description of relation (lines not touching, inside the circle, from the midpoint
of the left side toward the upper right corner).  What the viewer reads is not
the individual line either, but the gradient of density, the tension, and the
interval that arise between lines.

Current JSON Score has explicit sequential relations on ordered instructions.
A relation comes from the writer's DDL or an explicit macro emission; it is not
a fixed intermediate-filter technique recipe used to reconnect independent parts.

A vocabulary of relation adds a predicate — syntax — to the core rather than a
noun.  It sits well with the principle that the form pares away the ego: a
grammar of relation is a form that forces compositional judgment on the writer,
not a license for free rein.  It contradicts neither plugin principle 1 (limited
to a macro over vocabulary) nor the Go-like restraint.

### 14.2 Observable Relation Vocabulary (the Score's relations)


The distinction §13.3 draws between emotion words and motion words extends to
relation.  Only physical, externally observable relations are allowed into the
core.

**The Score's relations are limited to these eleven (DDL can write only mirrored):**

| Relation (ja) | Relation (en) | Meaning | Score representation |
|---|---|---|---|
| 沿う | along | placed along the path or direction of the preceding element | `along` |
| 触れない | not touching | approaches the preceding element without contact | `not_touching` |
| 切る | cutting | crosses the preceding element and makes a visual break (the *kire*, the cut, of tanka) | `cutting` |
| 間に | between | placed in the region between the preceding two elements | `between` |
| 触れる | touching | contacts the preceding element; coinciding endpoints compose a closed form | `touching` |
| つながる | connected | joins the current start to a selected start, end, or interior point of a prior Line or Arc, or to the prior endpoint when omitted (the nearest outline point of a closed prior) | `connected` |
| 載る | resting on | rests the lower edge of the current element on the top of the preceding element | `resting_on` |
| 中に | inside | placed inside the preceding closed element | `inside` |
| 重なる | overlaps | placed overlapping part of the preceding element | `overlapping` |
| 横切る | crossing | placed across the preceding element, from one edge past the other | `crossing` |
| 鏡写し | mirrored | mirrors the positions and orientations of two complete shapes or groups across the axis between them | `mirror_relations` |

**Words excluded**: nestle up to, answer, converse with, resonate with — words of
intent and personification, not observable from outside.

Up to Saijiki v4 (as of the v1.52 close), `relation` in the JSON Score appeared only where the
normalized DDL carried an explicit previous-object phrase.  The fixed phrases were
`前の線に沿って` / `前の形に触れない` / `前の線を切る` / `前の二つの間に` in
Japanese, and `along the previous line` / `not touching the previous shape` /
`cutting the previous line` / `between the previous two` in English.  `touching`
is used only where `前の線に触れる` / `前の弧に両端で触れる` or `touching the
previous line` / `touching the previous arc at both ends` makes the contact
explicit; it is never granted spontaneously. `connected` accepts the existing
`前の形につながる` / `connected to the previous shape` and
`connected/connects to [the] start/end of [the] [previous] line/arc`. The latter
selects only the target endpoint; the current shape remains at its canonical start.
For unrotated ordinary Lines and Arcs, left is start and right is end; rotation
and reflection preserve that same endpoint identity. The partway form instead
selects a point excluding both ends during performance. Without either an endpoint
or partway selector, the connection uses prior end to current start. Notions that arrive from natural
language — around, on the same beat, leading or lagging, near or far — are not
relations, and are expressed through position, path, rotation, and spacing.

Up to Saijiki v4, resting on, inside, overlaps and crossing became relations only through the fixed
phrases `前の形に載る` / `resting on the previous shape`, `前の形の中に` / `inside
the previous shape`, `前の形に重なる` / `overlapping the previous shape` and
`前の形を横切る` / `crossing the previous shape` (DDL 18, Score 0.20.0). The
English short forms are `resting on`, `inside`, `overlaps` and `crossing`; the
short form of overlapping is `overlaps` because `overlapping` is the group-layout
word. Crossing is a word apart from cutting, which makes a visual break. They were
added after measuring that 22 of 49 descriptions state joints between things and
that strong readers read those joints as stated.

**Second-round candidates (judged after measurement)**: set apart,
same direction, opposite direction, thinner than, piercing, spanning, surrounding, hanging.  They are added
only once measurement shows the current words to be expressively insufficient.
The one-endpoint `connected` relation entered only after its independent visual
value and finite Line / Arc / Point endpoint family were fixed.

### 14.3 The JSON Score Schema

An optional `relation` field is added to an instruction.

```json
{
  "primitive": "arc",
  "weight": "gouache",
  "relation": {
    "type": "not_touching",
    "gap": "narrow"
  }
}
```

| Field | Values | Meaning |
|---|---|---|
| `type` | `along` / `not_touching` / `cutting` / `between` / `touching` / `connected` / `resting_on` / `inside` / `overlapping` / `crossing` | the kind of relation; the last four, and `connected` to a closed shape, need Score 0.20.0 |
| `gap` | `narrow` / `medium` / `wide` | a guide distance; the concrete value is resolved by the performance |
| `target_instruction_index` | non-negative Score index | the exact preceding Score instruction for checked `connected` / `touching` / `along` / `cutting`; omitted for older relations |
| `target_path_position` | finite 0–1 / `"interior"` | numbers retain the Score 0.11 Line centerline position; the Score 0.13 string selects an interior Line / Arc position during performance, interpolated by sample order and preserving the explicit prior target |
| `target_endpoint` | `start` / `end` | explicit Score 0.12 Connected target endpoint on a prior Line or Arc; it cannot coexist with `target_path_position` |
| `position_authority` | `named_movable` / `numeric_fixed` | position authority of the checked current instruction |
| `touching_constraints` | boolean `dimensions_fixed` / `direction_fixed` pair | explicit dimension and direction constraints for typed `touching`, distinct from omitted normal; absent in older Scores |

**The referent is always the immediately preceding instruction — an implicit
prev reference.**  Only `between` refers to the preceding two elements.
Arbitrary reference by id is not introduced.  Why:

- hallucinated, circular, and forward references cannot arise structurally
- the shared core resolves relation targets deterministically; reference
  resolution is not delegated to the completion model
- it matches LeWitt's craftsman procedure: look at the line already drawn, then
  place the next one

Should reference by id become necessary, that too is considered as a second round
once measurement shows the need.

### 14.4 Sequential Resolution and the Performance (Macro Sway)

Relations are resolved by the renderer, at performance time.  The renderer holds
no constraint solver.  It processes instructions in order and places each one by
referring to the **settled** position and contour of the preceding element —
sequential resolution.

- `not_touching, gap=narrow` -> a distance and bearing within a fixed range of
  the preceding element's contour, drawn per performance
- `along` -> position and phase decided per performance inside a band
  that follows the preceding element's path
- `cutting` -> the crossing angle and the intersection with the preceding
  element, decided per performance within a range
- `between` -> decided inside the region between the preceding two elements
- `touching` -> applies to line, arc, and free line only; the element's two
  endpoints are made to coincide with the two endpoints of the preceding line,
  arc, or free line as the performance realized them (a free line takes the
  ends, and its path is decided between them)
- `connected` -> applies to Line, Arc, Point, and free line (a free line is also
  a target at its end or a selected endpoint, but never at its middle,
  §14.10.4); with `target_endpoint`, the
  current canonical start (Point center) is translated to the selected endpoint
  of a prior Line or Arc; without it, it is translated to the prior canonical
  end (Point center). When the prior is a closed square, circle, ellipse,
  triangle or polygon, the start is translated to the nearest point of its
  outline before any wobble, after rotation and transforms (Score 0.20.0;
  cloudforms and crescents are not targets). The prior, dimensions, curvature,
  and rotation remain unchanged
- `resting_on` / `inside` / `overlapping` / `crossing` -> apply to every shape and
  translate the current element only, from the performed bounds of the current
  and preceding elements. The preceding element never moves, and the current
  keeps its shape, dimensions and direction; free coordinates come from the
  performance seed. When the preceding element belongs to a fill
  (`fill_groups`), its bounds are the part seen inside the fill target, and the
  inner rectangle for `inside` is cut by the target as well (unchanged when they
  do not meet). The resting, crossing and inside positions are drawn from the
  part of the preceding element (its inner rectangle for `inside`) on the paper
  when the current fits there, and from the whole element otherwise. When the
  chosen resting or crossing position leaves the current (a group as a whole)
  off the paper, it moves the least that puts the current on the paper within
  the range that keeps the joint, or to the position in that range nearest the
  paper when none does. Overlapping tries other directions in turn only when
  the seed's direction leaves the current off the paper, and takes the first
  that keeps the current on the paper, or else the first that keeps its center
  on it (the author's decisions, 2026-10-12 and 2026-10-13). `resting_on` sets
  the current lower edge on the preceding
  top and chooses the horizontal center where the current fits the preceding
  width (the center when it is wider). `inside` chooses a position inside the
  preceding closed element's inner rectangle (the bounds of a square; the bounds
  shrunk by 1/√2 about their center for other closed shapes) and fails for open
  shapes, points, or a current that does not fit. `overlapping` chooses the share
  of the current bounds that overlaps the preceding element from 1/3 to 2/3
  (accepted 1/4 to 3/4) and shifts in a seeded direction. `crossing` extends the
  current past both sides of the preceding element across the element's thinner
  direction (vertically past a wide element, horizontally past a tall one) and
  chooses the crossing position along the other direction; when the element is as
  wide as tall, the current crosses along its own longer direction. A current no
  longer than the element in that direction fails (the author's decision,
  2026-10-12).
  A failure records `missing_joint_reference`, `joint_reference_omitted`,
  `unsupported_joint_geometry` or `numeric_joint_position_conflict` and omits only
  the relation. A group of copies (consecutive copies targeting the same preceding element)
  moves as a whole by one translation from its combined bounds for `resting_on`,
  `overlapping` and `crossing` (its arrangement or scatter is kept), and each copy
  is moved inside on its own for `inside` (the author's decision, 2026-10-12). A
  preceding group is taken by its combined bounds. An external group relation
  translates the whole group once.
  Macro emits do not carry these four words yet

Current typed Along / Cutting rendering covers count-one actual Scores. Macro repeated CompositionPlans retain shared relation intent; repeated-instance performance belongs to later materialization. Typed Along aligns
the current line parallel to the preceding line when both
elements are lines and the current direction is unspecified. Explicit direction,
dimensions, and numeric position remain authoritative. Typed Cutting likewise
retains the normal dimensions from the shared resolver or explicit dimensions;
it does not substitute a relation-specific random length. An explicit direction
takes precedence over the performed crossing angle. Ordinary DDL and Macro use
the same meaning. Metadata-free legacy Score relations retain their compatibility
behavior for saved formats.

Under `touching`, when the element is an arc: let the settled endpoints of the
preceding element be P1 and P2, the chord length `c=|P2-P1|`, and the signed
sagitta of the performed arc `b`.  The minor arc is reconstructed with
`r=c²/(8|b|)+|b|/2`.  Its center sits at `r-|b|` from the midpoint of the chord,
on the side opposite the bulge, and the sweep angle is always under 180°.  When
the preceding element is itself an arc, the bulge defaults to the opposite side.
The sign and sweep conventions of the minor arc share a single implementation
with the renderer's SVG arc drawing.  `variation` and the stroke hold the
endpoints fixed and act only on the intermediate span.  For a closed form, a
preceding element without endpoints, or a degenerate chord or sagitta, the
relation is dropped — no repair by coordinate estimation, and no governor.

Endpoints, tangents, and sagitta are verified in the canvas coordinate system,
with every drawing transform composed, including rotations on ancestor groups.

Because a relation is a relative specification, everything chained to a referent
moves when the referent moves.  That is what makes the macro sway hold: the
relation — the order written into the score — is preserved while the composition
changes every time.  §13.1's definition, fine movement inside order, extends from
the tremble of a line to the scale of composition without its principle changing.

An instruction that carries both a region (`at`) and a relation — twin arcs from
a plugin member, for instance — applies the region placement first and resolves
the relation afterwards (v1.94).  Under `touching` the preceding element's
performed endpoints settle the position, so the region is treated as the starting
point of the chain and as information.

The typed compiler carries `connected` from the exact bilingual full literal on
ordinary adjacent direct instructions, and from an explicit relation between
adjacent bound flat Macro Emits, into the same Score consumer. It preserves the
original Score index, dependency slot, owner, and seed. Named positions
are movable; numeric positions are fixed. After named-region resolution, the
checked performer applies only the translation needed to join the endpoints and
does not clamp again. A numeric position succeeds when the required delta is
zero at the existing physical geometry precision and otherwise reports an
explicit conflict.

Recoverable relation failure, including under legacy Stop input, never stops SVG
construction. It records an error and removes only the failed relation; the
current instruction or Macro Emit, its group, and dependent instructions remain
at their original transformed placement with their original Score indices,
owners, and seeds. A lost referent never retargets to the nearest survivor. When
several translations conflict, none is chosen arbitrarily: the original placement
is retained and only relations that cannot hold there are removed. Omitting every
drawing unit and any source, lock, owner, or exact-Score join failure stop both
modes. Older five relations retain their existing warning and wire behavior.
The normal pipeline uses this shared/native path.

An invalid relation discovered by the validator or coerce retains its existing
warning and drop behavior; neither layer invents a relation. A recoverable
failure discovered only by the checked performer records an error and removes
only that relation. Its instruction, group, and dependent instructions continue
at their original transformed placement. Warning-class failures, such as a grid
layout consuming a relation, record a structured warning. Canonically silent
fallbacks, including missing prior bounds and designated degenerate geometry,
drop the relation without a warning.

Engine 45 also carries typed `touching` from ordinary direct instructions and adjacent bound Emits in the same flat Macro into the shared checked performer. The four bilingual full literals carry their declared Line / Arc target to the original PreviousOne; a mismatched primitive cannot reach canonical success. Macros check the actual typed Emits without inventing a source noun condition. Only Line / Arc succeed. The prior stays unchanged, both endpoints coincide, and Arc uses the same minor-arc reconstruction described above. Explicit numeric geometry or relative scale (including normal at factor 1) fixes dimensions; an explicit angle fixes the performed chord direction in canonical endpoint order. Omitted normal may adjust to Touching. Numeric positions retain their anchor and allow clipping; named placement remains movable with clipping. Incompatibility is a typed conflict.

Typed Touching follows the same relation-recovery and original dependency, owner, and drawing-ordinal rules. On failure it records an error and removes only Touching, leaving the current, its group, and dependent instructions at their original transformed placement. Touching without the new metadata retains legacy reconstruction, warning, and drop behavior, and Connected is unchanged.

### 14.5 The Owner of Relations

A relation enters Score only when the writer states it through the sends that
write the instructions or direct typed DDL, or when an explicit macro definition
emits it. The intermediate filter neither adds
nor changes a relation; coerce may only drop an invalid relation with a warning.

### 14.6 Constraints and Prohibitions

1. each instruction has at most one relation
2. an unresolvable relation is not repaired by coordinate inference or a governor
3. The intermediate filter and coerce do not invent relations
4. usage, type distribution, and drop rate are audit mirrors, not firing-rate
   floors or generation controls

### 14.7 Display in Saijiki

A relations (あいだ) category is added to Saijiki.  Laid over the notion of *ma*,
the interval, it shows that the vocabulary of relation is not mere geometric
specification but words for writing negative space and tension.  Displayed as: mirrored. Saijiki v4 and earlier also displayed along, not touching, cutting, between, touching, connected, resting on, inside, overlaps and crossing.

---

### 14.9 The Design of Cloudform (v1.89.1)

#### 14.9.1 Why Cloudform

> The cloud outside the window is never the same shape twice, and people watch
> it without tiring.  To have a work looked at the way one looks out of a
> window — cloudform is the form for that.

A circle or a square comes from its definition.  Cloudform has no definition.
Then who decides the contour — **the performance decides**.  The score records
only the parameters of the process (the character and the size of the sway, the
material), and the renderer generates the contour from the performance seed.
From the same score, a different cloud every time.

"The description persists, the performance is one-time" has until now acted on
placement and on touch.  Cloudform extends the principle to form itself.  A
circle that sways is still a circle, but for a cloudform the realized value of
the sway is its identity.

Cloudform does not imitate a meteorological cloud.  The name follows the cloud
ruler: a shaping word for a **family** of irregular curves, not the cloud of
weather.  Yamato-e haze, the suhama forms of decorated paper, suminagashi
marbling — Japanese form-making has stylized the indefinite not as arbitrariness
but as a form that carries a grammar of irregularity.  Cloudform stands in that
line.  Just as LeWitt's "lines not straight, not touching" defined a line by
negation and by process, cloudform defines a plane by process.

#### 14.9.2 The Generative Process (the Contour Is Decided by the Performance)

The contour is generated by a two-stage deterministic synthesis.  All of it
depends on the performance seed, and the same seed reproduces the same contour.

1. **The base closed curve**: a closed curve whose polar radius r(θ) carries a
   seamless multi-octave 1/f signal.  Low-frequency components make a few large
   lobes ("undulating broadly"), high-frequency components make fine unevenness
   ("swaying narrowly").  The sway vocabulary maps onto the octave distribution
2. **Normal displacement**: a second periodic signal running along the arc length
   of the base curve displaces it along the normal, creating bays and waists —
   suhama-like concavities.  The displacement amplitude is clamped geometrically
   against local radius and curvature, so self-intersection is structurally
   prevented; a strictly positive single-valued polar radius supplies that
   guarantee.  This is not a governor, but the same kind of geometric safety as
   the existing "safe drawing"

The edge quality of the contour is carried by the stroke engine, the tool
grammar — a pencil cloudform and a rotring cloudform are different things.  The
interior is filled by surface (wash, stipple, hatch, mezzotint, and so on).
Combined with `mode: carve` it can cut an irregular light out of a dark ground.
Output passes through Bezier fitting and obeys the point budget.

#### 14.9.3 Composition With Existing Vocabulary (No New Modifier)

Every modifier a cloudform takes is expressed in existing vocabulary:

- **sway** -> the octave distribution of the contour (narrowly / broadly /
  undulating / swaying / bleeding)
- **proportion and size** -> the aspect ratio (written as a width and a height in numbers, for example a cloudform width 0.6, height 0.15 — a band of haze is written this way; up to Saijiki v4 it was written with the words tall, wide and full-width)
- **touch** -> the stroke of the contour (the tool grammar)
- **surface / color** -> the texture and the color of the interior
- **relation** -> a cloudform can be referred to as "the previous shape";
  sequential resolution works against its settled contour and bounding box
- **place / motion** -> its placement (several scattered cloudforms each receive
  their own contour)

#### 14.9.4 The Selection Rule (Not an Escape Hatch)

Cloudform is not "the approximation for when you do not know."  To preserve
condensation by constraint:

1. Filling the plan may select cloudform only when (a) the description explicitly writes
   雲形 / "cloudform", or (b) the instructed subject is itself amorphous — cloud,
   smoke, haze, stain, island silhouette, puddle, and the like
2. an unknown or unclear subject continues to be approximated with the existing
   forms.  Cloudform is never a fallback
3. The intermediate filter and coerce cannot inject or add a cloudform (§10.4 applies).  The lowerer
   only transcribes the normalized form into the primitive cloudform with center
   and size; it never asks an LLM for contour coordinates or control points
4. the frequency and the context of cloudform use are watched as a mirror by the
   motif ledger (see "Accounting for Refinement").  No governor, no floor, no
   generation gate, no automatic preference

#### 14.9.5 Determinism and Identity

Contour generation is a deterministic derivation from the performance seed; it
adds no new source of randomness and no new hash input.  The specification for
computing current `rh3` is unchanged, and saved `rh2` remains legacy without
recalculation. The score holds only the process parameters of the
cloudform — center, size, `variation`, touch, surface, relation, placement — and
stores no contour coordinates.  The contour is a realized value of the
performance.

#### 14.9.6 Accounting for the Form

- **Gained**: a form that does not come from a definition.  The first form in
  which sway is not decoration but the body of the form itself.  A contour that
  invites the viewer's projection — design principle 5, "the viewer is what
  moves," acts most strongly here
- **Lost**: the uniformity of a vocabulary in which form means a definable
  figure.  The risk of becoming an escape hatch when interpretation falters
  (sealed by §14.9.4)

The current identity domain for cloudform and other rendered work is `rh3`.
Stored `rh2` is a legacy read-compatibility domain and is never recalculated.

### 14.10 The Design of the Free Line (DDL 19, Score 0.21.0)

#### 14.10.1 Why a free line

> A line is the track of a moving point. Pushed by one force, the point draws a
> straight line; two forces acting at once bend it into a curve, and two forces
> acting in turn break it into an angle. (After Kandinsky, *Point and Line to
> Plane*.)

A line runs straight from its start to its end. A free line runs between the
same start and end along a path the performance decides. The path is not a
random walk: it is built from a few readable parts, the straight run of one
force, the arc and the free curve of two forces at once, and the corner of two
forces in turn, so the line is free and the viewer can still read the forces in
it (the author's instruction, I-715).

#### 14.10.2 How the path is made (the performance decides it)

The Score keeps a line's start, end, rotation, and placement, and no path
coordinates. The renderer builds the path once, when it draws the mark, from
the mark's seed. A free line that carries path points (`path`, Score 0.28.0,
§18) skips this and passes through those points, as a line does.

1. **Parts**: three to seven parts (straight runs, circular arcs, and free
   curves whose curvature changes evenly), joined smoothly or at corners. One
   part leads in length and the others alternate long and short
2. **The tool chooses the build**: the fine point tools (silverpoint, pencil,
   pen, etching, digital, technical pen; and a saved Score's rotring, burin, and drypoint) use
   straight runs and arcs only; the brushes and broad tools (chalk, oil pastel,
   gouache, watercolor, oil paint, painting knife; and a saved Score's crayon and
   thin and thick brush) also use free curves
3. **Conditions**: the chord is at least a quarter of the path length; the path
   strays sideways at most 0.6 chords and runs from -0.25 to 1.25 chords along
   it; the net turn is at most 450 degrees and the total turn at most 900. The
   path may cross itself. A failed draw is retried up to 64 times, then a fixed
   phrase is used
4. **Sides of the bends**: of the coin's sides and 31 other sets, the set that
   keeps the line farthest from the paper's edges and from the shapes drawn
   before it in drawing order (the boxes of marks that are not lines or free
   lines) is chosen. Lines do not avoid each other
5. The path is laid between the ends after the rotation and the group transform,
   and drawn as it stands

#### 14.10.3 Composition with existing vocabulary (no new modifiers)

- **Size** -> the chord's length: 11/20 of the short edge by default (a line has 6/25), written as `length N`; up to Saijiki v4 the size words had the line's factors and full and half width gave the chord
- **Placement, direction (two points), draw, scatter, line up** -> as for a line. One
  instruction drawing several free lines gives each mark its own path
- **Touch** -> the build and the stroke: a hand tool draws an open stroke
  tapered at both ends with its corners marked; watercolor, oil pastel, the
  painting knife, and etching draw their own line along the path (§13.5); a saved
  Score's rotring draws the path's polyline. Sweep, grain, oil paint, and
  continuity take the line's routes
- **Variation** -> sway about the path, settling to nothing at both ends, which
  stay where they are
- **Wild** -> the stroke synthesis widens the sway, as for a line
- **Relations** -> only those that join at the ends (§14.10.4)

#### 14.10.4 Relations (only those that join at the ends)

A free line takes the connection (to the prior end, a selected endpoint, or a
closed outline) and the touch, both as the current mark and as the one referred
to. Along, not touching, cutting, between, resting on, inside, overlapping,
crossing, mirrored, and a connection to a free line's middle drop only the
relation with its reason, and the free line is drawn (the author's choice,
2026-10-15). The path depends on the shapes drawn before it, so a relation
placed from bounds would make relation solving and path building depend on each
other. Performance bounds (groups and line-up cells) measure a
free line by its start and end, as for a line. Up to Saijiki v4, the only DDL phrase that took a free line as the
previous shape was `connected to the previous shape` (to its end); v5 DDL does not write it.

#### 14.10.5 Selection rule (not an escape hatch)

As for cloudform (§14.9.4), filling the plan may choose a free line only when the
description names one, or when what the description draws is itself a line
without a set shape (a track left behind, a path something took, the trace of a
moving hand). A moving thing or movement and propagation, a sound or its echo, a
feeling, a crowd or a texture, and an abstract mark never become a free line.
Lines with a set shape (a spiral, a wavy line, an arc) and straight or curved
lines are drawn with lines and arcs. Many free lines are never piled or
scattered into an area or a texture, and a free line never approximates what the
reader is unsure of. The rule is item 13 of the work-plan instruction in both
languages (DDL engine 60, I-715 stage B2; stage B2b narrowed it after readings
had spread it to motion, sound, crowds and textures).
The saijiki lists the free line and offers it to filling the plan (`prompt` and
`display` are true; it follows arc).

The composition writes a direction on a free line layer that has none, from how the reading moves the layer (rising, falling, flowing), as two numeric points joining the ends of the chosen range (the free line direction of §12.6.2). A free line has no set shape,
so its motion is said by its direction. Its length stays the default long line.

#### 14.10.6 Determinism and identity

The path derives deterministically from the mark's seed (`free-line-v1`: the
performance seed, the instruction, and the mark) and adds no new source of
randomness. The same Score, seed, and wild setting give the same SVG. The `rh3`
domain is unchanged, and the Score stores no path coordinates. Only works that
draw a free line use Score 0.21.0; every other work keeps its Score and its
picture.

---

## 15. Development Policy

### 15.1 Axes of Development

**Main axis**: web UI (browser) + Python FastAPI + LLM providers (with drawing and Vision model selection, §12.5)

- the reasons: speed of development, ease of demonstration, room to grow
- development happens on the Mac; sustained-load testing runs in dedicated Linux
  test containers (§22)

**Complementary axis (Apple clients)**: native SwiftUI apps (macOS / iPadOS / iOS, `apple/`, canonical: `apple/SWIFT_SPEC.md`)

- standalone apps requiring no server, calling the shared Rust core through UniFFI; distributed for macOS as a signed and notarized `.dmg` (versioned independently in `apple/VERSION`)

**Complementary axis (Android client)**: a native Android app (verified on a Pixel 9) +
LiteRT-LM (Gemma 4 E2B)

- a port that follows the server as canonical, calling the shared Rust core through JNI (the current state is in `android/ANDROID_SPEC.md`)
- kept as the "it runs on a local LLM too" point of difference
- the Android application version is maintained independently in `android/VERSION`

### 15.2 Where Completed Phases Live

Completion records for the PoC and initial features live in
[CHANGELOG.md](CHANGELOG.md) and the [public history
archive](docs/history/changelog-v0.1-v1.71.md).

### 15.3 Current Development Boundary

Current implementation status lives in [Implementation Status](docs/spec/implementation-status.md). New render engine changes belong in [CHANGELOG.md](CHANGELOG.md), and existing version records remain in the history below. This section defines no new implementation phase.

**The per-version engine record moved to the
[render engine history](docs/spec/render-engine-history.md) on 2026-07-28.**
The version history preserves past records. Current version, identity, reference-corpus, preservation, and PNG rules are in §2.1; new changes belong in [CHANGELOG.md](CHANGELOG.md).

## 16. Licensing

**MIT License** (Copyright 2026 Shinichiro Oikawa)

- aligns with the "usable by anyone" concept
- prioritizes adoption and spread of the project
- leaves room for a future dual-license transition if needed

---

## 17. Open Items

The public specification contains neither an open-items list nor operational
procedures. [Implementation status](docs/spec/implementation-status.md) is the
authority for implemented scope, [CHANGELOG.md](CHANGELOG.md) for design and
implementation history, and the [version history](docs/spec/render-engine-history.md) for existing render-layer version records.


---

## 18. JSON Score

`weight: "technical_pen"` requires Score 0.27.0 and cannot be inserted into an older Score edition.

**Painted outlines (DDL 47 / DDL engine 95 / Render 126 / Score 0.30.0)**

Draw one line or free line back to its start with flat or a texture word. The action must be draw; any other action makes no face. Leave out the width. Use at least three distinct points that are not all in a straight line. Give a straight side three points, both ends and the middle. Place a point about every 30 degrees along a curve. Count the repeated start in the limit of 48 points. An omitted surface or empty leaves only the outline. A specified width makes a band.

Score uses the existing `path` and fill or surface fields. These faces require Score 0.30.0 even inside object templates. Grain and sweep cover the face. Fineness, underpainting, reserved and all five fades work as on other closed shapes. Dashed and dotted are omitted with a diagnostic. Color and composition edits preserve the path points. The 3D export includes the face.

On closed paths without a width, turns of at least 63 degrees in screen space stay sharp. Straight runs stay straight and the other points join smoothly. The fill uses the nonzero winding rule. From Render 130, on any path of three or more points (an open line, a band or a closed outline face), a side written with both ends and the middle (the middle bending by at most 2 degrees, its two halves within a ratio of 0.85) is drawn straight with a corner at its end when it turns by at least 28 degrees there; the end of an open path needs no turn. Round shapes that keep turning the same way stay curved. Rows placed along a path are unchanged. Onpu stays at 18.

**Fading within a mark (DDL 46 / DDL engine 94 / Render 125)**

Use one of the five phrases on one shape, line, free line, arc or cloudform. A line may follow a closed path or fade across its width. The named side or center keeps its strength and the opposite edge fades to zero. The fade turns with the shape. On a point, on a background or for an outward fade on an unfilled outline without texture, only the fade is omitted (`unsupported_fade`). A two-point line with no width and no extent in the chosen direction keeps the line and reports `fade_direction_off_axis`.

Score 0.29.0 adds optional `Instruction.fade_within` before `process`: `left_to_right`, `right_to_left`, `top_to_bottom`, `bottom_to_top` or `outward`. Omit it when unused. It requires one non-point mark without a group or row fade. A resource limit reducing a row to one mark does not change its fade.

Measure before rotation. On a line, band or arc the outward radius reaches the farthest point from the box center. From Render 131, an outward fade on a painted or textured face other than a circle or ellipse follows the contour instead of the ellipse of its box, and ends at the edge on every side (only for shapes that every ray from the center crosses exactly once; oil pastel and painting knife faces without texture stay as before). Fade the contour, fill, texture, underpainting and mixed colors together before bleed. The way a mark runs out follows its tool. Chalk and pencil (and crayon in saved Scores) and oil pastel without a texture thin out into sparser grain or strokes. Gouache and oil paint pale while keeping streaks in a directional fade, and grain in an outward fade. A painting-knife face without a texture runs out in ever shorter, smaller and fewer pulls. Other tools fade smoothly. Beyond the point where a smooth fade runs out, no colour remains (render engine 129). Compat omits the fade and records `texture_degraded`.

**Curved bands and rotation along a path (DDL 45 / DDL engine 93 / Render 123)**

For one line or free line between two endpoints or along a path, `width 0.03` makes a band 3% of the short side wide. Use `width 0.1 to 0.3` to vary it from start to end. Width must be greater than 0 and at most 1. In a row it applies to each line. On a path both kinds of line follow the same curve. Omit width for the usual tool stroke. A two-point free line keeps its own bends. Avoid grain, brush marks, hatching and sweeps on bands. Render engine 124 smooths the edges of wide strokes on large loops. The centerline simplification tolerance is 0.00003 times the shorter paper side. The outline tolerance is 0.00005 times that side for the technical pen and 0.00015 for other tools. Mixing uses the same outline.

In render engine 124, wide strokes follow both explicit rotations and rotation along a path. The renderer builds the band from the rotated centerline and uses the same outline for filling and mixing. For lines and free lines with a path, with or without a specified width, 3D export uses the same smoothed centerline as the drawing, simplified with a tolerance of 0.0003 times the shorter paper side.

For example, `Draw one width 0.1 to 0.3 blue watercolor line on "bend" (from horizontal 0.1, vertical 0.5 to horizontal 0.5, vertical 0.3 to horizontal 0.9, vertical 0.5).`

Use 3–48 points for a single line or 3–16 for a standalone row of at least two marks. For a row between two endpoints or on a path, `rotated with the path` aligns the horizontal axis with the path. Lines specified by length cross it at right angles. Omit numeric rotation. The top faces outward on loops, generally up on open paths and left of travel on straight vertical paths. Path strokes and aligned rows pass smoothly through the points except at turns of 120 degrees or more. Ordinary rows still follow straight segments.

Score 0.28.0 uses optional instruction fields `path` (points), `stroke_width` (start and end widths) and `arrangement.follow_path` for rows. Curves use centripetal Catmull–Rom interpolation. Overlaps are painted once and holes stay open. Older readers warn and draw path strokes using `from_` and `to`. On loops `to` is halfway around the path.

**Counting a row made by one sentence (DDL engine 98 / Render 133 / Score 0.32.0)**

Under the limit on drawing instructions (the "instructions per work" setting, 64 by default), the drawing instructions of a row made by one sentence (an alternation, a sequence repeated in order, or sets) count as one. This applies only when everything in the row is an ordinary shape, with no object definition or named word. A kind that never performs because the count is too small is still counted on its own, so adding kinds cannot get past the limit. The limits on marks, marks per instruction and SVG size are unchanged.

Only a Score that would exceed the limit without this way of counting names 0.32.0. The version and content of every other Score are unchanged, and a Score of 0.31.0 or earlier is still checked the old way when it is drawn. The limit checks of the laws and color stages use the same count.

The record of a sentence left out for a limit (`resource_omissions`) carries `label` (`line` is the 1-based line of the DDL, `name` is the quoted place name on that line, or else the first 24 characters of the line), and Web, the CLI and the Apple apps name it. A request to review the DDL returns, for each line that would be left out, how far over which limit the drawing is, and marks with "(focal)" the lines that draw the focal thing of the composition reading. A review answer that loses more to the limits than the DDL it was shown is not used (stop reason `over_limit`).

**Ring widths and stated line lengths (DDL 48 / DDL engine 97 / Render 132 / Score 0.31.0)**

A Score with an instruction (including one in an object template) that carries `outline_width` or `arrangement.fixed_length` is 0.31.0. The edition and the bytes of a Score with neither are unchanged, and a Score that names 0.30.0 or lower and carries either field is refused. When an instruction in an older spelling is rewritten and the two Scores are compared, a difference in `fixed_length` alone does not make them different. In sets, alternations and sequences repeated in order, the width of a line or ring belongs to the shape of its own phrase.

A circle, ellipse or arc instruction carries `outline_width` (the width of its ring as one number above 0 and at most 1, in short sides) only when it was stated. It is separate from a line's `stroke_width`, and is not written when absent, so the bytes of scores without it do not change. An older reader ignores it and draws the thin ring, warning about the unknown field when the score is of a newer edition. The renderer takes the centerline after rotation, paper aspect and fluctuation words and paints it the way a wide line is painted. A width above twice the radius gives a disc with no hole; the ends of an arc are round. Rows, scatters, tiling, relations and fades (including fades within a face) apply as they do to other marks, and mixing with the paint below, size estimates and the 3D export count the width. The color stage does not fill a ring and counts its area as length times width.

For ordinary polyline rows, use these rules. Repeat to between points, as in from horizontal 0.2, vertical 0.2 to horizontal 0.8, vertical 0.2 to horizontal 0.8, vertical 0.4. Use 3–16 points with measured coordinates in [0,1]. Adjacent points must differ. Two points retain the exact edition and bytes of a numeric segment row.

Score 0.26.0 stores absolute points in the polyline recipe of arrangement.resolved.recipe in one instruction. Handwritten Scores must specify `jitter: 0`. Polylines reject jitter, rhythm spacing, a separate trajectory and an enclosing group anchor. Measure length L in short-side units. For the admitted count n, sample iL/(n−1) including both ends, or iL/n starting at the first point when the ends coincide, for i from 0 through n−1. A sole survivor goes at L/2. Skip centroid translation. Preserve color cycles, transitions and fades. For a row of two or more, a zero endpoint difference on the requested fade axis gives fade_direction_off_axis. Outward fade works on loops.

Legacy orientation phrases yield the same Score as numeric angles. On round dots, lines and free lines they block with `invalid_numeric_angle`. Use endpoints for line direction. Existing numeric angles retain their scope.

Explicit sway reaches the existing `Instruction.variation` through the three-dimensional resolver in §13.6. Score deserialization retains its existing Medium / Medium / None defaults, distinct from defaults resolved when source supplies at least one slot. Authors do not write internal Variation JSON directly in natural DDL.

Explicit named positions reach the same geometry consumer from ordinary DDL and declared flat Macros, which resolves `at.region` from the ranges below. Ranges use canvas axes from zero to one and are built from three equal bands on each axis (0 to 1/3, 1/3 to 2/3, 2/3 to 1); the edges and corners keep their own narrower ranges.

- Place and draw at one spot: `at.region` is the range shrunk to two thirds about its center, and the anchor is chosen inside it at performance time. It is not a whole-shape fit area.
- Scatter and tile keep the marks inside the range. A scatter anchors at the range's center with the range's size as its domain; a tile takes the range as `at.region` and lays its grid inside. On a canvas that is not square, the grid still fills the range from its own top-left corner (render engine 86).
- A line-up of more than one mark runs on the chord that the line through the range's center, in the row's direction, cuts across the canvas, with its marks at the centers of equal cells of that chord (DDL engine 63); the position word says where the row runs. A horizontal row or a vertical column crosses the whole canvas through the range's center and is centered on the canvas along itself; a diagonal row can be shorter than the canvas's short side, and its step is the chord over the count. Without a direction, the row follows the range's long side: comparing the range's width and height as fractions of the canvas, a taller range gives a vertical column and any other range a horizontal row. A row whose ends are written as a numeric segment puts its first and last mark on the two points (numeric segments below, DDL engine 65).
- A line-up or scatter of one mark behaves like place.
- An omitted position is `center` for place and draw, and the whole canvas for a line-up, scatter, or tile.

| Place identity | Region [x0,y0,x1,y1] |
|---|---|
| top | [0,0,1,1/3] |
| bottom | [0,2/3,1,1] |
| left_edge | [0,0,1/10,1] |
| right_edge | [9/10,0,1,1] |
| top_edge | [0,0,1,1/10] |
| bottom_edge | [0,9/10,1,1] |
| center | [1/3,1/3,2/3,2/3] (the middle cell) |
| corner | One of upper-left [0,0,1/5,1/5], upper-right [4/5,0,1,1/5], lower-left [0,4/5,1/5,1], lower-right [4/5,4/5,1,1] |

`center` (中心) is the middle cell, and a mark placed there anchors in `[7/18,7/18,11/18,11/18]`, the same as a mark placed with its position omitted; only an Anchor's `center` is the single point (0.5, 0.5). Edges are narrow bands, not fixed points. English names each edge with a hyphen or a space (`left-edge` or `left edge`, and likewise for right, top, and bottom; DDL 17), so the words a completion keeps before a range's parenthesis are matched against the edge's range in either spelling (§12.7.1).
The lowerer that lowers to Score selects a corner deterministically (no model) in the dedicated `inku.score-place-selection.v1` domain. It frames verified original
pre- and expanded-meaning digests, a composition seed tagged to distinguish None from Some(0), and either the
original direct logical ordinal or the Macro semantic ordinal, expansion path, and generated ordinal.
The first SHA-256 byte modulo four selects upper-left, upper-right, lower-left, then lower-right.
Different composition seeds may select the same corner. Source, canonical meaning, and provenance never receive the
selected corner; the existing Renderer render seed chooses its anchor within that region.
One rational policy table converts to Score f64 only at the final boundary.
The policy ID stays unchanged while its content digest changes; this does not introduce a semantic schema version.
Unspecified positions are not backfilled; named/numeric conflicts remain enforced.

Numeric ranges (DDL Spec 15, DDL engine 52): a position may be written as a range of canvas fractions.

- Form: the range follows the author's own words in parentheses (`右下（横0.67〜1、縦0.67〜1）に`, `at the bottom right (horizontal 0.67 to 1, vertical 0.67 to 1)`), or stands alone (`画面の横0.2〜0.5、縦0〜0.3の範囲に`, `in the range horizontal 0.2 to 0.5, vertical 0 to 0.3`). The words before the parenthesis are kept as the original words, and the compiler never reads them, so no vocabulary grows. In Japanese the words run from the start of the clause, a comma, or `を` to the parenthesis; in English they follow the preposition `at`, `in`, or `on`. A Japanese range is followed by `に`.
- Language mode: the Japanese forms are read only in a Japanese instruction and the English forms only in an English one. Japanese accepts full-width and ASCII parentheses, the wave dash `〜`, the full-width tilde `～`, the ASCII tilde `~`, and the ASCII and full-width hyphens `-` and `－` as the range mark (hyphens by the author's decision of 2026-10-05; a bound is never negative, so a hyphen between two numbers can only join them), `、`, `，`, or `,` between the axes, and full-width digits, periods, and slashes. English accepts ASCII parentheses, `to`, the ASCII hyphen `-` or the en dash `–` for the range (hyphen and en dash by the author's decision of 2026-10-05), `,` between the axes, and ASCII digits only; `~` is not a range there.
- Values: see §18.1. Every bound lies in 0 to 1 and each start is below its end (a zero width is refused). A range outside these limits is `invalid_numeric_range` (blocking). In English a period right after a whole number ends the sentence: a point is a decimal point only when a digit follows it (`… vertical 0.66 to 1.` reads the bound 1; DDL engine 71, before which a range or two points ending so were not read and fell to the default place).
- Meaning: the four bounds are exact rationals and draw by the same rules as a named position (the list above). A named position and a numeric range with the same numbers give the same plan. The original words stay in provenance only, not in the meaning or its digest, so rewording them leaves the drawing unchanged. When only the words differ from the record, placement rewrites the bounds before drawing (§12.17).
- Conflicts and unsupported uses: two or more of a named position, a numeric position, and a numeric range on one mark conflict. A call to an object word with an `aspect` (§4.14) uses a numeric range as its position, just as a square does. A numeric range on a scene word call applies once to the outer placement of the entire body (§4.14). A numeric range on a coordinated-group member has no Score form yet and is reported as unsupported.
- In the Score, the numbers from the range fill `at.region` and the `anchor` (a `named` region) and `domain` of `arrangement.resolved`.
- Fill (DDL engine 56, 2026-10-02): a fill range written in numbers (`右（横2/3〜1、縦0〜1）に、黄色い四角を埋める。`) fills that whole range, as the position word with the same numbers does; a fill run of colors or other fields does the same. The Score puts the numbers in the fill rectangle's `bounds` and records the range's origin (`fill_groups[].target.owner`) as `numeric_range`, with the `source` where it was written. A Score with that origin is version 0.18.0. The renderer reads only the numbers, so the drawing matches the position word with the same numbers. A numeric range on the shape being filled places that shape as a position word does, with no change to the Score form.
- Composition mark (2026-10-03, withdrawn 2026-10-05): in Builds 1155 to 1163 a range the composition writes (§12.6.2) carried the mark `［構図］` (`[composition]` in English) before it. Like the words before the parentheses, the mark is not read and enters neither the meaning nor its digest (`［構図］右下（横2/3〜1、縦2/3〜1）に` gives the same plan as `右下（横2/3〜1、縦2/3〜1）に`). It lowered how naturally the DDL reads, so by the author's decision of 2026-10-05 it is no longer written. Marks in saved works are read as before.

Numeric segments (DDL Spec 21, DDL engine 65; the author's decision of 2026-10-19 to let the ends be written in numbers): the two ends of a row or of a line may be written as two points in canvas fractions.

- Form: Japanese writes 「（画面の）横A、縦Bから横C、縦Dまで」 (`画面の横0.118、縦0.5から横0.882、縦0.5まで、半径0.03の青の細いペンの空の円を5個並べる。`), and English writes `from horizontal A, vertical B to horizontal C, vertical D` (`line up 5 blue thin pen empty circles radius 0.03 from horizontal 0.118, vertical 0.5 to horizontal 0.882, vertical 0.5.`). Like a numeric range, it is read as one lexeme before the words. `画面の` may be left out. The Japanese separators between the axes, full-width characters and spaces are those of a numeric range; English ignores the case of its words, and the comma between the axes may be left out, as in a numeric position. Values follow the range rules in §18.1.
- Check: both points lie on the canvas (each value in 0 to 1) and are not the same point. Otherwise the segment is `invalid_numeric_segment` (blocking).
- Meaning: the two points are exact rationals (the meaning's `numeric_segment` is `{"basis":"canvas_axes","from":[x,y],"to":[x,y]}`; a sentence without one keeps its meaning and provenance bytes and their digests). Two or more of a named position, a numeric position, a numeric range, and a numeric segment on one mark conflict.
- Line up (two marks or more): the first mark sits on the first point, the last on the second, and the rest at equal steps between. The anchor is the single point midway between them (the `named` region `[x,y,x,y]`). With the same vertical and the first point on the left, the row is horizontal (its cell is the horizontal difference in short-side units over the count minus one, and its domain is [cell × count, canvas height]); with the same horizontal and the first point on top, it is vertical (domain [canvas width, cell × count]); any other row, right to left and bottom to top included, steps diagonally from the first point to the second (its step is the difference in short-side units over the count minus one, and its domain is the canvas). A count reduced for resources rebuilds the cell or step from the reduced count and keeps both ends; a single mark left sits in the middle.
- Line and free line (drawn or placed, one): `from` is the first point and `to` the second, with no rotation.
- Unsupported uses and conflicts: one closed shape, point or arc placed, a line-up of one, scatter, tile and fill, two or more lines placed, a coordinated-group member, and a shape being filled are `unsupported_numeric_segment`. The two points set the direction and the length, so a single line's length (a numeric size) and a numeric angle are `numeric_segment_conflict` (up to Saijiki v4, a size word, width word (full width, half width), angle word and line-up direction word did the same; v5 does not read these words, so they are diagnosed as unreadable phrases). On a Macro caller it is `unbound_macro_caller_meaning`.
- The work plan (the underdrawing) does not read a sentence with a numeric segment, so, as with a numeric position, "Change the arrangement" (§12.6.3) does not choose the work again (except a layer of its laws record). The Score form is unchanged.

Numeric angles (DDL Spec 22, DDL engine 66; 2026-10-20, stage B-4a): the angle a mark turns may be written as a number of degrees.

- Form: Japanese writes 「回転A度」 (`画面の横0.5、縦0.5の位置に、一辺0.1の回転30度の赤い四角を1個置く。`), and English writes `rotated A degrees` (or `degree`; `place one red square side length 0.1 rotated 30 degrees at horizontal 0.5, vertical 0.5.`). Like a numeric range or segment, it is read as one lexeme before the words, so its whole number is not read as a count. Japanese writes it at the head of a phrase or after 「の」, 「、」 and the like, joined to the shape with 「の」; English writes it after the noun, as a numeric size, in any letter case. 「回転」 or `rotated` without a number is still the angle word whose angle the seed chooses.
- Values: a measure under §18.1, from 0 up to but not including 360. Otherwise the angle is `invalid_numeric_angle` (blocking).
- Meaning: the Score's `rotation` becomes A degrees (clockwise, y down, as the Score turns marks). It turns every mark of its sentence (one mark, a row, a tile or a scatter). A legacy waxing or waning arc (saved compatibility) adds its 90 or 270 degrees on top, as with an angle word. The meaning's `numeric_angle` is `{"degrees":an exact rational,"sense":"clockwise"}`; a sentence without one keeps its meaning and provenance bytes and their digests. A numeric angle on a mirrored sentence is treated as an angle word there.
- Unsupported uses and conflicts: a point takes no angle (`unsupported_angle_for_primitive`). Written twice, it is `conflicting_angles` (up to Saijiki v4, also with an angle word). One line or free line between two points has its direction from them, so it is `numeric_segment_conflict` there. On a Macro caller it is `unbound_macro_caller_meaning`.
- The underdrawing writes a numeric angle with `turn` (§12.6.2). As with a numeric position, "Change the arrangement" (§12.6.3) does not choose a numeric angle again (except a layer of its laws record). The Score form is unchanged.

Fades and color shifts (DDL Spec 23, DDL engine 67; the author's decisions of 2026-10-20 "add the words and take every law in", "a grammar form" and "in order, shifting step by step"): as the forms the color stage writes for its color laws (B13 and B14, the fades, and B16, the color shift), the marks of a row or a scatter may fade, and a color sequence may run once through the marks. Both are grammar; no Saijiki word is added.

- Fade form: Japanese writes 「左から右へ薄れさせて、」, 「右から左へ薄れさせて、」, 「上から下へ薄れさせて、」, 「下から上へ薄れさせて、」 or 「中心から外へ薄れさせて、」 (`画面の横0.1〜0.9、縦0.45〜0.55の範囲に、左から右へ薄れさせて、赤い小さな円を5個並べる。`), and English ends the sentence with `fading from left to right` (or `right to left`, `top to bottom`, `bottom to top`) or `fading outward from the center` (`line up 5 small red circles in the range horizontal 0.1 to 0.9, vertical 0.45 to 0.55, fading from left to right.`). Like a numeric range, it is read as one lexeme before the words, so the place words inside it (上, 下, 中心) are not read alone. Japanese writes it at the head of a phrase or after 「、」, 「の」 and the like; English reads it in any letter case. It may stand with a color sequence. One fade is allowed in a sentence; two are `conflicting_fades`.
- Fade for two or more marks: the Score's `Arrangement.fade`. The four directions are `directional` on a row of two or more marks (a range's row, a row between two numeric points, a diagonal row): the mark at the named end is the darkest (a line's opacity ceiling 0.70, a fill at 0.625 of it), fading to 0.26 at the other end. A row's marks are numbered from the left on a horizontal row, from the top on a vertical row, and from the first point on a row between two points. When the named end is not where the numbering starts, the same marks are numbered from the other end (a horizontal row becomes a diagonal row stepping (−cell, 0), a vertical row (0, −cell), and a diagonal row's step changes its sign), and every mark keeps its place. Outward is `outward` on a row or a scatter of two or more marks: the marks nearest the center (the arrangement's center, else the place's center, else the marks' centroid) are the darkest (0.62 to 0.18, a fill at 0.55 of it). A color hint's atmosphere words (haze and the like) take precedence over a fade. The meaning's `fade` is `{"direction":the direction}`; a sentence without one keeps its meaning and provenance bytes and their digests.
- Unsupported fades: a direction not along its row (left or right on a vertical row, up or down on a horizontal one) is `fade_direction_off_axis`. A tiled grid, a bundle at one place, a fill, or one of the four directions on a scatter of two or more is `unsupported_fade`. On a Macro caller it is `unbound_macro_caller_meaning`. Each leaves its sentence out with the reason; none is dropped in silence.
- Color shift: 「A・B・Cの順に段々に移して、」 (English `shifting through A, B, and C in order`) runs the same color sequence as 「順に繰り返して」 once from one end of the marks to the other instead of repeating it. Mark k takes item floor(k × items ÷ marks), so the Score's `color_cycle` is as long as the marks (`黄・橙・赤の順に段々に移して、小さな円を9個並べる。` is yellow, yellow, yellow, orange, orange, orange, red, red, red). It takes a line-up or a tile only: a scatter or a fill is `unsupported_color_shift`, and fewer marks than colors is `color_shift_longer_than_count`. A sequence of shapes, groups, tools or the like does not shift (`shift_needs_colors`). The meaning's color sequence has `kind` `shift`; a repeating one keeps `cycle`.
- Fades with colors: a row numbered from its other end for its fade widens its color sequence (alternating, in order or shifting) to one color per mark and then reverses it, so each color stays on the mark the row's own numbering gives it (`赤と灰を交互にして、右から左へ薄れさせて、` is red, gray, red, gray from the left).
- Three or more colors in turn: 「A・B・Cの順に繰り返して、」 (`repeating A, B, and C in order`) already cycles three or more colors. The work plan's numeric printing wrote only two alternating colors; from DDL 23 it also writes three or more in order (「順に繰り返して」), a shift and a fade, for the color stage. The laws stage still prints two colors only.
- The work plan's words do not include them. "Change the arrangement" (§12.6.3) keeps the clauses of a sentence with a color-only sequence or a fade as written and chooses its range again. The Score form and the render engine are unchanged.
Unsupported noncenter relations remain unsupported and are never silently discarded. The normal shared runtime,
UI, and persistence path uses this delivery.

JSON Score is the machine-readable score produced by the shared lowerer from verified meaning.  It is not the
final work; it is the structure that the renderer performs.

Important score concepts:

- `canvas`: selected canvas aspect identifier, such as `square` or `golden`
- `instructions`: ordered drawing instructions
- primitive fields: the canonical exact ten, line, circle, ellipse, triangle, square, polygon, arc, point, cloudform, and free_line, plus related process data. Point is a round filled mark with an identity distinct from Circle. free_line (the free line, Score 0.21.0) has a line's geometry and, without a written `path`, a path the performance decides (§14.10). `rectangle` is not a primitive and requires a separate author ruling and schema / version before it can be added
- `weight`: material / tool quality
- `process`: how the mark's making shows (the aspect tool): `scraped` (drawn, then scraped back with a knife), `reserved` (not drawn; the other marks are left out inside its shape) or `restated` (drawn three times, thinly, each shifted a little). It needs Score 0.25.0; a Score with no process keeps its earlier edition and its JSON, since the field is not written when absent. It is the last field of `Instruction`. Render engine 106 draws it (§13.5, “The making processes”).
- `variation`: visible wobble, blur, tremble, or motion behavior
- `arrangement`: count, distribution, paths, grouping, density, fade, and color cycles
- `rotation`: shape-level or group-level orientation
- `color_hint`: optional hint used when resolving catalog colors, and the descriptive markers the renderer reads as the character of a drawing
- `note`: optional machine-written processing annotation. It never reaches the drawing: it is outside the performance seed allowlist, and the old Stage 2 that wrote the Score was instructed never to emit it (no LLM writes the Score now). Coerce and the API record their diagnostics here so that a diagnostic can no longer be mistaken for a color description. **It is a chronological record of processing steps, not a summary of the final Score or drawing state.** A later step may supersede an earlier diagnostic while both remain recorded, so no single `note` clause is evidence of the current color, shape, or placement. It is declared second, because an optional field's fill rate rises toward the tail of the declaration order
- `at.region`: optional normalized placement region `[x0,y0,x1,y1]` resolved by the renderer seed
- `relation`: optional observable relation to the previous instruction(s), covering the 11 relations of §14.2: `along`, `not_touching`, `cutting`, `between`, `touching`, `connected`, `resting_on`, `inside`, `overlapping`, `crossing`, and `mirrored` (carried in `mirror_relations`); `touching` pins both endpoints, while `connected` translates only the current start to the prior end

A count the description states outright outranks any later reading of it.
Canonical meaning keeps the value as lossless symbolic intent. The pure
resource-ceiling preflight runs before expansion, allocation, or any other
O(count) materialization. A value such as `u32::MAX` is neither clamped nor silently
rewritten to a representative count; a standalone primitive draws its safe
source-ordered prefix and diagnoses the requested and executed counts. Threshold
and representation behavior remaining in the current runtime is compatibility
behavior, not semantic authority to change the canonical count into another
value.

**Size has three authorities.** Unspecified, explicit qualitative, and explicit
numeric geometry remain distinct. For standalone and repeated placements, independently of count, a circle, square, ellipse, cloudform, triangle, or polygon uses `6/25` (0.24) of the canvas
short edge for diameter, side, or width; ellipse and cloudform height is `3/5`
of width. Normal line length and normal arc chord are also `6/25`, and a free
line's normal length is `11/20` (0.55); arc sagitta
is one quarter of its chord, and normal point diameter is `3/250` (0.012).
The Saijiki size words of v4 and earlier, very small, small, normal-sized, large and very large, used factors `3/8`, `1/2`, `1`, `3/2` and `7/4` (v5 ordinary DDL does not read them; the migration of saved works rewrites them into numeric dimensions with these factors). The internal geometry policy also retains `3/4`, `5/4`, `2` and `8/3` for its nine `CoreModifierValue` classes and compatibility with saved Macro definitions; these are not Saijiki words. One exact rational factor is applied once to the
normal geometry: length for line, similar chord and sagitta for arc, and diameter
for point. Existing `small` means standard-small, while an explicit
"normal size" remains distinct from unspecified. A qualitative factor is not multiplied into explicit numeric geometry. When numeric geometry, qualitative size, or full/half width supply multiple candidates, each remains independent. `ConflictingSizeSpecifications` records the candidate and effective extents, and both legacy Stop and OmitAndContinue recover by scaling to the smallest reference extent while retaining the original specifications and explicit aspect. Free-form degree synonyms and hidden LLM completion are not added.

Explicit numeric geometry retains dimension, basis, canonical base-10
coefficient / scale, and source-spelling provenance. Conversion to Score `f64`
happens at one deterministic lowering boundary only, with no silent clamp or
rescale. Past fixed calibration of circle `0.038` and ellipse `0.06×0.032` is no
longer an active candidate. Before context is available, a candidate retains
symbolic size intent. The old values and rationale remain in the changelog.

For dimension syntax and units see §18.1. The single canonical owner for resolving size and position is `inku-ddl`; its
identity / digest is `inku.geometry-resolution-policy.v1`. The compiler lock
references and attests that identity / digest, while `ddl_engine_version` is
activation metadata only. There is no `size_rule_version` or second owner.

The same policy owns explicit angles. `horizontal=0`, `vertical=90`, and
`diagonal` selects from `45 / 135 / 225 / 315`. `rising` and `falling` select
integer degrees in `[-37,-23]` and `[23,37]`; `left_rising` and `left_falling`
select in `[203,217]` and `[143,157]`. `rotated` makes a finite uniform choice
among integer degrees more than five degrees from every 45-degree boundary.
The angle-specific SHA-256 domain frames the lock-verified original pre- and
expanded-meaning digests, tagged optional `composition_seed`, logical
occurrence, and angle identity. Equivalent inline and continuation meaning
selects the same angle; distinct true occurrences have distinct keys.
Render seed, raw source bytes, and the full lock digest are excluded.

A circle or point keeps the same radial extent under rotation. An ellipse uses its ideal
rotated ellipse extent, cloudform and square use the rotated rectangular envelope of
their declared width and height, and line, free line, and arc use their final finite geometry (a free line its ends, not its path). Numeric placement rotates short-edge units in
physical space and clips at the canvas. Named placement keeps the
existing size and `at.region`. Line, arc, and square angles use the
same resolver for direct instructions and flat Macro Emits and reach
`Score.rotation`. An explicit angle on round point is unsupported and is not
reinterpreted as another rotated shape.

A named Score instruction has no `center`
or `position`; it carries its resolved `radius` or `size` and `at.region`.
Line, arc, and point carry finite baseline geometry and a semantic anchor plus
`at.region`, which the Renderer moves by that anchor.
Numeric anchors remain in the unit interval. The named path does not
intersect the region with shape-safe bounds,
shrink dimensions, relocate or resample to fit, or stop on an empty intersection.

The author's A ruling allows clipping. The Renderer retains its existing
short-edge conversion of region extents, performance-seed anchor selection, and
unit-interval base-point clamp, including a square's top-left point. This is not
a promise that no coordinate adjustment occurs or that the whole shape always
stays on the paper. Engine 42 preserves the existing wire in which coordinates use
normalized canvas axes while size, radius, and gap use the canvas short edge.
It computes square and triangle semantic centers, movement, rotation pivots,
performed bounds, relations, composite offsets, and arrangement fitting in one
physical short-edge coordinate family before converting back to each axis.
Public helpers called without a canvas keep their prior normalized-coordinate
compatibility.
Engine 43 uses the endpoint midpoint for line, the chord midpoint for arc, and
the center for point as semantic anchors. A typed arc carries its chord midpoint
in the existing optional `position`; an old Score arc with that field absent
keeps its circle-center anchor and rotation behavior.

In the shared path, an omitted count resolves to one for place/draw and eight for a standalone line-up/scatter/tile; groups and fills use dedicated omission rules. Explicit count remains symbolic intent until resource checks permit repetition materialization. Zero is diagnosed, and a qualitative count is not silently assigned an integer. Omitted touch resolves to
pen, omitted continuity to solid, and an omitted closed surface to filled.
Explicit empty stays unfilled, while explicit solid reaches the same existing
fill path. An omitted color requires explicit observations of the actual
background, black, and white RGB and OKLCH L values from the same Renderer
`work_color_assignment` / `resolve_color` path. The single `inku-ddl` policy
chooses whichever of black and white has the larger lightness distance from the
background, choosing black on a tie. On a support that covers the background (the
charcoal ground and the mezzotint), the distance is taken from what the support
shows instead (its body laid over the background; the body's color and opacity
come from the `inku-score` table the renderer shares, DDL engine 61). An explicit color needs no color-catalog context
and remains unchanged. Explicit fields win independently. Legacy Stop and OmitAndContinue inputs share local recovery. Recovery omits
unsupported color, touch, continuity, surface quality, or intensity as an
independent field and records the contrast color, pen, solid, fill, or retained
explicit quality actually used. Other failures omit the smallest source
instruction, Macro Emit / structural subtree / invocation, Ground, or coordinated
group. A failed relation is diagnosed and removed on its own, leaving the shape or group at its original transformed placement. Previous-one / two relation meaning keeps
its original source indices and is never rebound to compressed post-omission
indices. The lowering result retains canvas, background, resolved color context,
geometry-policy digest, mode, outcome, gaps, owners, spans, and dispositions,
while source semantics, canonical meaning, and provenance remain free of
defaults.

The quiet-density governor, which thins repetition for still, membranous, or
remembered scenes, does not apply to a group whose count was stated: quiet is a
reading of the scene, and a stated number is not a reading. When the literal
groups together exceed `max_expanded_primitives` (400 by default), the largest is
represented first and the budget is rechecked before the next one gives way, so
the small groups a reader could have counted stay literal.

Line and arc remain unfilled, while point is a round filled mark. An explicit
surface or variation on point remains typed unsupported.

The scene-tone rule currently chooses from the abstract colors alone:

- spring, flowers, buds, and warm light lean toward red / green / white
- water, night, moon, rain, mist, and cold air lean toward blue / white / gray
- forest, leaves, grass, moss, and fragrance lean toward green / white / gray

Nuance that cannot be represented by the nine abstract colors (§3.1) is retained
in `color_hint` for catalog-based rendering.

Relations are sequential. `along`, `not_touching`, `cutting`, `touching`, and `connected` refer to the immediately previous instruction; `between` refers to the previous two. There are no arbitrary ids, forward references, or repair governors for relations. Invalid relations are removed with validation/coercion warnings, and their instructions are drawn without the relation. A recoverable Connected failure likewise omits only the relation, retaining the current instruction, its group, and subsequent instructions. Coercion may remove an invalid relation but must not add a new one. JSON Score `relation` is reserved for explicit previous-object phrases in normalized DDL: `前の線に沿って` / `along the previous line`, `前の形に触れない` / `not touching the previous shape`, `前の線を切る` / `cutting the previous line`, `前の二つの間に` / `between the previous two`, the explicit contact phrases `前の線に触れる` / `touching the previous line` or `前の弧に両端で触れる` / `touching the previous arc at both ends`, and `前の形につながる` / `connected to the previous shape`. Touching and Connected are never added spontaneously. Natural-language proximity, rhythm, ahead/behind, near, and far are represented with position, path, rotation, and spacing instead of relation.

An instruction that carries both a region (`at`) and a relation (such as plugin-member double arcs) is placed by its region first and then resolved by its relation (v1.94); for touching, the previous instruction’s endpoints decide the final position, so the region acts as chain-start information. Relations discovered unresolvable only at performance are dropped. Warning-class failures, such as a grid layout consuming a relation, record a structured warning; canonically silent fallbacks, including missing prior bounds and designated degenerate geometry, drop the relation without a warning.

In ordinary DDL, `touching` supports a current line, ordinary arc, or free line and a previous line or ordinary arc named by the complete phrase. There is no touching phrase naming a previous free line. The renderer takes the previous instruction’s performed endpoints and pins the current endpoints to them. For an arc with chord length `c` and signed performed sagitta `b`, it reconstructs the minor arc with `r=c²/(8|b|)+|b|/2`; its center lies opposite the bulge, and a previous arc makes the new arc bulge to the opposite side by default. Minor-arc winding uses the same shared convention as SVG arc rendering. Sway and stroke performance keep both endpoints fixed and act only on the interior. Closed forms and endpointless targets are rejected drop-only with a recorded warning. Degenerate performed geometry also drops the relation at render time; no coordinate repair or governor is introduced.

Endpoint, tangent, and sagitta verification is performed in canvas coordinates after composing every drawing transform, including rotations on ancestor groups.

`touching` (introduced as the fifth relation; six further relations were added later, bringing the total to 11 in §14.2) trades the former uniform family of loose distance constraints for one exact endpoint constraint. In return, it can write closed organic contours such as a two-arc leaf without freezing performed coordinates into the Score. The deferred `continuing` candidate remains outside this version; it is reconsidered only after cloudform surface/ground expression improves.

The system treats the DB history record as the source of truth.  SVG, JSON
files, PNG files, and other artifacts are derived outputs.

### 18.1 Writing Numbers

Numeric rotations measure clockwise degrees from 0 inclusive to 360 exclusive. Use unsigned ASCII in English, with `degree` or `degrees`. `rotated 45/2 degrees` and `rotated 22.5 degrees` have identical meaning. Out-of-range angles block with `invalid_numeric_angle`.

Position phrases, ranges, segments, angles, law measurements and object moves share a reader. Accept unsigned integers, decimals with an integer part and one to six fractional digits, and fractions with numerator 0–1,000,000 and denominator 1–1,000,000. Use ASCII digits, periods and slashes, also accepting full-width equivalents in Japanese. Counts retain existing integer forms. Bare coordinates, dimensions and corresponding Macro arguments share this reader. Signs (including negative zero) and more than six fractional digits produce a blocking diagnostic, `invalid_numeric_position` for coordinates or `invalid_exact_decimal` for dimensions. Only Japanese aspect ratios accept full-width digits and colons. Dimensions are positive fractions of the shorter side, coordinates span 0 to 1 on each axis and clockwise rotation spans 0 inclusive to 360 degrees exclusive. Validate quantities separately from lexing.

Compare exact rationals and convert to floating point only when lowering to Score. Keep numerator and denominator for ranges, endpoints and angles and existing coefficient and scale for terminating point coordinates and dimensions. `1/2` equals `０．５`. Even `1/128` stays exact as `0.0078125`. Store nonterminating point coordinates and dimensions as reduced fractions.

When generating new phrase numbers, round the binary value to the nearest millionth, ties to even. Print ASCII without trailing fractional zeros or a redundant point, integers as `1` and negative zero as `0` (the binary approximation to `0.0000005` prints as `0`). Keep exact third boundaries as `1/3` and never infer one from a nearby point `0.333333`. An English period after an integer is decimal only before a digit. Reserve legacy `1.0.` for sentence-final integers in §12.6.4. Use this printing inside phrase parentheses. When drawing from words with `placement` omitted (default `numbers`), core continues to print integers as `1.0` when rewriting numbers outside phrases. Preserve existing request bytes, meaning and Score except where affected by changed quote parsing, fractional angles, measurement of fractions or full-width numbers, or revised measurement of lines and partially readable objects.

---

## 19. Canvas Model

### Optional 3D viewing experiment

On Web, the Work tab shows a text button labeled Exhibit for saved works with Listen available. It opens the exhibition directly from 2D. Exit returns to the same 2D view. **Show title and description at the start**, in Settings → Exhibit and in the exhibition's own Viewing settings, controls whether to show them in the intro. It defaults to on and preserves the existing browser preference. Exhibit starts playback and prepares the relief in parallel. Intro controls only the title and description overlay. If the same work is playing or paused, Exhibit continues or resumes it at its current position. Both the exhibition and exported video omit a leading number such as `#12` from the description. The title, numbers in the body and the saved description stay intact.

Exhibit shares the regular 3D viewer’s geometry. Filled circles become spheres, triangles become triangular pyramids, rectangles become prisms and strokes become tubes. The exhibition reshapes only unfilled circles and ellipses: into a ring that follows the drawn outline, or a wire globe that adds meridians and parallels to it. When a work has 1 to 30 unfilled circles with an opacity of at least 0.8, all of its unfilled circles become wire globes. In other works they all become rings. The tube matches the width of the drawn line. Clipped circles keep their present form. A filled circle with nearly the position and size of an unfilled one, and a diameter over 0.1 of the short side, is not shown when the largest such circle in the work is at least 0.6 of the short side across. Works with only smaller ones, such as a moon or a sun, keep them. When no other shape of the same drawing instruction remains, the unfilled circle over it takes on the notes and light of its voice. Composition from the painting uses the shapes before this change. The surface samples filtered paint continuously in object coordinates, using the pigment color at transparent edges. The exhibition chooses a backdrop using each mark’s color and opacity to keep prevalent colors distinct. The original background stays unchanged. The paint is rastered by the area inside the paper, so shapes that reach far outside it do not coarsen the work. An object word, such as reeds, is shown as its own drawing, as painted, whatever its size. In Solids the sheet always faces the visitor; in Picture space it stands like the other sheets. It never becomes part of the place and does not decide the choice under Automatic. Composition from the painting still uses the box the object was placed in, and free lines that go around that box, so the music does not change.

In Solids, a large unfilled circle and the shapes within it turn together about its centre. Works with a wave or scatter movement are exempt. The shell candidate is the largest circle turned into a ring or wire globe. Ellipses do not qualify. Its diameter must be 0.4 to 1.1 times the short side of the paper and its width divided by its height must be 0.9 to 1.1. At least eight shapes must lie inside, excluding concentric rings from this count. The shell and the shapes inside must account for at least 80% of all shapes. An inside shape has its centre within 1.05 shell radii and its longer side measures at most 2.2 radii. Placement outside the shell and the choice under Automatic stay the same.

The group keeps the spacing on the paper. Lines tilt into depth at their original length. With at least six lines and at least 80% passing within 0.03 short sides of the centre, the golden ratio spreads their tilts up to 80 degrees either way. Otherwise their directions set tilts up to 27 degrees either way. Other shapes within less than 0.02 short sides of the centre stay at zero depth. A small shape has a half-length along its longer side of at most 8% of the shell radius. One less than 0.006 short sides from a line segment tilts with the nearest line. Extensions do not count and the earlier line wins a tie. A flat ring keeps the rest in its plane. A wire globe carries the remaining small shapes on its surface and those up to 60% of its radius at the greatest depth that fits. Of these two sets together in drawing order, the first half go behind and the rest in front. Larger shapes stay at zero depth. Only small filled shapes get stronger perspective scaling. Solids with opacity above 0.85 are drawn first, followed by translucent shapes from back to front.

Each mark is painted by the current drawing engine, so its color or strength can differ from the saved picture in a work saved with an older version. Exhibit lays the marks on the paper in drawing order and compares the result with the saved picture by the mean colors of blocks, about 64 along the longer side. Only when the mean color difference (CIE76) is over 2 are the marks brought closer to the saved picture. The plate tone over a whole print is not shown in Exhibit, so it is taken out of the saved picture first. Each mark is then compared on average where no other mark lies over it or close by. The strength it lacks and the difference in color are applied evenly to all of its paint, including where it is hidden and past the paper. Marks within a few steps (12 of 255) of the picture do not change. A mark of which 15% or less can be compared takes what was found for another mark of the same instruction, or stays as it is. Thin lines stay as they are, since a change cannot be told from a slight difference in place. Paint is never thinned, and the opacity of a solid rises in step with it. Automatic under Show as is decided from the paint before this change, and shapes, composition and the saved work stay as they are. If the marks cannot be brought closer, they keep their paint.

**Show as** offers Automatic (the default), Solids and Picture space. Solids gives every shape the forms above. Picture space separates the place that is painted from the things in it. Shapes that cover at least half of the paper, faces and streaks that run from one side of the paper to the other, and shapes laid out to fill it belong to the place. Together with the ground of the paper they become one picture at the back. Beyond the left and right sides of the paper, each part of the place goes one of three ways. Bands and the like are mirrored at the edge, a hill, cloud or tree cut by the edge shows the part the paper hid, and whatever does not reach the edge is left out. A large body such as a mountain becomes a solid in low relief. Unfilled circles and faces, and faintly painted shapes, stand as flat pieces with their 2D paint. Round bodies such as a moon or a sun, and small, firmly painted things, stay solid. Things close to each other sway as one group, and the groups stand from back to front in the order they were drawn.

Automatic selects Picture space for a work that would break as solids and has a place, a large body or a faintly painted filled face that covers at least 0.2 from the front, and Solids for all others. A work would break when it has any of the following. Areas are in papers and lengths in widths of the paper.

- A shape whose solid covers at least 0.2 from the front and is at least 0.1 thick.
- A filled rectangle that covers at least 0.2 from the front.
- An unfilled shape whose paint covers at least 0.1 while its solid covers less than a quarter of that from the front.
- A shape with an opacity of at least 0.2 that covers at least 0.02 from the front, where the mean density of its paint is below half its opacity.
- Shapes laid out to fill the paper.

Exhibit interprets the drawing medium as silver, graphite, lacquer, plaster, wax, ceramic, colored glass, thick pigment, mineral, copper or luminous resin. Grain, directional marks, highlights and afterglow reflect the work’s surface settings and written pitch, intensity and note duration. On supported devices, one watercolor shape chosen by area and opacity refracts the scene behind it. In suitable phrases, light passes between voices or a sustained note reveals a temporary crystal texture. The composition influences the elevation of the orbit. Video export uses the same effects.

Up to four shapes pass light along an arc in note order. A separate pair may respond at the same time. Color returns to the caller after arrival. From the shape the light reaches, three thin, evenly spaced concentric rings spread at one speed for about a second and fade. A ring is equally thick and bright all the way round. Only on water are the rings flattened into ellipses. They are light on dark ground and dark on bright ground. The same rings cross the painting of the picture space and the surface of the shape they leave. Plain ground does not change. Continuous strokes respond at the moving tip, and rings and wire globes at the part of the outline nearest the partner. Written intervals draw shapes closer or push them apart. Two points of light cross when a pair meets again in a similar musical figure. In longer pieces, three or more shapes may form a shallow arc once. Exchanges leave the first eight seconds clear, with a minimum pause of one to two seconds depending on tempo after the glow fades. In sparse passages, a sustained note may send light back to an earlier partner.

During playback, stroke tips recede and extend along the drawing path, and pigment drains and returns with note strength and duration. Circles and ellipses refill from the center and angular forms from below. Quiet accompaniment moves less. A faint shell remains where the color recedes. Strokes without path order, including clipped lines, keep their length.

The Exhibit backdrop defaults to Automatic. A light ground selects Passing mist, a midtone selects Rippling water and a dark ground selects Starlit night. All three are also available directly, along with Crimson silk, Dappled green and Solid color. It is chosen in the exhibition's Viewing settings or in Settings → Exhibit, and the browser remembers the selection. Motion follows playback and stops on pause. When the viewing style changes, the backdrop continues from the same position. The original in the upper right retains its saved background. In Picture space, Automatic keeps the ground and place of the picture itself as the backdrop. Only with another choice do parts of the place, such as sky, sea and land, stand on their own in front of that scenery, in place of the picture at the back. Grounds that cover the whole paper are left out.

In Web exhibitions and films, foreground and distant scenery shift at different rates with the viewpoint. Water carries a net of light, mist reveals layered ridges, stars shine through nebulae, gold threads run through silk and leaves drift through dappled light. The light responds to the shapes’ movements. Solid color stays unchanged. The mix brings out drum resonance, gives wooden hits a lower body and adds a brief drum resonance to existing metallophone pulses.

Exhibit uses the whole viewing area above the controls. Marks keep their proportions and can extend beyond the original frame. The camera orbits in one direction at a fixed distance, rising for an overhead view and passing behind the work. Short loops avoid rapid turns. With Intro enabled, the title and description remain over the picture for about 6.5 seconds of playback and fade out over one second. Pausing playback pauses the caption timer. The shared core uses playback position to determine the viewpoint, focus and strength of simultaneous voices. Individual marks shift, tilt, scale and catch light with their notes. Repeated instances share the attack and move in different directions. Music tempo stays unchanged. The relief animates regardless of the device’s motion preference. Original overlays the original in the upper right while the relief remains visible. Title and description lays both over the picture, and removes them while the intro shows them. It also works while Exhibit prepares and when only the original can be shown, and is left out for a work with neither. Each button changes color, keeps its label and closes what it opened when pressed again. Neither closes the other, and both preserve playback or pause. The inset is omitted from exported videos. An older saved original can be exhibited when the music and geometry come from the same saved Score and use the same render engine version. If these two versions differ or relief is unavailable, listen with the original. The work and music remain unchanged.

The exhibition's controls are one row at the bottom. Pause (Resume) and the notices are on the left. Original and Title and description, then Viewing settings, Save video and Exit, are on the right. A button that cannot be used now stays in place, disabled. One notice shows at a time, in this order: playback stopped, preparing or switching, a failed switch, listening with the original, playing the standard score. At 744px or less at the standard text size, the buttons show icons alone and keep their names in tooltips and for screen readers. At 900px or less, the notice lies over the picture above the controls. The controls and windows are dark in either theme.

The Viewing settings window changes Show as, the backdrop and the viewing style at once. The music and the intro take effect from the next time Exhibit opens. Settings → Exhibit has the same items except Show as and saves the same values. Show as is chosen for one work, so only this window has it. The browser remembers it for each work, does not store Automatic, and drops the oldest choices beyond 200. While Show as changes, the music and the present scene go on until the next scene is ready, and the two are exchanged at the same playback position. It never changes together with the viewing style; one waits for the other. If the scene is not ready within 30 seconds or fails, the present one stays and a notice says so. Changing Show as also prepares a scene again when only the original is showing. If Automatic cannot prepare Picture space, it gives Solids. Save video cannot be pressed during a change. A press outside the window or Escape closes it without ending the exhibition. With the window closed, Escape or a double press on the picture ends the exhibition.

#### Legacy 3D viewer (temporarily unavailable from the Web work screen)

The front view fits the paper within both the width and height of the host's display box. In the embedded viewer, double-click or double-tap the 3D view to return to 2D in either mode. In the controls, a touch starting on a button does not activate it if the finger moves more than 8 px or the panel moves.

The 3D presentation offers Glass and Solids, opening in Solids by default. Web stores the last presentation in the browser and uses it for other works and after reopening the page. The spheres, tubes and individual-object depth described below apply to Solids.

Solids GLB exports use an unlit material with paint and color only, without the viewer's lighting or shading.

Solids fold flat at the front to preserve 2D overlap, retaining at most 0.2% of their thickness and a quarter of the smallest layer gap (subject to a tiny floor). Thickness returns over 2–12 degrees from the front. With Open the layers as it turns enabled, layers spread up to 1.6 times over 3–30 degrees, carrying line joints with them. A filled square covering 20–50% of the canvas continuously becomes a plate 2% of the short side thick; that plate is not drawn from behind.

To reduce seams, walls fold the front edge's paint inward and spread color into transparent pixels. A sphere uses one material and gradually shows blurred color toward the back as it turns. A painted line's tube follows the center and width of its stroke coverage. Face lighting follows the paper normal, tinting dark faces toward the paper color; paint coverage supplies relief responding to the light. The pointer moves the light. For fill-color, white or black backgrounds, a paper board sits behind the work; rotation darkens the surroundings and a fixed-direction light's shadow, which is zero at the front. Pixels are allocated by face area.

Glass and Solids share inertia: releasing across the back does not reverse it; view buttons, front settling and reset stop it. A tap also stops turning. Resolution reduced for heavy frames rises again on light frames. Solids offers Keep turning without friction, Open the layers as it turns and Light direction. A 2D round trip remembers `solids.frictionless`, `solids.open` and `solids.light`.

Glass starts a layer when the chunk name changes in drawing order. A single chunk layer, absent title lines, or a mismatch between instructions and Score falls back to one layer per instruction. Adjacent layers merge to at most eight; presence stays on a separate rearmost plane. Each layer chooses for the work among 120 candidates (eight rise directions normal to vertical, horizontal and the paper's two diagonals; five axis positions; three angle fractions), plus flat. A device-independent grid of 48 cells along the longer side records paint and nominal-shape coverage. At every cell covered by a later layer's paint, its plane stays at least 0.002 in front of every earlier plane. A beam search of width 48 selects once on opening, scoring depth order, lift, a quiet ground, visible tilt, light rhythm and thickness. Plane angle ranges from 0 to 2 (default 1, with 24 degrees as reference), and layer depth from 0 to 3 (default 1). A glass block traces refraction, reflection, absorption and light paths. Positioned, sized lights give colored marks a sheen of their hue and achromatic marks a silver sheen. The lower-right light D moves with the main light under the pointer and Light direction. At zero front weight layers composite in drawing order; otherwise they follow light-path distance. Glass color can be Clear, Background color or Layer colors. The front orthographic view retains the 2D positions, overlap and colors.

Sway follows a petal path from the front to each layer's lit view and back in drawing order, six seconds per layer. Glass GLB records `layerMapping` as `glass-axes-v1` and each layer's `hinge`.

Dragging has inertia; Keep turning without friction is on by default and switching it off makes motion decay. Sway, light direction and leaf sheen are adjustable; the mouse also moves the light. A stop near the front settles there, and [ and ] adjust the plane angle. PNG saves the view; a Glass GLB contains painted layer planes and visible support, without the glass block. A 2D round trip remembers the presentation, plane angle, leaf sheen, light direction, glass color and friction setting; it does not remember Sway.

The 3D input accepts optional `ddl` and `instruction_lang_resolved` alongside the saved Score and drawing conditions. The adapter compiles with resource limits to match instructions to chunks. Missing instructions yield `no_ddl`; when today's DDL reads a sentence that the drawing left out, the extra instructions are passed over and the saved ones are matched in order, differing at most in their sentence number. Failure to compile, too few instructions, or instructions that do not match in order yield `ddl_mismatch`, using instruction layers instead.

Circle and ellipse surface subdivisions follow their painted bounds and count. Shapes are retained while triangle and memory limits remain enforced. The saved Score's abstract presence layer uses a transparent SVG from the shared 2D painter, placed on a plane behind the solids and in front of the support. PNG and GLB include this plane, and the display notes disclose the approximation.

A Score's making processes are drawn on flat paper only: a scraped mark keeps its whole paint, a reserve builds no solid, and a restated mark is one solid. Each instruction that names a process adds the display note `process_approximated:<instruction index>` (§13.5, “The making processes”).

Recoverable saved-Score diagnostics preserve the geometry retained by the same shared-core performance rules as 2D. Removing an unavailable relation keeps its shape; omitting an unavailable drawing unit keeps independent shapes. The viewer visibly reports these decisions with original instruction IDs and records them in GLB metadata. A diagnostic alone does not reject the whole work. The saved Score remains unchanged; invalid input, integrity errors and the viewer's own resource overruns still stop preparation.

Straight lines whose finite centerline points all coincide are kept separate without inventing tube length or adding point solids. Other shapes remain visible. Their count and source/performed/instance IDs are retained; the 3D controls show the count and original instruction numbers, and GLB records their IDs. These lines do not contribute depth layers. Invalid coordinates and contours still fail, while saved Scores and normal 2D rendering remain unchanged.

Web still bundles the 3D viewer for exhibition geometry. The former 3D / 2D switch is temporarily disabled. Exhibit appears to the left of `#` at the bottom right of the canvas. Legacy viewer controls are hidden. The Mac and iPad app places the same Exhibit at the lower right and serves a page bundled from the Web's exhibition components from inside the app. The app has no legacy 3D screen and does not yet save an exhibition movie. The iPhone exhibit remains the picture with its music.

The viewer loads only when 3D is selected. It reads the current Score and saved aspect, colors and seeds, replacing circles with spheres, squares with boxes, and lines with tubes. The first view is front-facing and orthographic, matching the 2D canvas's displayed dimensions, pan and zoom. Frontmost objects begin at their 2D pixel size regardless of Z. Orbit, perspective projection, pan and zoom remain independently available. Circles and ellipses project isolated marks from the shared 2D painter onto their spheres, retaining silhouette, color, brushwork and alpha without including the ground or other objects. Background choices are None (transparent), Support, Blue sky, Starry sky, Background fill color, White background and Black background. Background fill color is the default on first opening and for view states without a background choice. Background fill color uses the resolved background from the saved Score and colors; White background and Black background fill the entire view with fixed white or black. The choice survives a 2D round trip for the same work without changing the work's background setting. PNG/GLB export, guides and selection remain available; approximations, unsupported input and limits are disclosed. The 2D viewport and 3D camera remain independent.

Each object's faces receive its isolated shared 2D paint, including SVG filters, as a texture. The paint also matches 2D in the bands of brush fills, in the mixing with the work's other colors, and in the course a free line takes around earlier shapes. As in 2D, technical pen marks carry no hand tremor, and the ink spread of a closed arc pair goes on its interior alone. An object word (`object_templates`) is painted as its own drawing, the same as in 2D. It stands as a flat sheet as large as that drawing, seen from both sides, instead of the box it was placed in, and keeps its paint past the box where the drawing leaves it. In GLB it is a double-sided plane. A drawing that takes too much room is left out alone, with a note, and the rest is shown. Front and back faces use the original color and alpha; solid walls fold the front edge's paint inward. Circle and ellipse silhouettes continue to follow their original brushwork.

Resolved drawing order and original instruction IDs define depth layers, with later layers toward the front view. Copies of one instruction receive individual depths; later objects within a layer recede. A closed arc pair and its fill move as one object. Individual objects divide a total span of 0.8 canvas short sides; a single object is centered at Z=0. Where a straight line's endpoint meets another straight line's endpoint or centerline, their shared joint uses the mean of the participating objects' depths. Depth is interpolated between joints, inserting vertices at interior joints. An endpoint touching another shape follows that rigid shape's depth. Interior crossings alone do not create connections. Layer depth ranges from 0 to 3, defaults to 1, and scales layer, individual-object and joint depths together; 0 returns them to one plane. Solid thickness changes tube thickness without moving joint depths. This interprets drawing order rather than explicit Z coordinates or physical distances, so solids may intersect. Settings remain in memory across a 2D round trip for the same work, without rewriting its saved Score.

The experiment uses a separate package, iframe, Worker and Rust WASM adapter; shared core exposes only a default-off geometry-reading feature. It adds no database, saving/generation API or backup change. The bridge's `installation.json` registers the bundled distribution. `VITE_DDL_3D_VIEWER_URL` can override it with a same-origin `/experimental/ddl-3d/<build>/index.html`. Setting this override to `off` and restarting/rebuilding Web restores 2D-only operation; the registration, distribution, experiment and bridge can be removed. See [DDL 3D experiment](experiments/ddl-3d/README.md) for mapping, limits, installation and removal. The normal 2D canvas specification below remains in effect.

Canvas selection is not visible-DDL or macro meaning. It is a host option resolved from the shared-core `inku.canvas-format-registry.v1`. The same DDL can be used on different canvases, and its coordinates, words, and canonical meaning do not change. The registry's canonical eleven formats and positive integer width / height ratios are:

| ID | Ratio (width / height) |
| --- | ---: |
| `square` | `1 / 1` |
| `golden` | `809 / 500` |
| `a4` | `500 / 707` |
| `b4` | `500 / 707` |
| `pillar` | `1 / 5` |
| `oban` | `2 / 3` |
| `wide` | `47 / 20` |
| `byobu` | `11 / 5` |
| `vertical` | `9 / 16` |
| `sd_monitor` | `4 / 3` |
| `hd_monitor` | `16 / 9` |

A host boundary with no selection may choose `square` as its host default, but the DDL compiler does not insert `square` as a semantic fact. The host carries the resolved selection through Score / render context / history, and the Renderer chooses SVG `width`, `height`, and `viewBox`. If the completion send receives canvas through the current compatibility path, that value is host-resolved composition context rather than visible-DDL metadata.

**The canvas ratio declaration and fitting (DDL 26, render engine 93, the author, 2026-10-23).** A DDL declares the ratio it was laid out in with `Aspect ratio W:H.` (Japanese 「画面比W:H。」). W and H are integers from 1 to 10,000, width first; Japanese also accepts full-width digits and `：`. The ratio, reduced by its greatest common divisor, goes into `Score.canvas.declared_ratio`, while `canvas.aspect` stays the paper drawn on. The declaration creates no instruction, takes no sentence number and stays out of the seed material (`canonical_ast_bytes`), so a declared DDL's Score is the same DDL's undeclared Score but for `declared_ratio`. Only the first declaration is read; a later one is left out with its diagnostic, as an unread sentence is.

- **Who writes it**: a host writes the paper's ratio as the first sentence when a new DDL is made: a DDL the stages that write the instructions committed (a declaration those stages wrote is replaced by the host's) and a new direct DDL without a parent (one the author wrote is kept). An edit and a redraw of a saved DDL keep the text as it is. A DDL the declaration would carry past the source limit gets none. The declaration is not offered to a model (the hole completion and work plan prompts are unchanged), and the Saijiki screens show a display-only `aspect ratio` / 画面比 at the end of the じ / grounds category, since like a ground it speaks of the canvas itself (it is no Saijiki word and no parser candidate).
- **An undeclared DDL** is drawn to the paper as before. A saved work's ratio is taken from its `render_canvas_aspect*`; a work that records none is not offered a fit.
- **Fitting**: when the declared (or recorded) ratio differs from the paper's, the user is asked before drawing. "Fit it in" places the largest frame of the declared ratio in the middle of the paper and lays the composition out in that frame; background and ground cover the whole paper, and marks are not cut at the frame but reach the paper's edges. "Draw to this paper" is the former drawing. A saved work redrawn unedited is fitted from its saved Score, its version unchanged (the new derivation `canvas_fit`, which reads no description, so a description-locked parent's child stays locked). An edited or new DDL is compiled in the declared ratio and drawn in the frame (`canvas_fit: "contain"` as a host option). The fit stays in the Score as `canvas.fit = "contain"`, so a redraw draws the same picture. A declared ratio equal to the paper's is never fitted.

The current runtime's `plugin_storage["canvas-aspect"]`, `canvas_aspect` request alias, stored `Score.canvas` / `render_canvas_aspect*`, system / user plugin directories, and plugin-status / enable controls remain as read compatibility. They are not the new plugin-authoring model. Storage and API compatibility remain for saved settings and catalog discovery; they do not execute the old semantic decision layer. In the current UI, changing the aspect clears the rendered display for a placeholder but retains the displayed work as lineage context, and the next saved work may be recorded as its child with `canvas_aspect_change`.

Position coordinates remain normalized from `0.0` to `1.0`: X is a fraction of
canvas width and Y is a fraction of canvas height. Top-left is `(0.0,0.0)`,
bottom-right is `(1.0,1.0)`, and exact center is `(0.5,0.5)`. Named center, a
qualitative region, and an exact numeric coordinate are separate authorities.
An exact coordinate is never silently moved, clamped, or snapped. Boundary-anchor validity and a diagnostic that the shape's
extent clips the canvas are separate matters.

Direct typed DDL accepts the finite JA forms `半径N`, `直径N`, `幅N、高さN`, `一辺N`, `画面の横X、縦Yの位置`, numeric ranges, numeric segments, numeric angles and fades (§18), and corresponding EN forms (the five size classes of Saijiki v4 and earlier are not accepted). Decimal meaning retains exact signed base-10 coefficient and scale, with original spelling and source spans as provenance. The entrypoint takes a lock-verified intermediate filter v5 view and explicit host canvas/background; the matching resolved color-catalog context is required only when color is omitted. Supported standalone shapes, repeated placements, groups, and Macro Emits reach actual `Score` through the common geometry, omission, and resource-aware compact materialization rules of §18, without a count-one or center-only restriction. Omitted surfaces and `none` / `solid` retain their meanings; current `sweep`, `brushmarks`, `grain`, `stipple`, `hatch`, `crosshatch`, and `aquatint` reach the existing Renderer `SurfaceSpec`. `wash` and `bleed` are legacy saved-Score textures; the current bleeding word reaches independent `ink_spread`. Verified `paper`, `washi`, `ink_wash`, `charcoal_ground`, `canvas`, `drawing_paper`, and `mezzotint` reach `CanvasGroundSpec` in a `Canvas::Spec` with the host-resolved aspect. Surface intensity reaches tool-relative normal/dense/faint appearance for lines, arcs, and faces. Recoverable unsupported combinations, including an explicit Point surface or brushmarks on an open mark, omit only the affected field or execution unit with its owner, spans, and diagnostics under either legacy error-policy input. The effect of textures accepted on open marks follows §3.1. Ground alone is drawable content, and retaining it retains the original omission diagnostics. Integrity failure or omission of every target is stopped. The normal Server, Web, and Android runtimes use this Rust path. A nonterminating measure such as 1/3 carries numerator and denominator strings in meaning and expansion, with expansion kind exact_fraction and argument key exact_fraction:1:3.

Isotropic mark size, circle and arc radii, `radial` rings, `at.region` extent,
cluster bands, and a path's cross-axis spread become pixels from their allocation
or the short edge. Circles remain aspect-correct and ellipses retain their stated
aspect. Placement, region centers, and cluster centers scale with width and
height; path travel (`margin` / `span`) and `arrangement.margin` remain fractions
of their axes. This decision follows the single
`inku.geometry-resolution-policy.v1` owner in §18.

Finite direct geometry also includes Japanese `長さN` / `弦長N、矢高N` and
the corresponding English `length N` / `chord N, sagitta N`. Line, arc, and
point enter the same actual Score lowerer as the six closed shapes;
point reuses `radius` or `diameter`. Japanese `点` is Point as an independent
noun head and remains the existing stipple surface when the same phrase owns it
as a modifier of another explicit shape head. A Japanese prenominal modifier may
stand before a numeric size (the size word and its number) as well as after it:
`赤い太いガッシュの長さ0.6の線` means the same as `長さ0.6の赤い太いガッシュの線`, and
`赤い半径0.1の円` and `赤い幅0.3、高さ0.2の四角` lower to the same Score as
`半径0.1の赤い円` and `幅0.3、高さ0.2の赤い四角` (DDL 20).

### The Resolution of a Number (the Master Grid)

The Renderer’s shared `format_number` boundary rounds a number to six fractional
places, normalizes `-0.0` to `0`, and removes trailing zeroes and a dangling
decimal point. The representation is therefore not fixed-width: an emitted
value has at most six fractional digits and may be an integer. The current
contract defines numeric rounding, not a fixed-width lexical form or a
`-?\d+\.\d{6}` guarantee.

**Keep the precision of rounding to six fractional places; do not lower it to
write fewer bytes.** Reducing numeric precision in coordinates or texture-filter
settings can change the drawing, unlike removing trailing zeroes to write the
same value more compactly. Historical precision-comparison measurements are
recorded in [CHANGELOG.md](CHANGELOG.md).

---

## 20. Modes

For invalid sway in the shared typed compiler, both legacy Stop and Continue omit
the original instruction, malformed Emit, or undeclared caller invocation at its
existing unit with diagnostics and return the remaining Score, preserving owner,
reason, and actual disposition. Sway does not add a new field-level recovery unit.
Integrity failures or total omission stop both modes. The normal Server and Web
use this compiler and persistence path.

### Single Drawing

The user writes one instruction and runs the full pipeline. The resulting DDL
is inspected in its box and edited there, when available, or in the DDL editor
dialog. Replaying from DDL skips description generation and sends the edited
visible DDL through the shared compiler, lowerer, and renderer again.

The normalized DDL appears in an always-visible box under the single drawing
input. It is directly editable in single view with DDL and a lineage target,
outside generation, demo, or grid processing; otherwise it is read-only. The
box and dialog share highlighting, completions, numeric range folding and copying;
only the dialog shows line numbers.

- The `Saijiki` toggle opens the side drawer. When the box is visible and editable, a word
  chip inserts at its caret (or appends before a caret is placed) and previews
  the word. Read-only, batch, and open-editor-dialog states preview only.
  The read-only behavior described for v1.98 is historical.
- The `DDL editing` button opens a larger dialog with line numbers, a Saijiki
  vocabulary panel, and a short DDL syntax guide. Its inline Saijiki also
  inserts words and lists loaded plugin vocabulary
- The old `auto repair` setting is retired. The shared compiler owns semantic
  validation and recovery, diagnosing excessive placements and unsatisfied relations
  at their defined recovery units. The legacy API still accepts `auto_repair`,
  but it no longer selects behavior.

The same `Draw from DDL` action is also available below the interpretation box
for quick replay without opening the dialog. Candidate metadata shows render,
composition, variation, and interpretation seeds where applicable. `Draw` in
the DDL editor dialog saves the edited DDL under authoring authority, then runs the shared compiler, lowerer, and renderer,
and does not reinterpret the natural-language description.

The drawing tab also exposes an explicit regeneration action, **Another
composition** (**Another performance** was removed on 2026-10-14, §8.4). It preserves saved normalized DDL,
advances `composition_seed`, and reselects the concrete angle or corner in the
shared lowerer when that meaning is explicitly present. It changes no composition family, technique, color, touch,
relation, or element count. The same lock-verified meaning and attested
`composition_seed` reproduce the same effective meaning, angle, and corner. Saved Score / expanded
artifacts take precedence, source text remains saved, silent backfill does not
occur, and no permanent old/new runtime switch is introduced. Semantic schema /
identity never presents changed bytes as an old identity. The normal Server, Web, and Android
use the same shared route from typed v5 in §12.11 through the resource-aware compact Score
performance core. Saved Score and history retain the format compatibility needed
for display and replay.

The normal UI displays visible DDL, proposed patches, and saved results from
the shared pipeline execution state. The compatibility `POST /api/paint/stream`
returns shared-pipeline progress and the final result as NDJSON (§12.10). A pending
patch approval returns HTTP 409 before streaming starts. `POST /api/paint` remains
a compatibility entry to the same shared route.

DDL replay shows elapsed time, token information, a stop button, and the
progress mascot.  Stopping replay aborts the active request.
During single drawing and DDL replay, the single tab shows a running effect and
the batch/demo start actions are suppressed.

Single drawing, DDL replay, batch, and demo all show **one progress mascot, the
one chosen in settings**.  There are two, `Incu` and `Yuragi`, and the default is
`Incu`; the names are proper nouns and are not translated.  `Incu` is a cube built
from a 5x5 pixel grid that turns slowly, once every fifteen seconds.  `Yuragi` is
a crab that raises its left claw every eleven seconds and its right claw every
eight to greet you.  The mascot is switched in the settings dialog.  **No screen
shows a mascot of its own.**

### Batch Drawing

In Web **Batch** → **Descriptions**, the input shows work and character counts. The box allows 20,000 characters, including newlines and spaces. For longer batches, choose **Load text file** and select one `.txt` file in UTF-8 (with or without BOM) or Shift_JIS. Each line is one work. Blank lines and lines with only numbers or comments are skipped. The file limit is 10,000 works, 2,000,000 characters in total, and 20,000 characters per line. Above 100 works, confirm the count and model before drawing. You can resume a stopped file batch without selecting the original file again. **Remove file** returns to the draft in the box.

During a Web description batch or image-folder batch, tiles above the current work's status show the progress count, elapsed batch time, and average time per completed work. The average appears only after the first success and excludes failures and interrupted works. Times use `minutes:seconds` or `hours:minutes:seconds`, restarting when a batch is resumed. The individual work's elapsed time starts with that work and keeps the same start when a disconnected request is sent again.

Starting or resuming a batch clears the previous single-work execution from
the screen. A failed line is reported with its line number, input, and reason
in the batch failure report, rather than the single-work attention notice.
A successful batch does not keep showing a previous work's failure reason or
attempt count.

The batch panel groups the input, next-work conditions, progress, and resume for
multiple instruction lines. During execution, the active line is highlighted
and the current DDL interpretation is displayed read-only. Batch execution
keeps failure reports until the next batch run, and stores batch prompt history
per user. **The history keeps fifty entries
(v2.13.21; twenty before that).  The limit belongs to the server, which cuts on
both the read and the write.**  The list is capped at half the window height and
scrolls when it does not fit.

On Web, an idle batch with drawing errors from its last run offers **Retry failed
works** in the failure report. It retries only failed lines, keeping their full
descriptions, original line numbers, run ID, and starting conditions. Saved
successes, aborted lines, and unattempted lines are excluded. Recovered lines
leave the error list; remaining errors can be retried again, including after
stopping a retry. New failure reports retain the run ID, line numbers, short
excerpts, and conditions. The client reads the full source from the server's
individual batch endpoint. An older report's shortened display text is never painted as a
description; if the original text cannot be verified, the UI explains why retry
is unavailable.

**A batch that stopped part-way can be carried on from where it stopped.** In
one session it retains the original prompt, a stable run ID, the drawing
model, color catalog, sketch from life, Lift the stroke limit, and canvas selected at start, plus the
pending lines. A stop before the first success, and another stop after resume,
both resume **only lines not yet saved**, with **the original line numbers** and
the captured conditions. Editing settings during the run affects only the next
new batch. A line whose server save succeeded remains successful even when the
following history refresh fails, so it is not painted again.

After a page reload, a registered batch restores pending lines from the original
lines, drawing conditions and run state kept by the Server, together with saved
works matched by run ID and line number. An interrupted or lease-expired run
can be offered for resumption even before its first save; a run that reached the
end with failures offers to redraw the failed lines. An active run is not
offered for resumption. Older unregistered runs use saved-history discovery,
matching both line number and description. Missing conditions in old records
are not invented: absence means "older than the record," not "off." On resume, a wild or composition choice with no record keeps the batch's current choice (it is neither reset to the default nor to off).

**A line a restart of the Server cut short is not a failure** (2026-10-21). A
line whose request cannot connect, whose gateway answers 502, 503 or 504 for
the Server (with no `detail` of the Server's own), or whose paint stream ends
before `done` has its connection cut. The batch waits until `/api/info` answers
(every 2 seconds for the first 30 seconds, then every 5 seconds, for 5 minutes)
and shows that it is waiting for the server. When the server is back, the
newest works are read for the line's work (by run ID and line number): a saved
line counts as a success, and an unsaved one is sent again. This sending again
is not a retry round. A line cut three times in a row while the server answers
is a failure. A server that does not come back within 5 minutes interrupts the
batch, which resumes from that line (no failure is counted). A failure the
server answers with its `detail` (such as a busy 503) and a stream's `error`
count as failures as before.

Letting the server choose a color catalog by reading each line is **not a batch
option but the catalog selection itself** (below). **Until v2.9.39 the batch tab
carried its own checkbox for it, and until v2.9.22 that checkbox drew a catalog
at random in the browser.**

In the color catalog dialog, pressing the selected choice again or `Done`
confirms it; ×, a press outside and Escape cancel and restore the choice from
before it opened. In the model selection dialog, pressing the selected model again
also confirms it (2026-12-24).

The color catalog dialog puts **"From the description" above the thirteen
catalogs**.  It is a choice with no colors of its own: while it is selected, the
shared core reads the description's light and colors on every drawing and
chooses from anonymous candidates' actual colors, or uses a seed when the
reading is empty and a seed is supplied (the
request sets `catalog_mode` to `auto` and carries the default catalog as
`catalog_id`, which is the fallback the server keeps when the model is
unreachable or names a catalog that does not exist).  History records store the
catalog that was actually used, so **refinement and redrawing do not inherit the
automatic choice: they draw with the work's own catalog**.  **Beside the
resolved catalog, a history record also stores how it was asked for
(`catalog_mode`, v2.13.21)** — the resolved id alone cannot say whether the
automatic choice was asked for or a catalog was named.  **Only the batch resume
reads it, so a run that asked for the automatic choice carries on with the
automatic choice**; refinement and redrawing are unchanged.  **Works older than
this record carry no value, and the absence of a value means "not recorded", not
"was not automatic".**

**The catalog selection is stored per user on the server**
(`model_settings.color_catalog_id`).  Drawing needs a session, so a browser-wide
value would only ever be another user's selection.  Only a catalog that still
exists, or `auto`, can be stored; a retired id falls back to the default.

For works drawn from a description, Server saves the requested drawing route, sketch, and composition in history and includes core's `draw_options` in work APIs. Wild strokes, color, canvas, and models also come from the saved record; unrecorded choices remain null rather than being inferred. For image works, route, sketch, and composition are null and the model is returned as Vision. The color catalog (`catalog`) holds the `id` and the requested `mode`. Only when the request was `auto` and the saved context's `config.compiler.host.catalog_mode` is `auto_fallback_default` (the automatic choice failed and the default was used) does `catalog` also carry `"fallback": true` (I-730, 2026-12-07). The core's `options_of_work` takes it through the optional input `resolved_catalog_mode`; the Server keeps the listing's shared results and asks again only for such rows, and never writes the resolved mode itself into a response. Redrawing and the input tab of an opened work copy only `id` and `mode`, so the mark is not carried on (a replay child takes its parent's saved context, so it shows the mark too). A work drawn with a plan always passes the composition, laws and colors, so its composition is recorded as on. The process words (`kotei`, P9, 2026-12-06; Settings > Drawing defaults > Process words, off by default) give the read-and-draw writer the three process words (scraped, reserved, restated). Every work from a description records them in `kotei_requested` as they took effect: `1` only when the route was read and draw and the switch was on, `0` otherwise (a work drawn with a plan is always `0`); a picture or a direct DDL records nothing, and works saved before the field stay null (Server registry v12 adds the nullable column without rewriting a row or filling it in later). A new work without a parent sends the tab's default; a request with a parent leaves it out and the Server takes the parent's record (a parent without one gives off). Opening a work never changes the next work's process words: the core takes them, like the stroke limit, from the tab's default. No input panel shows them; the work's record shows them for a work from a description. `model_settings.draw_defaults` holds defaults for the four input tabs and can be updated by ordinary users. It is stored only when the user sends it, never as a side effect of saving another setting; sending some tabs or keys keeps the rest as they are. A user who has stored none starts from the release's defaults, `core/crates/inku-pipeline/data/release-defaults.json` (reviewed by the author at each release with `scripts/release-defaults.py`), with the drawing model, vision model and color catalog the user saved in the legacy settings laid over them. A tab's default model is kept on any provider in the Server's provider settings (one an administrator added included), not only on a built-in one: the core's normalization (`normalize_user`, `update_user`, `normalize_draw_defaults`, `default_draw_defaults`) takes the host's providers in an optional `providers` field (`{id: {"models": [{"id"}]}}`), and the Server passes only provider ids and model ids (2026-11-05; before, a model on a provider the built-in list lacked was replaced with the legacy setting's model). The legacy per-user `canvas-aspect` and the browser's old stroke-limit default `inku-wild-default` are not carried over: the first is dropped the next time settings are saved, the second when the page opens. The choices an input tab takes from an opened work come from `POST /api/auth/me/draw-options/for-tab`, by the core's rule.

On the Web, Drawing defaults saves each change automatically. The save result or a model-selection error appears immediately below the fields for the corresponding input tab. The defaults for choices a user has not saved depend on whether the user has ever saved a drawing setting (a drawing or Vision model, the color catalog, or Drawing defaults). A user who has not gets the shipped defaults (`release-defaults.json`), and saving any other setting, such as the text size or the caption, does not change that. A user who has keeps the earlier defaults (`legacy-draw-defaults.json`) (2026-12-29).

Web keeps current choices separately for description, image, text batch, and image folder. The strip shows only the saved work's choices and uses N/A for unrecorded values. Opening a work uses the recorded sketch and composition switches, or off when unrecorded, and fills other missing choices from that tab's defaults. The stroke limit always comes from the tab default, or off when that default has no value; its recorded value appears only in the work's information (the conditions strip). New work restores those defaults and clears its input and output. For a text batch it also hides the resume indication, asking first when there is one. A picture folder keeps the record of what it drew, so picking the same folder again continues where it stopped. The image tab and the picture folder never send the sketch and keep the stroke limit. A work whose automatic color catalog choice failed and fell back to the default (`catalog.fallback`) shows its catalog on the strip as "inku Default (auto failed, default)" (Japanese 自動に失敗し、既定), for a description and an image alike, and the color catalog row of its work information takes the author's sample form, "inku Default — automatic selection from the description failed, so the default was used" ("inku Default — automatic selection from the image failed, so the default was used" for an image work) (the author's decision of 2026-12-07, I-730). "(auto failed, default)" is the strip's alone and is not in the work information's row, nor is an id in brackets after the name. The existing "Selection: The choice failed; the default catalog" row stays, after the color catalog row. The Android, macOS and iPad strips and work information show the same words. The strip shows the choices of the saved work on screen (of the result on screen before it is saved), without route, sketch and composition rows for a picture's work. While a drawing runs, it keeps showing the conditions, creation time and lineage of the previous work whose picture stays on the canvas (while the same result is shown), and switches all at once when the new result appears. Until a saved result's work is read from the history, the tab reads “Lineage”. Refinement, lineage and instruction edits draw with the work's recorded stroke limit (off when unrecorded). The sketch result is read-only.

Clicking outside the dialog confirms the current selection exactly like the
save/confirm action. The cancel button still restores the selection snapshot from
when the dialog was opened.

### Demo Drawing

In the Web demo, a signed-in ChatGPT user can choose a model they published for the LLM purpose to write the instruction.

Demo mode repeatedly generates an instruction from a seed phrase and renders it.
The interval runs from one instruction generation start to the next: only the
configured interval minus elapsed generation, drawing, and saving time is waited.
If that time meets or exceeds the interval, there is no wait. No new work starts
after the stop deadline. Demo settings are stored per
user. Demo results are not saved by default; the user can explicitly save a
current render to history. Demo is in the settings modal's `Making` category,
not an input tab. Its running status and Stop action stay available outside
settings, where it can also be reopened, and starting it does not replace the
Description or Batch text.

Demo draws with the same selection. The work-conditions header reflects the
catalog reported by the render result, not only the current catalog selection.
**Until v2.9.39 the
per-user demo settings held a `catalog_mode` of their own, and until v2.9.22 that
option drew a catalog at random.**

`/api/paint` takes `catalog_mode` as one of `fixed`, `auto`, and `random`.
`fixed` uses `catalog_id` as given, `auto` reads the description, and `random`
draws a catalog other than `catalog_id`. **`random` belongs to refinement**: its
"Change the color catalog" exists to see one description in a different color, and reading
the description would settle on the same catalog every time. A request that omits
`catalog_mode` behaves as `fixed`. The field replaced the boolean
`random_color_catalog` in v2.9.22.

While demo is running, history interaction is restricted where it could confuse
context.

---

## 21. History and Data Integrity

History is stored in the server DB.  The DB record is the source of truth for:

- original input
- one DDL (`ddl`) for saving, display, editing, and redraw, with the legacy-text origin (`ddl_source_origin`) recorded only where needed
- JSON Score
- SVG rendered by the server
- model metadata
- color catalog
- timing and token metadata
- star state
- trash state

The old two-text format is unified at manual migration and old JSON input
boundaries. A `ddl` with a non-whitespace body wins; only if it has no body is
the entire old `expanded_ddl` transferred verbatim. If neither has a body, the
original `ddl` NULL, empty string, or whitespace is retained. Absence uses the
fixed Unicode whitespace set in the [portable persistence contract](persistence/README.md),
without trimming the selected text, converting newlines, or normalizing Unicode.
Only a transfer from the old expanded text records `ddl_source_origin=legacy_expanded`;
NULL implies no author or generation stage.

`expanded_ddl` is completion output from the old engine; 100% compatibility with
the current engine is not guaranteed. Migration does not compile, complete, or
redraw. It preserves saved Scores, SVGs, edition identities, permissions, lineage,
and pipeline links. Ordinary redraw sends the unified `ddl` to the shared pipeline
and saves a new work with the current document and authority, leaving the old
work's text and saved drawing intact. Works without a body can still display
and replay their saved Score/SVG.

A fresh Server DB uses schema registry v14 `history_model_indexes` (following v7 `draw_options_history`, v8 `work_title_history` added the work-title column, v9 `history_search_text` added the normalized search column, v10 removed the legacy FTS tables, v11 `saved_context_bodies` added the saved context body tables, v12 `kotei_history` the process words column, v13 `render_platform_history` the drawing device column, and v14 the two indexes the Library's model filter reads, `ix_history_stage1_model_value` and `ix_history_stage2_model_value`. They index not the column but the expression `coalesce(trim(<column>, ' \t\r\n'), '')`, the value without surrounding blank space or '' when none, with `trashed`, and the filter and its counts ask by the same expression: SQLite uses an expression index only for the same expression. v14 changes no row or column). Startup makes a verified snapshot (`migration-backups/<stem>-pre-v<n>-<ns>.db`) of an existing v4–v13 database, then upgrades sequentially to v14 in one transaction (from v5 or earlier it also turns `lineage_only` works and nodes into `normal` and `active`, and existing rows retain NULL or specified initial values in added columns). A start checks that a v14 database holds both indexes and refuses one without them (the other listing indexes are neither made nor checked at a start).
Ordinary startup still refuses old two-text databases with a manual-migration reason.
After migration it checks the retired column's absence, origin, image record, search columns, and registry consistency. Rollback to
an older release restores the pre-migration database and old code together. Old
backups are restored only into an explicit copy with the original retained. See
[the migration entry and guards](persistence/README.md#manual-server-migration).

Server works have no separate lineage-only history. At startup, a verified database snapshot precedes conversion of existing `lineage_only` works and nodes to `normal` and `active`, preserving works and edges. Deleted `tombstone` nodes remain. Older API visibility fields follow each model's extra-field policy.

The web UI does not send client-generated SVG back as trusted history content.
`/api/paint` generates and saves server-side history directly.  Compatibility
history endpoints re-render from JSON Score instead of trusting SVG sent by the
client.

For SVG download, the web UI exposes Display, Editable, Compat, and Live
variants. Display downloads the stored SVG.  Editable, Compat, and Live call
server render endpoints so past history can benefit from the current export
structure without duplicating SVG blobs in the DB.

The CLI `paint` and `batch` commands also accept
`--svg-profile display|editable|compat|live` for saved SVG files.

Server-side output artifact saving is an admin-managed, server-wide setting.
The settings dialog includes an admin-only "other (server)" tab for:

- enabling or disabling automatic drawing file artifact saving
- setting the output folder as an absolute server path
- selecting the automatic PNG artifact size, either 1080px or 2160px

The server stores these values in `app_settings.output_save_settings` as
`enabled`, `output_dir`, and `png_size`.  `INKU_OUTPUT_DIR` and
`INKU_OUTPUT_PNG_SIZE` provide initial values; if unset, the defaults are
`~/.local/share/inku/outputs` and 2160px.  The API endpoint
`PUT /api/settings/output-save` is admin-only, accepts only absolute output
paths, and restricts PNG size to 1080 or 2160.  `POST
/api/history/rebuild-output-files`, which writes a work's files again from the
DB, is refused with 409 while automatic saving is off and takes at most 50 works
per request. File writing and PNG rasterization are queued on the save executor,
and the request returns upon acceptance. `count` is the number of works accepted,
not the number completed. A full queue returns 503 with a `Retry-After` header.

Disabling automatic artifact saving does not disable DB history saving.  The
history DB remains the source of truth, and only derived files such as SVG,
JSON, input text, normalized DDL, and PNG artifacts are skipped.  When enabled,
artifact files remain grouped by user and date under
`<output_dir>/<user_id>/YYYY-MM-DD/YYYYMMDD_HHMMSS_<history-id>...`.

The "other (server)" tab shows save worker and queue settings, save statistics,
and the PNG artifact size.  Save workers are concurrent file-save jobs; the
queue is the maximum number of pending artifact save jobs.  If the queue is
full, the server preserves DB history and skips only artifact file saving.

Juxtapose's candidate limit (`app_settings.juxtaposition_settings`, 2026-10-19
author) was removed with Juxtapose on 2026-11-13.  A row left in the database is
not read.

Server log retention is also an admin-managed, server-wide setting.  The
settings dialog includes an admin-only "log retention" tab for enabling or
disabling application log retention, setting the retention period in days,
choosing a daily / weekly / monthly rotation interval, and enabling compression
for rotated logs.  The default policy is enabled, rotates daily, keeps 90 days,
and compresses rotated logs.

The server stores this policy in `app_settings.log_retention_settings` as
`enabled`, `retention_days`, `rotate`, and `compress`.  `INKU_LOG_RETENTION_DAYS`
and `INKU_LOG_ROTATE` provide initial values.  `PUT /api/settings/log-retention`
is admin-only and updates the stored policy.

**The application executes this policy itself.**  The server writes its log files
under `INKU_LOG_DIR` (`~/.local/share/inku/logs` by default, `/data/logs` in the
container image), keeps one generation per retained day, gzips rotated files when
compression is on, and prunes older generations on its own.
`GET /api/settings/status` returns the current policy together with **the log
directory and the files present in it**.  **There are no generated files to apply
to the host OS.**  This matches the shape of the database backup policy, and it
was chosen because a policy the platform executes cannot be the same policy in the
container distribution, which has neither systemd nor logrotate.

**The same lines keep going to stdout**, so operators can follow logs through
`journalctl -fu <service>` and through `docker logs` as before.  In the container
distribution, `logging` in `compose.yaml` caps what the daemon collects from
stdout.  `inku-api` and `inku-server` also print startup banners wrapped in
60-character `=` borders; the banners
include the service role, application version, build number, build date, mode,
listen host/port, runtime / platform, and log destination.  The API banner
includes the active render engine ID and version.  The API and web UI use
different emoji sets that match their roles.

---

## 22. Security and Operations

The web app includes authentication, permission groups, the visibility scope of a work
and its sharing, sessions, per-user settings, user profile editing, and user management.
Passwords are stored as salted PBKDF2-SHA256 hashes.

Password changes through the Web and API require the target account's current password, except when an administrator resets another user's password. The server's `inku-admin reset-password` remains available for recovery when sign-in is impossible.

**Permission groups (v2.12.0).**  What a member may do is decided by the permission
groups they hold.  The groups are **fixed at three — `admins`, `leaders`, and `users`** —
and members cannot create more: the demand for more is really per-work sharing, which
the visibility side carries.  **One member may hold several groups** (many-to-many).
**The test lives in a single predicate**; scattering the branch would leave gaps when
visibility is written on top of it.  **The `role` column stays on the user row and is read
by no decision.**  It stays for backup and restore — dropping it would mean a database
taken after this version fails to open on a build from before it.  **The column is written
as a mirror the machine derives from the memberships, never by a person** (a copy written
by hand and frozen in a test keeps guarding a stale value from the day the source of truth
moves).  **The startup migration is one-to-one and idempotent**, mapping the old `admin` to
`admins`, `group_lead` to `leaders`, and `user` to `users`.  **It does not read `admin` as
"an administrator is also a leader"** — reading it that way would make a membership the
migration widened indistinguishable from one a person widened on purpose.  **The
organisation group is a separate thing, one per member**, judged independently of
permission.

**Visibility and per-work sharing (v2.12.2).**  What a member may do (the permission
group) and what a member may see are separate axes.  **The default scope follows
membership** — `admins` see everything, `leaders` their own organisation, `users` their
own works — and **a per-work ACL adds to it**.  One ACL row is a **triple of (work,
recipient kind, recipient)** with two permissions, `read` and `write`.  It is a triple so
that **the same person may hold different permissions on different works**.  **The ACL
stores ids and not a single name**, so renaming a member or an organisation carries the
sharing with it.  **Every decision runs through one visibility predicate, and the paths
written in raw SQL run through it too** — when the full-text search path is left out, it
shows up **not as "too much is visible" but as "it goes missing when you search"**, which
a test written in the "now it is visible" direction cannot catch.  **A refused write
answers 404, or a count of zero, rather than 403** — a 403 would confirm that the work
exists.  **Settings carry no ACL**: personal settings stay with their owner, and global
settings stay with `admins`.

**A group-aimed share the work carries itself (v2.13.36).**  The third entrance to the
visibility scope.  **When the works to be shown are a set rather than a list, the ACL has
to be written row by row** — in real usage as of v2.13.36, sharing demand was
primarily group-based rather than per-row ACLs.  **The shape follows a Linux filesystem**: the owner is `user_id`, the group is
`share_group_id`, and the read bit is `for_share`.  **Nothing corresponding to world is
created** (author's ruling, 2026-08-17; "anyone may read" is a decision to publish outside
the organisation, not something to add alongside a flag).  **A work is readable only when
the bit is up AND the group matches** — the bit alone is a permission with no destination,
the group alone a destination nobody opened, and **neither means a permission by itself**.
**Raising the bit without naming a group fills in the owner's own organisation group**, the
way a new file takes the group of whoever made it.  **Only `admins` may name another
group**; anyone else gets a 403.  **That 403 applies only when a group is named** —
`chmod g+r` asks nothing of the group the file is in, and requiring administrator rights to
re-open a work already opened would **stop the very person who chose the destination from
repeating it**.  **Dropping the bit keeps the destination** — `chmod g-r` does not forget
the group, and clearing it would silently re-aim the work the next time the bit went up.
**The flag widens reading only; `_writable_by` does not move.**  **Lineage nodes and edges
follow, the colophon does not** — the flag's clause sits on the same branch as the ACL, the
one handed a work id, and `list_okugaki` is the only call that is handed none.  **The
decision runs through the same single visibility predicate as the ACL, and the raw-SQL path
carries the same clause.**

**A lineage may cross owners (v2.12.2).**  Any readable work of another member can be a
parent, and the root id is inherited, so **one group spans two people and the number of
visible nodes differs per viewer**.  **A node that cannot be read is returned with its
content withheld**, and `deleted` is **told apart from `not_permitted` in words** — both
draw as the same empty dashed card, so **without the label a viewer cannot tell "gone for
good" from "ask its owner"**.  **An edge follows its child, and the consequence is that
even the parent's owner cannot see the derivations** — an exception there would revive,
on the parent's side, the very reason the follow-the-parent design was rejected.  **The
colophon of a shared work is readable even when somebody else wrote it**, because a
colophon is read as an annotation on the work.

**Single-user mode (v2.11.19).**  For one person on their own machine, the entry
ceremony a shared server needs is too much.  A server started with
`INKU_SINGLE_USER` settles on one person and treats them as already signed in.
**The multi-user machinery is not removed; only the default moves** — the code
defaults to off, so a deployment that merely takes a new version does not lose
its authentication, while the source-build compose file (the root `compose.yaml`) defaults to on (the
released-image `deploy/compose.yaml` defaults to off and uses sign-in; only while recovering local sign-in can `.env` set `INKU_SINGLE_USER=1`), so bringing the
server up and opening a browser is enough to start writing.  The single user is
resolved once, as the oldest administrator, and that result is recorded by the
account's id.  **The id rather than the name is recorded so that renaming does
not move it, and it is recorded in settings rather than on the account row so
that there can structurally be only one single user.**  Because the record lives
in the database, it leaves with a backup and comes back with one.  On a database
with no administrator the mode does not engage and requests stay refused.
**Even in single-user mode, changing the password and managing users stay
visible** — under the distribution default the account's password is a value
nobody knows, so that is the only way back from single-user operation to
ordinary operation.  The server reports whether the mode is on through the same
public response that carries the version and build number.

In single-user mode, Web hides group-sharing buttons, the sharing dialog,
sharing filters and sharing-status marks, including the `Shared` filter in the
history strip and Library. Group and permission administration remain available.

In single-user mode, browser requests resolve to the recorded owner regardless
of the presence or validity of a session cookie. A cookie from another port on
the same host cannot close the entry or switch it to a different account.
An explicit Bearer is checked as a session first and gets 401 when invalid;
requests also get 401 if the pinned owner cannot be resolved. Ordinary
multi-user mode keeps Cookie/Bearer session authentication. Cookies are not
deleted, other ports are not signed out, and cross-site write rejection remains.

The app rail user menu opens a profile dialog for the signed-in user.  The
dialog can update the user's email address and password through
`PATCH /api/auth/me/profile`.  Password changes require the current password,
and the endpoint is separate from admin user-management APIs.
**Setting a password again ends the account's other sessions (2026-09-26).**  A
change through the user-management API or `inku-admin reset-password` ends every session;
a change through the profile ends every session but the one that made it — a reset
is how someone who learned the old password is locked out, and a session they
made with it would outlive it.

Settings visibility follows the permission groups.  DB settings are visible only to
members of the `admins` group.  **User management is visible to `admins` and to
`leaders`, who see only the ordinary users of their own organisation group**
(author's decision, 2026-09-26; the API and the CLI already gave `leaders` that
scope).  A leader's page shows no choice of permission group or organisation
group and no management of organisation groups — the server allows each of
those to `admins` alone.  The plugins tab is visible to all
signed-in users, but plugin setting changes and plugin-storage update APIs are
restricted to `admins`.

**The server keeps an administrator and a way in (2026-09-26).**  A change that
would take `admins` from its last member, and deleting that member, are refused
with 409 — once it happened, nothing inside the product could undo it: the
settings that grant `admins` are `admins`-only, `inku-admin` only resets
passwords, and single-user mode does not engage on a database without an
administrator.  For the same reason a request to turn local sign-in off
(`local_enabled: false` on `PUT /api/auth/config`) is refused with 409: there
is no Google sign-in (the switch that was only stored left on 2026-11-28), so
local sign-in is the only way in.

**A change the browser marks as sent by another site is refused (2026-09-26).**
A `POST`, `PUT`, `PATCH` or `DELETE` carrying `Sec-Fetch-Site: cross-site` whose
`Origin` the CORS policy does not admit (`INKU_CORS_ORIGINS` and localhost) gets
403.  Single-user mode answers every request without credentials as the owner,
an administrator, so a page on another site could have the owner's browser send
a `POST` with no body — a backup, a thumbnail rebuild, a plugin reload — and have
it done as an administrator without a CORS preflight.  The CLI and the Android
app send no such header, and the Web's proxy forwards `same-origin`, so they are
not affected.

**A server that cannot be reached at start-up is not a request to sign in
(2026-09-26).**  The Web shows the sign-in form only when its start-up
`/api/auth/me` answers 401 or 403.  A failed request or a 5xx (the API
restarting, the proxy's 502) shows "Cannot reach the server" instead, asks
again every 3 seconds, and reopens the page once the server answers.  It used to
show the sign-in form, asking a single-user install for a password nobody knows.

The Server's canonical persistence uses SQLite through SQLAlchemy only.
`INKU_DB_URL` and the derived thumbnail-store setting accept SQLite URLs only;
both are validated before either engine is created. Rejection of a non-SQLite
URL never falls through to a new empty default database. Server
SQLAlchemy/SQLite, Android Room/SQLite, and Swift GRDB/SQLite each own a
physical schema mapped to the same version 2 logical contract. This does not mean
sharing one database file, table names, or column layout. Swift's physical schema
version is defined by `hosts.swift.schema_version` in
[`persistence/contract.json`](persistence/contract.json); it does not reuse the
Server or Room schema version.
Canonical logical meaning and host mappings
live in [`persistence/README.md`](persistence/README.md) and
[`persistence/contract.json`](persistence/contract.json). Server-only
authentication and administration tables and device-only provider, model, and
cache tables are host extensions, not parity gaps. The mapping does not change
the meaning of stored SVG, Score, hashes, or NULL values.

Release API images pin SQLite to engine 3.37.2 and Ubuntu
security revision `3.37.2-2ubuntu0.13`, specified in
[`server/runtime/sqlite.json`](server/runtime/sqlite.json). The Debian-based
Python platform remains; the Ubuntu library lives separately under
`/opt/inku-sqlite`. Only the unchanged `_sqlite3` module from checksum-verified
CPython 3.12.15 source is rebuilt against those headers, avoiding a library
replacement underneath a stock module compiled for newer SQLite symbols.
Both amd64 and arm64 builds verify the versions, checksums and distribution
notices of the library and module actually loaded by Python, then verify again
with the API virtualenv. An unavailable pinned package or identity mismatch
stops the build instead of falling back to another revision or Debian's
library. Because Ubuntu removes superseded revisions from apt, which stops the
build the same way, a pre-release check
([`server/scripts/check_sqlite_package_candidate.py`](server/scripts/check_sqlite_package_candidate.py))
confirms in the amd64 and arm64 base image that the pinned revision is still
offered, and otherwise stops naming the current candidate; it never changes the
pin itself. Compilers do not ship. This pin changes no database schema, saved work,
host SQLite or Android SQLite.

A versioned migration registry owns the Server schema lifecycle. A fresh
database creates its schema and registry in one single-writer transaction. A
registered database verifies its version and checksum and then starts without
repeating legacy whole-database repair scans. A pre-registry database is
accepted only when its schema fingerprint and complete FTS state are explicitly
named. An unknown fingerprint, partial FTS installation, future registry
version, or checksum mismatch fails before any schema or row is changed.

Before an accepted legacy database is changed, the Server creates and opens a
WAL-safe snapshot through SQLite's Backup API. It then takes a `BEGIN IMMEDIATE`
or equivalent single-writer boundary and compares every table's primary-key
identity plus the canonical `id`, `input`, `score`, and `svg` history bytes by
streaming digest. SQLite quick check and foreign-key check must also pass. Any
failure rolls back the transaction and retains the verified snapshot for an
explicit recovery decision. Migration, manual, and scheduled backups share the
same SQLite-native snapshot owner and never fall back to copying only the main
file while ignoring WAL.

`server/src/inku_server/db.py` is a compatibility and composition facade that
preserves existing imports and call shapes. Physical schema, configuration,
engine, migration, invariant, backup, and domain persistence owners for
accounts, settings, history, search, lineage, and related data live under
`server/src/inku_server/persistence/`. New persistence work belongs to the
corresponding owner; facade line count alone is not a reason to split it again.

Android shares this logical contract but never opens the Server database. For
the Room v1–9 to v10 transition, a coordinator runs before the normal Room
singleton, deletes only v1–9 database and journal files plus derived
thumbnails, and creates a fresh v10 database. Downloaded model files outside
SQLite remain. Existing v10–v18 is kept (v10–v17 are upgraded to the current
v18 by explicit Room migrations); a version newer than v18, non-empty v0, and
unreadable databases fail without changing database, thumbnail, or model
bytes. There is no generic destructive fallback after v10: a later change
needs an explicit Room migration or a new author ruling.

The DB settings tab also shows the current SQLite DB file size. Admin users can
configure DB replica backups with an interval in days, a time of day, and a
maximum number of automatic generations. The defaults are seven days, 03:00,
and four generations. Manual backups can be created immediately and are stored
separately from the automatic generation limit. Backup and restore use the
SQLite file boundary.

An administrator may explicitly compact the database; writes stop during compaction and its size before and after is shown. Execution records are retained indefinitely by default. Saving a retention period removes older finished executions and provider observations at once, and the backup scheduler removes them again once a day while the period is set (with `INKU_DB_BACKUP_SCHEDULER=0` only the removal on saving remains). Documents linked to works remain. Unlinked documents can be removed at the end of a request, through the discard endpoint, or after a verified backup. Documents needed by children or running executions remain, and backup cleanup has a seven-day default grace period.

`POST /api/pipeline/executions/{execution_id}/discard` discards an owner's unwanted execution. An optional `revision` keeps a document that has since changed. The outcome is `discarded`, `absent`, or `kept` with a reason. Documents needed by saved works, children, or active executions are kept.

**The interval decides which day and the time of day decides when on that day.**
The next due moment is derived from the last backup taken, not from the moment
the scheduler happens to wake, so a backup taken late at night does not drag its
successors along behind it.

Scheduled backups are taken by a resident scheduler owned by the application
lifespan, which asks once a minute whether a backup is due.  `INKU_DB_BACKUP_SCHEDULER=0`
removes it.  **The one-minute tick is deliberately coarse**: because the due
moment comes from the last backup rather than from the loop's own period, a late
wake-up delays a copy instead of skipping one.  The first check waits three
minutes after the Server starts.  A copy that fails is retried after five
minutes, the wait doubling up to an hour, because every try copies the whole
database; a copy whose time could not be recorded is removed.  The same tick
applies the execution record retention once a day.  **Reading the settings status
endpoint does not create a backup.**  Until v2.9.7 that endpoint was the only
trigger, which meant an interval of N days was really "whenever an admin next
opened the panel after N days had passed", and it also meant that merely
refreshing the panel could write a replica.  Both properties are gone.

The settings status response also reports what the backups currently occupy:
each retained file with its generation, kind, timestamp and size.  **Generation 1
is the newest automatic backup** and the highest number is the next to be pruned.
**Manual backups are never pruned and therefore carry no generation number.**  The
listing stops at 50 rows, but the reported total count and total size cover every
file, so the cutoff cannot understate usage.

Concurrent drawing requests are bounded at the application layer. The shared
pipeline's model effects (color catalog selection, sketch from life, the sends
that write the instructions, hole completion) run in the shared pipeline service's worker pool (4 threads by
default), and the pool keeps up to 8 executions resident by default. When every
resident execution is busy, a new start is refused with 429. Each effect is sent
to the provider once; the core decides whether and when to retry within the
finite budget of §12.8. The effects one run may advance are bounded as well (32
by default), so no backlog grows without limit. The installation's pipeline
manifest holds these limits.

**One render at a time per account.** Each account renders one drawing at a time in arrival order. After AI processing, a drawing waits up to 180 seconds in total for its turn and a server slot. Exports and replays of saved Scores wait up to 30 seconds for their turn and return 503 immediately if no slot is free.
The server has two slots by default. When a non-batch `perform` times out,
the 503 (`render_capacity_full`) includes `pipeline_variation_id` and `pipeline_execution_id` in `detail`, including in a stream error line. Repeat `perform` on that execution without calling the AI again. When this ID is present, the CLI tells the user to draw with `inku-cli execution perform <execution_id>` instead of sending the request again. Batch lines and background failures omit these IDs.
One render of an extreme shape takes gigabytes, so an account
holding every slot stopped everyone else's drawing too.  It waits rather than
being refused because the Web asks for four candidates at once.

Per-user drawing counters are updated with a single database-side atomic
increment so simultaneous `/api/paint` requests for the same user do not lose
generation counts. History listing, retrieval, starring, trashing, restoring,
and deletion are all scoped by the visibility predicate. **Until v2.12.2 that
scope was a `user_id` match and nothing else**; membership-derived defaults and
the per-work ACL now add to it. **The path is still a single one, and no route
goes without a scope.** Admin status responses include `stage_execution` with Stage worker count,
queue limit, and submitted/completed/failed/timed_out/rejected counters.

Operational details for the author's local server are intentionally not part of
this public specification. They are consolidated in private internal documentation
outside the product repository.

The application is developed on macOS. **Checks that hold the CPU -- the whole
suite, a whole perturbation sweep, rebaking the reference corpora, rasterizing,
benchmark runs, and the port's JVM tests -- are run in dedicated Linux test-only
containers** (one image per toolchain). Production Docker Compose images are
verified at milestones such as release candidates rather than rebuilt for every
ordinary source change. **The test container and the release image are not the
same image**: the release image is built without the test dependencies
(`uv sync --frozen --no-dev`), so the test container is that same base with the
dev group added. What a measurement there may claim is "on the same footing as
the release image", never "in the release image". **Frozen output -- the
reference corpora and the port's reference fixtures -- is baked on the same
Linux the release runs on**. Before render engine 101, macOS libm and glibc
disagreed by one ULP on sin/cos/hypot, and values that sat outside the
quantisers split there. From engine 101 the core computes its transcendental
functions with the pure-Rust libm (`libm` 0.2.16, through `inku_score::math`),
so the core's output no longer depends on the host's C library (computation
outside the core, such as in Python, is not covered). The rule to bake on Linux
continues.

**The record of each engine version moved to the [render engine history](docs/spec/render-engine-history.md) on 2026-07-28.**
The version history preserves past records. Current version, identity, reference-corpus, preservation, and PNG rules are in §2.1; new changes belong in [CHANGELOG.md](CHANGELOG.md).

---

## 23. CLI

`paint` and `batch` send `--limits` for DDL input too; API DDL input follows the
same restrictions. A new request takes the element-wise minimum of current
settings and requested values, mapping the four supported values to the
compiler resource policy and drawing budget. A derivation from a saved managed
work gives priority to that source's locked settings.

`inku-cli` is a command-line client for controlling the inku server through the
API.  Its initial purpose is to support automated prompt/image generation,
quality review, and feedback loops for tuning the behavior of the sends that
write the instructions, the intermediate filter, completion, and the renderer.

CLI configuration is local and editable.  It stores base URL, provider/model
selection, and timeout values outside the server DB.

`inku-cli render-local` is a testing command that renders Score with a selected
product checkout's core without a server. `--core-root` defaults to the checkout
containing the CLI and also accepts a non-Git archive directory. With the pinned
Rust toolchain and dependencies installed beforehand, each execution builds
incrementally offline to pick up source changes. `--from-work-file` inherits the
Score, color map, seeds, wild, performed canvas aspect and size, profile and
render limits from a history-export item and compares the saved SVG bytes.
`--file` reads Score JSON with explicit color map, seeds, aspect, profile and wild
options; omitting the map uses core defaults. The saved Score's resource policy
is preserved and `--limits` selects a replay budget within those bounds.
`--output` writes SVG and optional `--png` uses that core's raster path. Standard
output JSON records paths, SVG bytes and SHA256, separate build and render times,
checkout provenance with Git HEAD/dirty state when available, and comparisons.
It does not save or change history, or change the render engine version.

Choose the drawing model with `--stage1-model` (in `provider:model` form); the CLI sends the same value for every send (the summary's provider is split out of `provider:model`; there is no provider flag, and a `stage1_provider` or `vision_provider` left in an old configuration file is neither used nor written). `--stage2-provider` / `--stage2-model` are retired, and the completion-model keys (`stage2_*`) in the configuration file are neither read nor written.

A `paint` or `batch` that writes no flag for a drawing choice sends none: the Server draws under its own defaults, which are not the Web UI's. `--defaults web` makes the CLI read the signed-in user's drawing defaults for the run's input tab (`model_settings.draw_defaults` of `GET /api/auth/me`; tab `describe` for `paint`, `batch_text` for `batch`, `image` for `--image`) and fill only the flags the author did not write (a written flag wins; `--route stages` gets no `--placement`; a child gets no `--kotei`). A Server that does not return the defaults is refused. `--like WORK_ID` fills the same way from the choices a saved work recorded, through `POST /api/auth/me/draw-options/for-tab`. A request that names neither is unchanged byte for byte.

`paint --composition-form`, `--main-law` and `--thesis` name the composition the way the Web does; `/api/paint` has no key for them, so a run that writes one is sent as a pipeline run (`POST /api/pipeline/variations`, `kind=description`) and performed, and answers in the shape of `/api/paint`. They need `--route read_and_draw` and `--composition on`, a thesis stands alone, and they are refused with `--parent` (the pipeline route has no `description_locked` guard for a parent whose DDL holds the work), `--input-mode ddl` and `--image`. `models --list [--purpose]` prints the same published models from `GET /api/models` for drawing and vision; a model saved with `--stage1-model` or `--vision-model` is first resolved by `POST /api/model-references`: only a reference it cannot read, or one whose provider the Server does not know (the core leaves `provider:model` unsplit, and the whole reference is no listed model name; developer-only providers count as known, and a listed name that holds `:`, such as `llama3.2:3b`, is kept), is refused, and a model missing from the list or unusable now is saved with a warning, because the list is narrowed by developer mode while the gate that draws is not. `render-score --wild` sends `wild: true` only when written. `history` takes `--batch-run-id`, `--trashed` and `--model` (`batch_run_id`, `trashed` and a repeated `model` of `GET /api/history`).

`inku-cli paint` and `inku-cli batch` support `--input-mode paint|ddl`.
The default `paint` mode sends natural-language input to `/api/paint` and runs
the full pipeline: writing the instructions -> completion when holes remain ->
compile (including the intermediate filter) -> render.  `--input-mode ddl`
treats the input text as already-normalized DDL, skips writing the instructions, and sends it to
`/api/compose`.  When `--input-mode ddl --save-history` is used, the CLI saves
the compose result through `POST /api/history` so the output appears in normal
server history.  `/api/compose` returns the effective DDL after compile
(plugin writing-down and the intermediate filter), and CLI output/history use that effective DDL for DDL-to-render
benchmark parity. This form of saving is intended: a CLI DDL input, and a
child saved by `refine`, are saved without a link to a variation (the web
"draw from DDL" draws through `POST /api/pipeline/variations` with
`kind=direct_ddl`, and its work is linked to a variation).

`inku-cli paint --image PATH` calls the same API, in the same order, as the web
image tab. It sends the image bytes to `POST /api/pipeline/images`, starts
`POST /api/pipeline/variations` with `kind=image` and the source note
(`--provenance` / `--provenance-file`, empty by default) as `text`, waits for
the run, and asks for `perform` once the Score arrives. The options are the
image tab's too: the Vision model (`--vision-model`, defaulting to the CLI
Vision setting; with neither, no model is sent and the Server uses the
user's own Vision model, refusing with `image_model_not_vision` when there is
none) for both stages, no sketch, no wild, the `--instruction-lang` value and
`canvas_fit=contain`. Without `--canvas-aspect` the paper is
`canvas_format_id=image`, the paper nearest the image's ratio. The pipeline
saves by default, so the CLI always sends `save_history`, as `false` unless
`--save-history` is given. A saved work keeps the source note and `image_ddl`
apart from its description. The description, `--input-mode`, the sketch,
`--wild` and the drawing model are refused with it. When
the CLI is interrupted it sends `cancel` to the run.
The CLI sends instruction language through `--instruction-lang auto|ja|en`.
`auto` is the default and lets the server resolve Japanese or English from the
input text for descriptions. For images it uses `--ui-lang`, falling back to Japanese when missing or unsupported; the source note is ignored. `--ui-lang`
does not otherwise control description interpretation.

`inku-cli batch` can write a benchmark summary JSON file.  When an output
directory is used, the default summary path is `analysis-summary.json` in that
directory.  The summary includes all successful samples and review groupings for
fallback, slow, and normal samples.  Slow samples are diagnostic only; successful
drawings remain part of quality review even when the free inference endpoint was
queued.

Benchmark summaries also include diagnostic traces used for tuning:

- `color_trace`, including requested colors, colors present in the Score,
  missing requested colors, warnings, and negated color markers.
- `negated_color_markers`, so phrases such as "not green" or Japanese
  equivalents such as `緑には寄せず` do not incorrectly count as missing green.
- `score_motif_hint_counts` and `score_motif_hint_lines` for compound motif
  repairs such as `leaf_cluster`, `paper_shard`, `ripple_knot`, and
  `mountain_sign`.
- `math_balance_markers` and `math_balance_marker_lines` for detected
  compositional markers such as radial Fibonacci counts, golden-like centers,
  rule-of-thirds-like centers, and counterweight-like opposite placements.

`inku-cli contact-sheet` builds a PNG contact sheet from a directory of PNG
outputs, making benchmark review less dependent on manual image assembly.

---

## 24. Source of Truth

`SPEC.ja.md` is canonical.  This file is the maintained English public version.

When updating the specification:

1. Update `SPEC.ja.md` first.
2. Refresh this English `SPEC.md` so that it carries the same content, section
   for section.  Neither language may hold a section the other lacks (the
   author's ruling of 2026-08-02).
3. Do not abridge.  Earlier practice asked the English wording to stay concise;
   that instruction is withdrawn, because it produced a file that silently said
   less than the canonical one.
4. Do not introduce English-only behavior that is absent from the Japanese
   source.
5. Keep current contracts in the specification and chronological implementation
   detail in the changelog.
6. `server/scripts/check_docs.py` checks that the two files have the same
   heading shape.  It is the only gate on this rule, and it must be run before
   a documentation change is merged.
7. The same gate also reads the **forbidden words on the English side**
   (`artwork`, `palette`, `AI-powered`, `magic`, from §5-1 of
   `web/src/lib/i18n/GLOSSARY.md`).  A span wrapped in backticks is treated as
   an identifier and is not checked — an enum member or a JSON field keeps its
   real spelling even inside English prose.  `CHANGELOG.md` and
   `docs/history/changelog-*.md` are frozen records and are a declared
   exemption.

## 25. Onpu

On the Web, Settings → Exhibit → Music offers Standard (default), Chamber and Compose from the painting. The browser keeps this choice, including the earlier Chamber preference. Chamber plays 60 bars in 4/4. When the original score uses a non-Western scale, Compose from the painting keeps its scale, melody and form by playing that score. For Western scales it uses position, spread, colour, shape and ground to choose the melody, harmony, instrumentation and timing of the theme’s return. A cycle lasts about three minutes at the original tempo in 3/4, 4/4 or 6/8. Display size and the exhibition background do not change the music. The first two bars anticipate the theme with voices, strings, keys or percussion chosen from the painting. Sustained opening voices and strings overlap the first attack of the theme slightly. The theme rises to its usual strength over its first bar. Individual shapes respond under the opening titles. Exchanges of light between shapes wait until the first eight seconds have passed.

Chamber and Compose from the painting start from the beginning on entry to the exhibition. Film export uses the same score. Without usable shapes or notes the exhibition uses the standard score. Ordinary listening, WAV export from a saved work and existing scores are unchanged.

On the Web, Settings → Exhibit → Viewing style is saved in the browser independently of Music. Quiet (default) uses the original tempo. Beat is about 18% faster and Festival about 9% faster. Beat shortens the perceived tails of drum and wood strikes by reducing their reverb, brings plucks, keys and repeating strings forward and gives shapes a sharper response. Festival centres drums and low strings, spreads strings and choir across a wider room and increases movement. Both styles place existing solo voices near the centre and soften accompanying strings, choir, plucks and keys that enter while a solo is sounding. The loop and visuals follow the tempo while pitch stays fixed. Exhibition playback and film export blend individual drum and wood samples into existing hits. If loading fails the synthesizer continues alone. Both styles start the next exhibition from the beginning and carry over to film export.

In a song written around one melody (How a Song Is Composed, below), the viewing styles change neither voices nor notes. Quiet plays the song as it is. Beat has less reverb, lowers the accompaniment so that the melody and the strokes come forward, and makes the softer strokes between stronger. Festival has more reverb, spreads the accompaniment to the left and right and raises the melody a little. The choice of voices in the next paragraph and the balance by instrument above are for Chamber, Compose from the painting and performances that layer a part for each shape.

In Web exhibitions and films, sustained drone parts fall silent when other musical parts are present. Dense low string accompaniment becomes softer with more space between notes. Brief plucked lines recede. Longer melodies and repeating figures use soft keyboards or, where there is room between notes, bowed strings. Shapes rebound, sway, rise or turn through depth in response to attacks. Individual shapes also contract to as little as 22% of their original dimensions or fade to as little as 8% of their original opacity, and return to their original size and opacity as the response subsides. One beat in four can start a turn of exactly one full circle around the centre. The turn runs to its end in one direction, whatever the strength of the sound and whatever sounds meanwhile, and never goes back halfway. It lasts whole beats: at least 4 beats and 3 seconds in Quiet, at least 3 beats and 2 seconds in the other styles. No other turn starts within three times that length of its start. Shapes wider or taller than 0.4 of the paper do not turn, nor do shapes that belong to a group in the picture space, unless they are small. Nothing is turned while the original shows at the start and end. Overlapping notes blend the movements, and light follows the moving shapes. Ordinary listening and saved scores are unchanged.

In Solids, one movement of the whole work joins these responses, chosen by how the work is made. Picture space has none. When at least 80% of the shapes are strokes, a wave runs along them in drawing order, gathers speed over four bars and makes every stroke spring at the head of the next phrase. It also sways the viewpoint by up to about 15 degrees, but not while a returning phrase holds the viewpoint still. Other works with at least 20 small shapes, whose picture frames cover less than 4% of the original, are divided by the placing of the instructions that draw two or more shapes. If scattered shapes equal or outnumber arranged ones, their order in depth breaks up over two bars and is restored over the next two. If arranged shapes are more, the shapes of each instruction stay together and trade depths every two bars. Large shapes take no part. Other works, and older works without a record of their placing, keep only the responses to notes. Rings and wire globes do not count as strokes. A phrase starts on a bar line in any metre, and its number of bars divides the loop: 4, 3, 5 or 2 for the wave and 2, 4, 3 or 5 for the movements in depth, in that order of preference. If none divides it, the whole loop is one phrase. The movement depends only on the playback position. Changing the viewing style retimes it to the new tempo together with the sound, and exported films move the same way.

In a group formed around a large circle, notes move the balls to new resting places in place of the exchange of depths between blocks. When a line or one of its beads sounds, its beads shift in order along the segment, starting at the leading end. The motion passes to up to six lines on either side in order of direction, half a beat apart. A ball that sounds on the globe travels along its surface, choosing a path that reduces overlap. The motion spreads to the nearest 16 balls, two at a time every half beat. Balls already moving or due to sound within four beats do not join the ripple. If no surface ball has notes, a resting ball moves half a beat after a line sounds. Motion continues while the viewpoint holds still. The balls wait while the original is visible at the start and return separately on notes or beats in the last six bars. The Quiet score determines the paths once. In both the exhibition and exported movies, all viewing styles place the balls at the same points along these paths at the same fraction of the loop. Notes and exchanges of light do not pull the group apart or spin individual shapes in place. The shell and lines retain a tenth of the changes in size and opacity, the other shapes half. A line retracts by at most about 9% of its length. At the loop seam, line and bead tilt, other depths, movement and perspective ease back to the original painting.

Web exhibitions and films apply the same stereo ambience after mixing the percussion. The mix softens high frequencies and sharp attacks, limits bass in the reflections and damps treble on each repeat. Quiet evokes a quiet church with a long, soft tail and faint echoes. Beat uses a short live-room tail and clear rhythmic echoes. Festival combines a broad cathedral tail with echoes alternating between left and right. Delay follows the tempo of each style. Tails continue across loop boundaries and reset on a jump. Ordinary listening, saved scores and their WAV exports stay unchanged.

During an exhibition, use Viewing style in Viewing settings to switch mid-performance. If you choose again during the preparation, only the last choice takes effect. The current mix keeps playing while the next one is prepared. The two mixes crossfade for about 0.18 seconds at the same playback position. Switching while paused leaves playback paused. Settings shares this choice. Film export uses the selected style from the beginning.

On the Web, the saved-work export menu saves one steady Onpu cycle as 48 kHz, 24-bit stereo PCM WAV. Its `smpl` chunk marks a forward loop from the first through the last frame. A Worker makes the sound with the shared core. `inku-cli onpu --work <id> --out onpu.json` saves the Server's Onpu JSON bytes. On HTTP 429 the CLI reports `Retry-After` and exits.

**The picture stays a still image. Onpu (音譜) is a performance in sound, separate from the picture** (the author's ruling of 2026-12-11). Design principle 5, "the output is a still image", is unchanged. Onpu does not move the work's picture and adds nothing to it.

Listen keeps the picture still. Web 3D Exhibit moves the relief in time with the music. Open Save video during moving or paused relief playback to pause the exhibition. Only Export creates an MP4 in the browser, starting at the beginning of the performance. It keeps the selected backdrop and what Show as gives at that moment, omits the controls and leaves the saved work unchanged.

Choose landscape, portrait or square. Standard defaults to landscape 1920 × 1080 at 30 fps with H.264 targeting 12 Mbps. High uses 3840 × 2160 at 60 fps targeting 60 Mbps. Portrait swaps the dimensions and square uses the short edge. AAC-LC stereo at 48 kHz targets 256 kbps or 320 kbps respectively. Turning off music preserves the animation. Available settings depend on device encoding support. Browsers without a direct file picker use downloads for estimates of up to 400 MB.

The default includes one cycle, music, title and description, with no logo. Clips can use the first 30 or 60 seconds, capped at one cycle. The picture fades in from black. Text fades over one second after 6.5 seconds. Video and audio fade out at the end. Loop mode uses one cycle with no fades, text initially off and reverberation carried over from the preceding cycle. Independently of the text, place the share card’s monochrome or color inku logo in any one corner.

- Onpu is the score of sound (the JSON `inku.onpu.v1`) that the shared core makes from a saved work's Score, its drawn geometry and its DDL. With the same version of the core, the same work gives the same Onpu at any time and on any device. When the render engine or the Onpu version rises, the same work's sound may change.
- Onpu is not saved with the work (the database and work packs are unchanged). It is made from the saved work each time the work is listened to.
- The Onpu seed (`onpu_seed_v2`) draws on shape types, colors, tools, counts, instruction indices and order, ground, symmetry, canvas ratio, and render and composition seeds. It excludes mark positions and sizes. Changing the canvas ratio, approximated by a fraction with both terms at most nine, can change the scale or tonic. Vertical position still affects register, horizontal position affects pan, line slope affects Shepard tones and step modulation, and mark size affects the balance between harmony and modality.
- Every work sounds at one level (an RMS of about −28 dBFS over the turn). The level is estimated from the Onpu, corrected by each voice's level as the synthesizer measures it. A song's drums and nature sounds are left out of the estimate, and the whole song is lowered by about 1.1 dB to make room for them.

### How a Song Is Composed

This is the method from Onpu engine 14. It writes one melody first and then places the chords, bass, accompaniment, drums and nature sounds to serve it. It uses neither an LLM nor recorded melodies. Every choice is computed in integers from values drawn from the Onpu seed, so one version always gives a work the same song. Standard in the exhibition, Listen, WAV export and the apps on devices all use this song.

- **What is read from the picture**: only the shapes before painting, made from the saved Score. Display size, the exhibition background and the spread of the paint do not count, nor do shapes off the paper or invisible ones. The shapes drawn by one instruction are read as one group. The reading starts at the group with the largest shape and moves each time to the nearest group not yet seen. That path is the material of the melody. In a picture of two groups or fewer, the top and bottom of their outlines join the path.
- **What the picture decides**:

| In the picture | In the song |
|---|---|
| The ups and downs of the path | The rise and fall of the melody |
| The number of shapes, how even their distances are, the shares of filled and curved shapes | The character of the rhythm: held, walking, pushing or lilting (three to a beat). One is chosen and kept as the face of the song |
| The width of the first shape and the distance to the next | The rhythm within that character |
| A pair apart left and right, one instruction drawing many shapes, few shapes | How the phrases grow: question and answer, building up, or song form |
| Lightness, warmth of colour, number of shapes, lines or planes, share of curves, share of the paper covered | The ensemble |
| The largest shape | How the introduction opens, and the shape moved by the heavy strokes |

- Where the picture does not decide, or candidates score nearly the same, the Onpu seed decides.
- **Scale, tonic, metre and tempo** follow the same rules as layering a part for each shape (the next section). The scale is one of the 67 scales of the world and is not replaced by a Western one.
- **Form**: introduction (2 to 4 bars, within 10 seconds), theme (8 or 16 bars), theme again (8 bars, or 16 in 3/4), middle part (8 or 16 bars), return of the theme with the summit (8 or 16 bars) and close (4 bars), in a combination that lasts 150 to 200 seconds. The introduction opens with a call from the head of the melody, a figure of the accompaniment or a heavy stroke. The close ends on a chord that does not fully settle, and on its last beat the bass walks to the first bass note of the introduction to enter the next turn.
- **Motif**: a short tune of two bars. Many candidates are made from the seed and the path, and only those that fit the register and leave room to rise to a summit remain. A good candidate moves smoothly, has exactly one leap to remember it by, has a long note other than the tonic or the fifth, and sits on a chord. Of these, the seed picks one among those nearest the vertical arrangement of the shapes.
- **Melody**: it grows by bringing the motif back as it is, moving it to another height, turning it upside down, doubling its lengths, repeating a part of it and answering it. To keep one gait from running on, it also stops on a long note, runs up by steps or leaves the first beat empty. When the theme returns, one note comes early or late or leans in from the note above. It moves mostly by step, and after a large leap it turns back the other way. Phrases end with a breath. Its highest point lies in the return of the theme with the summit.
- **The middle part** changes the leading instrument and sings mostly in long notes. A Western scale of seven notes moves to a near key or to another resting tone of the same scale. Other scales keep their tonic and centre on the second stable degree.
- **Chords** use only the tones of the scale: three or four tones with a fifth or a fourth among them and no pair near a semitone, a major seventh, a minor ninth or a tritone. A scale with three or fewer such triads also uses pairs of tones a fifth or a fourth apart and, if these are too few, a third or a sixth apart. The whole progression is searched at once for one that fits the supporting notes of the melody, moves the bass smoothly, does not keep a tone through three chords and does not repeat the same four bass notes. A phrase that asks ends open. The theme and the return with the summit close on a settled chord.
- **Ensemble**: the picture narrows these nine to three, and the seed picks one. The tool of the shapes does not choose the leading instrument. Plucked strings are not used.

| Ensemble | Lead of the theme | Lead of the middle part | Chords | Bass | Second melody | Ornaments | Heavy strokes |
|---|---|---|---|---|---|---|---|
| Night keys | Electric piano | Choir (oo) | Pad, electric piano | Round synth bass | Choir (oo) | Glass bell | Great drum |
| Low song | Round synth bass | Electric piano | Electric piano, pad | Low notes of the strings | Choir (oo) | Shō | Great drum |
| Cathedral | Choir (ah) | Electric piano | Strings | Low notes of the strings | Electric piano | Bell | Great drum and gong |
| Electric river | Bright synth bass | Choir (oo) | Pad | Round synth bass | Choir (oo) | Square-wave sequence | Muffled kick |
| City lights | Electric piano | Bright synth bass | Choir (oo), electric piano | Round synth bass | Strings | Metal bars | Great drum |
| Tide | Choir (oo) | Electric piano | Pad | Round synth bass | Men's choir | Broken chords on strings | Great drum, only where a part begins and in the part with the summit |
| Chamber | Strings | Choir (ah) | FM piano | Low notes of the strings | Choir (ah) | Glass bell | Great drum |
| Shadow | Men's choir | Bright synth bass | Strings | Low notes of the strings | Strings | Broken chords on soft keys | Great drum and gong |
| Analog | Synth brass | Choir (ah) | Pad, strings | Round synth bass | Electric piano | Square-wave sequence | Great drum |

- Where the lowest string note lies too high for a bass, the round synth bass takes its place. In scales whose fifths beat because they are off pure, held chords move to keys that die away. In such scales, and where the scale would put it above the melody, the FM piano gives way to the electric piano too. Where a synth bass carries the melody, the bass part plays only short notes at the heads of bars or fills the melody's rests. A soft round synth bass doubles the low notes of the strings an octave below (except in Low song). A picture with few shapes has no second melody and no softer strokes, and its heavy strokes fall only where a part begins and at the summit.
- **Accompaniment**: chords take heights and voicings that do not clash with the melody, and change their manner from part to part (held, broken, pulsing or off the beat). The bass walks in the second theme and in the return. The second melody enters only in the latter half of the second theme and in the return with the summit, moving while the melody holds and holding while it moves. Ornaments answer only where the melody rests or holds a long note.
- **No tone sounds on and on**: there is no ground tone running through the turn. One pitch is held for at most 6 seconds, and one part strikes the same pitch at most three times in a row.
- **Clearing clashes**: at the end every note is looked over. While an accompanying note clashes with a long note of the melody or one on a beat, it is taken out or shortened. Where the tail of a chord would clash with the next, it is released early. The notes of the melody do not change.
- **Drums**: heavy strokes fall at the head of each part, at the heads of four-bar phrases and at the summit. The chords and bass stop just before a stroke and come back a little late and softly, which gives it weight. Softer strokes between them enter from the second theme. The viewing styles Beat and Festival quicken the song and change the levels and reverb of the melody, strokes and accompaniment. They do not change the melody, chords, form or drum pattern.
- **Nature sounds**: in works that take waves or wind, breaking crests and gusts come where the melody rests and the chords and bass stop. Smaller ones at irregular intervals fill the time between. Large waves mostly come at those crests. In a song with few bright sounds the waves are smaller and further apart, and a wave where the music is quiet is smaller too. They are lowered by at most 6 dB in all, and a small wave where the music did not make room may be left out. A stream or a great river flows softly through the whole turn.
- **Response of the shapes**: the shape that carries the melody changes with each unit of the motif. With singing voices and strings it changes only at a breath. Shapes not used by the melody go to the chords, broken chords, ornaments, second melody and drums. The heavy strokes move the largest shape.
- A work with no readable shape, or a scale that yields no chord, is played by the method of the next section.

### Layering a Part for Each Shape

This is the method up to Onpu engine 13. From engine 14 it is used only for works whose song cannot be made by the method above.

- Onpu engine 11 follows a path through the picture based on shape positions, sizes and line directions. Differences in lightness and chroma between a shape and the background also help determine which shapes draw the eye. Entrances are spaced two to six bars apart according to distance. When too many melodic parts coincide, the engine looks for room in two-bar steps. Explicit relationships between shapes take precedence.
- The next part answers the rise and fall of the first three notes of the preceding part, keeping within its register and moving toward chord tones or stable degrees of the mode. In a left-right pair the right part moves in contrary motion. The main melody neither answers in canon nor moves in contrary motion, so these rules preserve its notes and pan. Bilateral or radial symmetry specified by `presence.symmetry` takes priority over the paired pan of ±650 per thousand.
- Plucked circles outside the main melody and their octave copies rest every other period from the start of their playing window. The bright plucked voice (`pluck.bright`) changes to the softer `pluck.soft`, and the affected parts play 2 dB more quietly. Note duration is capped at 92% of the interval to the next onset, or at the minimum note length if that is longer. Parts with these rests and parts answering in canon count the whole loop as one cycle (`cycles_per_loop=1`). When a phase loop resumes at the window entrance, an inaudible onset less than 12,000 samples before it outside the window is removed.
- The overall level estimate accounts for overlapping unisons in point fields, fades at window entrances, and strong reverb sends on sustained or overlapping notes. Some dense works play 1–2 dB more quietly. Saved works use these rules on their next playback without rewriting works or migrating the database.
- Onpu turns once in about three minutes and goes into the next turn without a seam. It keeps turning until it is stopped. Around the seam only the ground sounds, for 3% of the turn at each end (11–17 s in most works).
- Each instruction's shape decides its figure (a circle one of five ostinato figures, an ellipse two ostinati of different periods, a triangle, square or polygon the rhythm of its sides, a line a held or gliding note, an arc a rising and falling melody, a free line a melody moving a step at a time, a point a note at its place, a cloudform a cloud of grains). A surface becomes a texture layer, and the arrangement, line style, variation, restating and reserving change the notes of the figure.
- The whole work's material weighs three techniques (phase loops, build, sequenced scales), and the heavier a technique, the more of its rules are added (loops of different lengths, a stacked ostinato, a sequence through the scale, one key change, and others). A key change returns to the tonic within the turn.
- Harmony: each work takes a strength toward harmony (0 to 1) from its picture's brightness (the background's colour and material, the marks' lightness), chroma, number of marks and sharpness of line (tool and shape). A work at 0.5 or more is on the harmony side: it chooses a scale that bears chords (major, minor, Mixolydian and others), moves its tonic to the nearest pitch of 12-tone equal temperament, lays its layers over the opening progression of chords (notes on strong beats and long notes move to chord tones; below 0.7 a work keeps its short notes on weak beats in its scale), and switches its key instead of gliding. At chord boundaries near 38% and 72% of the loop, it moves to a contrasting progression and then returns to the opening one. A work below 0.5 keeps its modes and their dissonance. There are 67 scales of the world: the first eighteen and variants of the one nearest each by its intervals.
- If a work's scale tradition matches the rhythm table, its drums and clock strike at the table's onsets. Repeating strings keep their timings and lengths and take the pulse's dynamic weight at each onset. Teentaal's khali sounds softly. Other traditions keep the existing patterns.
- A creature-like work adds brief calls of two or three notes every four to eight bars outside the seam margins. The calls use the less crowded side after the other layers are settled and are omitted if their window would exceed the concurrent-layer limit. Circles and free lines with a color sequence take the chromatic colors in turn as the center pitch of the figure. The surface scale gives texture grains 0.7 to 1.5 times their standard length.
- Bilateral symmetry mirrors positioned accompaniment across the stereo field. Radial symmetry distributes it evenly. A figure between two others rises and falls within the range between their pitches.
- A free line's melody has a question and an answer. The question visits a characteristic degree of the scale, ends on a stable degree, and leaves a brief rest. The answer repeats the question's opening and reaches the tonic through the scale's cadence degree. Within a phrase, a leap is followed by a step back the other way.
- For a scale with stacked held chords, the upper strings stay above the bass strings and each new chord takes the inversion and octave with the least pitch movement from the previous chord. If harmonization puts two notes on the same degree at the same time within one part, the extra note moves to the nearest unused chord tone.
- The men's voices under a choir or solo enter late by 8% of the period or one beat, whichever is shorter. Voices with no assigned motion vary in brightness twice per loop.
- On the modes side, held line figures move to the second stable degree during the middle of the loop (about 38–72%) where the scale has such a degree. In scales with intonation inflections, melodies and vocal parts shade designated degrees according to the direction of motion, within each degree's range. Gliding line figures keep their own pitch slides.
- A relation between instructions (overlapping, touching, along and the other seven) and a mirror pair change one layer's figure by the other's. Where the DDL has title lines, the layers of one chunk come and go in one section. The chunks are read by compiling the DDL again with the colors, canvas and Macros the work was drawn with, and are used only when that compile gives the saved Score's instructions one to one.
- Each work takes one main melody by rule (the melodies of free lines, arcs and lines first, then the held figures, the sequenced scales and a solo voice, then the repeated and gliding figures) and places it 5 dB in front of the other layers, in the middle, with less reverb; a main melody softer than the layers around it is raised to them (at most twice). No more than six melodic layers and four held layers (pads, strings, choirs, drones and the like) sound at once: where more would, the lowest-ranked layer closes its window early or leaves the work (the layer opening the loop and a chunk's or an instruction's last layer give way last). The layers that caps of four and three would take out stand 7 dB further back.
- The main melody swells and falls once over its window. In the final 12% of the loop it sometimes drops a short offbeat note, except in a vertical layout. Strings and singing voices swell toward the middle of a phrase, and pulse layers accent the beat. Pads and grain layers with no motion of their own slowly vary their brightness and pan, respectively.
- The layers spread from left to right by the horizontal place of the marks they read (the work's spread of places widened to ±0.85, layers close together moved apart). Strings, choirs, pads, the ground drone and the nature sound are wide: their parts fall in two groups, left and right (the nature sound has a different noise on each side).
- The ground drone and the Shepard glide take their voice, register, motion and range from each work's material. The drone's overtones swell and sink slowly. The Shepard glide, reedy or hollow, falls one octave a loop, centres on 400–566 Hz and sounds very softly in the same section as its instruction's part (never alone); each component's pitch and level move. Over it the same instruction plays a voice modelled on gagaku's shō (bright, on the vowel i): clusters (aitake) of the scale's tones, about 330 to 1000 Hz, falling one step every two bars or so, changing one pipe after another and swelling with the breath; a tone falling out of the window at the bottom comes back at the top.

### Sound and Playback

- The timbres keep no recorded samples: they are synthesized by procedure, in ten methods (additive, subtractive, FM, plucked string, sawari, modal, formant, noise, membrane and Shepard). No white noise is used. During a key change the held notes glide to the new tonic too (on the harmony side they switch with it).
- The voices of a song: the choirs that carry the melody (ah, oo and men's) take a breath before each phrase, change their vowel from note to note and let their vibrato set in late. In each singer the pitch, the vibrato, the level and the pace of a slide wander by chance, and each period of the voice differs a little from the last. Soft notes are darker, and a dying note closes from the top. The breath rises and falls with the voice's periods, and the mouths move slowly. Delayed copies that sway a little add singers around them, and they have a reverb of their own of about 4.4 s, which draws back while they sing and opens when the phrase ends. The great drum, muffled kick, gong, electric piano, synth basses and synth brass are also voices made for songs. The synth brass is the brass of an analog synthesizer: five saws a little apart with a tone an octave below. Its filter opens a little after the start of the note, then closes part of the way and holds; a stronger note opens it further. Vibrato sets in late, the pitch falls slightly at the end of a phrase, and notes that follow at once are blown again more gently. (In engine 14 a synth bass had this place.) Earlier voices used in a song play with levels, reverb and sound values set for songs. Performances made by the other methods do not use those values.
- The waves of a song are layered from separate sounds: the water rising, the crest falling, a low thump under a large wave, the break running along the shore, spray, foam and backwash. The wind of a song never stops, and its hum rises in pitch as it strengthens.
- Under a performance that layers a part for each shape lies a layer of nature sound chosen for each work from its material (the background's colour, the ground, the surfaces, the marks' colours): wind, a stream, a great river or waves. It sinks a little while the other layers sound. A song's nature sound is chosen by the same rules. The waves come every 10 to 20 seconds, irregularly; a swell's band opens and brightens as it rises and darkens as it draws back, its level churns irregularly, and its rumble below 100 Hz is a different noise left and right. It breaks into many small hits of water, thousands a second crowding into a crash that thin out within about a second into the scattered pops of its foam, and is followed by the backwash, whose band falls as it washes away. Under them the whole sea sounds without a break: on each side many far waves swell at their own pace, so the sea moves left and right, and its low tide rises and falls two to four times a turn. Under the waves the paper grain is silent. The stream is a low murmur that always flows and the resonances of bubbles, each rising in pitch as it dies. Of the works that take the stream, those with a black, blue or purple background or a canvas at least half again as wide as high take a great river instead: a broad low flow that never stops, its deep rumble apart left and right, swaying slowly and irregularly, with now and then a deep gurgle, ringing far off.
- A singing voice moves slowly between vowels, mixes in breath and has an irregular vibrato; its singers differ in pitch, entry and level, and the breath swells at the onset. Strings drift oscillator by oscillator, take a vibrato that sets in late and have a bow noise. The braam's oscillators drift, it has noise and a square an octave below, and it rises into its pitch from below. A solo voice slides into a note that follows within 0.3 s from the pitch before, and has more reverb of its own. A choir sings its chord in four parts, the root an octave below added. Under a choir a men's choir, and under a solo voice a man, sing the root and the fifth with lower formants and a chest resonance. A sung note's end turns into breath and dies over 2 to 3 seconds. The keys are an FM piano rather than a classical one: a pair of operators at the note whose modulation deepens with the touch and settles within a few hundred milliseconds into a clear aftersound, and a second modulator off the harmonics that rings like a bell at the strike and dies quickly, brighter and louder the harder the touch; a note dies away by itself, longer low and shorter high. A cloud of grains plays soft keys on a sixteenth-note grid, on the chord's tones (the harmony side) or the tonic and the stable degrees (the modes' side).
- A plucked string has the noise of its pick and a scrape while its pitch moves. A melody of plucked strings, keys and the like accents each phrase's head, swells toward the phrase's middle and falls away, leans on the bar's head, and plays its notes off the beat up to 10 ms late, with the same timing shift each time the figure repeats. The sawari belongs to the plucked string itself, and only to a plucked main melody in a work of a tradition of buzzing bridges (Japanese or Hindustani; no layer of its own): the harder a note is plucked, the more the string strikes the barrier and buzzes, and the buzz dies as the string calms; two sympathetic strings tuned to the tonic and the scale's fifth ring with the notes whose partials meet theirs. The strings hold each chord to the next (a held tone is not bowed again) over low strings on the roots (six bows over a tone an octave below, swelling in slowly); a stacked string ostinato moves its root over four bars.
- The reverb lasts about 2.0 s on paper. Singing voices, plucked strings, keys, and strings send more, while the ground and the braam send less. The main melody sends 0.6 of its voice's share, and other parts normally send 0.9. Parts placed 7 dB behind keep their voice's full share.
- The output cuts the sharper 3.8 kHz region by about 6.9 dB and rounds the highs with a low-pass filter (13 kHz setting, Q 0.5, about 9.7 kHz at −3 dB when rendering at 48 kHz).
- The Server answers a work's Onpu at `GET /api/history/{item_id}/onpu`, with the same visibility as the work's SVG. The Server only makes the Onpu; it makes no sound. The client plays it with the shared core's synthesizer (wasm32 on the Web). The synthesizer makes sound at 48 kHz, and on a device whose output runs at another rate the client converts it to that rate.
- To make an Onpu the Server reads only the columns of the work's DDL, its Score and the values a redraw takes (seeds, colors, canvas, limits), never the SVG. A work whose DDL is longer than 100,000 characters, or whose Score is larger than 16 MiB, is refused before it is read (422 `onpu_unavailable`, reason `input_budget_exceeded`); the core refuses deep nesting and too many tokens. One Onpu is made at a time for each account and four for the whole Server; a request past that is refused at once, not queued, with 429 `onpu_busy` (`Retry-After: 1`). An Onpu once begun holds its slot until the core has finished, even if the client has gone. Every answer is `Cache-Control: no-store`.
- On the Web, Listen at the work's lower right plays it. The same button pauses playback and resumes from the paused position. Only a saved work can be listened to. Opening another work, showing an unsaved candidate, leaving the work tab, signing out, or the system interrupting the audio stops it.
- Web Listen and WAV export are available in public release builds. Developer mode shows controls to jump to 10 seconds before the seam or advance 10 seconds from the current position, plus the current and total loop time. The times stay visible while paused.
- On macOS and iOS, Listen is available without developer mode. On iPhone, the work plays with its original picture in Exhibit. iPhone and iPad play it even with the ring/silent switch set to silent, and stop other apps' audio while it plays. The Mac menu's Listen/Stop has no keyboard shortcut (the author's rulings of 2026-12-12).
- On Android, users can play and stop the Onpu of a saved work on exhibit. The shared core on the device creates and plays it. The information page shows the sound engine version.

---

## Appendix: Repository Layout (an Overview)

```
inku-lang/                 # github.com/oikawas/inku-lang
├── SPEC.ja.md / SPEC.md               # the specification (Japanese canonical / English public)
├── PROJECT_CONTEXT.ja.md / .md        # the short entry point for developers and AI
├── CHANGELOG.ja.md / .md              # the chronological implementation and design record
├── README.ja.md / README.md           # the project introduction
├── server/                            # the FastAPI backend (inku_server, managed with uv)
├── web/                               # the SvelteKit 2 + Svelte 5 frontend
├── cli/                               # inku-cli (an HTTP API client, managed with uv)
├── shared/                            # the analysis package the server and CLI share (inku_analysis)
├── core/                              # shared Rust core (DDL compiler / render engine / score / SVG raster / Onpu)
├── persistence/                       # logical SQLite persistence contract for Server, Android, and Swift
├── apple/                             # SwiftUI / shared-Rust / GRDB clients for macOS / iPadOS / iOS
├── docs/                              # published documents (architecture / spec / guide / history / i18n)
├── manual/ja|en/                      # the user manual (nine Markdown files per language, plus templates)
└── android/                           # the native Android implementation (canonical: android/ANDROID_SPEC.md)
```

The **current values** of the module layout, the API routes, the CLI
subcommands, and the vocabulary constants are **not listed in this document**.
These are canonical instead:

- vocabulary, fixed phrases, markers, regions, weight characteristics, and
  validation thresholds: the **reference dump** (`GET /api/reference` /
  `inku-cli reference --md`, a machine-generated mirror of the implementation
  tables)
- API routes: `server/src/inku_server/api_core/routers/` (twelve FastAPI route
  definition files) and `server/src/inku_server/api.py` (assembling `app`,
  the middleware, and `include_router`)
- CLI subcommands: `inku-cli --help` and `manual/en/cli-reference-for-ai.md`
- the internal layout of each package: "The current state of the product" in
  `PROJECT_CONTEXT.md` (**the delegation to the package READMEs was dropped on
  2026-08-02**. `server/README.md` was empty, `web/README.md` was still the
  SvelteKit template, and `cli/README.md` holds usage recipes and a copy of
  `--help`, so none of the three described an internal layout)

The early Python PoC directory `ddl/`, which the complementary Android axis was
built from, has served its purpose and left the tree; `server/` carries the
implementation.

---

## The Refinement Contract

Refinement does not accumulate branches, words, parts, or rules unnoticed; the
reason for removing or retaining them is recorded in the changelog. Similarity
features, motif frequency, Vision observations, and coerce firing rates are
observation mirrors and never automatically control default generation,
suppression, acceptance, or a quality function. Lineage follows explicit
derivation edges only and is never inferred from similarity.

Normal generation detects instruction language from its input. Saved per-stage
language and `language_variation` metadata remain readable and replayable for
compatibility, but the language-comparison UI is not a current feature.
Version-by-version introductions, removals, UI changes, and accounting records
live in [CHANGELOG.md](CHANGELOG.md) and the [public history
archive](docs/history/changelog-v1.72-v2.4.md).

## Records of the Removed Autonomous Refinement

The AI refinement (the work-editing menu's Autonomous refinement process, which the Server took as a run of laws moves, juxtaposition moves and chunk moves) and the work-editing menu's Juxtapose (a model picks four sentences from the author's other works, and the chosen sentence is added after the description to draw) were removed from the Server, Web, macOS, iPad and Android on 2026-11-13 by the author's decision.

Works and lineages drawn before the removal read as they are.

- The lineage edge's `ai_move` (`inku.ai-move.v1`) is the record of a child an AI move drew. It holds the run, turn, move, model, outcome, visible-difference share and direction, and what each move did (for a laws move the laws and reason, for a juxtaposition move the sentence and its rank, for a chunk move the move and the title of the chunk it took). The details of a lineage card show it as AI move.
- The derivation kinds `laws_change` (a laws move's child) and `chunk_move` (a chunk move's child) were drawn from the saved DDL, so they are still description-locked (§12.7.1).
- A juxtaposition child is a child of the derivation kind `description_edit` and holds `derivation_metadata.juxtaposition` (the added sentence, the works it came from, its rank, the reason, its place in the list, the number of candidates and the model). It read the description again, so it is not locked.
- Records of the browser-driven Vision method up to 2026-10-20 (`autonomous_refine_mode`, `vision_model`, `vision_observation`, `vision_next_direction`) and generations a random run recorded (`autonomous_refine_mode: random`) stay readable too.
- The Server no longer opens the separate SQLite file that kept how runs stood (`<canonical name>-autonomous-runs.db`). The file is left in place; removing it is separate work for when the author asks.

---

## Colophon: Reading a Lineage

A colophon is an append-only, first-person reading attached to one lineage branch from its root to the displayed work. It is neither a verdict nor a summary. It describes observable changes between generations and closes by verbalizing what remained invariant across the branch.

- Each generation is read sequentially. The request for generation i contains only generations 0 through i, so later works cannot turn earlier choices into steps toward an alleged final form.
- Inputs are existing lineage edge facts, captions, server-rasterized PNG pairs, and deterministic differences from the v1.80 feature mirror: composition family, primitives, colors, density, angles, and arrangement paths. No new quality metric is introduced. Vision images are bounded to a 512px single work or an aspect-correct 768×384 before/after pair.
- A successful generation response may be cached briefly by model, language, prefix, and image hashes so retrying after a timeout reuses completed work. Different works, models, or prefixes never share entries, and optimization must not combine all generations into one request that exposes later works to earlier observations.
- Invariants are computed mechanically as shared feature and retained-Score elements. The LLM only verbalizes those facts and may not add causality, authorial intent, scores, ranking, praise, or condemnation.
- Japanese and English evaluation terms are scanned as warnings only. A warning never forces rewriting, regeneration, or rejection.
- The server appends the reader model and date as a mechanical signature. Records store the target node, branch snapshot, model, time, language, body, warnings, and fact sheet in the current user's scope.
- Records can be appended or deleted, but never edited. Idempotency keys prevent duplicate saves, and lists are displayed oldest first.
- The colophon is available only through the explicit Lineage action or `inku-cli colophon`; `--dry-run` generates without saving. It affects neither dh1, current rh3, legacy rh2, generation, refinement selection, acceptance, quality functions, nor branch recommendation.

---

## Changelog

Chronological public release notes are maintained in [CHANGELOG.md](CHANGELOG.md). The more detailed Japanese history is in [CHANGELOG.ja.md](CHANGELOG.ja.md), and [PROJECT_CONTEXT.md](PROJECT_CONTEXT.md) is the short developer entry point.

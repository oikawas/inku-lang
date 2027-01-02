# inku Project Context

**Target version: v2.15.756 / Build 1849**

This is the starting point for developers and AI agents.
It avoids reloading the full specification for every task.
`SPEC.ja.md` remains the canonical design source; when this summary conflicts with it, follow the
Japanese specification.

## What to Read First

For ordinary work, read only what the task requires:

1.
If a local `AGENTS.md` exists, read it for development, verification, deployment, and security
rules.
2.
Read this file for the purpose, architecture, and current contracts.
3.
Inspect `git status --short --branch` and recent history.
4.
Read only the relevant sections of `SPEC.ja.md` or its public English adaptation, `SPEC.md`, plus
the implementation files being changed.
5.
Search `CHANGELOG.md` or the more detailed `CHANGELOG.ja.md` only when historical context matters.

A full specification read is appropriate for first-time onboarding, design-philosophy changes,
broad cross-cutting work, or a specification consistency audit.

## Purpose

`inku` is the reference implementation of DDL, the Drawing Description Language.
DDL is conceived as a language for writing visual tanka rather than as a conventional drawing
command language.

- The description is the durable work; an SVG is one performance.
- Authors write physical material, placement, motion, and observable relations rather than emotional judgments.
- Brevity and constraint reduce assertion and foreground presentation.
- The default path is reproducible.
Variation belongs to renderer performance and explicit user operations.

A short description becomes a typed semantic document retaining shared meaning;
the lock-verified lowerer resolves it once to a Score, and SVG is one
performance of that same Score. The normal Server, Web, and Android paths are connected to the
shared authoring pipeline and its resource-aware compact Score compilation that selects the minimum required version
and performance entry points. Viewing old works and replaying their saved SVGs
remain available; changes from an old work are stored as a new variation while
the original is preserved. Saved compact Scores can be replayed by the shared engine. SPEC defines the current contracts.

## Current Architecture

```text
description or direct DDL
  -> shared Rust authoring state machine
  -> Stage 1: generate normalized DDL (description start only)
  -> atomically CAS-save visible DDL with authority and revision
  -> typed compiler (known holes automatically request a completion proposal)
  -> CAS-save a completion patch only after author approval
  -> typed Stage 1.5 + shared lowerer
  -> minimum compatible Score (resource-aware compact baseline 0.10; later versions as the representation needs)
  -> resource-aware Render Engine: SVG performance
  -> save raw Score, SVG, and the history-authority link
```

- `server/`: FastAPI backend for APIs, authentication, DB access, shared-pipeline host adapters, rendering, lineage, and old-work compatibility paths.
- `web/`: SvelteKit 2 / Svelte 5 frontend.
- `cli/`: `inku-cli`, which operates only through the public HTTP API.
- `android/`: Kotlin / Jetpack Compose host with shared-Rust pipeline and renderer bindings; `android/ANDROID_SPEC.ja.md` is its detailed canonical specification.
- `SPEC.ja.md`: canonical Japanese design and behavior specification.
- `SPEC.md`: maintained public English adaptation.
- `CHANGELOG.ja.md` / `CHANGELOG.md`: chronological design and implementation history.

### Shared typed DDL foundation and compact performance core

The shared Rust compiler interprets normalized Japanese and English DDL as a typed semantic document, retaining source provenance, canonical meaning, and finite Macro expansion. The compiler lock attests source and provenance; only lock-verified meaning reaches the shared lowerer. The lowerer resolves once to an actual Score or a symbolic plan for repetition. A recoverable failure receives a typed diagnostic and local omission while independent drawing continues. [SPEC.ja.md](SPEC.ja.md) is authoritative for the types, lock, recovery, geometry, relations, and Macro contracts.

The current lowerer shares finite background syntax and source-priority background, line / arc `draw`, omitted position (None in source and selected from the central region at performance time), explicit position, existing surface / Ground, and finite geometry and relations to Score. New works select the minimum Score version their representation requires; resource-aware compact output starts at Score 0.10. It stores recipes with source owners, namespace-scoped ordinals, placement / repetition / fill groups, fill targets and boundaries, and separate Macro inner and outer repetition. Performance samples from those recipes without storing instance coordinates. It preserves exact resolved counts and shapes; resource excess omits one complete source or coordinated placement before instance allocation, records diagnostics, and continues with independent later work. Legacy Score 0.9 remains readable for old-work compatibility.

`compile_ddl_to_score_with_resources` and `render_with_resources` form the shared-core boundary. The normal Web and existing interpret, compose, and paint APIs use the same pipeline service. Provider transport is attempted once for each action requested by core; core retains the retry decision. The shared core is the source of truth for all 11 canvas IDs and integer ratios. The six new resource limits are 4,096 logical objects, 128 template nodes, 4,096 anchor instances, 4,096 transform instances, 64 placement instances, and 64 fill instances. The existing four limits, administrator authority, and budgets saved with old works remain intact. An over-budget placement is omitted locally and later work continues.

The normal Web and API paths use the shared-Rust authoring service. Lineage editing inherits the selected history owner and saved context while preserving the original work. Active DDL source edits retain CAS and the authority lock; changed settings create a parent-linked new variation. History restores the diagnostics for its revision and continues displaying saved DDL, Score, and SVG for old formats or a corrupt sidecar. See [CHANGELOG.md](CHANGELOG.md) for implementation history and SPEC for the current contracts.

Web's Image tab asks a Vision model to write DDL directly. Images prepared by
`POST /api/pipeline/images` stay in owner-scoped worker memory and expire after
15 minutes or when the run ends. Review PNGs are transient too. `image_provenance`
is a source note, separate from the drawable description; `image_ddl` holds only
image references and the DDL history. When `before_review` is recorded, the tab
can show those instructions after painting and use the existing DDL edit path
to paint a child. Schema v5 adds the two nullable columns to
v4 after making a verified backup.

`Drawing` set to In words in the Describe and Batch tabs reads the
description from the speaker's eye, writes what that eye sees as DDL directly,
and corrects it once beside its drawing (SPEC §12.6.7; the run option `route`).
When composition and laws are selected, the run decides them from the description
and applies colors after writing and review. The sketch on passes through the reading, which is saved as the sketch text and can
be edited. The record `description_ddl` is kept in the work's saved context; the
DB's shape is unchanged.

## Contracts That Must Remain Intact

- Render 134 — Neighbouring pencil, chalk and crayon lines no longer break at the same place, and a small crowded scatter of thirty or more marks is round.
- DDL 48 / DDL engine 98 / Render 133 / Score 0.32.0 — Under the drawing instruction limit, an alternation, sequence or set made by one sentence counts as one. Sentences left out for a limit are named.
- DDL 48 / DDL engine 97 / Render 132 / Score 0.31.0 — Empty circles, ellipses and arcs take a ring width in numbers, lines laid out with a stated length keep it, and widths are kept for lines and rings inside sets and ordered sequences.
- DDL 47 / DDL engine 96 / Render 128 / Score 0.30.0 — A sequence repeated in order keeps two or more groups as they are written.
- DDL 47 / DDL engine 95 / Render 126 / Score 0.30.0 — You can now draw a mitten, a half moon or a leaf by marking points along its outline and filling the inside.
- DDL 46 / DDL engine 94 / Render 125 / Score 0.29.0 — A single face, line or arc can fade from one side to the other or outward from the center.
- Render 124 / Onpu 18 — Watercolor follows the underpainting. Colour mixing, brush direction and sway on small shapes have changed.
- DDL 45 / DDL engine 93 / Render 123 / Score 0.28.0 — Curved bands and rotation along a path
- Render 122 and Onpu 18 — Refined dense strokes and pastel fills, hand sway and the outlines of filled shapes.
- DDL 44 / DDL engine 92 / Render 121 — Read counted groups and the English form `repeating a group of … in order`.
- DDL 42 / DDL engine 90 / Render 121 — Read object words alongside colored shapes and distinguish the sequence count from a scene word’s own count.
- Render 121 and Onpu 18 — Large watercolor washes are less likely to break into small islands or leave holes along their edges.
- Render 120 and Onpu 18 — Stacks of similar shapes now sway one tier at a time. A roof and wall or a head and body that meet at the edge can sway together.
- Render 119 and Onpu 17 — Keep bars and shallow arcs aligned in reversed and diagonal rows. Highlights move with their bodies. Thin shapes bend without excessive widening.
- Render 118 and Onpu 16 — Keep rows of shallow arcs and panes filling a frame aligned. Onpu uses the resulting positions and sizes.
- Render 117 — With the shorter side of the paper set to 1000, fades on lines and outlines grow shallower from width 4 and preserve the full width at 16 and above.
- Render 116 — The grain of fills and ink spreads differs from mark to mark and from work to work. Noise seeds are written below 2^24, where every renderer reads them exactly.
- Render 115 — A watercolor fill lies on its stated shape. A shape closed by two arcs is filled with every tool. Faint or dense handling applies to a flat fill once, and a faint oil face lets the paper show through.
- Render 114 — A dotted, dashed or dash-dot line of a hand tool is its own stroke cut along its length, with no thin geometric line added.
- DDL 42 / DDL engine 89 / Render 113 — Read `黄色い` as a color word, 点線, 破線 and 実線 as lines of that kind in a sentence without a shape word, and a leading point or two points as the place of a whole group, alternation or repetition. Name each sentence without a shape once, whatever is wrong in the others.
- Render 113 — Long shapes in a horizontal or vertical line do not sway, and rows that make the parts of one thing sway as one body. Every work writes each SVG id once.
- DDL 41 / DDL engine 88 / Render 112 — Add the technical pen within Saijiki v5. It preserves resolved positions, color, constant width and dash gaps.
- DDL 40 / DDL engine 87 / Render 111 — An object template's body draws as the same instruction does outside it, and a medium's solid face writes no unused filter. Write rotation in clockwise degrees, e.g. `rotated 30 degrees`. Use endpoints for lines and free lines.
- For grouped, alternating or repeating shapes, a single leading placement phrase, numeric range, point or pair of points applies to the entire group. Two points belong to a line-up only. Give each size before its shape. For example, `In the range horizontal 0.9 to 1, vertical 0 to 1, place a diameter 0.02 black point and a diameter 0.1 white circle.`

- DDL text may be written in the author's language.
JSON Score keys remain English.
- Description-path Stage 1 produces visible normalized DDL only; it does not decide Score meaning.
- The shared compiler and lowerer treat visible DDL and verified meaning as authoritative; typed Stage 1.5 does not overwrite intent.
- Old Stage 2 and coerce remain compatibility paths only and are not semantic authority for new work.
Local recovery injects no house style and omits the smallest affected field or execution unit with a diagnostic.
- The same Score and seed reproduce the same work.
Do not add implicit time seeds or automatic variation counters.
- A redraw runs under the limits the work was drawn under.
Today's settings are used only for a work whose row recorded no limits, and the answer says which of the two drew it.
A request may lower a limit but never raise one.
The ceiling belongs to the administrator, not to the caller placing the order.
- A raised ceiling reaches the page.
No place keeps a shipping number written into it, and the bands and the cap on cluster count are held as ratios of the setting.
A ceiling that does not reach the page is a second ceiling the administrator cannot see.
- The number on a ceiling says what it weighs.
What is counted is marks; what reaches a reader is a file.
The conversion comes from the per-mark cost the server measured, with no copy of it kept in the browser.
- Keep `dh1` description identity, `rh3` work-edition identity (legacy `rh2` values are retained), history IDs, and lineage node IDs distinct.
- Lineage records explicit derivation operations only.
Never infer parentage from similarity, time, or matching hashes.
- Metrics, similarity, and vision reviews are diagnostic mirrors, not generation gates or automatic best-branch selectors.
- Language-level macros use one generic `MacroDefinition` format rather than domain-specific code
  or grammars. Saved Macro definitions and old Score/SVG artifacts retain compatibility; the shared compiler determines new-work meaning.
- The shared Rust asset `core/crates/inku-ddl/assets/saijiki-v5.json` is the vocabulary authority. Shared Stage 1 prompts use its projection; the Server display table, Web/Android Saijiki, and reference follow the same vocabulary.
- Japanese and English behavior must stay aligned.
Do not introduce English-only requirements.
- **The engine does not go backwards** (SPEC "Design Principles", principle 9).
Past drawing engines are not kept in the system and no mechanism selects a version.
Replay always runs on the latest engine, and reproducing an edition as it was is **guaranteed by
returning the saved SVG**.
As in printmaking, the carving advances and the prints remain, but the block cannot be restored —
**which is why the reference corpus, a proof print, is pulled while a version is still current.**

## Current Product State

**This section describes only what exists now, in the present tense.**
The chronological record of what each version did lives in `CHANGELOG.ja.md` / `CHANGELOG.md`; this
document does not copy it.
To learn why something took its current shape, search the changelog by term, version, or Build number.

### Versions

| Subject | Value | Source of truth |
|---|---|---|
| Application | the "Target version" line at the top of this file | **the two files `web/APP_VERSION` and `web/BUILD_NUMBER`**. The UI, `/api/info` `version`, and the CLI all read them (the value is not copied here) |
| Render Engine | read the source of truth (the value is not copied here) | `RENDER_ENGINE_VERSION` in `core/crates/inku-render/src/lib.rs` |
| DDL | read the source of truth (the value is not copied here) | `DDL_VERSION` and `DDL_ENGINE_VERSION` in `server/src/inku_server/layer_versions.py` |
| Android | read the source of truth (the value is not copied here) | `android/VERSION` (a namespace separate from web and server) |
| Python package | read the source of truth (the value is not copied here) | `version` in `server/pyproject.toml` (moves only on a product release) |

The current values of Render Engine, DDL, Score, the application, and the distributed package, and when each goes up, are in the version table of `docs/spec/render-engine-history.md`.

### Vocabulary

The shared Rust asset `core/crates/inku-ddl/assets/saijiki-v5.json` is canonical; the Literals in
the Server's `schema.py` and the saijiki table (`saijiki.py`) are projections of it.

- forms 12 — `circle` / `ellipse` / `triangle` / `square` / `line` / `arc` / `free_line` / `point` / `cloudform` / `polygon` / `semicircle` / `crescent`
- continuity 3 — `solid` / `dashed` / `dotted` (`dash_dot` remains for saved Score compatibility)
- touches 12 — `silverpoint` / `pencil` / `pen` / `chalk` / `oil_pastel` / `gouache` / `watercolor` / `oil_paint` / `painting_knife` / `etching` / `computer` / `technical_pen` (`computer` is displayed as digital; the retired `rotring` / `crayon` / `brush_thin` / `brush_thick` / `burin` / `drypoint` remain only for replaying saved Scores)
- widths 4 — `extra_fine` / `fine` / `thick` / `extra_thick` (the thick values require Score 0.16.0 or later)
- colors 9 — `white` / `black` / `blue` / `red` / `green` / `gray` / `yellow` / `orange` / `purple`
- surfaces 9 — `none` / `solid` / `sweep` / `brushmarks` / `grain` / `stipple` / `hatch` / `crosshatch` / `aquatint` (`aquatint` is displayed as mezzotint)
- grounds 7 — `paper` / `washi` / `ink_wash` / `charcoal_ground` / `canvas` / `drawing_paper` / `mezzotint`

The shared asset is a single source: the Stage 1 vocabulary projection, plugin closure markers, relation
phrases, the web and Android Saijiki displays, and reference §1 are all derived from it.
Vocabulary changes go through the shared asset and its checks (such as
`core/crates/inku-ddl/tests/saijiki_asset.rs`).
The shared asset holds the saijiki's categories and words, and among them `おもて` / surfaces says how the inside of a
closed shape is (ddl-engine 15) — the counterpart to continuity, which says how a line is, with
state nouns rather than actions. On lines and arcs, grain and sweep remain as ways the mark is made; other surface textures are omitted with a diagnostic. Bleed is an independent handling word.

### Pipeline layers

- **Shared authoring state machine** — the normal Server, Web, and Android paths apply commands to the same versioned snapshot in shared Rust. The normal Android UI reaches it through `InkuRepository`, `AndroidWorkPipeline`, and JNI. Core returns the next snapshot, progress events, and at most one typed effect.
- **Drawing with a plan** — the underdrawing gives words and numbers for places named in the description. Composition chooses the remaining places and writes joints as points or pairs of endpoints. For older works, including those with only unnamed numeric ranges, the same instructions are drawn again with a different composition seed if no range can be changed.
- **Host effects** — Python and Kotlin hosts perform one provider call for Stage 1 or known-hole completion, or one visible-DDL CAS save, as requested by core, and return an identity-preserving result. Core owns retries, authority transitions, and the next effect; hosts own no separate meaning branch.
- **Visible DDL and authority** — only a description start uses Stage 1 to produce visible normalized DDL. Direct DDL and an author-approved completion patch enter the same CAS-save boundary, and only the exact acknowledged bytes are parsed again. Description authority locks monotonically to DDL authority after the first author commit that changes source bytes.
- **Typed compiler, Stage 1.5, and lowerer** — the compiler lock verifies source, provenance, and Macro definitions. Bounded Macro expansion and the input-verifying typed Stage 1.5 feed one lowering to an actual Score or compact recipe. Only known holes can request a completion proposal; with no hole there is no Stage 2 LLM call. Recoverable failures omit the smallest affected field or execution unit with a diagnostic and preserve independent later drawing.
- **Score and resources** — the lowerer selects the minimum Score version required by the representation. Resource-aware compact output starts at 0.10, and later versions are chosen as the representation needs (the range of versions is `ScoreVersion` in `schema.py`; the rule is `SPEC.md` §18). Replay recomputes demand from saved policy and omits one excessive source or coordinated placement before materializing instances.
- **Compatibility boundary** — old works display and replay from their saved Score, SVG, and context. Shared Rust determines the meaning of new work. Android camera DDL uses the shared vocabulary, and history display uses saved information without reconstructing an unrecorded prompt from the old implementation.
- **Render Engine** — the SVG performance, owned by the shared Rust core and called through the same one-request boundary by the server's thin Python adapter and Android's thin JNI adapter.
Android main preview, thumbnails, and PNG export rasterize canonical saved/current SVG through the
separate `inku-svg-raster` (`resvg`) crate. Pixels are derived presentation; SVG remains canonical storage.
The macOS work area is drawn by the display-only `inku-display` (Skia) crate, so it looks as the Web does in Chrome. On Apple silicon, zoomed windows are drawn with Skia's Graphite (GPU) by a separate process (`inku-display-gpu`).
**A sheet called by name changes how the brush runs**: each of the seven grounds carries its own
absorbency and tooth, and those values reach the stroke synthesizer, so the same description leaves
a different mark on washi than on canvas. Grain on a line or arc increases the support's tooth for that mark; sweep leaves the paper unchanged and makes a band 3.0 times the width (see SPEC §3.1 for thick lines and arcs).
A surface texture (hatch, crosshatch) has each row clipped at its ends to the outline, so it stays
inside the shape that carries it. The clipping happens in the coordinates before anything is drawn,
so a profile that uses no filters keeps the same shape, and the angle, spacing, and density gradient
are exactly what they were before the clipping.
A sweep (and a saved Score's wash) lays each stroke as wide as the pitch or wider, so no paper is left between two sweeps: it
reads as a field rather than as stripes. A sweep merges the bands of one pass into one film kept inside the contour, and only
the second, turned pass darkens where it overlaps (render engine 90).
Brushmarks lays the same bands one by one, so they darken in steps where they overlap and read as streaks (render engine 91).
A saved Score's wash keeps its band-by-band tone.
The ground is one of seven supports you can name (paper, washi, ink-wash ground, charcoal ground, canvas, drawing paper, mezzotint): its broad light and dark is drawn once, never tiled, and its fine texture is laid as several `<pattern>` tiles whose sizes never line up.
**No filter is used at all, so all three profiles emit exactly the same ground.**
A mark's extents become pixels through the canvas's short edge, so the same description draws the same shape on any aspect (placement still scales with width and height).
The layer that arranges marks follows the same rule: a `radial` ring's radius, an `at.region`'s extent, a cluster's band, and the cross-axis spread of a `path` all become pixels through the short edge.
A region's centre and a cluster's centre stay proportional, so "upper right" is the upper right of any canvas.
How much of the paper a group uses along its own line (`margin` and `span`) is not a shape and is untouched.
It carries closed-shape outlines and fills, arcs, the material layer, ground resistance, and master
grid quantization of coordinates.
Each member of a group holds a size (±35%) and a turn (±27°) of its own.
The wander's amplitude is a multiple of **that tool's stroke width** (0.35 / 0.6 / 2.0; a line's path
wave takes the larger of that and a share of its wavelength, 0.032 / 0.054 / 0.135) rather than of
the figure's size, the tool's tone takes its offset from the **performed ink** rather than the intended
geometry, and the fray comes from a contact field standing for the paper's tooth rather than a dash table.
**The lengths that contact reads sit on the same six-decimal grid the SVG writes, so the same Score
counts the same number of teeth whatever machine draws it.**
**A fill sits on an underlay that holds the field as a real element, and what sits on top splits at
coverage 0.2 into scan lines and rubbings.**

Per-layer results live in the response's `compiler_outcome` and `pipeline_diagnostics` and in the
history sidecar. In developer mode, `developer_capture_provider_io` records raw provider traffic
for the owner only, never in ordinary history, responses, or logs.

### web (SvelteKit 2 / Svelte 5)

An authenticated single-page application with description, work, batch, demo, and lineage tabs.
**The screen is drawn by the browser** (`export const ssr = false` in `+layout.ts`).
**Until it is built, the curtain in `app.html` is what shows** — the ground colour and the word
`inku`, painted from inline CSS alone, so it waits on no external resource. **It is dismissed by one
CSS rule as well: `app.html` holds no `<script>`.**
Per-feature settings hold reactive state directly at module level in `.svelte.ts`, so drawing on the
server could mix one person's state across requests. The boundary is stated as a setting.
**On a server started with `INKU_SINGLE_USER`, one person is settled on and signed in automatically,
so the sign-in screen never appears and the sign-out control is hidden** (the multi-user machinery stays
in place).

- Description entry and reproducible refinement (touch, placement, reading), plus variation. AI
autonomous refinement and juxtaposition left the Server and the Web on 2026-11-13. A leading number and a bracketed comment stay in the stored work, reach
no layer of the drawing, and are greyed in the editors
- 13 color catalogs (`color_catalogs.py`; every catalog carries all 9 colors) plus "from the
description", canvas ratios, and display mode. The catalog selection is stored per
user on the server
- **The canonical colors for redrawing a stored work are the `render_color_map` the work recorded.**
When a request names a work (`work_id`), the server draws from that row and never reads today's
definition of the catalog. **A renamed catalog and a retired one both draw**, and an older work with
no record falls back to the current definition. The catalog name is shown under its current name,
with a note when it is retired or when the work holds no record of its colors
- Per-user history, stars, To refine marks, share marks, comments, trash, search, lineage groups, and
explicit lineage nodes and edges.
The three marks are independent: filtering on them together shows only the works that carry them all.
A listing shows **images baked from the stored SVGs**, kept in a derived `thumbs.db` beside the
canonical database. Baking happens after saving and never runs the engine, so the picture stays
the one the work was drawn with; works not baked yet are drawn from their SVG.
How many run at once is entered by an administrator, since the machine is not asked for its core
count -- in a container the host's is the wrong answer.
The rasterizing runs in child processes -- the rasterizer holds the GIL, so threads would sit
on one core -- while the writing stays in the parent, and one work that cannot be baked does
not stop the rest.
**When the bake is small, the texture of marks drawn in a row with one tool is folded into a
single run before rasterizing.**
That cuts how many times the filter is applied and raises the area it covers, so **it only pays
while the width is small.**
The door that rasterizes reads the width and decides; it is not a flag the callers pass, because
a flag any caller could forget is one some caller would.
**The stored SVG is never folded** -- the fold happens only at bake time, so neither the identity
of the picture nor the engine version moves
- Per-work sharing.
A recipient and a permission (`read` or `write`) are chosen one work at a time, and a shared work
carries a mark in the list.
Recipients can be picked by name among the members of your own organisation group; the full roster
stays closed.
A lineage may cross owners, so a node you cannot read appears as a card with its content withheld,
and deleted is told apart from private in words
- A share mark aimed at a group. The work itself says "this group may read me".
**It is visible only when the read bit (`for_share`) and the destination (`share_group_id`) are both
there**: the bit alone is a permission with no destination, the destination alone is one nobody
opened.
Raising the bit without naming a group fills in the owner's own organisation group, and only an
administrator may name another.
Dropping it leaves the destination, so raising it again returns to the same recipients.
**What widens is reading only; writing does not move**
- Model, language, and drawing-element comparison; generation-info, prompt, and JSON inspectors; the
colophon
- SVG, PNG, and animation export, plus a shareable one-sheet card (drawing, headnote, and seal
composed into one image, the drawing in its own shape with a band under it; the server bakes it with a bundled font,
so the same characters appear on any machine).
One code path drops every file, and it can write to a folder the user picked (browsers with the File
System Access API; the rest fall back to the browser default)
- A Japanese and English UI.
**English terminology is canonical in two places**: `docs/i18n/glossary.md` holds the term-by-term correspondence (gathered on 2026-08-17 from the web table and two local notes), and `web/src/lib/i18n/GLOSSARY.md` holds the style rules, the forbidden and restricted words, and the pairing with the machine checks. **`npm run lint:i18n` enforces them over the web display strings, and `server/scripts/check_docs.py` enforces them over the English public documents**.

UI dimensions come from the `:root` tokens in `+page.svelte` (`--btn-sm-*`) and colors from
`--action-*` and `--accent*`; literal px values and literal colors are treated as regressions.
**The base, hover, disabled, and `ghost-active` rules of the shared button class (`ghost-btn`) live as
one global rule each in `+page.svelte`.** Under Svelte's scoping, writing the class name does not reach
a rule that lives elsewhere, so **restating the base inside a component is duplication, not sharing.**

A feature's settings stay inside `web/src/lib/features/<name>/`.
Storing them in localStorage, persisting them on the server and putting them on the render request
are collected by **three registries that name no feature at all**
(`persisted-settings.ts`, `user-settings.ts`, `render-payload.ts`),
so adding one setting moves no line of `+page.svelte`.

### server (FastAPI)

- The 149 endpoints live in the twelve files under `server/src/inku_server/api_core/routers/` (`auth`,
`chatgpt`, `description`, `feedback`, `history`, `lineage`, `me`, `plugins`, `public`, `render`, `settings`, `users`) and in
the shared pipeline's `pipeline_api.py` (the fifteen `/api/pipeline/*` routes).
The count is owned by `EXPECTED_ROUTE_COUNT` in `server/tests/test_route_authorization.py`.
Shared definitions live in `api_core/{state,models,deps,common,rendering}.py`.
- `api.py` holds only the `app` assembly, `_lifespan`, middleware, startup calls, and `include_router`
lines.
**Dependencies run one way — `api.py` → routers → shared** — and no router imports `api.py`.
- Authorization is enforced by router-level default dependencies.
Every endpoint except the three on the public allowlist (`/health`, `/api/info`, `/api/auth/login`)
sits behind a guard. **Every entry on that list has to give a reason that was measured** (narrowed
from six in v2.13.26; ledger I-086).
**A per-route `Depends` remains in only two cases: when the body uses the `actor` value, and when the
route imposes a stronger guard than the router default (the seven admin-only routes in `plugins`).**
**Restating the router's own guard as a parameter is a second enforcement point, not defence in depth.**
What a guard asks is membership in a permission group (`admins`, `leaders`, `users`), and one member
may hold several. The test lives in a single predicate; the `role` column that remains on the user row
is a mirror derived from those memberships and is read by no decision. Memberships are assigned through
the existing user APIs. The organisation group is a separate thing, one per member, independent of permission.
- **What a member may do** (the permission group) and **what a member may see** (the visibility scope)
are separate axes, and both run through a single predicate.
The default scope gives `admins` everything, `leaders` their own organisation and `users` their own
works, and a per-work ACL and the group-aimed flag the work carries itself add to it.
**The paths written in raw SQL run through the same predicate** — when full-text search is left out,
it shows up not as "too much is visible" but as "it goes missing when you search".
- The LLM layer reaches Anthropic and OpenAI-compatible local or cloud providers. A local Ollama is a
separately installed and operated provider whose model, connection, and shared Stage 1/2 drawing model choice must be
configured; it is not a guarantee that the whole product works without API keys or authentication
settings. Vision can use the same compatibility path when a separately configured model accepts image
input, but the verified local catalog has no standard Vision model.
Model reference resolution follows three rules — explicit qualification, sole ownership, then the
stage default — and never guesses.

### cli

`inku-cli` uses only the public HTTP API.
It carries drawing, history, plugin, reference-dump, administrative, and benchmark commands, and does
not import server internals.
**Feature tests use the surface that owns the changed behavior.** CLI/API drawing flows use
`inku-cli`, Web or Android UI uses its respective UI, and backend contracts use focused API checks.
Only when a requested CLI workflow requires a missing flag is it implemented in the CLI first and
tested there.
**An unnamed key is not an error — it is filled with a default — so request fields are counted per
sender** (`server/tests/test_cli_sender_census.py`).
**The path that counts raster measurements counts the image it was handed, at the width it was
handed.** The width is decided by the burning step, not the counting step, so that path declares no
width or scale flag.

### android

A separate implementation in Kotlin, Jetpack Compose, and Room that runs the whole pipeline on the
device.
`android/ANDROID_SPEC.ja.md` is canonical for its detail.
**It follows server as the source of truth and server design is never bent to match Android.**
It can lag at any time, so an Android version number must not be read as the server version.
Its interface is bilingual and the language is chosen in the settings screen (default `ja`).
A Kotlin language pack holds the wording; `server/scripts/gen_saijiki_kt.py` generates the saijiki
vocabulary.
Android and the server now use the same shared Rust authoring pipeline and Render Engine.
The Android-specific Kotlin drawing engine, the AndroidSVG display path, and Kotlin's old
Stage 1 / 1.5 / 2 and Score coerce are retired, with no runtime fallback. The Android host owns the
UI, provider transport, Room, and history, and asks the shared core for the `dh1` and `rh3` computations.

### Verification surfaces

- **`server/tests`** — pytest, including route-authorization coverage (walking the live routes
through `fastapi.routing.iter_route_contexts`; **reading `app.routes` directly yields nothing from
fastapi 0.141 onward**), API-surface identity (compared against
`tests/data/api-surface-baseline.json`), and route-body location (counting
`route.endpoint.__module__`).
- **Frozen reference corpora** — proof prints per version under `server/reference/`.
The latest frozen records are `render-engine-66` (620 cases) and `ddl-engine-45` (3 cases, shared
Rust pipeline). A new version directory is created only at an explicit full-update checkpoint, not
with every version bump.
- **Android reference material** — `android/app/src/test/resources/server_reference/` retains only
the history compatibility fixture (`lineage_wiring.json`). The drawing oracle is the shared Rust core
and the frozen corpora under `server/reference/`; Android does not copy a versioned SVG corpus. Device
acceptance stages a bounded selection from the canonical manifest and compares packaged-JNI SVG
bytes and raw pixels directly.
- **`cli/tests`** — pytest.
- **`npm run check`**, **`lint:i18n`**, **`lint:models`**, **`lint:recommendations`** — web types,
terminology, and model resolution.
- **`npm run test:unit`** — unit tests over web's pure functions (Node's `node:test`; no new
dependency).
- **`scripts/check_docs.py`** — internal references in public documents, the heading shape of each Japanese/English pair, and the **forbidden words on the English side** (the four words of `GLOSSARY.md` §5-1; a backticked span is an identifier and is skipped).

The **deterministic layers** are `core/crates/inku-ddl/`, `core/crates/inku-pipeline/`,
`core/crates/inku-score/`, `core/crates/inku-render/`, `core/crates/inku-svg-raster/`, the native
request boundary, `persistence/legacy_score_backfill.py`, `render_engines/default/`, `renderer.py`, `schema.py`,
`saijiki.py`, and `language_support/{ja,en}.py`. An output-affecting change is checked by a direct
test that observes the changed behavior, and frozen corpora are created at explicit checkpoints;
a host-only change proven not to alter the native request or output uses proportionate direct checks.
Within rendering, the Rust core owns planning, geometry, marks, surfaces, layers, SVG emission,
deterministic seed derivation, and performance metadata. The raster crate owns only SVG-to-explicit-
pixel presentation. Python and Android own host adapters, resolved inputs, persistence/identity, and
UI-specific conversion; Python additionally owns the registry, the SVG-only compatibility facade,
and fresh host entropy.

**CI has three workflows.**
`reference-corpus` re-bakes the frozen corpora and requires byte-identical output, but runs only on
manual dispatch. On ordinary pushes and pull requests, `checks` runs
**server (ruff and pytest), cli (ruff and pytest), web (`npm run check`, `test:unit`, `lint:i18n`),
and the published documents (`check_docs.py`).** `android-native` is path-scoped to shared Rust,
raster, JNI, and Android-host changes; it checks Rust 1.99, NDK 29, the `arm64-v8a` native library,
and focused host-JVM boundary tests.

**⚠ Some surfaces are still outside it.**
**(1) real-provider acceptance** — passing pytest does not prove drawing or Vision works through a person's connection and allowance;
**(2) local-only material** — nine tests that use `cli/bench/leaf`, and one that wants `cairosvg`;
**(3) device instrumentation** — canonical SVG-byte and raw-pixel comparisons use the packaged JNI
on an accepted Pixel 9 and are not replaced by host CI;
**(4) the full Android JVM suite** — CI runs the focused tests for the shared native boundary while
the complete suite remains a local gate;
**(5) internal operational scripts**, which are maintained outside the product repository and are not CI inputs.
**The population is not the same as a full local run.**

For future real-provider tests and comparisons, follow the model table in the [AI CLI testing procedure](manual/en/cli-reference-for-ai.md), select the model explicitly, and stop on connection failure. Exclude NVIDIA NIM from candidates, defaults, fallbacks, and Vision evaluation. Keep the product's NIM connection features and regression tests that check its wire format with mocks.

### On open issues

**Unresolved issues and undecided questions are not recorded here.**
Anything written here freezes at the moment it is written, so a stale claim survives its own fix.
A separate developer-facing register holds them, with state.

## Where to Look for a Change

| Change area | Primary references |
|---|---|
| Language philosophy, vocabulary, variation, relations | `SPEC.ja.md` §§1–14 or the corresponding `SPEC.md` sections |
| Web UI, refinement, comparison | `SPEC.ja.md` §§7–8 and `web/src/` |
| Score, interpretation, composition, rendering | `SPEC.ja.md` §§5 and 12–14; `server/src/inku_server/` |
| History, lineage, Okugaki | refinement accounting and Okugaki sections; related API and DB code |
| Operations and verification | local `AGENTS.md`, `compose.yaml`, and component READMEs |
| Historical rationale | search `CHANGELOG.ja.md` or `CHANGELOG.md` by term, version, or Build number |

## Documentation Update Rules

- Update `SPEC.ja.md` first for a specification change, then carry **the same content, section for section**, into `SPEC.md`. Neither language may hold a section the other lacks (the author's ruling of 2026-08-02; **Japanese remains canonical**). `server/scripts/check_docs.py` is the only gate on this and must be run before merging. The same gate also reads the forbidden words on the English side (a backticked identifier is not checked).
- Update both project-context files only when current architecture, an important contract, or runtime integration actually changes. Completing, stopping at, or moving to the next Step does not itself require an update.
- Update `CHANGELOG.ja.md` first for release/Build history, then reflect publicly relevant content in `CHANGELOG.md`.
- Keep current contracts in the specification and chronological implementation detail in the changelog.
- For Web behavior or UI changes, increment `web/BUILD_NUMBER`.
When the application generation changes, also update the Web `APP_VERSION`.
- **Do not stack per-version paragraphs in "Current Product State".**
The changelog holds what each version did, so this document keeps present-tense statements and
rewrites the parts that changed.
Appending a paragraph at every release turns this file into a second changelog and it stops working
as an entry point.
- **Do not record unresolved issues or undecided questions here.**
A statement here freezes when written, so it survives its own fix.
Track issues where they can carry state.

# Current implementation status

**What the reference implementation actually carries today.** Split out of `SPEC.md` §15 on
2026-07-28: an inventory of what is built is not a specification of what the language is, and
it was the single largest section standing between a reader and the concepts.

**Both languages.** By the author's ruling of 2026-08-02 this file corresponds to
[`implementation-status.ja.md`](implementation-status.ja.md) section for section. Japanese is the
canonical source; this replaces the 2026-07-28 ruling under which the inventory was English only.

The reference implementation currently includes:

- FastAPI backend (SQLite migration registry v10)
- SvelteKit frontend (fullscreen Library, CodeMirror 6 DDL editor, experimental 3D viewer)
- native Android app (Kotlin + Jetpack Compose, Room schema v18)
- native Apple apps (macOS / iPadOS / iOS, SwiftUI, GRDB schema v13)
- authenticated users, single-user mode, permission groups (`admins`, `leaders`, `users`), admin/leader account management, and signed-in profile editing
- DB file size display and WAL-safe SQLite backup settings
- DB-backed history with stars, notes, work titles (`title`), trash, share ACLs, explicit-parent lineage, colophons, and Work packs (`.inkupack`)
- two description authoring routes (default "In words" and structured "With a plan"), Sketch from life, two-step automatic color catalog selection, composition reading / laws / colors stages, works written from an image (Vision input), and direct DDL editing with known-hole completion (autonomous refinement and juxtaposition were removed from all apps on 2026-11-13)
- batch rendering and demo rendering
- model/provider selection (OpenAI API Platform, Sign in with ChatGPT, Claude API, Gemini API, NVIDIA NIM, Ollama, Ollama Cloud, LM Studio, MLX, and on-device LiteRT-LM)
- color catalog selection (13 catalogs) and dark mode
- shared-core canvas aspect registry (`inku.canvas-format-registry.v1`, consolidated from the former `canvas-aspect` plugin) and v2 plugin packages (`inku.plugin-package.v2`, bundled `Nature.leaves` 2.1.0, installable and managed in Web and macOS)
- four SVG export profiles (`display`, `editable`, `compat`, `live`), template-based PNG export, and card, animation, and Work pack export
- CLI client foundation, benchmark summaries and contact sheets, `--input-mode ddl` (`/api/compose`), `paint --image`, `plugin list / validate / preview`, render-hash history export, and version/build reporting
- two progress mascots (`Incu` / `Yuragi`) chosen in settings and shared by single drawing, DDL replay, batch, and demo
- shared Rust core (11 crates: `inku-app-logic`, `inku-pipeline`, `inku-ddl`, `inku-score`, `inku-render`, `inku-svg-raster`, `inku-display`, and host bindings) owning typed DDL compilation (Saijiki v4), generic Macro expansion, compact Scores (0.10–0.24), Render Engine 104, and Skia screen display (including `inku-display-gpu` for zoomed windows on Apple silicon macOS)

The Android app is a Kotlin + Jetpack Compose native package with Room/SQLite (schema v18) as its local data layer. It is a single-user application package rather than a multi-user server client. The shared Rust core is the source of truth for DDL interpretation, Score resolution, SVG rendering, render hashes, shipping defaults, and saved-work rules; Server, Web, Android, and Apple all call the same core.

Android local LLM support uses LiteRT-LM with Gemma 4 E2B as the on-device model (Gemma 4 E4B ran short of memory on Pixel 9 and was withdrawn on 2026-09-26). On-device Gemma models support **"With a plan" only** and skip composition reading. Model license acceptance, download state, re-download, checksum validation, and file paths live in Room. The LiteRT-LM GPU backend is required; CPU fallback is not part of Android behavior.

Android simplifies model selection to one drawing model while keeping server-compatible `stage1_model` and `stage2_model` fields in settings, JSON, and history records. It offers mobile drawing controls (pinch zoom, pan, left/right swipe, double-tap presentation mode), a three-column thumbnail and list history view (trash, restore, permanent delete, bulk selection), launching the image tab from the standard camera, the experimental 3D viewer, work backups, and bundled `Nature.leaves` (including temporary plugin resolution when loading DDL files). SVG export covers all four profiles (display, editable, compat, live), and PNG export uses `1080px` and `2160px` defaults (Android caps height at 2160px with no `4320px`) through the platform share sheet. As a single-user device app it does not include Server user management, DB administration, permanent plugin administration, or server logs.

Android versioning is independent of the web build number: `android/VERSION` is the canonical source for `versionName` and `android/BUILD_NUMBER` for `versionCode` (starting historically at `1.48.0-android.1` and `148001` in the v1.48 generation; current values follow `android/VERSION`). See [ANDROID_SPEC](../../android/ANDROID_SPEC.md) for details.

The Apple apps (macOS, iPadOS, and iOS) are native SwiftUI apps built from four Swift packages (`InkuCore`, `InkuHost`, `InkuPersistence`, `InkuExport`) with GRDB/SQLite (schema v13) as the local data layer. As single-user device apps, they call the shared Rust core through UniFFI (XCFramework) and never call the Server API. The distributed macOS app is a Developer ID–signed, notarized Universal (arm64 / x86_64) `.dmg`. API keys and ChatGPT OAuth tokens are stored in Keychain, supporting OpenAI, Sign in with ChatGPT, Claude, Gemini, Ollama, LM Studio, and MLX. Screen display uses shared `inku-display` (Skia), with macOS on Apple silicon launching separate-process `inku-display-gpu` (Skia Graphite / Metal) for zoomed windows. They support all four SVG export profiles (including `live`), PNG, card, animation, and Work pack export, SQLite Backup API backups, the experimental 3D viewer, and macOS v2 plugin package management. Versioning is independent of Server/Web via `apple/VERSION` (`1.1.6`) and `apple/BUILD_NUMBER` (`22`). See [SWIFT_SPEC](../../apple/SWIFT_SPEC.md) for details.

History records carry `render_hash` (`rh3:<sha256>` — derived only from saved Score, seed, `wild`, engine, and color catalog, never SVG text) and the four-character uppercase `render_hash_short`; saved `rh2:` values and legacy 64-character hashes remain display-compatible. Web's fullscreen **Library** (which replaced the earlier 80%-viewport History Manager modal) provides work browsing, grouping by description, filtering, search, stars, trash, and bulk actions. The `#` identifier button copies the work ID (UUID), while `render_hash` is viewed and copied from the provenance drawer and JSON tab. The CLI resolves hash suffixes to export selected history items.

The JSON tab, paint/compose responses, history records, and saved artifact JSON include resolved `stage1_model` / `stage2_model`, render engine metadata (`render_engine_id`, `render_engine_version`), canvas aspect, color catalog, and `render_color_profile: { id: "srgb", name: "sRGB IEC61966-2.1", standard: "IEC 61966-2-1:1999" }` (color management is intentionally limited to sRGB).

In the Server settings dialog, the admin-only Model Settings tab manages adding/removing connection services, fetching provider model lists, and selecting published models. Connection kinds support `openai_compatible`, `anthropic`, `gemini`, and `mlx` (including local MLX on Apple devices), plus Sign in with ChatGPT (defined in shared-core `sign-in-services.json`). **Raw API keys stay server-side only**, encrypted in DB as `enc:v1:` (the browser only learns whether a key is set). Model references resolve deterministically in three steps — explicit provider prefix, unique catalog match, or stage default provider — never by guesswork (Intel OVMS, withdrawn on 2026-07-30, stays readable only for historical work labels). On screen, models are shown as `<provider> / <model>`, and per-user drawing and Vision model selections live in `user_accounts.model_settings`.

Web status-bar PNG export templates default to Y-axis heights of `1080px`, `2160px`, and `4320px` (labeled `Y軸` / `Y軸の高さ` in Japanese UI), while preserving user-customized templates.

## Historical snapshots (v1.51–v1.71, 2026-07)

The sections below are historical snapshots recorded at the time of v1.51–v1.71 (2026-07). For the current specification and later changes, see [SPEC.md](../../SPEC.md) and [CHANGELOG.md](../../CHANGELOG.md).

### v1.51 (2026-07-02)

Version 1.51 adds the relation system, called `aida` in Japanese, and assigns
variation to both micro and macro scales.  JSON Score instructions may now carry
`at.region` for renderer-resolved placement and `relation` for observable
relationships to previous instructions: `along`, `not_touching`, `cutting`, and
`between`.  Renderer performances record `render_seed` so macro placement can
vary between performances while remaining reproducible when a seed is provided.

Stage 1.5 is redirected away from fixed finished recipes and toward
composition-family selection plus relation attachment.  Invalid relations are
dropped rather than repaired, and the coerce layer is forbidden from adding
relations.

For detailed implementation history, see [CHANGELOG.md](../../CHANGELOG.md) and [docs/history/changelog-v0.1-v1.71.md](../history/changelog-v0.1-v1.71.md).

### v1.52 (2026-07-04)

Version 1.52 materializes post-selection through two explicit regeneration
paths. `render_seed` supports another performance without an LLM call.
`composition_seed` supports another composition by mixing an explicit counter into the
Stage 1.5 selection seed while preserving the default rule that the same input
produces the same expansion. The vary path changes composition-family, focus,
and technique selection; it does not intentionally change Stage 1
interpretation.

Version 1.52 also forbids repair parts from becoming a system fingerprint. CLI
diversity analysis now reports marker-based repair-part counts and sample
rates. Coerce repair parts use input-derived placement and shape variation
instead of fixed coordinates, and adjacent focal reactions fire only for
isolated visual events.

Build 442 verification confirmed that the `composition_seed` path is implemented
through the API, CLI, and web UI. A 5-prompt x 5-vary run succeeded 25/25 with
no fallback, and JP/EN 30-sample repair-part measurement reduced
`adjacent_reaction` from 56/60 to 14/60.

Build 442 did not satisfy the benchmark acceptance gate. `angular_pulse`
remained at 14/60, `vanishing_trace` rose from 21/60 to 26/60, and average
`visual_event` fell from the Build 441 baseline of 93.0 to 77.8.

Build 443 tightened `vanishing_trace` so it requires both a disappearance
context and a trace subject such as footprints, breath, outlines, figures, or
circles. It also changed the generic `visual_event` fallback from a small
angular pulse to an input-derived compact mark. The JP/EN 30+30 benchmark then
reported `adjacent_reaction` at 11/60, `angular_pulse` at 0/60, and
`vanishing_trace` at 2/60, satisfying the repair-fingerprint gate. Average
`visual_event` remained 77.93 and `negative_space_pressure` remained 88.97, so
the Build 441 quality-regression guard is still not satisfied. Version 1.52
should therefore be read as complete for feature delivery and repair-fingerprint
suppression, with low-quality sample investigation still remaining.

Build 444 targeted the remaining low-quality samples without adding a new
global floor. The generic compact visual event now carries a color cycle and an
input-derived opposing center; a `brief_arrival_departure` event type covers
temporary arrival-and-leaving moments; and the existing doubled-river-road and
tilted-room-drop recipes now carry color cycling and opposing placement. The
targeted benchmark recovered EN #06 to `visual_event` 98 /
`negative_space_pressure` 100, EN #27 to 70 / 76 on a single rerun, and JP #28
to 76 / 86.

The Build 444 JP/EN 30+30 full benchmark
(`cli/out/jp-en-30-equivalent-444/{jp,en}/`) completed 60/60 with no fallback.
Repair parts remained within the v1.52 fingerprint gate:
`adjacent_reaction` 10/60 (16.7%), `angular_pulse` 0/60, and
`vanishing_trace` 2/60 (3.3%). The quality averages were `visual_event` 79.90,
`negative_space_pressure` 89.97, `motion_energy` 94.57, and
`constraint_adherence` 93.33. Compared with the Build 441 guard baseline
(`visual_event` 93.0, `negative_space_pressure` 96.23, `motion_energy` 97.7,
`constraint_adherence` 86.0), `visual_event` and
`negative_space_pressure` still miss the within-5 regression guard. The current
v1.52 status is therefore: Phase A-D implementation, measurement, vary, and
repair-fingerprint acceptance are complete, but the quality-regression guard is
not yet accepted. Further work should inspect low-scoring rows such as EN #21
(`visual_event` 40 / `negative_space_pressure` 26), JP #23
(`negative_space_pressure` 42), and JP #02/#03 (`visual_event` 48), and improve
existing recipe placement, color cycling, and opposing relationships rather
than adding marker vocabulary or a new governor.

Build 445 generalized the Build 444 low-score fixes into DDL coverage handling
for small dots, circles, and ellipses. English DDL sentence splitting is now
more precise, `circle` and `ellipse` are no longer collapsed into one fallback
shape, and `radius` / `半径` plus small-mark coverage such as `small dot` is kept
as a compact, low-density foreground mark with outward fade and preserved
negative space. This is a shape, size, and spacing correction in the existing
coerce fallback path, not a new marker vocabulary or global governor.

The Build 445 JP/EN 30+30 full benchmark
(`cli/out/jp-en-30-equivalent-445/{jp,en}/`) completed 60/60. JP #27 and JP #28
still hit stage2 timeouts on the final server-timeout retry and used saved
fallback results, so fallback was 2/60. Repair parts remained accepted:
`adjacent_reaction` 8/60 (13.3%), `angular_pulse` 0/60, and
`vanishing_trace` 2/60 (3.3%). Quality averages were `visual_event` 80.43,
`negative_space_pressure` 91.47, `motion_energy` 93.73,
`constraint_adherence` 94.17, `color_resonance` 96.83, and
`figurative_risk` 1.33. Against the Build 441 guard baseline,
`negative_space_pressure`, `motion_energy`, and `constraint_adherence` are back
within the allowed -5 window, but `visual_event` is still below the required
threshold (`80.43` versus `93.0`). The remaining v1.52 work is now concentrated
on restoring semantic eventfulness for low rows such as JP #02 (`visual_event`
40) and JP #21 / EN #04 / EN #20 / EN #21 (`visual_event` 48).

Build 446 / 446-2 addresses those sticky low-event rows by strengthening only
existing instructions and arrangement metadata. Compact dot, circle, and ellipse
coverage can now be treated as a compact focal visual event in an event context.
Existing focal events receive an opposing arrangement center, color cycle,
preserved negative space, low density, and outward fade so that they read as
compositional counterweights. For inherited-memory scenes, an existing support
instruction can carry an inherited-memory trace instead of adding a new repair
part. This is not a new drawing primitive or global floor; it is a placement,
color-cycle, and semantic-hint correction on existing elements.

The Build 446-2 JP/EN 30+30 full benchmark
(`cli/out/jp-en-30-equivalent-446-2/{jp,en}/`) completed 60/60. JP #09 still
used a fallback result after the final stage2-timeout retry, so fallback was
1/60. Quality averages were `visual_event` 92.85,
`negative_space_pressure` 94.30, `motion_energy` 96.95,
`constraint_adherence` 95.50, and `color_resonance` 99.75, satisfying the
Build 441 -5 regression guard. Repair fingerprints also remain accepted:
`adjacent_reaction` 13/60 (21.7%), `angular_pulse` 0/60, and
`vanishing_trace` 1/60 (1.7%). The inherited-memory arc that fable5 identified
as a possible successor fingerprint is now measured as `inherited_memory_arc`;
it appeared in 4/60 samples (6.7%).

The remaining risk is relation drop rate. Build 446-2 measured JP 15/53
(28.3%), EN 22/51 (43.1%), and 37/104 combined (35.6%), above the 20% reference
used by fable5. v1.52 keeps relation validation drop-only: coerce must not
repair or complete relations. If this rate is treated as blocking, mitigation
should be limited to Stage 2 prompt guidance that emits relations only when they
are safe in output order and omits them when uncertain.

Build 447 treated relation drop rate as blocking and strengthened the Stage 2
prompt. Ordinary placement language such as along a diagonal band, along an
undulating trace, riverbank, and roadside must not become relation; `between`
requires two immediately previous outline instructions; and uncertain cases
must omit relation. The Build 447 JP/EN 30+30 benchmark still measured JP 13/55,
EN 4/29, and 17/84 combined dropped relations, or 20.2%, just over the 20%
reference used by fable5.

Build 448 adds a Stage 2 output gate that keeps relation only when the
normalized DDL literally contains one of the fixed previous-object phrases:
`前の線に沿って` / `along the previous line`, `前の形に触れない` / `not
touching the previous shape`, `前の線を切る` / `cutting the previous line`, or
`前の二つの間に` / `between the previous two`. Natural-language-derived ideas
such as around, same beat, ahead/behind, not touched, near, and far are expressed
with position, path, rotation, and spacing instead. Coerce remains drop-only for
relations and still does not repair or complete them.

The Build 448 JP/EN 30+30 full benchmark
(`cli/out/jp-en-30-equivalent-448/{jp,en}/`) completed 60/60. JP #01 still used
a fallback result after the final stage2-timeout retry, so fallback was 1/60.
Combined quality averages were `visual_event` 92.40,
`negative_space_pressure` 95.87, `motion_energy` 97.77,
`constraint_adherence` 92.00, and `color_resonance` 99.27, satisfying the Build
441 -5 regression guard. Repair fingerprints also remain accepted:
`adjacent_reaction` 14/60 (23.3%), `angular_pulse` 0/60, `vanishing_trace` 2/60
(3.3%), and `inherited_memory_arc` 4/60 (6.7%). Relation drop improved to JP
1/6 (16.7%), EN 0/2, and 1/8 combined (12.5%), below the blocking 20% reference.
The relation sample rate is intentionally low on the natural-language fable set
because relation is again reserved for fixed previous-object phrases. Version
1.52 is therefore accepted for vary, repair-fingerprint suppression, the quality
guard, and the relation-drop blocking item.


### v1.60 (2026-07-07)

Version 1.60 moves the project from quality-loop closure to a one-person playable 1.0 candidate: another person should be able to set up inku from the README, write a visual tanka, consult Saijiki, read interpretation feedback, choose with vary, save, and replay a result.

- `render_hash` is redefined as an `rh2:<sha256>` work-edition identifier computed from the saved JSON Score, `render_seed`, `composition_seed` (the rh2 payload keeps the frozen key name `vary_seed`), `render_build_number`, `render_color_catalog_id`, and render-engine metadata. SVG text, input text, normalized DDL, and raw LLM responses are excluded. Existing 64-character hashes remain legacy display-compatible values.
- History now stores `composition_seed`, and the history manager can replay a saved Score with its saved seed.
- The input panel shows approximate post-processing interpretation feedback using ink-density shading. This does not change the Stage 1 schema or prompt.
- The canvas displays the input text as a caption by default, treating the relation between words and image as part of the work.
- The English and Japanese READMEs now include Quick Start setup, provider/API-key guidance, two-stage regeneration, the six-color Saijiki constraint, and history replay.
- Final gallery selection is deferred to v1.70 or later. Version 1.60 is complete once the candidates are recorded; selecting works for publication belongs to the next evaluation and release cycle.
- Phase E sparse-output handling adopts the E-2 policy: use the existing `visual_event` / `negative_space_pressure` metrics and visual review only, without adding a dedicated metric or marker. Sparse outputs are not a blocking implementation target for v1.60.

### v1.70 (2026-07-08)

Version 1.70 implements the aesthetic-selection phase: it keeps judge metrics out of the acceptance gate and instead makes form, post-selection, and comparison visible in the product.

- The language/spec alignment pass clarifies that writer-facing words such as random scattering remain valid input, while unordered randomness is forbidden only as an internal Score representation. The core color vocabulary remains six abstract writer-facing colors; color catalogs are server-owned resolution metadata, not vocabulary expansion.
- The writing surface now carries only a quiet, non-blocking length hint: roughly 31 Japanese characters or roughly 12 English words.
- Saijiki relation entries keep poetic headings while examples show the reachable fixed previous-object phrases. Stage 1 only normalizes explicitly written element relationships into relation phrases; place or scene words such as riverbank-style "along" are not relation predicates.
- Post-selection is now concrete: a variation grid can produce four default candidates, optionally include a fresh interpretation candidate, allow multiple selections, and save selected works to history. Starred history items may carry a short optional note explaining the choice.
- Explicit interpretation variation records `interpretation_seed` and displays a normalized-DDL diff. Reproduction is anchored in the saved DDL/Score rather than in replaying the LLM nondeterministic text output.
- The `Nature` reference vocabulary plugin adds `Nature.wind`, `Nature.undulation`, and `Nature.stillness` as deterministic Stage 1.5 macros. The explicit `Nature.` namespace is required; plain natural-language words do not trigger the plugin. The implementation uses existing DDL/Score variation and arrangement only, so no new primitive, Score field, or coerce rule is added.
- Saijiki shows Nature plugin terms in a separate plugin category with distinct, subdued styling.
- The comparison area shows previous/current renders side by side, a subdued prompt diff, and an LLM Model Inspection view for two Stage 1 models. It is a viewing tool, not a judge surface, and displays no judge values.
- Localized tooltips were added to the main action controls, including the four-candidate grid, interpretation variation, save selected, model comparison, and DDL auto-repair controls. Tooltip text follows the main UI language switch.
- The left app rail no longer expands on mouse hover. Its width is controlled by an explicit top-left expand/collapse toggle, so the working area can remain stable while editing.
- Build 458 was verified for D-1 / D-2.

### v1.71 (2026-07-08)

- Added `instruction.surface` and `canvas.ground` to JSON Score for object-surface and canvas-ground texture.
- Added renderer support for display, editable, and compat texture profiles, including texture metadata and deterministic seed handling.
- Updated Stage 1 and Stage 2 prompts so texture words become score attributes instead of hidden helper shapes.
- Preserved backward compatibility: existing scores without surface or ground render as before.
- Expanded Svelte tooltip coverage across AppRail icons, Input panel tabs/buttons, and Canvas panel controls (zoom, vary, downloads, navigation) to improve usability.

---

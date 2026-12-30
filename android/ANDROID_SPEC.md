# inku Android Implementation Notes

## 2026-12-24 The phone screens

This section describes Android's current screens. What the dated sections below still say about the studio, the bottom navigation, library search, lineage, the full-screen viewer, the instruction editor and the settings pages is a record of its time; this section takes precedence. Their rules on saving, drawing and model connections still hold. See [Using the Android app](../manual/en/android-app.md) for the steps.

- **Shell** (`PhoneRoot`, `PhoneNavigation`): the library is always there, and the pages (`PhoneRoute`: a work, the drawing as it happens, instructions, refinement, the saijiki, Settings and the exhibit) are stacked over it. Only the last page is composed. The windows for the description, the examples, Ready to draw and the review (`PhoneSheet`), and what covers the work page (`PhoneCover`: ▶ and the picture alone), are kept apart from the pages. The phone's back closes one thing at a time: the window, the cover, a page inside Settings, then the page. At the library it leaves the app. The examples window alone goes back to the **Create** window when it closes. When a window leads to Settings while Settings is already the page on view, the page inside it changes and no second one is stacked.
- **Moving between pages**: pages never call each other; every move goes through `PhoneNavigation`. A work and the drawing page stand directly over the library wherever they were opened from. The pages are kept in memory only, so a new start begins at the library. Restoring the database restarts the app.
- **Owners** (`PhoneSession`): `InkuViewModel` holds one, which gives moving, drawing, review, refinement runs and the library's reads and writes an owner each. The phone screens do not write the old studio's state.
- **Drawing runs**: one at a time over the whole app. Whoever starts takes the place with `begin()` and returns it with `end()` however the run ended. `PhoneDrawing` calls `InkuRepository` directly, so neither the selected work nor the old studio's state can stop it. What the page tells is read from `InkuRepository.drawingMaterial`, which carries the run's id. The conditions come only from the Description values of the drawing defaults, or the Image values for the camera; an on-device model draws by stages. Stop cancels the waiting work and then ends the run in the database too. If the work was already saved when Stop was pressed, that work opens.
- **Review** (`PhoneReview`): four stages: approving or declining a proposed completion, continuing a run that stopped partway, phrases that could not be filled, and instructions that cannot be drawn. Closing the window leaves the run in the band. `finishReview` is the only way out: it ends the run in the database before the band goes away. A review left from an earlier start appears only in the band and moves no screen.
- **Library**: two columns, with the first two lines of the description under each picture (**From a photo** for a photo, the first instruction for a work without a description). The star shows only starred works. On a long press, star and share act on the work shown, and **Move to trash** on the whole series. Saved values for search, order and grouping are neither used nor changed.
- **Series**: the key is `COALESCE(lineage_nodes.root_node_id, lineage_nodes.id, history_items.id)` (`SERIES_KEY`). The library stacks a series under its newest work, shows the count when it has two or more, and orders series by their newest work, newest first. While the star is on, the newest starred work stands for its series and the count still covers the whole series.
- **Thumbnails**: drawn on white without added margins, 512 px on the long side. The file is named by the SHA-256 of the saved SVG (`svg-<hash>-fit512.webp`). The render hash leaves the color map out and is the same for works that differ only in their color arrangement, so it does not name them. Old thumbnails are remade one after another after a start and shown until then.
- **Create**: opens Ready to draw when the connection, key, sign-in or model is missing, and the review window when a review waits; it is unavailable while drawing. Photos come only from the phone's camera app and stay in memory until the work is saved. The app asks once before the first photo goes to an external model. The typed description clears only when a work of that same text is saved.
- **Examples** (`PhoneExamples`, `PhoneExamplesSheet`, `PhoneExamplesPage`): the original texts, the limits on their number and length, and the normalization come from the core (`settings_defaults`, `normalize_example_descriptions`); the host holds no copy. Only the languages that were changed are saved, under the key `example_descriptions` of `app_settings`; a language left alone follows the original texts. A saved value that cannot be read counts as nothing saved.
  - **Window**: opened by **Examples** in Create, unavailable while drawing, with the language of the screen first. Choosing a text puts it in the description and goes back to Create; drawing does not start. The app asks before discarding only when the author’s own words are there. An example put in does not count as unsaved writing until it is changed, also when it comes back from a failure, a stop or a review.
  - **Settings page**: `PhoneSession` holds the texts being edited, so they stay after leaving the page. The window’s list does not change until they are saved, and they are lost when the app ends. Saving puts only the changed languages over what is saved. Nothing can be edited during a save, and a failed save keeps the edited texts.
- **The drawing as it happens** (`PhoneDrawingPage`, `PhoneStory`): Words (or Photo) → Phrases → Instructions → Picture. Phrases appears only when phrases were read. The name and a bar of all its colors appear only when a model chose the color catalog (`select_description_catalog`, `select_image_catalog`). After the save, the build-up plays up to eight frames of grouped lines within six seconds. The whole picture appears at once when the frames are not ready within 1.5 seconds of the save, when there are fewer than three, or when **Show drawing motion** is off.
- **Band and notification**: below the library, work, refinement and settings pages the band shows the progress of a drawing or refinement, a finished drawing, a waiting review and why a run failed. Outside the app a notification announces a finished drawing when permitted, and opens the work. Permission is asked for once, after the first work drawn on these screens.
- **Work**: the picture and the whole description on black. A sideways swipe moves between series in the order they were opened in, a downward swipe closes, a pinch zooms, a long press holds a thing, and a tap leaves the picture alone. Only the work and exhibit pages turn with the phone's auto-rotate (`PhoneAllowsLandscape`), and sideways they show the picture alone. Refinement and the exhibit cannot be opened while drawing; star and share can be used.
- **Moving things** (`PhoneGrab`, `PhoneGrabLayers`, `PhoneGrabBand`; the host's part is `WorkGrab.kt`): a long press on the work page's picture holds the thing under the finger. The core does the calculation. `grab_map` of `chunk_moves` answers which thing it is, what moves with it and how far it can go (a finger reaches 14 dp), `shift` makes the moved instructions and Score, and `render_saved_layers` draws three pictures: the held thing, what is under it and what is over it.
  - **Gesture**: the long press is read in the same loop as swipes, zoom and taps. The phone vibrates once when a thing is held, and the thing glows along its own shape; until the three pictures are ready only a frame moves. It stops at the limit the core gave. Letting go draws the three again from the Score `shift` answered, so what the paper's edge cut off also takes its new shape. The iPhone does not vibrate.
  - **Band**: letting go shows **Cancel** and **Keep this** under the picture, and **With overlaps** / **Only this** only when something moves with the thing. Switching keeps the same amount of movement for the thing held last. Holding another thing adds its move; holding the same thing again in a row stays one move. While the band shows, ways to other pages, swipes and taps wait.
  - **Draft** (`GrabDraft`): kept in memory only. Cancel, the back button at the top and the phone's back drop it and return to the saved picture without asking. None of them acts during a save. Turning sideways keeps it, with the band alone under the picture.
  - **Saving** (`saveManagedMoveHistory`): every move goes into one new work of the same series, and nothing is sent to a provider. The edge's kind is `layout_change` and its metadata is `moves`, one entry for each move. The colors, the paper, the render and composition seeds and the recorded models come from the parent; the composition record (`description_ddl`) is left out. The authority is `user_authored_ddl` / `ddl_authoritative`; a work drawn from a photo, or one that already stands on its instructions, keeps its parent's origin and authority. In every case the description is held fixed, so only colors and touch can be refined. Inside the save's transaction the same moves are made again from the parent, and nothing is saved if the instructions, Score or metadata differ.
  - **Refusals**: when nothing can be held, the reason shows over the bottom of the picture for 2.5 seconds: nothing to move there, a fitted work (`fitted`), or anything else, such as a work without saved conditions. While drawing, on a work in the trash, sideways, or with the picture alone, nothing is held and no reason shows. Where a thing cannot be put (`undrawable`, `no_numeric_place`) it goes back and the band says **It can’t go there.**; at the same place (`unchanged`) it says **It is already there.** A failed save keeps the draft.
  - **TalkBack**: the picture's action **Move a thing** opens a list of the things and then the nine places. The same band follows. Refusals are read aloud.
- **▶ and the exhibit**: ▶ replays the scenes from the saved records alone and sends nothing; scenes without a record are left out. The exhibit hides the system bars, keeps the screen on and plays the saved work's Onpu. The music stops on leaving the page, when the app goes to the background and when a drawing starts. "2026-12-12 Onpu S8 and publication" says how the Onpu is made and played.
- **Instructions and the saijiki**: both fill the screen and are for reading only. The core's `saved_work.instruction_sections` answers which words of a description became which section; the underlines on the work page and the phrases of the drawing use it. The host does not search for words itself. Ranges arrive as UTF-16 positions. The saijiki lists the words of enabled plugins too.
- **Refinement** (`PhoneSeriesPage`, `PhoneSeriesRun`): the series' works outside the trash, two a row, oldest first from the original. A long press branches from a work. Options are drawn one at a time and each is saved as soon as it is drawn. The run goes on after leaving the screen, one failure does not stop the rest, and works already saved stay after a stop.
  - **Colors**: the host only gathers the options; the core's `saved_variants.color_choice` chooses. The options are the color catalogs the series has not used and the first eight color arrangements the parent's children have not used. The colors of the series' works are passed as what to differ from.
  - **Touch**: the core's `saved_variants.uniform_tool_choice` is told the tools the parent's children have used and answers with options that draw the whole work with one other tool. Colors and touch each draw three at a time without an LLM. What was used is gathered from the saved lineage edges, so the choice goes on from there after a restart. The shared fixture `fixtures/phone-series-choices.json` keeps the gathering the same as on Apple.
  - **Composition, words and model**: only for works that have a description and do not hold it fixed. Composition changes one of form, main law or thesis. A form or law draws one or four, a thesis you write draws one, and theses the AI proposes draw four; proposals are offered only for works with a record of being drawn in words. An on-device model cannot change the composition. Words draws one, and model takes up to four.
  - **Stroke limit**: every refinement draws with what the original work records (`drawnWild`), and within the limit when it records nothing. There is no switch, and the value under Drawing defaults is not used.
- **Redrawing from a Score**: the saved Score goes to the shared core and to the new work's row as the text that was read. Android's JSON turns `1.0` into `1`; the Score then differs from its parent's and the save is refused.
- **Trash**: works move in one transaction without a confirmation, and **Undo** shows for about five seconds and brings back only those works. There is no list; Settings under **Data** offers **Put all back** and **Empty…**. Neither is available while drawing or exporting.
- **Works only the lineage keeps**: a work whose `lineage_nodes.state` is `lineage_only` is in none of the library, the series, the trash count, **Put all back**, **Empty…** and the export of all works (`SHOWN` in `PhoneLibraryDao`). A new read must carry the same condition.
- **Exporting every work** (`WorkPackSpool`): every work outside the trash is read one at a time, and its lines are written by kind under `cacheDir/inku-export-<uuid>/`. The header is made once the counts are known, and then the place is asked for and the pack copied there. If the total exceeds 256 MiB (`WORK_PACK_LIMIT`, the same as the import limit) the export is refused before the place is asked for; it is not split. The temporary files are deleted however the export ends, and any left by a process that died are deleted when the next export starts.
- **Import**: **Import…** and opening an `.inkupack` from another app take the same path. `MainActivity` is `singleTask`, so the file reaches the app already open. Import waits while drawing, and shows the counts and previews first.
- **Settings** (`PHONE_SETTINGS_PAGES`): theme and language, then **Text size and drawing motion**, **Drawing defaults**, **Model settings**, **Sign in with ChatGPT**, **Share cards and watermark**, **Data** and **About inku**, and the version and build. Tapping Build seven times reveals the developer mode switch.
- **First drawing defaults** (`DrawDefaultsState.RELEASED`): only a device that has never saved drawing defaults starts from the shared core's `release-defaults.json`. Descriptions start with In words, sketch from life, composition and an automatic color catalog; photos with an automatic color catalog and a canvas that matches the image. Saved values do not change, and a field missing from a saved value means what it always has (no composition, the default color catalog).
- **No longer on screen**: editing or creating instructions, changing the layout, refining the ground, the sketch from life and the like, search and filters other than the star, selecting several works, the lineage map and colophons, work and generation information, comments and revision marks, headnotes, 3D, drawing from an image file, batches and demos, the pages for plugins and unread words, the limits page, and exporting SVG, PNG or contact sheets.
  - Saved data and settings are not deleted. Saved limits, plugins, image provenance and the like still take effect when drawing, although no page shows them.
  - The old screens' code remains; only instrumented tests open it, with `InkuApp(legacy = true)`.

## 2026-12-23 Works without recorded models

A work drawn directly from instructions without any LLM call records no model. Only the shared core's saved row decides this (the `provider_usage` and `parent_models_unrecorded` rules in `SPEC.md`); Android passes the values the decision needs and saves the answer as it is. The Room version, saved works and work pack field names do not change.

- Values passed: a new run starts with an empty `provider_usage` object. An older stored run without the field passes `null`, so it is not treated as having sent nothing. When there is a parent work, `parent_models_unrecorded` is `true` if both of its model fields are empty.
- Forks from editing an unsaved run: `parent_models_unrecorded` is `true` when the source run sent nothing and has no parent, or a parent without recorded models. Repeated edits carry the value on.
- Saving: a `null` returned by the core is not replaced with the text "null", an empty string or the selected model (`recordedModel`).
- Redraws without an LLM (redrawing from the saved Score, saving from the replay comparison, canvas fit, touch changes and so on): each of the parent's two fields is copied to the child unchanged. If the parent has no record, neither does the child.
- Refinements that cannot be drawn from the saved Score alone: the parent's recorded model is used. Without one, the model selected on screen is used, then the default model (`refinementModel`). A model chosen in a model comparison takes priority over all of these.
- Display: the model rows in the generation information show "—", and the JSON keeps `stage1_model` and `stage2_model` as `null` instead of omitting them. In "Change model," every model can be chosen for a work without a record.
- The model selected on screen does not change after a direct drawing.

## 2026-12-22 Technical pen

Android bundles the shared core's technical pen and shows it in the Saijiki v5 tool list. It supports DDL 42, DDL engine 89, Score 0.27.0, render engine 118 and onpu engine 16. Saved works' DDL and Saijiki are not migrated or rewritten.

## 2026-12-16 Position notation

In Drawing defaults, choose Position notation independently for Description and Text batch. Like the drawing method selector, the control shows Words and coordinates (`words`) and Coordinates only (`numbers`) side by side and highlights the current choice. Words and coordinates is selected by default, including for saved preferences without `placement`. The selector appears only in settings.

Single works drawn In words use the Description setting regardless of the screen they started from. This includes children drawn from an opened work, model comparisons, composition changes, description edits and sketch changes. Batch retries use the choice made at batch start. Older batches without a choice retry and record Coordinates only. Work information and the lineage detail table show the recorded choice and omit the field when absent. Lineage cards omit it.

## 2026-12-16 Placement in instructions

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

Show placements also displays marks on the main work. In the refinement menu, select a phrase to bind it again or reposition it. Refit and reposition are also available for all applicable phrases. Reposition shows the target and model and asks for confirmation before sending. Work information shows the recorded system prompt and input sent to the placer.

Tap a quoted position to reveal its numbers. After typing numbers or dragging a mark on the paper, use Bind again to associate the words with the current numbers. Refit to the law runs locally. Marks and previous positions are display overlays. Copy and export preserve the original text including the numbers.

Direct drawing calls the placer for the phrases counted under Uses an LLM. Reposition selects phrases explicitly in a saved work. The drawing model receives instructions and existing shapes without the description or photo. The first send for an empty phrase introduced by migration marks it used in the same transaction. Editing only the words of an unquoted range also shows the count and model below the editor. Drawing uses the current text even during IME composition. No additional confirmation appears for the placer.

Successful repositioning creates a child work. Change layout uses the composition record without a model call and keeps the selected instructions and record together. If selection fails for a work with a composition record, the app stops without drawing with another seed.

## 2026-12-16 Placement of unquoted ranges (A3)

The editor reads badges and counts from JNI `placement_states`. Editing just the words shows “words edited” and “Uses an LLM”. With ordinary holes, placement is evaluated again after approval of their completion. Editing numbers, even together with words, shows “moved from the words” and does not send automatically. Bind again runs locally. Named ranges without records still have draggable marks and support explicit repositioning in saved works. Ranges without words are excluded.

Only matching names and numbers fold and receive dotted underlines. The core supplies marker spans, fold positions and name changes following numeric edits. Keep tags out of the source, clipboard, selection and IME input.
For quoted positions and named ranges, tapping a dotted word shows its numbers, tapping it again or outside the phrase hides them, and tapping another dotted word opens only that phrase.

Prefer a readable `placement_record`. Keep `completion_ranges` for legacy input. Avoid dual writes in new snapshots, saved contexts, derivatives and work packs. Preserve Room tables and original packs. The JNI `completion_range_states` export was removed (no host called it); display `range_words_not_kept` only in historical records.

## 2026-12-12 Onpu S8 and publication

> The music now plays in **Exhibit**. There is no Listen button.

Tap Build seven times in settings to reveal the Developer mode switch. It stays visible while settings remains open and, when enabled, when settings is opened again. Developer mode is off by default and persisted on the device. The creation screen and full-screen viewer offer Listen / Stop for saved works, including in public release builds. The reason is shown when the work is unsaved, drawing, or in the trash. Playback stops when the work changes, the work screen is left, or the user signs out.

The shared core makes Onpu (engine 1) from the saved work's DDL, Score, drawing conditions, language, and saved context. The information screen shows the device's sound engine version. An unrecorded seed remains null. The JNI synthesizer produces 48 kHz stereo, played by AudioTrack at media volume; if the output does not accept 48 kHz, samples are converted to the output rate. Playback fades in for two seconds and manual stop fades out for 1.5 seconds. Loss of audio focus, headphones becoming disconnected, or the app going to the background stops playback immediately. There is no seek to ten seconds before the seam.

## 2026-12-11 Work packs: importing permanently deleted works again, and the trash count

> The import window now says "In the trash, not imported: K (restore them in Settings, under Data)".

Following the author's decision (12-11), aligned with the core, Apple and the Server (Web). A permanently deleted work can be imported again. A trashed work is still skipped, and the number skipped because they are in the trash is reported apart.

- Stored lookup (`WorkPack.existingIn`): works, nodes and edges are read with SQL, and the core plan's `existing` gains `tombstones` (nodes with `lineage_nodes.state='tombstone'`, still also in `node_roots`) and `trashed` (works with `history_items.trashed`, still also in `works`).
- Revived nodes: the core gives a tombstone in the output `node_roots` under its stored root. `insertNode` is REPLACE, so the pack's live row (`state`, `history_id`, hashes, `at`, no `deleted_at`) replaces it whole. No foreign key points at `lineage_nodes`, so the replacement removes nothing in other tables.
- Edges: the lineage stays as stored. For the core's `restored_edges`, the stored edge with the same parent and child gets its `metadata_json` back from the pack (the permanent deletion had set it to `{}`).
- Refinement records (`pipeline_history_links` and `saved_context_body_refs`): a permanent deletion now removes the work's links and refs as well, as the Server's `HistoryPermanentDeleteWriter` does (by work ID, for every owner). A body (`saved_context_bodies`) is removed only when no ref is left, so a body shared with another work stays. An import removes, in the same transaction and before writing, any link and refs already stored under the ID of a work it accepts (left by a permanent deletion before this change; an accepted work has no stored row, so a link under its ID is a leftover). Before, writing the link failed on its primary key and the whole import rolled back.
- Reporting: in the dialog before the import, "already present" is `skipped − skipped_trashed`, and only when the trash count is 1 or more, "In the trash, not imported: K (restore them from the trash)" is shown under the counts (the Web's `historyWorkPackTrashed` text). No count is shown after the import, as on the Web.
- Android has no colophon table, so there is no colophon overwrite.
- Checks: `WorkPackReimportTest` (the real Room 20 tables in a host SQLite: a trashed work is skipped and counted, a permanently deleted work comes back on a live node with its edge metadata, deleting and re-importing a work with a refinement record, and re-importing over a link left by an earlier deletion), `WorkPackTest`.

## 2026-12-07 The work strip, and the mark of a failed automatic color catalog choice (I-730)

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

Android gains the Web's work strip (`CanvasPanel`'s `render-meta-strip`), and the strip and the generation information say when a work's automatic color catalog choice failed and the default was used (the author chose "build the strip on Android too").

- Strip (`WorkConditionStrip`, `ui/WorkConditionStrip.kt`): under the first row of `CanvasHeroCard` (star, hash, 2D/3D, full screen) and above the canvas. Its items follow the Web's `INPUT_PANEL_ORDER` (canvas, drawing model, color catalog, drawing route, sketch, composition/laws/colors, lift the stroke limit), then size (KB, as the Web's `formatCanvasCapacity`) and created. A picture shows no route, sketch or composition, and its model is the vision model. An unrecorded item reads `N/A`. Each value is the Web strip's (`CanvasPanel` and `drawOptionRows`): the canvas by name, the model by the core's `model_label` (the Web's `modelShortName`; two lines, "Interpretation …" and "Performance …", when the stages differ, "-" for an unrecorded stage), the catalog as "name (From the description/Fixed)" (the name as the Web's `statusCatalogName`, noting a retired id and a work without its own colors), the sketch as its state (the Web's `sketchStateShort`, `Sketches.stateShort`) and "(On/Off)", composition, laws and colors as one item, and created as the Web's `toLocaleString`. The words are the Web's (`workCondition*`). The Web shows a glyph in place of each label; Android has no copy of those glyphs, so it shows the written label.
- The values come from the core's `options_of_work` (`catalogRequest`). The record is shaped as Swift's `DrawOptionsCore.recorded`: columns under the core's names (`color_catalog_id` → `render_color_catalog_id`, `canvas_aspect` → `render_canvas_aspect_id`), the sketch, composition, process words and stroke limit booleans as `"1"` or `"0"`, `image_ddl: {}` for a picture (its saved context has `image_ddl`), and the saved context's `config.compiler.host.catalog_mode` as `resolved_catalog_mode`.
- The first row no longer names the drawing route (In words, With a plan, From a photo): the Web shows the route only on the strip, and Android now does the same (the author's choice).
- The mark: when the request was `auto` and the saved context's mode is `auto_fallback_default`, the core sets `catalog.fallback`. The strip's catalog reads "inku Default (auto failed, default)", and the generation information's color catalog row takes the author's sample form, "inku Default — automatic selection from the description failed, so the default was used" ("inku Default — … from the image …" for a picture). "(auto failed, default)" is the strip's alone, and a marked row drops the "name (id)" bracket too (`generationInfoColorCatalogName`). An unmarked row is unchanged. The existing "Selection: The choice failed; the default catalog" row is unchanged. Works saved earlier show it too when their saved context holds the mode. The database and work packs are unchanged.
- The send fix (`strict` only for Sonnet in the color catalog stage) is in the core's `provider_wire`, so Android sends that way only once it ships a rebuilt core.
- Checks: `WorkConditionStripTest` (the record, the real core marking and not marking, the Web's order and words, the description and picture notes, no route on the first row). On screen, import f50a44a7 through a work pack.

## 2026-12-06 Process words and Room 20 (aspect tool P9b)

Following the Web and Server's P9a (Build 1585), Android gains `kotei`, the switch that gives the writer in words the three process words (scraped, reserved, restated).

- Settings, Drawing defaults: a "Process words" switch (`drawKoteiSwitch`) for Description and Text batch, after Composition, laws, colors; not for Image or Image folder. Off by default, saved as `kotei` in each tab of `draw_defaults`; a saved default without the key reads off. Not on the studio's input panel.
- What is sent (`PaintRequest.kotei`): a new description work without a parent sends the Description default and a batch the Text batch default (as it was when the batch started). A redraw from an opened work and a composition-form change send nothing, and `AndroidWorkPipeline` takes the parent's `kotei_requested`, as the Server's `prepare` does (off for a parent without the record). Only with read and draw does `SharedPipelineConfigBuilder` put `kotei: true` in the manifest and the run's `host_options` get `kotei: "on"`; an off run keeps its configuration and host context as before.
- Record: the core's saved row writes the value that took effect to `kotei_requested` ("1" only for read and draw with it on, "0" for other works from a description, none for a picture or a direct DDL). `AndroidWorkPipeline` reads it by name, a replay copies its source's, and `InkuRepository` saves it.
- Room 20 (`MIGRATION_19_20`) adds the nullable INTEGER column `history_items.kotei_requested` (the shape of Room 16's draw options). Existing rows stay NULL and nothing is filled in (`SavedWorkContextMigration` is unchanged). A database opened by the new build cannot be opened by an older one. The contract's `hosts.android` reads `20.json` and maps `kotei_requested`.
- Work packs: a work without the record does not write `kotei_requested` (as the Server does), so packs of existing works keep their bytes. Import saves the value as it is.
- Work screen: Android's generation information has no list of draw-option records, so the process words are not shown there either (the record stays in the database and in work packs).
- Checks: `KoteiRequestedMigrationTest` (Room 19 to 20 keeps every value and matches `20.json`), `PipelineManifestCoreTest` (the key only when on with read and draw), `DrawDefaultsTest`, `WorkPackTest`.

## 2026-12-01 Pipeline views and next actions

The core `view` decides pipeline stage, running and cancellation, resume, failure reason, proposal, incomplete holes and sketch. `next` decides sends, commits, rendering, waits and required images; `render_invalidated` decides whether the previous drawing remains valid. Restoration sends the saved snapshot and Android's facts to `pipeline_view`. Android owns transport, Room, the drawing-in-progress display, image storage and cancellation when an image is missing. SVG limit refusal handling stays as before.

Before a model request, Android atomically saves a send mark alongside the snapshot. A restored marked send is not repeated and asks for cancellation. Older saved executions without a send-mark field are read as unmarked; an explicitly unknown mark does not send. Image DDL failure and undrawable image DDL retain Android’s distinct photo-specific messages without the provider cause; description failures show a provider cause only when the core selects it.


## 2026-12-01 Shared work plugin context and DDL portability

The core `work_plugin_context` decides definitions, locks, compiler, enabled and disabled names, import diagnostics, and picture eligibility for new, saved and running works, receiving saved context or execution snapshots without host interpretation. It also decides when a description redraw refreshes definitions, the catalog limit and bundled packages. Android retains input debounce, settings, database access and file I/O.

The core `ddl_export` and `ddl_import` build and validate DDL files. One invalid definition rejects the entire import. An empty note remains empty at import and the core supplies a qualified name when building a new work's catalog. Legacy history JSON, old DDL fields, null and `legacy_expanded` provenance are preserved. Exports use Saijiki v4 and older editions migrate to v4 on import. The saved config language returned by core takes precedence when exporting; import notice names follow the DDL text's language.


## 2026-12-01 Shared model routing and choices

The shared core `send_target` decides the target, publication, availability and whether a key is required; `model_choices` supplies drawing and Vision choices. Each send uses current settings and key presence and stops with a reason when unavailable. Secrets do not go to the core. Android retains its device model assets, ordering and HTTPS or loopback HTTP restriction, and also checks URLs with core `url_valid`. Drawing from a photo uses `camera`, photo observation uses `camera_observation`, and explicit key checks use `model_inspection` (text). Explicit inspection of unpublished models remains possible.

A saved bare model name found only in the ChatGPT plan's published list is saved with a `chatgpt:` prefix to preserve its previous target. Initial drawing models come from core `initial_model_selection` for Android. No Room tables or columns are added.


## 2026-11-28 "Change placement" and "Change composition & laws" save as the rules say; four retry budgets are written

Step 1 of the core review (the author's 15:26 ruling).

- "Change placement" (a thing's place): the edge is `layout_change` with metadata `{"place": {title, thing, at_from, at}}` (SPEC §12.6.3). The `place` is the answer of the core's `chunk_moves` action `place` as it is, and the metadata is written by the core's composition rules (`composition_rules_json`, action `metadata`). The parent's render and composition seeds are kept, as on Swift. Before, it wrote `chunk_move` with `{chunk, at}`, a kind Android's table lacks, so the save was refused.
- "Change composition & laws": the metadata uses the core's keys: `{main_law_from, main_law_to, form}` when the main law changes, `{form_from, form_to}` when only the form does. The "from" values are the parent's own composition answer (`description_ddl.composition.answer`), as on the Server. A parent whose description is held by its DDL is refused by the core before anything is sent.
- The core's `place` and `work_boxes` are asked with the inputs Swift sends: the work's own composition record (`description_ddl.composition`, unless its edge copies one), else the ancestor's that the core's `walk` names, the kind of the work's edge, and its saved configuration. Before, no record was sent (`work_boxes` read a top-level `composition` no saved context has), and `place.thing` was null. The lineage label of `layout_change` is 配置, as on macOS and the web.
- `composition_form_change` joins the derivation kinds and the kinds that read the description again (`DescriptionLock`), seven as on the Server. Its label is "Composition and laws".
- JNI gains `compositionRules` (only the `inku-render-android` entry; the core itself is unchanged).
- `sketch_retry`, `composition_retry`, `laws_retry` and `colors_retry` are written with the Stage 1 budget, as the Server's `pipeline_defaults.py` does.

## 2026-11-28 The "Show the thinking" setting is removed

The author's ruling in the Server and Web source review (08:22): remove `include_thinking` from the Server and from what Web, CLI and Android send. Android never sent it to the Server, and the value reached no drawing (the core does not read it either). The "Show the thinking" switch in the model selection dialog (shown for qwen3 only), the `includeThinking` state, the saving and reading of the `include_thinking` setting, and the `include_thinking` field of `model_selection` are removed. A saved `include_thinking` setting row is kept and not read.

## 2026-11-28 The camera development overlay and its machinery are removed

The author's instruction: remove the development overlay and the view model's development machinery, which nothing called any more. Since 2026-11-26 (Step 5) a photo is drawn the ordinary way, through the image tab. Where the sections below describe camera development (its phases, retry, cancel, the model choice over the preview, the pending copy of the photo before saving), this section replaces them.

- Screen: the development card (`CameraDevelopmentSurface`) and its drawing functions, the reveal card (`CameraRevealCanvasHeroCard`), the model panel over the preview (`CameraModelOverlay`) and the note that a remote model is sent the photo (`CameraVisionRemoteNotice`) are removed, with their colour tokens (`CameraDevelopment*`) and size tokens (the card width, signal lines, saving outline, plotter stroke).
- View model: the run that took a capture through to saving (`runCameraInstantPrint`, `retryCameraDevelopment`, `cancelCameraDevelopment`, `CameraInstantPrintCoordinator`) is removed, with what it kept for a retry, the photo pending before saving and the id of a stopped run. Approving or resuming a stopped drawing no longer passes a photo.
- The model choice over the camera preview (`openCameraModelSelection`, state `modelSelectionForCamera`) is removed. The model selection dialog offers drawing models only.
- The camera state (`CameraCaptureState`) is now taking a photo (`Capturing`), the camera could not be opened (`Failed(CaptureUnavailable)`), none (`Idle`), and the older `ReadyToEdit`. The seven development phase strings ("Preparing image" and the rest) are removed.
- Kept: a saved work's original photo (`CameraOriginalPhotoThumbnail`) and its removal with the work. `ReadyToEdit`, which nothing has made for some time, and the drawing branch that reads it (`CameraDrawRouting`). The repository's `originalPhoto` parameters of `approvePipelinePatch`, `resumePipeline` and `composeFromDdl`, which nothing passes now.

## 2026-11-27 Drawing defaults choose a model as the iPhone does

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

The author asked for the drawing defaults' model choice to match the iPhone. It follows the iPhone's `DrawDefaultsSettingsView` and `BatchModelPickerView`.

- Row: "Drawing model" for Description and Text batch, "Model that reads the image" for Image and Image folder. The model's name (the core's `resolve_display`) shows on the right in up to two lines, and the chevron opens the choice.
- The model with nothing chosen (the author's choices: follow the core's defaults, and "Not set" when unusable): read from the core's `normalize_user`, as the iPhone's `DrawOptionsCore.normalized` does. The model chosen earlier in the studio (`stage1_provider`, `stage1_model`) lies over the core's default. Android keeps no separate vision model, so Image and Image folder get the core's default vision model. When that model is not one the device can choose (not a card in the sheet), the row reads "Not set", the sheet opens with nothing selected, and the Image tab and the camera stop before drawing with "Choose a model that reads images…". Description draws with the studio model in that case. The empty item in the Image tab's model list follows the drawing default.
- The works library shows no `message`, so why the camera button stopped (that text, or a model not ready) goes to `homeNotice` and shows in a band above the library's draw bar (`HomeNoticeBar`). Close or the next press of the camera button clears it.
- Choice sheet (`DrawDefaultModelPickerSheet`): "Model selection" and close at the top, the purpose tab, a one-line hint, and the models for the purpose (`llm` or `vision`) as cards under each service's heading. A card shows the name, the chosen mark, labels and the recommendation; an unselectable model is dimmed and cannot be pressed. "Selected …", Cancel and Confirm are at the bottom. A card only moves the draft; Confirm saves it. With no models, it says to choose them in Settings → Model settings.
- The on-device models (`local-litert-lm`) read images too, so they are offered for both purposes.
- The "use current model" item is gone, as on the iPhone. "Restore the defaults" returns to nothing chosen.

## 2026-11-27 Fixes to Steps 1-8e: restore, settings that did nothing, camera permission, wording

Fixes for what the review of Steps 1-8e found. Where this section and the Step 7 and Step 8e sections below differ, this section replaces them.

- Database backup (`InkuApplication.backupDatabaseTo`): `VACUUM INTO` through the open connection builds one file, which is copied to the chosen document. Writes still in the WAL are in the copy (before, only the `inku.sqlite` file itself was copied).
- Database restore (`InkuApplication.restoreDatabaseFrom`): the picked file is copied to a temporary file and its SQLite header and version (10 to `SCHEMA_VERSION`) are checked; a version outside that range is refused before anything is replaced. The current database is copied once to `noBackupFilesDir/inku-before-restore.sqlite`, Room is closed, the main file and its `-wal`, `-shm` and `-journal` are replaced, and the app restarts. Restore is unavailable while drawing (before, the files were overwritten under the open connection).
- The auto-backup switch is removed. It saved a setting and nothing made a copy.
- Taken off the screen: user plugins (import, enable, remove; they never reached the drawing), the provider "Options" (rate limit, output cap, note; never used when sending), the hand-written limits table (not read from the core's values), and the hand-written third-party list (six entries, not every dependency). The saved `user_plugins_v1` and `provider_meta_v1` setting rows are kept and not read.
- Settings "Plugins, Saijiki & Unread words" is now "Saijiki & Unread words" (`SettingsPane.Saijiki`). The unread words ledger compares with the built-in Saijiki only.
- Camera: the in-app capture (`InAppCameraCapture.kt`) and the CameraX dependencies are removed, and so is the manifest's `CAMERA` permission. An app that declares it without holding it cannot start the system camera (`ACTION_IMAGE_CAPTURE` throws `SecurityException`). The development overlay (`CameraDevelopmentSurface`) and the view model's development machinery remain, with nothing calling them.
- Wording: the 62 Japanese literals in `InkuApp.kt` moved to `InkuStrings` or went with the items taken off the screen. The English strings use the glossary's word for a finished piece, "work".

## 2026-11-27 Plugins, Saijiki, unread words, DB backup, limit details, and library grouping (Step 8e)

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

As Step 8e, Android expands device management, vocabulary inspection, provider options, and library grouping.

- User plugins, Saijiki, and unread words ledger (`SettingsPane.Plugins`, `ui/settings/ManagementPanels.kt`): supports importing and inspecting `.json` / `.zip` user plugins (enable/disable/remove), browsing and searching the built-in Saijiki vocabulary inside Settings, and surfacing an unread words ledger from saved works (with clipboard copy).
- Database backup & restore (`SettingsPane.DataManagement`): provides SAF-based manual SQLite backup (`CreateDocument`) and header-validated restore (`OpenDocument` checking `SQLite format 3\0`), plus an auto-backup preference and last backup timestamp.
- Drawing limit details & provider options (`DrawingLimitDetailsCard`, `ProviderMetaDialog`): adds a structured drawing processing limits breakdown to Limits settings and per-provider rate limit (RPM), default max output tokens, and service note fields in Model settings.
- Library grouping (`LibraryHome.kt`, `HistoryGroupMode`, `LineageDao.getHistoryRootPairs`): adds "No grouping / Group by description / Group by lineage" to the Library overflow menu with section headers in the grid. Since 2026-12-07 (I-755), "Group by description" is the core's `description_groups`, as on Server, Web and Swift: groups are keyed from the whole description (`source_text`, else the input), works drawn from an image and works with no description are left out, groups and their works run newest first by save time (`created_at`), a group of one is shown, and the heading is the first line, up to 48 characters, of the group's newest work's description.

## 2026-11-27 Lineage enhancements: overview, collapsible branches, multi-select, detail sheet, colophon, and long-press menu (Step 8d)

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

As Step 8d, Android expands the Lineage screen (`LineageColumns`, `LineageNodeCard`, `ui/lineage/LineageEnhancements.kt`).

- Overview & collapsible child branches: adds an Overview zoom toggle to the toolbar and per-node collapse/expand toggles (`Expand (+N)`) with an "Expand all" action.
- Multi-select in Lineage: supports selecting multiple works in Lineage for bulk WorkPack export (`exportWorkPackMany`) and bulk trash with confirmation.
- Lineage detail sheet, Colophon, and long-press menu: adds a long-press context menu on lineage cards (`combinedClickable`) opening a Lineage detail bottom sheet (node metadata, derivation metadata, parent/child navigation), a readable/copyable Colophon dialog (`buildLineageColophon`), refinements, multi-select, and trash.

## 2026-11-27 WorkPack & export extensions (Step 8c)

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

As Step 8c, Android extends WorkPack sharing and PNG/clipboard exports.

- Bulk WorkPack export & `.inkupack` direct launch (`WorkPackExport.many`, `AndroidManifest.xml`, `MainActivity.kt`, `InkuApplication.kt`): exports multiple selected works into a single `.inkupack` from Library multi-select and handles `ACTION_VIEW` intents for `.inkupack` files directly into the import preview flow.
- Share card & contact sheet (`ui/export/ExtendedExports.kt`, `ExportSheet`): adds a framed Share card (PNG) option to `ExportSheet` and a Contact sheet (PNG, up to 24 works) action to Library multi-select.
- Clipboard image size setting (`ExportSettingsPanel`, `WorkViewer.kt`): adds a persisted `1080px` / `2160px` setting used when copying a work as PNG to the clipboard.

## 2026-11-27 Advanced refinement: composition & laws and object placement pad (Step 8b)

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

As Step 8b, Android adds "Change composition & laws" (`composition-form`) and "Move thing to place" (object placement pad) to the refinement menu.

- Change composition & laws (`CompositionFormSheet`): extends `PaintRequest` and `AndroidWorkPipeline`'s `compositionJson` so the author can pick a picture form (7 canonical forms) and/or main law (`B1`–`B10`, etc.) and redraw from the parent work (under the LLM refinement group). Its Wild switch starts from the work's record and holds for that one drawing.
- Object placement pad (`RefinementPlaceSheet`, `NativePipelineBridge.chunkMoves`): exposes shared Rust `inku_pipeline_uniffi::chunk_moves` over JNI to inspect movable units (`work_boxes`) and move a selected unit onto golden-section, rule-of-thirds, or center slots without calling an LLM (under the non-LLM refinement group).

## 2026-11-27 Work annotations (Room 18, comments, revision mark, WorkPack sync) (Step 8a)

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

As Step 8a, Android adds per-work comments and revision marks backed by Room schema 18.

- Room 18 migration (`WorkAnnotationEntity`, `WorkAnnotationDao`, `WorkAnnotationsMigration`): adds `work_annotations` (`history_id`, `note` up to 240 chars, `for_revision`, `updated_at`) via `MIGRATION_17_18`, cleaned up on permanent work deletion.
- WorkPack (`.inkupack`) integration (`WorkPackExport.kt`, `WorkPackImport.kt`): exports and imports shared-core `annotation` records (omitting empty annotations).
- UI (`WorkInfoSheet`, `WorkViewer`, `LibraryHome`): allows editing comments and toggling the revision mark in Work info and Viewer menu, filtering by "Marked for revision only" and searching comments in Library, and showing a revision badge (`✎`) on library tiles.

## 2026-11-27 Categorized settings, Display & Controls, Color Catalog sheet, About inku, and Drawing log (Step 7)

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

As Step 7 of the iPhone UI port, Android reorganizes Settings into categorized groups and expands Display & Controls, Color Catalog selection, About inku, and Drawing log.

- Categorized Settings home (`SettingsHomePanel`): adds top quick switches (Theme, Language, UI Mode including Custom), grouped sections (Display & Controls, Studio & Drawing, Connections & Models, Export & Limits, About & Diagnostics), and a bottom Drawing log entry with Build number.
- Expanded Display & Controls (`MiscSettingsPanel`): adds a 5-step text scale slider, Custom UI mode toggles, work caption settings (visibility, horizontal/vertical, left/right placement), and drawing motion toggle (`draw_motion_enabled`).
- Color Catalog sheet (`ColorCatalogSelectionDialog`): upgrades the dialog to a `ModalBottomSheet` showing full swatches and Japanese color names (`paletteNamesJa`) while preserving the `CatalogSelection.AUTO_ID` sentinel contract.
- Expanded About inku (`VersionInfoPanel`, `ui/settings/AboutInkuExtensions.kt`): adds concept, glossary, author/project overview, and a full Third-party notices dialog (`ThirdPartyNoticesDialog`).
- Drawing log (`ui/settings/DrawingLogPanel.kt`): lists up to the latest 100 runs and opens a detail sheet with elapsed time, models, catalog, canvas, SVG size, Score version, tokens, and copyable Work ID.

## 2026-11-27 Work info, 3-tab provenance, refinement sheets, and DDL editor updates (Step 6)

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

As Step 6 of the iPhone UI port, Android separates Work info from 3-tab Provenance, upgrades refinement menus and sheets, and adds discard/always-on preview to the DDL editor.

- Work info sheet and 3-tab Provenance (`ui/info/WorkInfoSheets.kt`, `GenerationInfoSheet`): adds a dedicated Work info summary sheet (thumbnail, hash, date, canvas, catalog, copyable description, SVG size, Score version, Build, tokens, origin) accessible from both Viewer and Studio, and upgrades Provenance into a 3-tab sheet (`Details / Prompt / Score JSON`).
- 3-group Refinement bottom sheet (`ui/refinement/RefinementSheets.kt`): replaces the flat `WorkActionsDialog` with a `ModalBottomSheet` grouped into reworking the picture, LLM re-interpretation (with `LLM` badges and lock reasons), and work management.
- Independent sketch sheet (`WorkSketchBottomSheet`): includes the target work card, inline model switcher, and Wild toggle. The toggle starts from the work's record and holds for that one drawing.
- Unified refinement candidate and tool-change layout (`RefinementPanel`, `ToolChangeDialog.kt`): adds the shared `RefinementTargetWorkCard`, tap-to-enlarge `RefinementCandidateCompareDialog`, and multi-candidate checkbox batch save across both flows.
- DDL editor improvements (`DdlEditorDialog`): adds a "Discard edits" button restoring saved DDL and an always-on thumbnail preview with range hints while preserving the Saijiki vocabulary bar.

## 2026-11-26 Studio 3 tabs, Image tab, Drawing defaults, and camera alignment (Step 5)

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

As Step 5 of the iPhone UI port, Android aligns Studio inputs to 3 tabs (Description / Image / Batch), adds the Image tab and Drawing defaults settings, and aligns camera capture with the iPhone flow.

- Studio 3-tab input switcher (`StudioInputTabs`): switches between `Description`, `Image`, and `Batch` inside Studio, with a Series shortcut pill in `StudioHeader` when a work is selected and an Image entry in Production tools. Existing DDL editing, completion approval, overwrite confirmation, IME-pinned action bars, and batch history/retry remain intact.
- Image tab (`ui/studio/ImageDrawPanel.kt`): imports images via Android Photo Picker (`PickVisualMedia`) or file picker (`OpenDocument("image/*")`), displays a preview with original/sent dimensions and nearest canvas format, allows editing an optional provenance note, and lets the user choose Vision model, color catalog, and canvas ("Match image" plus all formats). Includes a first-time remote upload consent dialog persisted under `image_upload_notice_ack`.
- Drawing defaults (`ui/settings/DrawDefaults.kt`, `DrawDefaultsPanel.kt`): adds a Settings pane for the four purposes (Description, Image, Text batch, Image folder) persisted immediately under `draw_defaults` (draw route, sketch, composition, Wild, color catalog, canvas, and model). Applied on new work (`clearPrompt`), quick draw (`startQuickDraw`), and image/camera runs.
- Camera alignment to iPhone: retires in-app CameraX (`InAppCameraCapture`), preview model overlay, development card overlay (`CameraDevelopmentSurface`), and original photo storage for new captures. Camera launches the system camera (`ActivityResultContracts.TakePicture`) directly, deletes the temporary capture file after loading into the Studio Image tab, and draws immediately under the `Image` defaults with standard progress reporting (existing on-disk historical original photos are left untouched).

## 2026-11-26 Quick draw sheet, full-screen drawing wait, and completion notices (Step 4)

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

As Step 4 of the iPhone UI port, Android adds the home quick draw sheet, full-screen waiting view, and completion banner/haptics/notifications.

- Bottom draw bar state (`QuickDrawState.kt`): resolves running, review-needed, unsaved candidates, model/connection unavailability, and prior failure into targeted guidance and navigation destinations.
- Quick draw sheet (`QuickDrawSheet`): multiline input with character/line meter, "Draw in detail" (transfers text to Studio), and "Draw" (starts a rootless work). Clears the input on save only when it still matches the submitted text.
- Full-screen waiting screen (`DrawingWaitScreen`): fixed black ground with back (continues in background), stop, 4-step principle bar (`Words → DDL → Score → Picture`), step log, mascot (respecting `draw_motion_enabled`), elapsed timer, review open, and retry on failure. Saving while on the wait screen triggers haptics and transitions straight into `WorkViewerScreen`.
- Completion notices: when finished off the wait screen, shows a "Finished drawing / View" banner on Home, Viewer, and Settings, and posts a local Android notification when backgrounded (`POST_NOTIFICATIONS` permission checked).

## 2026-11-26 Full-screen work viewer redesign (Step 3)

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

As Step 3 of the iPhone UI port, the full-screen viewer is extracted from `CanvasHeroCard` into `WorkViewerScreen` (`ui/viewer/WorkViewer.kt`) matching the iPhone viewing experience.

- Ground & bars: fixed black ground (`PresentationDarkBackground`), top bar with close (`‹`), "Return to 2D" only while in 3D, and `⋯` overflow menu (with `CompactRunStatusBar` directly below while running), plus bottom action bar with Star / Refine / Share (or Restore / Delete permanently for trashed works).
- Gestures: single tap toggles chrome, double tap enters 3D when available, pinch zooms and pans, left/right swipe navigates works (preserving device-rotation coordinates), downward swipe closes (guarded while zoomed), and long press opens the overflow menu.
- Caption: supports show/hide, horizontal/vertical orientation, and left/right placement for vertical captions (persisted under `caption_visible`, `caption_vertical`, `caption_position`) with fit clearance.
- Menu & trash: includes Generation Info, Lineage (preserving `Lineage max-current`), Open in Studio, Export (including work pack export), Copy to clipboard, Copy work ID, hash copy (only when `renderHash != null`), Latest / Oldest, and Move to trash. Trashed works can also be opened in full screen from Trash.

## 2026-11-26 Library-centered shell and home list redesign (Step 2)

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

As Step 2 of the iPhone UI port, the library (`AppTab.History`) is now the root screen and the persistent four-button bottom bar is removed.

- Root shell: launches on `AppTab.History`. Back navigation unwinds selection mode, trash view, settings, lineage/refinement, and studio back to the library root. Studio exposes a top-left back button to return home.
- Fixed top header: `All | Starred` segment, overflow `⋯` menu (count, Select, sort order newest/oldest, display mode Grid/List, Trash, Import work pack, Refresh), and top-right Settings gear. Pulling down at the top reveals the search bar (preserving `HistoryIdSearch`).
- List presentation: 3-column square thumbnail grid (no titles, bottom-left star badge, top-right selection check, long-press context menu) and 1-work-per-row list mode, plus multi-select bulk trash, restore, permanent delete, and empty trash.
- Bottom bar: persistent Draw input bar (opens studio) and right-side Camera button; replaced by a compact running status & stop bar while drawing (also shown at the bottom of Settings).

## 2026-11-26 Theme foundation (light / dark / system), typography, and 3D theme sync

As Step 1 of the iPhone UI port, Android now supports light, dark, and system-following themes alongside typography and 3D theme synchronization.

- Theme preference (`ThemePreference`: `system` / `light` / `dark`, default `system`) is persisted under `ui_theme` and drives `inkuColorScheme(darkTheme)`, `LocalInkuColors` (`inkuExtendedColors(darkTheme)`), and system bar icon appearance.
- Text scaling uses the same 5 steps as iPhone (`90% / 100% / 110% / 120% / 130%`), with `inkuTypography` enforcing a `12sp` minimum floor (legacy stored values normalize to the nearest step).
- The 3D viewer (`Ddl3DController` / `Ddl3DCanvas`) forwards the active theme (`"dark"` or `"light"`) in `load-work`.

Room 17 allows null `render_hash`, `color_catalog_id` and `canvas_aspect` on saved works. Redrawing uses default colors and canvas when absent, and does not calculate and store a hash for the original work.

## Saved work context and search

> Today's screens have no search. The rules on saved work context still hold.

The shared core creates and validates `inku.saved-work-context.v1`, derives child contexts, and builds saved-render requests. Room 16 stores the chosen drawing route, sketch, and composition. At startup the host upgrades old Android contexts together and reports any refusal without writing changes. Links without works are counted and retained. Works and canvas searches match complete, prefix, and suffix work IDs.

Room 19 compacts saved contexts to v2 only in the database and shares plugin definition bodies by their content SHA-256. On read, core restores the v1 use form for work packs and child works. Existing rows are compacted after the earlier v1 upgrade is complete; refused rows remain v1 and their count is reported. Links without works are retained without compaction, and no VACUUM is performed.

## 2026-11-15 "Sign in with ChatGPT": the general action names, and the host's copies gone

Step 6 (the shared core's tidying). Nothing the author sees changes.

- Android sends the core's sign-in actions under the general names with the service: `sign_in_<name>` and `"service": "chatgpt"` (`ChatGptCore.call`, and `sign_in_request`, `sign_in_stream`, `sign_in_error`, `sign_in_transport` and `sign_in_failure` to the provider wire). The core refuses the old `chatgpt_*` names, and the parts only its own procedures use.
- Gone: `ChatGptEmailJson`, the `/models` request of the host (`chatGptModelsSend`), `chatGptResponseError`, `chatGptFailureFor`, `modelArray`, and `UrlConnectionChatGptHttp`'s own headers and form body (every request is the core's answer).
- From the core instead of copies: the bounds of an answer and of an error body (no defaults; a stream is bounded by its `wire_limit`), the bound of the callback head (`sign_in_auth_constants`), the registrations' label and state and the unfinished registrations (the store as the core reads it, once), and the publication (`ChatGptCore.publication`, the one place it is asked). The host's 2 MiB bound on a body the core wrote is gone. A diagnostic line keeps a code and a failure class by their shape, not by a copy of the core's table.
- Kept, as the host's own: the list of hosts a token may go to (`api.openai.com`, `auth.openai.com`; a test holds it to the core's issuer and resource), the `"chatgpt"` id, cancelling an attempt and exchanging the code once inku is in front, the once-a-second checks while an answer streams, the status beside a ChatGPT model while drawing, and when "Model selection" can be pressed.

## 2026-11-14 "Sign in with ChatGPT": one connection per device

The author's instructions ("the behaviour of select, reauthenticate, sign out and delete is rubbish", "no need to assume several registrations", align Web and Android too, keep the client_id) and three answers (offer one action when another account signs in, send `id_token_hint`, keep the registration chosen now when tidying).

- The connection screen shows the shared core's `sign_in_connection_view` answer for one connection:
  - the status (`status`) and label (`label`), and the one action for that state (`primary`);
  - `primary` is one of four: `sign_in` ("Continue with ChatGPT"), `grant_plan` (allow plan usage: a sign-in with consent), `retry` ("Check usage and retry": the core's `resume`), and `new_sign_in` ("Sign in with a new registration", when the status is "This is a different account");
  - while signing in, only "Cancel" (Android cannot open the same page again); when connected, the guide and "Open model settings"; always "Manage usage".
- "Sign out" sits apart and acts after a confirmation (title "Sign out", text "This signs the registration out. Using it again needs another sign-in.", button "Sign out"; the Japanese words became 「サインアウト」 on 2026-12-10, replacing 「接続を解除」, as on Web). It revokes and drops the tokens, and keeps the registration (`client_id`), the host ID and the published-model settings. The next sign-in uses the same registration, and the authorization URL carries `id_token_hint` (the URL is never logged). Beside it is the note (`notice`): "You can remove inku's connection in ChatGPT's settings. Signing in after that makes a new registration."
- Removed: selecting a registration, deleting, "Check connection", the list of unfinished registrations and "Add account". The core's `select` and `delete` procedures are gone too.
- `login` takes no registration ID (the core uses the store's one registration). A new registration is made only by "Sign in with a new registration" (`new_registration`).
- At start-up the core's `tidy` runs once. It keeps the registration chosen now (else the newest connected one) and drops the others and any unfinished one. Entries on OpenAI's side are removed in ChatGPT's settings.
- The status is read from the connection's `status` every time. An action's failure shows there too, not as a message kept below the screen.
- The store: a signed-out registration, or one that must sign in again, gains `retained_id_token` (written and read as is).

## 2026-11-14 "Sign in with ChatGPT": the procedures follow the shared core's next steps

Step 5, following the author's answers (build it at once; settle each difference by the recommended table).

- Sign-in, using and refreshing the token, refreshing the model list, sign-out, deletion, selection, and pausing and resuming at a usage limit do the `todo` that the shared core's `sign_in_flow_start` and `sign_in_flow_next` answer, one at a time (`ChatGptPlanManager.runFlow`). Android keeps:
  - the locks: `edit` (reading and writing the store), `refresh` and `wire`;
  - reading and writing the encrypted store (milliseconds against seconds);
  - sending and receiving with `UrlConnectionChatGptHttp` (the deadline and bounds as the `todo` gives them; I/O failures as `timeout`, `unavailable` or `too_large`);
  - the signature check with JCA (including the key's shape), randomness and the offset at a local date or time;
  - the `127.0.0.1` listener (the bytes of the request head go to the core, and its answer is written as given) and Chrome.
- The token exchange (`purpose: token_exchange`) is still sent once inku is in front (Android 17 stops background networking). The callback page uses the core's `respond_before_exchange`: when the callback is received it answers "ChatGPT authorization received" and "Return to inku to finish connecting."
- The store's shape: a registration whose sign-in has not finished is kept under `registrations_pending` (before, it was a profile without `sub`; it moves on the next write). `refresh_owner` and `issuer` go to the core as saved (an older registration has neither, so `runtime` and the core's issuer are added).
- What changes by the table of differences: the verifier is 64 bytes (32 before), the callback page is the core's Japanese and English HTML, refreshing the model list waits 15 seconds (30 before), a date-only refresh time is given that day's offset, and finished and unfinished registrations are counted apart.
- Reading the callback request's head, checking the state and client ID, the attempt count, the registration limit, and discovery, JWKS, claims, the label, the generation and saving are the core's. The copies `CHATGPT_ISSUER`, `CHATGPT_TOKEN`, `CHATGPT_RESOURCE`, `CHATGPT_USAGE` and `CHATGPT_SCOPE` are gone.

## 2026-11-14 "Sign in with ChatGPT": the request route and I/O failures from the shared core

Step 4, following the author's answers (add the timeout text, send `Accept` on both, retry an unreadable stream).

- The URL, method, headers, where the token goes and the bounds of an answer and of an error body are the shared core's answers. `/responses` uses the `sign_in_request` answer and `/models` the core's model-list procedure (`catalog`). The host check before sending (https to `api.openai.com` and `auth.openai.com` only) stays. Sign-in (token exchange, refresh, revocation) is unchanged (step 5).
- An error answer's `x-request-id` is read, and its body goes to `sign_in_error` as text (a body that is not JSON gives the code the status decides). The `/models` answer is read by the core's procedure, and a list that cannot be read is the core's `chatgpt_response_invalid`.
- I/O failures are named by the new `sign_in_transport`. A read or connection timeout and the whole deadline running out are `chatgpt_transport_timeout` (`transport_timeout`, retry); other I/O failures are `chatgpt_transport_unavailable`; an answer past its bound is `chatgpt_response_too_large`. A malformed stream uses the core's code, class and next action (`provider_rejected` for bytes that are not UTF-8, `malformed_payload` otherwise).
- `ChatGptException` carries the next action (`retry`, `diagnose`, `usage`, …) besides the code and class.
- The timeout text "ChatGPT did not answer within the time limit. Try again later." is added (before, "the connection was interrupted").
- The bytes sent (body, `Authorization`, `Accept`, `Content-Type`) and the URLs are the same as before. Android still sends no ChatGPT Vision request.

## 2026-11-14 "Sign in with ChatGPT": the connection view and the publishing draft from the shared core

The author's decision (show the connection state as Web does; the wording tables stay in the hosts) makes this step 2.

- Connection screen: what is shown and what can be pressed is the shared core's `sign_in_connection_view` answer.
  - Each registration shows its status, and reauthenticate, allow plan usage, sign out and delete appear on registrations that are not chosen as well. A usage limit offers "Check usage and retry" (the core's `resume`, as Server's `/retry`).
  - The actions at the top gain "Check connection" (reads the saved registrations again and clears the last failure).
  - The notice (`chatGptPlanDescription`) always heads the card, and the status line appears only for the last failure code. The first-time "You're using your ChatGPT plan" dialog is removed (the author's answer: "remove it, as on Web").
  - "Open model settings" appears, with its guide text, only when the chosen registration is connected and allowed the plan. `canUsePlan` reads the same answer (`guide`).
  - A registration whose sign-in never finished (a provisional one with no `sub`) is listed apart, as "Reauthenticate (client id)".
  - Signing out still asks first (the core's `confirm`); deleting keeps its two-step confirmation.
  - The status next to a ChatGPT model while drawing is unchanged.
- Choosing the published models: the rows, the draft, what can be pressed and the saved body are the shared core's `sign_in_publication_draft` over the `sign_in_publication` rows. Saving sends every model's purposes and publishes in the list's order (as Web). The assessments come only from the `sign_in_publication` rows (the bundled catalog's rows replaced by measured records, built by one function, `SignInServices.chatGptAssessments`, for both the saving policy and the screen). Only the models in the person's own list are shown.
- Unchanged: the sign-in procedure (authorization in Chrome, the token exchange), sending and saving, and failure codes.

## 2026-11-14 "Sign in with ChatGPT" first in the lists, its name from the shared core

The author's instruction ("put ChatGPT first in model settings and model selection on web, Swift and Android"; first of all, before the on-device models) and the official name (Japanese 「ChatGPT でサインイン」, English "Sign in with ChatGPT", abbreviation "SIWC") change Android as Web, Server and Swift.

- Order: the "Sign in with ChatGPT" group comes first in model selection (the service chooser), model settings and the drawing-model choice list. The shared core's `provider_groups` (`model_catalog_json`) sets the order. The other groups keep theirs (the on-device models before the services; "Add a service" and the on-device LiteRT at the bottom of model settings). The card that starts the sign-in, shown while not signed in, also comes first in model settings.
- Name: the connection's name is read per language from the core's sign-in service descriptor (`sign_in_services`). The `chatGptPlan` string and the two provisional ChatGPT provider rows (`displayName = "ChatGPT"`) now share one construction (`SignInServices.chatGptProviderSetting`).
- Wording: the not-connected failures (`chatgpt_not_connected`, `chatgpt_session_required`) read "Sign in with ChatGPT."; `chatgpt_reserved_provider` and the sign-out confirmation name the connection "Sign in with ChatGPT". Text about the user's subscription plan itself ("your ChatGPT plan allowance", "Using ChatGPT plan") is unchanged.
- Unchanged: the id `chatgpt`, model names `chatgpt:…`, failure codes, sending and saving. "ChatGPT plan" in the sections below stays as the records of the screen names of their day.

## 2026-11-13 "Juxtapose" and "Autonomous refinement" leave the work-editing menu

The author's decision ("reduce the menu to ten items", "remove them from all three apps") removes both, as on Web and Server. The refinement items go from 11 to 9 (Android has no "Change the composition shape").

- Removed: the juxtaposition dialog and its sentence choice, the autonomous refinement dialog, its run and its entry in the running row, the Vision model chooser only those two used (`VisionModelPicker`), the path that redoes only the laws stage (`saved_laws`), the path that sends a saved SVG to Vision as a 768×768 PNG (OpenAI-compatible, Gemini, Anthropic, ChatGPT plan), and the JNI calls `juxtaposition` and `autonomousRefine`.
- Kept: the readers of older records (the `laws_change` kind label; an edge's `ai_move` and `juxtaposition` fields stay saved and the lineage reads them as before), and whether the drawing model serves Vision (the description run's and the batch's review).
- Nothing saved on the device is deleted. `files/autonomous-refinement-runs.json` and the setting row `autonomous_refinement_settings` stay, unread.
- This replaces the sections below on autonomous refinement (2026-10-21, 2026-10-18), juxtaposition (2026-10-20), the Vision model chooser (2026-10-24) and the PNG paragraph of Vision advice.

## 2026-11-12 The screens that choose a model show no evaluation details

The author's instruction ("abolish every float shown while choosing a model", "remove the display on Android too") follows Web, which removed its floating evaluation card and tooltips. Android has nothing floating; it showed the same content inside each card, and that is what goes.

- Choosing the drawing model (the model list in settings) and the Vision model (juxtaposition, autonomous refinement): no recommendation lines, mean seconds, estimated cost, speed label or comment. The Vision card also loses its LLM and Vision purpose badges. The name, stars and status labels stay.
- Choosing the published models (administration): the note under the LLM and Vision buttons ("A purpose framed in red …", and for a ChatGPT plan "A greyed purpose is not selectable …") is gone (the author's choice). The recommendation, mean seconds, cost and comment are still read under "Model details ▸".
- This replaces "the drawing model chooser's details are unchanged" and "a note … is shown" in the 2026-10-26 sections below, and "the LLM and Vision purpose badges and the catalog's figures" of the 2026-10-24 section.

## 2026-11-07 Room schema 15: a work's large columns in their own table

A work's `score_json`, `display_svg` and `render_metadata_json` move to `history_payloads` (one row per `history_items` row, by id). Queries that read a whole work join the two tables; the list, star, trash and thumbnail queries read the small `history_items` alone. Saving and deleting a work write both tables in one transaction. The migration does not change any value. The single `starred` and `trashed` indexes (the head of the composite ones) and `render_hash`/`render_hash_short` (used only by a lookup nothing called) are dropped; the thumbnail path, lineage parent and variation id gain one each. The empty `color_catalogs` table is dropped. At start, the stored state of ended executions (completed, failed, cancelled) is removed, except the newest one and any written in this process; `needs_user_edit`, which can still be continued, is kept.

## 2026-11-02 Color catalog reading and choice

Automatic selection from a description receives the drawing seed and records the reading and choice prompts separately. Work information shows the selection method, color reading, and items dropped because they were absent from the description. Fixed catalogs and image selection do not retain a description catalog seed, and a child does not inherit the reading record. The Room version is unchanged.

## 2026-11-18 Cleaning documents without works

When candidates are discarded, a work is permanently deleted, or the app starts, it cleans documents without a linked work together with their acknowledgments and execution records. Active documents and their parents, restored executions, and records written after process start are kept; startup removes eligible leaves first. While a document forked from it remains, a document keeps only its row: the description and DDL are emptied (`source`, `description`, `ddl_digest` and `authority_digest` empty, `document_json` `{}`) and its acknowledgments and execution records go (2026-12-25, as the Server). Startup also empties what earlier deletions left, does not write an empty row again, and removes it at a start after its last fork has gone. The saijiki and plugin-name migrations do not read empty rows. Permanent deletion checks other works and the revision, and removes the work's history link too. Cleanup is transactional and failures are logged.

A permanently deleted work is not offered at startup as a drawing that was never saved (2026-12-25, `PermanentDeletion.kt`, `DraftCleanup.kt`).

- When one run saved two works, one on the way and the completed one, the result is the same in either order. Deleting the work at the revision the run reached removes the run's execution record unless another work is at that revision, even while the one on the way stays; deleting the last work removes the document. A run written on past its save, and its document, stay.
- While a work at the same revision stays (a child with other colors or touches), the document and the execution stay. A completed run is not offered at startup when a history link names the same document at the same revision.
- Putting away a completed drawing that was not saved removes its execution even while another work uses the document.
- History links left by permanent deletions before 2026-12-11 hold the description and the DDL. The last step of the startup cleanup removes those without a work under the same rules, and waits for the next start while the execution is in use.
- While a drawing forked from a work is stopped before its first commit, the parent document keeps its row and only its text is emptied: the commit asks only that the row is there. Executions from earlier starts that never committed and are not restored, those that failed or were cancelled before their first instructions among them, have no document; startup removes their execution records alone, except the newest.

## 2026-11-01 Saijiki v3 / render engine 95

History migration prefers its saved instruction_lang_resolved, then the work's saved config language, then the app's shared DDL language detection. Missing language metadata must not leave retired English tools unmigrated by treating the text as Japanese.

Definitions returned by the core as `recovered_definitions` are deduplicated into the work's existing fork-context `config.definitions`; catalog locks move only when their original digest matches. No new definition field is created on variation documents.

Before reading works, `SaijikiMigration` moves saved v1/v2/v3 records in one transaction, retaining earlier markers and recording `saijiki_v4_saved_records`. Editionless documents use the v1 core entry; v2 and v3 documents use their respective entries, along with any definitions in the same unit. V4 stays unchanged and other editions are refused. History and definition-only units use v3 when its marker exists, otherwise v2 when its marker exists, otherwise v1. Exceptions roll back all writes; refused units stay intact and are listed alongside document approximation locations and definition approximation reference locations (`approximated_ref_records`) in `files/saijiki-v4-migration.json`. Execution snapshots are discarded; Scores, SVGs and descriptions are preserved.

Definitions come from a complete matching lock in the same variation, then a unique Nature definition bound to the same name/version/digest in another context, then the core's historical fallback. Link locks move only on `(qualified_name, version, old_digest)`.

DDL and history exports carry `saijiki: inku.saijiki.v3`. V2 imports (including missing edition) migrate definitions to obtain original digests, then migrate document and definitions together. Other editions and core refusals use the invalid-file notice; successful changes show their count. Plain DDL is current-edition input. Current tools are silverpoint, pencil, pen, chalk, oil pastel, gouache, watercolor, oil paint, painting knife, etching and computer. Saved Scores using the six retired tool values remain readable.

This directory is the Android workspace for the native standalone app and is
tracked by Git. Local-only artifacts, device IDs, downloaded models, logs, and
secrets must remain outside tracked files.

Last updated: 2026-10-27.

## 2026-10-27 Draw in words

The studio and batch conditions default to drawing in words; selecting it turns sketching on. It is unavailable for on-device LiteRT, which uses the plan route. Composition, laws, and colors are optional for drawing in words and always run with the plan route. The route and composition are not persisted as settings; opening a work restores them from its record. The stroke-limit switch is in the drawing conditions.

Model, color catalog and canvas names appear beneath their heading and change action. The drawing route is a segmented control; steps and options use switches with drawn on, off and lock marks. The flow lists each step separately, with optional steps in the accent color and the endpoints subdued. Wording comes from the Japanese and English language packs.

The shared core receives `read_and_draw`, source labels, sketch and optional composition. When the published drawing model serves Vision, it reviews the instructions beside a PNG of the drawing. Reading, rounds, composition and colors are saved as `description_ddl`, and the reading text is the work's sketch. The Room schema is unchanged.

## 2026-10-27 DDL title lines (DDL 27) show as headings

A line that, without the spaces around it, is wholly `「name」`, `"name"` or `“name”` is a title and draws nothing (the shared core's `ddl_title_lines` and `without_ddl_title_lines` are called through JNI). The DDL editor and the ranged DDL view set a title line in bold and colour no word in it. The vocabulary bar's detected words come from the DDL without its title lines. The drawing and the Score are the same as for the DDL without titles.

## 2026-10-26 Model settings lead with the model selection

At the author's instruction ("the model selection is what is used most often; lay the UI out for that"), the model settings follow Web's model settings (`ModelAdministrationSettings`).

- Order: the services (the ChatGPT plan among them), the ChatGPT plan connection prompt (when not connected), Add service, then the on-device LiteRT models, which moved to the end.
- Connection card: the service ID and API key state show under the name (Web's `model-provider-choice-meta`). It leads with "Models visible to users", "N models visible" and a filled Model selection button, with the visible models below in an LLM row and a Vision row. The base URL, API key and service deletion are folded under "Connection settings ▸" below a divider (Web's `model-connection-details`). The on-device LiteRT card has no URL or key to set and cannot be deleted, so it has no such fold. The ChatGPT plan card also leads with its model selection; its account screen opens from "ChatGPT plan ▸" at the bottom.
- Model publication picker: a dialog of nearly the whole screen (96% wide, 94% high). From the top: search; fetch, select all and clear; "Showing x of y models"; the list; and at the bottom "N models visible", "Unsaved changes" when anything changed, Cancel and Save (Web's `model-picker-footer`).
- Model rows: each model sits in its own frame (Web's `model-picker-entry`), framed and tinted when chosen for publication. The name, ID and labels always show; the recommendation, average seconds, estimated cost, comment and Ollama Cloud's access check are folded under "Model details ▸". The drawing model chooser's details are unchanged.
- LLM and Vision toggles: a pressed one is filled and ticked ("✓ LLM", bold), an unpressed one only outlined ("LLM"). Material's `FilterChip` differed only by a pale tint and did not show clearly which were chosen (the author).

## 2026-10-26 A purpose that gave no response can be chosen, framed in red as not recommended (withdrawn 2026-12-05)

Withdrawn at the author's instruction (2026-12-05, catalog 4.2.0). The idea of a purpose measured without a response (`unsupported_purposes`, `allowed_unsupported_purposes`) is gone from every host. What a model is offered for is decided by its `purposes` alone: no red frame, no "Not recommended (no response when measured)" note, and no ordering of such models after the others. A saved row that still carries either key is read with the key dropped. The shared `model-catalog-cases.json` no longer holds an `unsupported` answer, and the `Dimens.notRecommendedFrame` token is renamed `Dimens.selectedFrame` (2dp), now used only for the selected model card.

## 2026-10-24 The camera with a ChatGPT plan

The camera's model choice also lists the published ChatGPT plan models (as for every connection, those serving both LLM and Vision). A photo taken with a ChatGPT plan model is drawn by the shared core's image run, as with a remote Vision model. The image stages (`select_image_catalog`, `write_image_ddl`, `review_image_ddl`) pass `prompt.images` and the images' `data:` URLs to the shared core's `chatgpt_request`, as the server's Image tab does, sending the photo (for the review, the photo then the review drawing) as `input_image`. The answer limit is the other stages'. The run pins the author's connection when it starts; when the plan cannot be used the camera stops before the capture with “Not ready to capture”, the same readiness check as other connections. The rule that refused a ChatGPT plan model before the capture, and its message, are retired.

## 2026-10-24 The camera draws through the shared core's image run

A photo taken with a remote Vision model is drawn by the shared core's image run (SPEC §12.6.6). It skips the observation, the poetic description and writing the instructions from a description: the one chosen model writes the DDL from the photo, reviews it beside a drawing of it, and the result is committed as a DDL edit. With the color catalog on automatic, the catalog is chosen from the photo first. The work is DDL-authoritative and has no description (description-locked); 写生 and Wild are not used. An on-device model (LiteRT) has no way to be sent the photo with a DDL request, so it keeps the observation, poetic description and the route that writes the instructions from that description (the author's choice, 2026-10-24).

The photo is prepared by the core's rule (`image_input_policy`, `image_canvas`: long side 1568, JPEG quality 90, at most 4 MiB): oriented, any transparency set on white, scaled to the sent size and encoded as JPEG. The paper is the registered format nearest the photo's ratio (`nearest_format_id`); the DDL's first sentence declares the photo's ratio and the drawing is fitted (contain). Writing and reviewing answer within the shared core's `answer_budget` (16384 tokens, the default of the server's `image_max_tokens`); choosing the catalog keeps the 2048-token limit of fill the plan (`stage1_max_tokens`). The review drawing is the core's SVG (`image_review_svg`) drawn with the work's own colors, seed and paper, rasterized to the requested size as a PNG and sent after the photo. When it cannot be drawn, the core receives `image_review_undrawn` and commits the DDL as written.

The photo and the review PNG are held in memory only while the run writes; the snapshot, Room and logs receive only their references (type, size, SHA-256, length). A run whose image is gone, for example after the app was stopped, is cancelled without sending (`image_missing`). The committed run's `image_ddl` record (sent image reference, declared ratio, nearest paper, rounds, the DDL before review, the review drawing's reference, dropped lines) is saved in the work's render metadata, and `input_provenance` names the route `image_ddl_to_pipeline` (output mode `ddl`). The Room schema is unchanged. JNI gains `imageInputPolicy`, `imageCanvas` and `imageReviewSvg`, wrapping the uniffi functions without changing the core.

Development shows “Preparing your photo”, “Writing the instructions from your photo”, “Finishing the work” and “Saving your work”. A draw-only retry writes again from the kept photo. Stop reasons gain “instructions could not be written from the photo” and “the instructions written from the photo drew nothing”. Headless `input_mode=image` takes the same route with a remote model and writes `timings.json` and `image_ddl.json` (references and rounds only).

## 2026-10-23 Canvas declarations and fitting

For DDL 26, DDL engine 70 and render engine 93, only a new direct-DDL start without a parent sends `declare_canvas: true`. Edits and redraws of saved works leave it false. When a model writes the instructions from a description or a picture, the core adds the declaration itself.

Drawing DDL, editing a saved work's DDL and drawing new DDL use Web's question when the declared ratio differs from the current paper: “Fit it in”, “Draw to this paper” and “Cancel”. An untouched saved DDL without a declaration uses its recorded paper ratio. An unknown or equal ratio needs no question. Cancel keeps the text and editor open without starting a drawing or save. Ordinary DDL compilation sends `compiler.host.canvas_fit: "contain"` only for fitting. A choice that changes an existing execution's settings starts a new execution under the saved policy.

Fitting an untouched saved work sends its saved Score, recorded paper and target paper to the shared `saved_variants` action `fit_render`. The returned Score is drawn without changing its version and saved as a `canvas_fit` (Fit) child, preserving the DDL, colors, seeds and Wild setting. No new DDL compilation or model request occurs, and the parent's description lock is inherited. Saving verifies the parent, Score, DDL and derivation record against the core result; the ordinary replay guard still rejects a changed Score.

Saijiki displays aspect ratio as the eighth and last item of the generated grounds group, with 16 groups, 110 displayed words and 220 recognized surfaces across both languages. It adds no separate group or color, preserving the existing colors, including relations. The example is `Aspect ratio 16:9.` / `画面比16:9。`, following the DDL language. Parsing and drawing semantics remain in the shared core.

## 2026-10-23 Saijiki brushmarks and the sweep explanation

Brushmarks follows sweep in the surface group, with Web's Japanese and English explanations, example DDL and preview. The sweep explanation and drawing show each pass as one film at 0.6 of the tool opacity. The brushmarks drawing overlaps individual bands at 0.5 opacity without a filter. Explanations follow the UI language and examples the DDL language. The screen retains 16 groups and now shows 109 words, recognizing 218 across both languages. Group colors stay the same. Word meanings and targets follow the shared core's DDL 25 and render engine 91; Android adds no drawing semantics.

## 2026-10-22 Saijiki fineness and underlayer

Following the generated Saijiki's 16 groups and 108 words, the four fineness words (fine-grained, coarse-grained, packed and sparse) and underpainted show Web's Japanese and English explanations, example DDL and comparison drawings. Explanations follow the UI language and examples the DDL language. Each drawing has default stipple on the left and the selected word's effect on the right; underpainted lays light dots over the tool's color. Two group colors are inserted for fineness and underlayer, preserving the earlier colors of the existing groups after handling. Word meanings, targets and rendering follow the shared core's DDL 24 and render engine 89, with no Android semantics or changes to the generated table.

## 2026-10-21 Move autonomous refinement to the shared core's laws and juxtaposition moves

Autonomous refinement in the work menu uses the same `inku.autonomous-refine.v1` as Server and Web, through JNI `autonomousRefine`. Android sends, draws and saves locally, without calling the Server API. Only the shared core chooses the next move, when to stop, the visible-difference gate and the child's edge record. This replaces the Vision method described under October 18 and 17 below.

- Choose 1–10 moves (default 5), at least one of laws and juxtaposition, and a direction of at most 1,000 characters after trimming. Choose one model with Juxtapose's Vision-purpose model picker; sentence selection, the sends that write the instructions, completion and the laws stage all use it. The interface language is the run's language. Wild follows each parent unless overridden. A parent without a drawing cannot start a run.
- A laws move sends the saved parent's DDL and description, configuration, seeds, colors, aspect and limits, and its `placement_record`, `laws_layers` and `laws_basis`, to the shared pipeline's `saved_laws` start. Neither the sends that write the instructions nor the composition reading are repeated. If the parent's saved configuration has `colors`, the color stage follows the laws stage; otherwise it does not (author decision, 2026-10-21). Direction is passed unchanged from the core. The child is description-locked, with kind `laws_change` (label "Laws"). The post-send reasons `laws_refused`, `laws_compile` and `laws_unavailable` are failed attempts; other refusals are unavailable attempts reported to the core.
- A juxtaposition move uses the existing juxtaposition to choose four sentences. It excludes the core's exclude list and sentences already added in the lineage, reuses the turn's answer when reuse is true, and draws from the joined description at rank. Kind is `description_edit`; the edge keeps `edited_from_history_id` and `juxtaposition`.
- The core measures the child's SVG against its parent and writes `ai_move` (and `juxtaposition` for that move). Only a kept child becomes the next parent. Every child is saved in the lineage only. On completion, stop, failure or interruption, only the last kept child is shown in ordinary history. A stop overlapping a save finishes the saved child's record before stopping.
- Only one run can run at once. Auxiliary progress is written atomically to the app-private `autonomous-refinement-runs.json`. The work database and lineage edges remain the work's authority; its schema is unchanged. Closing the dialog leaves the run going. On startup a remaining running run becomes interrupted and its last kept child is shown in history.
- The dialog follows Web's order: title and help, held-work note, model, moves to take, move count, Wild, direction, Start. While running it shows the turn, attempts with a thumbnail, kind, outcome, visible difference, sentence or main law and refusal reason, plus the continuation note and Stop. Afterward it shows the ending and Open the last kept child. The existing setting `autonomous_refinement_settings` remembers the previous count, kinds, direction and model.
- The old Vision-driven choice of color catalog or layout, its wording and settings are removed. Historical edges with `autonomous_refine_mode`, `vision_model`, `vision_observation` and `vision_next_direction` remain readable and unchanged. The visible-difference gate judges no quality: saving, starring and choosing remain the author's decisions.

## 2026-10-21 The laws stage and the color stage of drawing from a description

Following the author's "support the current drawing engine", drawing from a description now passes, after the composition reading, through the laws stage (`choose_laws`, root `SPEC.md` §12.6.4) and the color stage (`choose_colors`, §12.6.5), as on Server. The shared core owns the two stages' prompts, answer checks, re-requests and fallbacks; Android owns only the host side.

- Configuration: a new work's configuration gains `laws` (empty) and `colors` (the run's render seed as a decimal string), as Server's `default_manifest`. They are added only when the configuration reads the composition, so an on-device model is never asked for them. A run from a saved work keeps its saved configuration; when it has `colors`, only the seed becomes the run's. A child of an older work without the stages does not gain them.
- Paint names: when the configuration has `colors`, each color catalog's resolved `palette` gains `paints`: the catalog's names of the observed paints in their order, Japanese when the instruction language is ja and English otherwise, null for a paint the catalog does not name (Server's `_paint_names`).
- Sending: both stages go to the drawing model; their answers are tagged `laws_chosen` and `colors_chosen`. The ChatGPT plan sends them too. Their time and failures are recorded under the `laws` and `colors` stages, apart from the sends that write the instructions (`stage1`).
- Sent prompts: a run records the stages `sketch, stage1, composition, laws, colors, stage2`, and the laws and color stages keep the message they sent. The work information's sent-prompt view shows "Laws stage" and "Color stage" after Composition and before Effects, in the same form (system prompt and sent message).
- Running label: "Choosing the laws…" during the laws stage and "Choosing the colors…" during the color stage (Web's `stageChoosingLaws` and `stageChoosingColors`).
- Laws records: a run that applied laws saves its `laws_layers` and `laws_basis` in the work information, as `placement_record` is saved. A child drawn without a run (color arrangement, support, touches, redraw) keeps its parent's records. A child drawn from DDL (a DDL edit, Change the layout) hands its parent's records to the run it starts, as on Server, and Change the layout passes `laws_layers` to the core's `recompose`. No screen reads the records yet.
- Removing the main layer and choosing the ground, 2026-10-21: new laws records have a null `main_layer`; Android saves it and passes it to autonomous refinement's `ai_move.laws` as null. Existing records keep their stored layer numbers. Target layers and an optional `ground` when the description names no ground color follow the core's response schema. Android chooses neither a main layer nor a ground itself, and saves the instructions the core returns, including the background sentence.
- Autonomous refinement and its laws move (`saved_laws`) follow the section above dated the same day.

## 2026-10-20 Choosing LLM and Vision use in the model settings

At the author's instruction, as in Server's model administration, each connection's Model selection now lets the author choose whether a published model is used for LLM, for Vision, or both.

- Each model row in Model selection has LLM and Vision toggles. They start at the purposes chosen before, or the catalog's when none were chosen. Turning both off unpublishes the model and turning one on publishes it (Web's `toggleModelPurpose`); checking a model whose purposes are empty restores the catalog's.
- The choice is kept in the app setting `model_purposes` (`{"<connection>": {"<model id>": ["llm", "vision"]}}`); the database schema is unchanged. The ChatGPT plan's published models are kept the same way under `chatgpt`.
- A connection card shows its published models in an LLM row and a Vision row, as Server's summary does; a model used for both appears in both. The on-device connection keeps its single row.
- The purposes shape the lists: the drawing model chooser and model inspection offer the models used for LLM (Server's `drawing_catalog`), and the Vision chooser of Juxtapose and Autonomous refinement the models used for Vision (`vision_catalog`); the Vision cards' purpose badges follow the same choice. The camera's model chooser offers only the models used for both LLM and Vision, because the camera reads the photo and draws with the same model. On-device models carry no purposes and are unchanged.

## 2026-10-20 Juxtapose in the work-editing menu

Web's Juxtapose (root `SPEC.md` §7.8) now reaches Android. It waited, by the author's decision, until its rules were in the shared core. Which sentences are offered, the prompt, how an answer is checked and how the chosen sentence is joined belong to the core's `inku.juxtaposition.v1` (`inku-pipeline/src/juxtaposition.rs`). Android decides which works lend a sentence, sends the work's image to Vision and draws the child.

- Menu: Juxtapose follows Change model in the work-editing menu. A work with an empty description (drawn straight from DDL) does not show it. A work drawn from its DDL (description-locked) shows it disabled with the reason below. The reason says what Web's `descriptionLockedReason` says, and names this menu's Change the description, in place of Web's Describe tab, as the way to start again from the description; the lock is read when the menu opens, and the entry stays disabled until it is known.
- Sources: the device's works, leaving out those in the trash, those kept only in a lineage, those with an empty description, those starting with `[demo] `, description-locked ones and the work itself. Labels (a leading number and a bracketed note) are removed by the shared `pipelineDescription`. Android keeps no display label or comment, so Server's "DDL" label is the empty description, its "[demo]" label is the input's prefix, and no "test data" comment is read. The lineage's descriptions from its root to the work and the sentences its edges record (`juxtaposition.sentence`) go along for the core to leave out. At most 400 (Server's default) are offered, with no setting. The seed is a fresh 64-bit random number per request, sent as a decimal string.
- Asking: the work's image becomes a 768×768 PNG and goes to Vision with the core's prompt (temperature 0.35, at most 1200 tokens, action `juxtaposition_vision`). An answer the core refuses is sent back once with the reason; a second refusal is an error. Fewer than four candidates send nothing. The answer is checked against the stored description with its labels, so that the child keeps the author's labels.
- Dialog: laid out as on Web: the description, the Vision model that picks, "Four picked from {count} sentences" with each sentence and reason, and, once one is chosen, the description with the sentence. While waiting it shows the elapsed time and Stop. Pick again asks again leaving out every sentence the dialog has shown. The Vision model is the one Autonomous refinement uses; choosing it in either place changes both, and it lasts while the app runs. The wording is Web's `juxtapose*` keys in both languages.
- Vision model chooser: Juxtapose and Autonomous refinement use a chooser shaped like Web's `ModelCardPicker` (`purpose="vision"`), replacing the plain drop-down at the author's instruction. The button names the chosen model and its connection, or says "Not in the list". Opening it lists cards under each connection's heading: selectable models first, then by Vision recommendation, then by name. Each card shows the Vision stars, the model's labels, the LLM and Vision purpose badges (a purpose it cannot be chosen for, not offered or measured not to answer, greyed out) and the catalog's figures. A model with a label that keeps it from publication, or one that answers neither purpose, is shown greyed and cannot be chosen (from 2026-10-26 one that answers neither can be chosen; one that does not answer Vision is framed in red and placed after the others). The models are the published ones offered for Vision, as Server's `vision_catalog`; on-device models are not among them.
- Drawing: Draw with this description closes the dialog and draws the child with the lineage on screen, as the sketch redraw does; the lineage's running row shows the progress and Stop. Web keeps its dialog open while it draws. `derivation_kind` is `description_edit`; the metadata is `edited_from_history_id` and the same `juxtaposition` field as Web's `juxtapositionMetadata` (`sentence`, `history_ids`, `rank`, `reason`, `position`, `candidates`, `model`). Wildness, colour catalog, canvas and sketch state are the parent's; the description changed, so its sketch is asked for again.
- Tests: the shared table `server/tests/data/juxtaposition-cases.json` — its 36 same, join, gather, check and prompt rows — crosses Android's call into the production core. Its 13 first_sentence and language rows have no action of their own; the core uses them inside gather.
- The database schema is unchanged.

## 2026-10-18 Random autonomous refinement retired

By the author's decision (no feature that rolls the dice on its own), a work's "Autonomous refinement" no longer offers the random method. The source of truth is "Autonomous refinement methods" in the root `SPEC.md`; this follows Web's `cc0972a71` and supersedes "random or Vision" in the 2026-10-17 section.

- No method is offered. The Vision model and the direction are always shown, and starting needs a Vision model.
- Each generation's element is Vision's `suggested_kind`; an element that is not allowed falls back to the first allowed one. Nothing draws it at random.
- For a work with an empty description (drawn straight from DDL), Vision receives the saved instructions in place of the original text, as on Web and macOS.
- New generations record `autonomous_refine_mode: vision` only. Generations made with the random method keep `random` and stay readable.

## 2026-10-18 Experimental 3D view of a work

> Today's screens have no way into 3D.

At the author's request the experimental 3D view of Web and macOS now reaches Android. The shapes are drawn by Web's viewer build (Three.js, Worker, WASM); Android does not rebuild it and only connects it in a WebView. The sources of truth are `experiments/ddl-3d/README.md` and its protocol `inku.ddl3d.v1`.

- Distribution: on every build the Gradle task `syncDdl3dViewer` reads Web's registration `web/src/lib/features/experimental-3d/installation.json` and copies the registered `web/static/experimental/ddl-3d/<build>/` unchanged into generated assets (`ddl3d/`), with the registration and the shared parent page. No copy is committed; a new Web registration arrives with the next build. With an empty `viewerUrl` only the registration is copied and no 3D switch is shown. A JVM test compares the copy with Web's build file by file.
- Parent page: the viewer requires a same-origin parent window, so the native-neutral parent page in `experiments/ddl-3d/host/`, shared by Apple and Android, sits between them. The WebView serves only that page and the registered build's files under `https://appassets.androidplatform.net/` (anything else is a 404; nothing goes to the network). Messages travel as JSON text on one MessagePort per mount. The 15-second deadline is native.
- Input: the work's Score and saved drawing metadata are projected onto the 14 fields of Web's `snapshot()` by the shared core's `ddl3d_snapshot` (JNI `NativePipelineBridge.ddl3dSnapshot`; UniFFI `ddl3d_snapshot` for Swift). Values keep their stored spelling with only white space removed, so a seed above 2^53 arrives as written; an unsafe numeric seed is refused (`unsafe_numeric_seed`) and an input over 16 MiB is `input_budget_exceeded`. Four cases matched Web's implementation byte for byte.
- Screen: the row above a work shows 3D / 2D next to the hash, and the full screen's control row shows the same switch. In 3D the canvas holds the viewer; the swipe and the 2D taps step aside, and the full screen's zoom figure and reset are the viewer's. Preparing shows "Preparing 3D…" with Return to 2D; a failure shows its text with Details, Retry and Return to 2D. Back returns from 3D to 2D. The viewer defaults to Solids. The last selected mode, Solids or Glass, is saved in device preferences and used across works and app restarts. Other view state, such as the camera, stays in memory only for the same input. The viewer has no object selection. The wording is Web's seven `ddl3d*` labels.
- First front view: `initialView` carries the box the picture filled on the 2D canvas (its aspect fitted into the canvas, times the full screen's magnification and move; dp, which are CSS px), so the button seems to give that picture depth where it stands and the whole picture shows, as on Web and macOS. When the full screen has turned the picture on its side none is sent and the viewer fits it by itself. In the full screen the viewer starts below the status bar and camera's safe inset, so its "3D controls" button is clear of the clock; the 2D picture is centred in the whole frame, so the first view is moved up by half the inset to keep it in place.
- The viewer's PNG and GLB saves are read by the parent page from their same-origin blob and handed to the app, which offers them on the export share sheet.
- Third-party notices: Settings → Version has "3D view (experiment) licenses", which reads `THIRD_PARTY_NOTICES.txt` from the APK's copy when opened.
- No database, saved work or 2D drawing changes. No WebView is created until 3D is chosen.

## 2026-10-18 Navigation and the making of a work

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

Fixes for the navigation gaps a code and on-device review found.

- A refinement candidate becomes the parent of a new work only when that refinement is still open and the drawing comes from the same work. Selecting a work clears the candidate mark, so a work drawn from another work is never saved as a child of an unsaved candidate. If the candidate cannot be kept, the drawing keeps its declared parent.
- While a drawing runs (including a batch, the demo, a DDL drawing and the continuation after an approval), moving to the previous, next or latest work and picking a lineage card are refused; selecting used to stop the drawing without a word. Moving through a full screen opened from Works still works and does not stop the run.
- In the full screen, ‹ goes to the newer work and › to the older one, the direction of the swipe to the right and of web's buttons.
- Pressing Paint after editing the instructions by hand asks first ("The edited instructions will be lost"), with Redraw from the description, Cancel and Draw from instructions. The DDL editor's draw button is called Draw from instructions.
- A drawing that runs on the lineage screen (redrawing with or without 写生, drawing from the DDL editor) shows its progress row and Stop there, and its result or failure afterwards. The lineage is read again when a refinement opens and closes, so children saved one at a time appear.
- When adding a service, or saving its name, Base URL, API key or published models, is refused, the add dialog keeps what was typed and says why; the connection card keeps showing the saved values and says why.
- While a proposal waits for approval, Studio in the bottom bar does not drop it; New cancels the run. A run that needs an answer leaves the full screen for the studio, and a full screen does not hide the answer. A stopped run's proposal and its Approve and Decline are taken off the screen.
- A batch line or demo cycle the pipeline stops is cancelled and counted as a failed line, and the batch or demo goes on; the line can be retried by hand or automatically. A line stopped for an approval reads "Stopped: a proposed DDL change needed approval."
- A camera drawing the pipeline stops with nothing to answer (no proposal, no resumable stop) is cancelled and shown as a failed development, keeping Retry from the poetic description and Cancel back to before the capture, with the reason as the detail. A run with something to answer is answered on the studio as before. The captured photo goes only with that capture's approval or resume. The bottom bar is hidden while a failed development is shown.
- The row under a work has Search, which opens the canvas work search (its 2026-10-17 entry sat in a component nothing drew).
- The full screen's ⋯ has Export and Generation info, so a work opened from Works can be exported from there.
- Back from the trash view returns to the works. Moving the full-screen work to the trash removes its refinement entry at once.
- Closing the keyboard lets go of the description field's focus, which brings the bottom bar back.
- Refine and New under a result are disabled while a drawing runs.
- (Retired on 2026-10-24; see “The camera with a ChatGPT plan”.) When the selected model is a ChatGPT plan model, the camera stops before the capture with "Not ready to capture" and a pointer to choose a model that can read a photo (the plan is not a camera Vision candidate); it used to fail right after the shutter with no reason. A readiness failure before the capture is no longer titled "Image processing failed".
- Entering another work's lineage or refinement again from Works (the list or its full screen) makes back return to that screen; the studio draft kept is still the one from before the first work.
- A work entered through Change description can be edited and drawn from its description even when its DDL leads (a refinement child, an edited DDL). Paint on a locked description says why instead of doing nothing.
- The ChatGPT connection a stopped drawing cuts is no longer recorded as a ChatGPT transport failure.
- Signing out of the ChatGPT plan asks first.
- Every action that drops unsaved refinement candidates (closing or backing out of a refinement, Studio in the bottom bar, switching the sub-view, switching to the colour element, closing the tool change) asks "Discard unsaved candidates?" and drops them on Discard. This replaces the tool change's refusal to close until its options were saved or discarded (the author, 2026-10-18). Closing the DDL editor opened on a saved work with edited instructions asks "Discard the edited instructions?"; Discard returns to the saved instructions.
- A long press on a work card no longer toggles its star; only the card's star badge does (the author, 2026-10-18).

## 2026-10-17 ChatGPT plan failure classes and model list in the shared core

The failure class of a ChatGPT-plan code Android raises itself now comes from the shared core's failure table (`chatgpt_failure`), the same table the core uses for the failures it reads; Android's classes are unchanged. A model list is no longer refused whole for an empty or overlong name, and repeated slugs are not removed in the host: the core drops each such row (`slug` over 256 UTF-8 bytes, `display_name` over 512) and Android stores the rest as the core returns them. The core also checks the stream's response and call ids. The table's next actions are not shown on Android screens.

## 2026-10-17 ChatGPT plan bodies and streams in the shared core

ChatGPT-plan drawing and refinement Vision bodies, the reading of their SSE streams, the failure classes and the personal model list now come from shared-core `inku.provider-wire.v1` through JNI (`chatgpt_request`, `chatgpt_vision_request`, `chatgpt_stream`, `chatgpt_error`, `chatgpt_catalog`), byte for byte as Server writes and reads them. At the author's decision, Android receives the whole stream, bounded only by the core's `wire_limit` while it arrives, and the core reads it once; each event and the answer are bounded as the core reads them. Bytes that are not UTF-8 are refused; events and arguments of the wrong shape are `malformed_payload`. A tool-shape diagnosis is logged to Logcat (tag `InkuProvider`) as one `chatgpt_tool_shape` line without text or arguments. `OrderedSchemaJson.kt` is removed.

The host keeps the operation checks before sending (the `chatgpt:` name, the drawing effects, the 768×768 PNG of refinement advice), OAuth and tokens, the session generation, cancellation, the usage-limit pause, HTTP. (Since the failure-table section above, the model list's length bound and de-duplication are the core's.) Host-JNI tests read the 69 `chatgpt` rows of `server/tests/data/provider-wire-cases.json` too.

## 2026-10-17 Provider bodies and responses in the shared core

OpenAI-compatible, Anthropic and Gemini request bodies and response interpretation call shared-core `inku.provider-wire.v1` through JNI `providerWire`. Drawing uses `pipeline_request`/`pipeline_response`; Vision and demo instructions use `text_request`/`text_response`. The core decides URLs, non-secret headers, authentication header names and prefixes, output budgets, thinking and sampling, schema projection and order, body strings, and answer/cut/malformed/HTTP-refusal outcomes. The host sends the returned UTF-8 body bytes without reformatting and adds its key under the named header.

At the author's decision, refinement Vision advice has no tool and extracts JSON from the text answer. Its image remains a 768×768 PNG. Remote camera Vision also uses core text responses without applying LiteRT stream cleanup. Keys, HTTP, timeouts, rate control, observations and on-device LiteRT-LM remain in the host. Gemini returns a `count_tokens` descriptor; Android does not add a preflight HTTP request it did not previously make.

ChatGPT-plan requests and SSE moved in the next stage (the section above). Only the dedicated Vision-advice admission changes to accept no tool; ChatGPT body and SSE formats stay the same. Host-JNI tests read all 246 pipeline requests, 81 text requests and 97 responses in `server/tests/data/provider-wire-cases.json`.

## 2026-10-17 Three saved-work refinements in the shared core

Touch, ground and color-arrangement options and replacements call shared-core `inku.saved-variants.v1` through JNI `savedVariants`. Kotlin only transports inputs and displays or saves responses; it does not copy the tool/ground lists, defaults, sampling, Score replacement or color enumeration. The host supplies a new random 64-bit seed whenever touch options are requested. Refusals retain the core's `detail` unchanged.

An added ground sentence uses the saved instruction language when present, otherwise the shared instruction-language rule. Color indices, cursors and totals use `BigInteger`, preserving both core u64 numbers and larger string integers without rounding. A color child's metadata is the core response's `{color_arrangement_index, catalog_id}`. Touch and ground save-time checks also recalculate through the core. Room schema, migrations and existing saved values remain unchanged.

Host-JNI JVM tests read the shared `server/tests/data/saved-variant-cases.json`. APK packaging, numbering, installation and device UI acceptance are separate work.

## 2026-10-17 Align composition reading, provider resolution and refinement Vision images with Server

**On-device Vision models do not read composition (the author's decision, 2026-10-17).** `composition.read` is `!isLocalVisionModel(modelId)` and remains true for external-provider models. Acceptance on E2B spent about 114 seconds on four composition attempts before falling back to the default reading, so the on-device models return to their former behavior. This is an intentional difference from Server's always-true setting. New runs and forks from saved works use the same rule. The existing shared pipeline retains external-provider retries, answer validation and fallback.

Provider resolution uses an explicit `provider:model`, then a sole enabled provider listing the model, then the user's stage default, using the shared core. `complete_visible_ddl_holes` (completion) uses the `stage2` default; every other request uses the `stage1` default. Confirming a model selection also saves `stage1_provider` and `stage2_provider` in `model_selection`. Older settings derive each provider from its qualified stage model without a Room migration. First-run defaults retain the existing on-device model. An unresolved setting or disabled default never silently switches to the device. ChatGPT-plan routing follows the same order and uses the session reference pinned at run start.

Autonomous refinement rasterizes the saved SVG with its aspect ratio preserved inside 768×768, centers it on a transparent square, and sends PNG. The request MIME is `image/png` and IHDR dimensions are 768×768. Camera JPEG preparation and the on-device photo path remain unchanged.

## 2026-10-17 Work identities, canonical JSON and instruction language in the shared core

`dh1`, `rh3`, canonical JSON, and instruction-language normalization/detection call shared-core functions through `NativePipelineBridge` (JNI). `PythonJson.kt` and the Kotlin hash/language rule copies are removed; lineage canonical JSON also delegates to the core. Kotlin retains only JSON transport that preserves floating-point/integer types and maps saved fields. No stored hash rewrite or Room migration is performed.

JVM tests build the host JNI library and read `server/tests/data/identity-cases.json` and `instruction-language-cases.json` in place. They do not package, number, or install an Android APK.

## 2026-10-17 Saved-work refinement, search and execution details

The saved-work menu adds Change color arrangement, Change ground, and Replay and compare saved Score. Color arrangement uses colors actually visible in the saved SVG and its saved color map to make distinct assignments within the same catalog, excluding the original, eight options at a time. Ground offers named supports other than the current one and changes the saved Score and DDL ground. Generating either kind of option does not save it; a chosen option is saved as a `color_arrangement_change` or `ground_change` child. The parent's saved render seeds and other drawing conditions are retained.

Score replay places the original SVG next to a rendering by the current engine, showing the recorded and current engine versions and both SVG byte counts. An older work without a recorded render seed explicitly marks the preview as provisional with seed `0`. Save replay as a child saves that exact compared rendering as a `replay` child, rechecking its parent, Score, render hash and SVG SHA-256. Retrying the same comparison's save does not make a duplicate child.

Before drawing the next four layout options, checked unsaved options are saved. A failed save leaves the options and checks in place and prevents the new drawing. Opening catalog refinement generates options for every other catalog. Model inspection skips models already drawn, appends new successes to the existing options, continues with other selected models after a model fails, and shows failures per model. Published ChatGPT-plan models that meet the connection conditions are eligible for model inspection. The camera's Vision-model choices still exclude ChatGPT (retired on 2026-10-24; see “The camera with a ChatGPT plan”). Refinement offers Wild Inherit, On and Off: Inherit uses the saved parent's value; an explicit value applies to that refinement.

The Works list also searches UUIDs and their prefixes. Canvas search finds saved works by description text, render hash, description hash or full UUID, debounces input for 250 ms, opens a selected result, and distinguishes clear, empty results and errors. Generation information shows and copies a saved work's UUID, distinguishing an unsaved work. A saved work's prompt view reads the system prompts actually sent for its exact execution, grouped by stage: Color reading, Color catalog choice, Sketch from life, Fill the plan, Composition, Laws stage, Color stage, Completion, Reading, Composition and laws, Writing and Review (`sentPromptStages` in `SavedWorkParityStrings.kt`); sketch from life and Composition also show their sent messages. It distinguishes unrecorded, uncalled and unreadable data instead of reconstructing sent text from the saved source or DDL.

Progress says “Reading the composition…” while `read_composition` runs. Batch drawing retains each original line number, text and drawing conditions so only failed lines can be retried manually. Automatic failed-line retries default to zero and allow 0–5 rounds; stopping a run does not restart it automatically. Saijiki shows a word's explanatory drawing, effect and example instruction, with the effect in the UI language and the example in the instruction language. Model-choice headings show recommendation stars for their purpose using the existing catalog evaluation.

For supported Anthropic Claude models, normal drawing and Vision requests add 8,192 thinking tokens to the answer budget. A pipeline response ending at `max_tokens` is rejected and diagnosed before accepting even an apparently complete tool input or JSON body.

Autonomous refinement on a saved work lets the author choose Random or Vision, 1–10 generations, allowed color-catalog and layout changes, and inherited or explicit Wild before starting; merely opening it draws nothing. Every generation starts from the preceding saved work's DDL. Intermediate generations are saved for lineage only, while the last child also appears in the normal Works list. Random chooses from the allowed elements. Vision sends a 768×768 PNG of the current work to the selected Vision model and receives an observation, a next direction and a suggested allowed element. Empty advice fails; an element outside the allowed set falls back to its first element. The dialog shows progress, observation, next direction, stop and failure. Only the dedicated Vision-advice request attaches an image through existing connections and the ChatGPT-plan session pin; this does not enable images for ordinary pipeline requests or add ChatGPT to camera model choices.

## 2026-10-14 Change the touches

At the time of this addition, the saved-work menu placed Change the touches after Another catalog. Its separate dialog offers Same tool for every sentence by default and A different tool for each sentence. Opening draws nothing; Make four options draws four in the chosen mode. Pressing it again discards the options shown and draws four new ones. Uniform options use the drawing tool's name; per-sentence options show a number and each sentence's change. Unsaved options must be saved or discarded before closing; discarding keeps works already saved.

Options and replacements call shared-core `saved_variants` (`inku.saved-variants.v1`), which uses `retouch` internally. The core supplies eligible sentences, twelve tools and the tools actually drawn by the saved Score's source_instruction owners. Only the corresponding instructions' weight changes. Placement, color, ground, canvas, seeds, Wild and drawing policy remain the parent's, and plugin-owned instructions stay intact. Only the core's rewritten and verified instructions are used. No model is called.

Saving redraws from the parent and the chosen tools, recording `tool_change` and `{tool_mode, tools, changes}`. A managed child keeps its own DDL authority and the parent's fork context in a dedicated transaction. The existing same-source/Score replay guard stays strict. Room schema and migrations stay unchanged. This operation is separate from retired Touch and word-derived seeds; adjustment still has the two color catalog and layout elements.

## 2026-10-14 Remove touch refinement

At the author's decision, refinement no longer changes touch with words. After reading was removed on the same day, its two elements are color catalog and layout. The words field, word-seed plan and dedicated messages are removed. A saved `touch`, `reading` or `variation` selection displays layout without deleting the old setting.

New drawing requests and execution options omit `seed_text` and do not derive a seed from words. Saved works replay with their stored `render_seed`. Historical `seed_text` remains in generation information and saved records; saved `touch_change` lineage edges and their Touch label remain readable. Room columns, schema and migrations are unchanged. At the time of this removal, Android had no autonomous-refinement screen, execution entry point or Vision-advice `enabled_kinds`.

## 2026-10-14 Remove reading refinement

Remove Another reading from refinement and Edit drawing parameters from the work menu. Another composition and Another catalog open the same saved work's existing refinement workspace; opening makes no drawing or save. The remaining elements are color catalog and layout, with layout as the default. Color candidates replay the parent's saved Score in another catalog without writing the instructions from the description again.

New drawing requests and execution options omit `interpretation_seed`, and allocate no such identifier. Saved `reinterpretation` lineage edges and their Reading label, and a work's recorded `interpretation_seed` in generation information, remain readable. Description editing and model comparison keep their existing drawing entries.

## 2026-10-13 Canonical model information and labels

The shared core `modelCatalog` supplies provider definitions, settings normalization, updates and validation, model references, list refresh, purposes and access decisions. Room sends encrypted key strings through the core unchanged. The host supplies the on-device model assets. Android additionally restricts remote URLs to HTTPS or loopback HTTP. ChatGPT plan registration remains separately managed.

`core/crates/inku-pipeline/data/model_catalog.json` (`inku.model-catalog.v2`) is the model-information
source. The shared core embeds it, and Android receives the catalog, labels and selection decisions through JNI `modelCatalog`. Android
commits no duplicate evaluations, candidates, initial published models or label wording.
Startup preserves existing publication choices. ChatGPT-plan evaluations also come from
`providers.chatgpt`; personal offerings and publication choices remain within their registration.

Model management shows five folds in label-table order, with counts, initially closed. Every
label appears in rows and descriptions: blocking labels use the warning color and publishable
labels use subdued color. The last label determines the fold; core `selection` decides whether a model can be published or selected. Core sort keys order names with the same collation as Web. No remaining purpose adds `no_response`
(publishable from 2026-10-26, still in the warning color);
models without measurements carry no such label and stay in the ordinary list. Management and drawing
model selection show the available recommendations (LLM, Stage 1, Stage 2, Vision), average
seconds, estimated USD costs and comments from the source. Missing values are not invented.

A refetched list adds `eol` to missing models and removes it from models offered again.
Previously seen models remain visible. The paid-plan-only label was dropped (2026-12-05), so neither a successful
request with this installation's key nor a 402/403 changes any label. There is no per-model check button:
refetching the list of a provider that must be asked (Ollama Cloud only, decided by core `access_enabled`) asks
`/api/show` once for each offered model, up to the provider's concurrency limit, with no key and no model call.
A 410 records the retirement date and adds `eol`; any other status or transport failure leaves
labels unchanged and the refetch goes on. There are no automatic mass probes or measurements besides that. Observations live
in existing `app_settings` and are invalidated by key or connection changes; they never
modify canonical evaluations. No Room table or migration is added. Acceptance uses the
15 shared cases and the Pixel 9 display check.

## Generated-SVG ceiling (I-375)

> Today's screens have no limits page. A saved limit still takes effect.

Settings → Limits stores an integer ceiling from 1 to 32 MiB on the device, with 12 MiB as the default and recommendation. Cancel and restoring draft defaults do not apply changes until saved. Each actual draw reads the current value for the shared renderer's output allowance and SVG-body UTF-8 check. Added JNI entries return SVG separately from JSON, so transport escaping is not mistaken for a work's size. Oversized works are not saved. The attempted limit and failure remain in execution state, preventing restart from presenting an earlier success as the current attempt's success. The setting is not part of compiler budgets, Score, or work identity and is not automatically synchronized from Server. Stored-work display and export use a separate 64 MiB consumer envelope without retroactively applying the generation setting.

**Catch-up status**: Android sits at generation `2.1.4-android.80`. DDL conversion and Score → SVG
rendering run in the shared Rust core (`core/crates/`) of the same commit, packaged with the app, so
Android implements them exactly as the server does and declares no version constants of its own.
The packaged `core/crates/inku-render/` reports its `RENDER_ENGINE_VERSION` through JNI, and the
server's `server/src/inku_server/layer_versions.py` declares the DDL Spec and DDL engine versions.
This document does not copy the numbers, which would go stale. The DDL engine `20` that `ReferenceCorpus.kt` used to name was the
fixture version of the removed Kotlin Stage 1.5 expander, not a current version.
On the device, `NativeRenderDeviceTest` compares the packaged library's SVG, version, and renderer
reference with expectations that the Linux host core of the same commit generates
(`render-parity-expected`). Other build hosts explicitly import that directory with
`-PinkuRustParityExpectedDir=<directory>` when packaging this comparison. Ordinary device-test
builds do not generate comparison images or SVG on macOS. Frozen corpora supply only Score and raster inputs, so a render engine
bump needs no new expectations.

**The shared-Rust cutover is complete**: production Score-to-SVG/metadata calls
`core/crates/inku-render/` through one JNI request owned by `AndroidRenderHost`. Large work
views use shared Skia in `inku-display`; thumbnails and PNG output use resvg in `inku-svg-raster`.
Android transfers premultiplied RGBA directly into an NDK Bitmap. Kotlin Engine 35 and AndroidSVG
have been retired from production. Saved SVG, Room and Score schemas, DDL engine, and `rh3` semantics are unchanged.

**Matching layer versions is not the same as a finished port.** The version number asserts that
drawing is identical; it says nothing about the UI, storage, or vocabulary. **The gaps that remain
are held by the issue ledger under the `android` area** — they are deliberately not copied here,
because a copy goes stale. The port proceeds in phases; see the phase sections at the end of this
document.

## Specification Update Workflow

`ANDROID_SPEC.ja.md` is the canonical Android specification note.
`ANDROID_SPEC.md` is the maintained English version of the same intent.

When updating Android specifications:

1. Update `ANDROID_SPEC.ja.md` first.
2. Refresh `ANDROID_SPEC.md` as an English translation or public-facing
   adaptation of the Japanese source.
3. Do not introduce English-only Android requirements that are absent from
   `ANDROID_SPEC.ja.md`.

## 2026-10-13 Schema field order for non-Gemini requests

OpenAI Responses and compatible Chat function parameters, ollama response_format schemas,
Anthropic input_schema and ChatGPT plan namespace function parameters also serialize properties
in propertyOrdering order. Apply the same rule inside items, arrays and nested objects;
unlisted properties follow in their previous order. Preserve every other key and value,
propertyOrdering itself and all keywords. Composition readings put thesis first;
the C5 schema puts joints last when all its fields are listed.
The shared core performs ordering, projection and compaction for OpenAI-compatible, Anthropic and Gemini requests. ChatGPT plans have used it too since the 2026-10-17 ChatGPT section.
Write the order explicitly in the sent text rather than relying only on reinsertion into JSONObject.
JSON whose order does not change uses its original toString, so the sends that write the instructions, completion and other requests
without propertyOrdering keep the same bytes.

## 2026-10-13 OpenAI API drawing and reasoning

Only a connection whose host is `api.openai.com` sends pipeline drawing to `POST /v1/responses`.
Use store=false, instructions and user input, a flat function tool carrying the core schema unchanged
with strict=false, tool_choice=required and parallel_tool_calls=false. The request does not stream.
Reasoning models matching `^(gpt-5|gpt-6|o\d)` get no temperature.
Models matching `^(gpt-5\.\d|gpt-6-(sol|luna)(-|$))` get effort=none and the original output budget.
Other reasoning models (GPT-6 Astra, GPT-6.1 Sol, base GPT-5 and the o-series) get low and 25,000 extra tokens.
Non-reasoning models such as GPT-4.1 get temperature and no reasoning setting.
Drawing uses max_output_tokens and reasoning.effort; other Vision calls, photo descriptions, colophons and demos
keep Chat Completions with max_completion_tokens and reasoning_effort. Dedicated autonomous-refinement Vision advice
uses an image-bearing Responses request on this official OpenAI connection.

Only status=completed is an answer. Read arguments from exactly one function_call with the offered name
and string arguments. With no calls, concatenate only message output_text. Exclude reasoning and refusals.
An incomplete/max_output_tokens response becomes malformed_payload with output_limit_reached;
provider_output_limit records the requested budget, output_tokens, reasoning_tokens and presence of text/calls.
Other unfinished responses are refused too. Usage comes from input_tokens and output_tokens.
Other OpenAI-compatible providers and the ChatGPT plan's SSE are outside this switch.

## 2026-10-13 NVIDIA NIM Gemma 4 thinking control

Only connection id `nvidia` gets `chat_template_kwargs: {"enable_thinking": false}` when
the model name, after removing the connection prefix and taking the part after the last `/`,
matches `^gemma[-_]?4([-_]|$)` without regard to case. This turns off NIM Gemma 4's thinking
through the common request path for drawing, Vision, photo descriptions and demo instructions.
Other NIM models and connections do not get this field; max_tokens and temperature stay unchanged.
Android sends raw JSON, so the field is at the top level rather than an SDK's extra_body.

## 2026-10-13 Ollama reasoning and output budgets

Requests on connection ids `ollama` and `ollama-cloud` use Server's `openai_sampling()` rule
for drawing, Vision, writing a photo description, and demo instructions. After removing the connection
prefix, models matching `^gpt-oss(:|-|$)` get `reasoning_effort: low` and 8,192 added to the original
max_tokens. Other models get `none` and the original budget. Other connections' gpt-oss models
do not get this rule. Android's drawing/photo budget goes from 2,048 to 10,240; its demo budget
goes from 256 to 8,448. Keep temperature, image format, local response_format and Cloud tool_choice.
A drawing response from any OpenAI-compatible connection with finish_reason length is refused
even if its text or function arguments look complete: return malformed_payload and output_limit_reached.
Logcat's `provider_output_limit` records the action, connection, model, requested budget, output/reasoning
token counts and presence of reasoning, text and calls, without their text. HTTP402/403 refusals and
unsupported image inputs keep their existing handling.

## 2026-10-13 ChatGPT plan stream errors

Read the error code from the HTTP body's `error`, `response.failed`'s `response.error`,
then the event itself when `type="error"`, in that order. Treat a non-object body or response
as empty; do not adopt top-level codes from other events.
A streamed `subscription_sharing_usage_limit_exceeded` also puts the connection in quota state,
stops new plan requests, and shows the existing usage guidance.
Treat `subscription_sharing_usage_unavailable` and `subscription_sharing_user_unavailable`
as temporary transport failures, retaining the connection and credentials for a retry.

## 2026-10-13 Gemini thinking levels by model

Gemini drawing, photo analysis, writing a description from an observation, and demo instructions use
Server ca0fb583's `gemini_thinking()` mapping, updating the 2026-10-12 table.
Remove the connection name and `models/` before matching.

| Model | thinkingConfig |
| --- | --- |
| gemini-2.5-flash-lite/image (followed by a hyphen or end), names starting with antigravity- | Omitted |
| The 13 exact names below and names starting with gemma- | thinkingLevel: minimal |
| Others (including Flash/Pro latest aliases, 3.7 Flash, and unknown names) | thinkingLevel: low |

The exact minimal names are gemini-3.6-flash, gemini-3.5-flash, gemini-3.5-flash-lite,
gemini-flash-lite-latest, gemini-3-flash-preview, gemini-3.1-flash-lite,
gemini-3.1-flash-lite-preview, gemini-3.1-flash-image, gemini-3.1-flash-image-preview,
gemini-3.1-flash-lite-image, gemini-robotics-er-2-preview, nano-banana-pro-preview, and gemini-nano-banana-2.1.

When a thinking level is sent, add 8192 to the answer budget for maxOutputTokens; otherwise add nothing.
All Gemini requests omit temperature and use default sampling.
A drawing response marked MAX_TOKENS is not an answer even if its function arguments look complete:
return a malformed_payload failure to the shared core with the core's reading of it (`read`).
Cut sends and reduced sends are counted per stage in the run's host context `output_limits` (the keys of the
server's `provider_usage`), copied to the saved work's metadata, and shown as Web's "Output limit" row in the
generation information.
The core names it `output_limit_reached` and sends the rest of the stage with reduced thinking (2026-11-27);
Android passes the action's `thinking` to `pipeline_request` unread.
Camera description writing still refuses truncated output. Demo instructions read only text without thought parts.
Claude demos also omit temperature and add 8192 to max_tokens when Server's Claude 5/Mythos Preview rule matches.
Sources: Google's [thinking guide](https://ai.google.dev/gemini-api/docs/thinking),
[Gemini 3 guide](https://ai.google.dev/gemini-api/docs/gemini-3), and Server's request rules based on measured refusals.

## 2026-10-12 Completion approval and stop reasons while a work is displayed

The Compose screen keeps its approval and stop section outside the description editor.
While a safe performance saved before completion is displayed, show the current instructions,
proposal, incomplete-hole reasons, and approval and decline actions too. A run awaiting an answer
also keeps this section visible when the work-only fullscreen presentation was selected.
Read stop reasons from the run. Show the existing resume action for score_ready and an unsaved
completed revision; keep the core's transitions for stops requiring source edits unchanged.
Approval uses the existing execution, revision, and proposal digest. Save finalized ranges in
`placement_record` and display badges from `placement_states`. Displaying the section does not approve or decline anything.
Installation and acceptance of proposals waiting on the device remain separate checks.

## 2026-10-12 Display linear gradients

The shared display support table accepts `linearGradient` and `color-interpolation="sRGB"`.
Android's normal display also uses Skia for the ink-wash ground's bands and computer fills.
Other color-interpolation values stay outside the table with code `attribute` and use resvg as before.
Exports and thumbnails still use resvg. This does not introduce Graphite on Android.
The focused Pixel 9 check draws the shared core's two synthetic fixtures through the production
AndroidDisplayRenderer and observes Skia use and comparison with Chrome references.
Saved author works are not fixtures.

## 2026-10-06 Completion reasons on screen (A1)

Completion display follows "Completion reasons on screen" in shared
[SPEC §12.7.1](../SPEC.md). The existing JNI byte envelope carries each hole's
`source`, `status`, and `reason` from snapshot `hole_completion_check.results` into
the screen's view. `source` is the author's original text, never a model proposal
or a substitute from the current instructions. Reloading a stored snapshot reads
the same fields.

When completion stops with `hole_completion_failed` or `hole_completion_context_limit`,
and on approval when some gaps were not completed, "Gaps that could not be completed"
shows each `rejected` or `unresolved` gap's original text and a plain reason. On approval,
these appear before the approve/decline buttons. `validated` gaps are omitted. Both
languages follow the shared SPEC's reason table; an unknown code is included in
"Refused by the check". The context-limit stop also has a plain explanation. An old
check without `source` shows the available reason without inventing original text.

JNI `provider_attempt` carries `asked_again`, shown as "Asking again with the reasons
the proposal was refused (2/4)". A legacy report without that field reads it as `false`
and retains the retry display. The screen does not change core checks, the number of
second requests, communication retries, or saving and approval semantics.

## 2026-10-06 Work display with shared Skia

The creation work area, full-screen view, Instruction editor, and refinement/model-comparison
candidates call shared `inku-display` through `NativeDisplayBridge`. Compatibility rewrites run
only in memory immediately before display. They also end the mask of a small shape around that
shape (2026-12-25: a work with hundreds of filled shapes first appears on a Pixel 9 in about 1.4
seconds instead of 12.6). Strokes in a row under one touch are also filtered
together. Works that stack many filters can still take time. The ordinary whole is capped at a 2048px long side,
candidates at 512px. A coarse 256px whole appears first, followed by shared 512px tiles.
In full screen, zoom, pan and rotation request the visible window from the original SVG at screen
density. The host transforms and intersects coordinates; shared core limits density, rounds outward,
and joins the tile pixels.

Display uses two dedicated threads. Cancellation is checked between tiles, and results belonging
to an old work or request are not adopted. Copied window snapshots appear about every 150ms.
A mark appears during display; failures show a short message in the work area. A failed detail
update retains the whole. Existing full-screen gestures and range frames remain the host UI.
Completed Bitmaps share a 64MiB cache with two simultaneous requests; the scene cache holds at
most one estimated 16MiB scene. Eviction releases its cache reference without closing an active
request's reference. Windows are limited to an 8192px side and about 4Mi pixels, below the common
pixel limit; the virtual whole is limited to a 120,000px side. Density-limited requests are counted.

Only shared `Unsupported` failures return to resvg once, with diagnostic reason counts. `Refused`,
caught panics and JNI/Bitmap failures show an error. This host policy differs from macOS's existing
broader fallback. Both paths have a 64 MiB SVG consumer ceiling: at most 32 MiB of a generated work plus up to 32 MiB of description/export wrappers, retaining independent pixel and dimension protections. Saved history/lineage thumbnails, small
saijiki previews, PNG output, model images and headless rasterization use existing resvg.
`AndroidDisplayRenderer.drawsWithSkia` selects display rollback.

The shared SHA inventory and `scripts/skia-binaries.sh` verify Android's pinned binary on every
build. That binary includes Ganesh/Vulkan, while display uses CPU only; `no-compile` refuses a
source-build fallback. Native notices use `core/crates/inku-display/licenses/` and
`scripts/skia_notices.py`, including Android's FreeType, VMA and static C++ runtime.
`NativeDisplayDeviceTest` compares four public SVGs with fixed Chrome references and checks
windows. Its comparison library and assets enter only the instrumentation APK. The criteria in
Rust's `tests/common/difference.rs` are shared with the existing Skia checks.

## 2026-10-06 Closing the differences from Server and Web

The differences found by the Server/Web parity audit now follow the rules below. This section takes precedence over the same items in earlier sections.

- **Description labels**: leading numbers and bracketed notes are cut by the shared core's `pipeline_description` (JNI; the rule of Server's `description_labels.py`, with lines broken at `\n` only) before the description reaches the core. The work keeps the description as written. A description of labels alone is refused in the Web's words.
- **Instruction language**: a run from a description reads the label-free description; a run from DDL reads the DDL itself. Without a request the parent's `instruction_lang_requested` is inherited, else `auto`. The interface language is inherited from the parent too. An edit to a running execution that changes the language forks a new variation.
- **Stored seeds**: requests deriving render seeds from words were removed on 2026-10-14. Replays use the stored `render_seed`; historical words remain only in generation information.
- **Fork colors**: a fork from a saved work or a run resolves every catalog's colors from today's catalogs. A replay of a saved work still uses the work's own colors.
- **Another composition**: the work identity passed to the core is `sha256:` plus the SHA-256 of the visible DDL, and the seed is `composition_seed`, else `render_seed`, as in Server's `/api/compose`.
- **Input length**: a description, DDL or sketch text is limited to 100,000 characters (code points) and refused before anything is sent beyond it, the compatibility API's limit.
- **Safe performance before completion**: before a known-hole completion is requested, the Score as it stands is drawn and saved, so the drawing stays while the proposal waits and after a decline or a failed completion. A run that stops (`needs_user_edit` / `failed`) with an undrawn Score is drawn and saved too. One work is saved per revision, and the approved completion is a separate work (siblings in the lineage, as on Server). Refinement candidates are not saved.
- **Approving and declining a proposal**: the revision and digest of the proposal on screen are sent, and the core refuses a proposal that changed. A DDL edit while a proposal waits is left to the core rather than declined by the host; when refused, the screen says "Answer the completion proposal before editing the DDL." (author's decision, 2026-10-06).
- **Why a run stopped**: the reason of `needs_user_edit` / `failed` and the model failure of that stage are shown in the Web's words (`attention.ts`), including "the model has no API key".
- **Providers**:
  - On OpenAI-compatible providers the composition reading (`read_composition`) is sent at temperature 0.3, as fill the plan (`generate_normalized_ddl`) is.
  - A response missing its expected shape is `malformed_payload`. A configuration error (key, base URL, provider, http URL, an undownloaded on-device model) is `provider_rejected`, so the core does not retry it.
  - The providers that need a key follow Server's definitions (openai, anthropic, gemini, nvidia, ollama-cloud). OpenAI-compatible requests send `Bearer none` for an empty key.
  - A success body is read up to 1 MiB (bytes) and an error body is classified from its first 16 KiB. The ChatGPT argument limit is 1 MiB, and its failure classes and SSE framing match Server.
  - Gemini model IDs are encoded as Python's `quote(model, safe="")` encodes them.
  - Remote-provider rate control uses shared-core admission, excluding the ChatGPT plan. Gemini defaults to 27 requests and 14,400 input tokens per minute, and 14,400 requests per day; each send first calls `countTokens`. The core determines the wait after a 429, stored under `provider_rate_usage:<id>`. Corrupt state refuses a send. There is no limit-editing screen, and ollama-cloud retains its two concurrent slots (author's decision, 2026-10-28).
- **Saved records**:
  - A new work records `render_color_profile`, `compiler_outcome`, `render_limits` (four values), `render_limits_source` (`settings` for a new work, `work` for one drawn under its parent's saved configuration), `ui_lang`, and `elapsed_stage1_ms` / `elapsed_stage2_ms` / `elapsed_total_ms` (model time summed per stage).
  - A replay records the catalog name and sub, `render_color_source`, `render_color_profile`, `seed_text`, and `render_limits` / `render_limits_source`.
  - `ddl_version` / `ddl_engine_version` are Server's Python constants and `render_build_number` is the Web build number; Android has no counterpart and does not record them.
- **`rh3`**: the hashed text is written as Python's `json.dumps(ensure_ascii=False, sort_keys=True, separators=(",", ":"))` writes it (no escaping of `/`, numbers as Python's `repr`). Saved rows keep the hash they were saved with.
- **Refinement**: a work without a description can still take color and layout refinements. Layout needs the DDL, and model comparison needs the description. The color refinement draws every catalog but the parent's in list order, one option each, named after the catalog, with no 1/4 option count. Progress lanes count the planned options, four per row.
- **Description lock**: a saved work follows the lineage rule of Server's `description_lock.py`, including the `moves` made by hand and, while the parent is permanently deleted, the mark `description_locked`; an unsaved one follows its authority, as on the Web.
- **Export**: PNG height is 64–2160px (author's decision, 2026-10-06). A height out of range is refused, not shrunk. The width is computed from the canvas ratio before drawing, and a size beyond `inku-svg-raster`'s limits (8192px per side, 16,777,216 pixels) is refused. The default templates are `PNG 1080px` and `PNG 2160px`; the built-in `png-4320` row is removed at start-up (templates the author made are kept, and one above 2160px is refused at export with the reason). Like the Web, a PNG carries the work's creation time as `eXIf` and a tEXt `Creation Time`, and the display SVG export inserts the description as `<desc>` right after the first `<svg>` tag. Exported SVG, PNG, share card, contact sheet, quick-share, and clipboard outputs also apply the shared core's electronic watermark (`WatermarkCore` via `SavedWorkCore.call` `watermark_svg` / `watermark_png`), persisted in Room `app_settings` (`"watermark_settings"`) and configured under `ExportSettingsPanel` (localized via `InkuStrings`). Invisible metadata and `render_hash` default to on while instance-identifying fields (`work_id`, `created_at`, `export_kind`, `author`) and the visible corner signature default to off; when the visible signature is enabled for PNG export, Android rasterizes with the bundled Noto Serif JP font (`ensureShareCardFont` + `rasterizeRawWithFonts`) and omits the corner mark on share cards. Share cards are composed by the shared core (`SavedWorkCore.call` `card_svg` via `ShareCard.kt` `composeShareCardSvg`) as a 1080px-wide modern exhibition plate (32px margins on `#fcfbf8` above a `#f4f0e8` lower plate with a 1px `#e6e0d5` rule) and drawn with the bundled variable `NotoSerifJP-Variable.ttf`; the headnote and bottom-right seal (`inku_card_seal`, pairing the official 5×5 15-tile color inku mosaic logo with `inku`) are on by default, while optional `title`, `date`, and `model` parameters default to off.
- **Kept as Android decisions**:
  - Cancelling a finished run: no cancel is sent to the core in a terminal phase. Android saves after drawing, so always sending it, as Server does, would lose an unsaved completion in a race.
  - The fork context shape: `inku.pipeline-history-fork-context.v2` keeps ten keys, adding `authority` and `color_maps`, and is read only on the device. No path carries it between hosts, and renaming it would rewrite every row.
  - MLX connections: the device's loopback is the device itself and LAN http is refused, so a Mac's MLX is unreachable (the same reason as local Ollama).
  - Developer provider I/O capture and retry disabling: Android has no developer mode.
  - Replaying version 0.1.0 Scores: Server validates and coerces before drawing, while Android draws through the shared core's `render_saved`. The 28 such works in the 2026-10-06 backup were compared on Linux: 27 drew the same SVG, and one differed because Server clamped range coordinates into 0–1 when reading them (`1.0001` to `1.0`); none of the four coerce stages fired. By the author's ruling of 2026-10-06 Server no longer clamps ranges and uses the saved range values as they are, and Android adds no clamp either. Full visual compatibility is not a condition; the minimum compatibility that keeps a Score drawable and the resource limits remain.

## 2026-10-05 Displaying and editing numeric ranges

New DDL omits `［構図］` / `[composition]` marks (shared SPEC §12.6.3 and §18). JNI `compositionRanges()` transports the shared core's `composition_ranges()` table, `inku.composition-ranges.v1`. Android keeps no copy of the names or coordinates. Older bindings without the function display the original text.

Instruction views fold the parenthesized numbers only when both the name and exact rational bounds match the table. The entire name uses the place-word color with a dotted underline. The display reads Japanese and English names, reduced fractions, decimals, and Japanese full-width digits, decimal points, slashes and parentheses. Japanese joins numbers with `〜`, `～`, `~`, `-` or `－`; English uses `to`, `-` or `–`. Spaces around English dashes are optional, and `~` is not read as a range in English. Input errors show an example and the joining marks in the interface's language (the English interface shows English only; the author's decision, 2026-10-06). Mismatched names and bounds, custom ranges and numbers-only ranges stay unfolded. An old mark is hidden together with a matching name's numbers. Refinement candidates, DDL proposals and saved-instruction views use the same display.

Pressing a name expands muted numbers and frames the range on the actual drawing rectangle; mouse hover also shows the frame. In the current instructions an in-place number field edits the same DDL draft as Edit instructions. Matching another table entry updates the name. Valid edited bounds outside the table replace a table name with the chosen place and keep the numbers visible. Words the user wrote retain their opening name: after an intermediate table match, custom bounds restore those words. Unedited ranges keep their names. Out-of-canvas, reversed or unreadable input shows a localized explanation, leaves the name unchanged and keeps the last valid frame. Candidate and proposal views remain read-only.

The frame follows the actual drawing rectangle and full-screen rotation. In-place previews and candidates fit the SVG's aspect ratio, excluding letterbox margins from the frame. The ordinary canvas keeps its previous display behavior. Typing invokes no DDL rendering or saving; Draw from instructions explicitly redraws the work. Saving, copying, exporting and the full-text editor continue to use the original numeric text. Displaying instructions never rewrites saved DDL, Scores or SVGs. Room, binding and Android versions and Build are unchanged. Pixel 9 E2B works without numeric ranges keep their previous display.

Edit instructions uses Compose `TextFieldState` and `OutputTransformation`. It shares `DdlRanges` and the JNI range table, folding only the displayed numbers and old marks of ranges whose names and bounds match. Names use the place color and a dotted underline. Pressing a name or moving the caret into its range opens ordinary editable text. On leaving, edited bounds that match the table update the name and fold again. Valid edited bounds outside the table replace a table name with the chosen place, preserve words the user wrote and remain open. Merely opening a range does not change its name. Incomplete axes or parentheses retain the last valid frame and existing localized input error, with a small view of the current work inside the dialog.

The standard field maps caret and selection positions. Japanese composition text is never folded or automatically renamed; deferred names follow after composition ends and the caret leaves. Selected ranges stay open even when a menu takes focus, so ordinary copy and cut receive the raw numbers and old marks. Vocabulary colors, word selection and insertion, file import, scrolling and read-only behavior during drawing remain available. Edits synchronize with the existing DDL draft, and closing or Draw from instructions receives its latest raw text. No dependency or SDK version is added or changed.

## 2026-10-05 Another composition: By principle / By chance

Under the layout refinement, choose By principle or By chance. By principle is the default, and the choice remains in the current screen state. Each candidate receives a new composition seed. JNI `recompose` takes the same configuration used to compile the work, its saved instructions, the mode, that seed and a stable work identifier (shared SPEC §12.6.3). It calls no model and saves no composition reading.

Selection precedes compilation for both a new direct-DDL execution and a fork of an existing execution. A `recomposed` response supplies the new instructions; `unchanged` keeps the original instructions. Both are compiled normally with the candidate seed. Invalid requests, core errors and older bindings that lack the operation also keep the original instructions. The shared core chooses every numeric range again, whoever wrote it and with or without an old mark, preserving place words and corners. It no longer returns `author_range`; Android retains that old label only for older bindings and makes no range decisions itself.

The candidate card names its mode and displays each moved range, with layer numbers starting at one, or the reason the composition stays. Reason and mode labels follow the UI language; moved-range text follows the instruction language. In particular, nothing_to_move says “This work has no numeric ranges.” and unsolved says “There are too many combinations to find another composition.” An unchanged candidate also states that it was redrawn with the same numeric ranges. The mode names are the author's By principle / By chance.

Only a chosen candidate is saved. Its layout_change edge records composition_seed and recompose_mode (principled / chance), fixed in the generation plan even if the screen choice changes later. Room columns, the schema and the binding version remain unchanged. Pixel 9 E2B works have no composition ranges under I-714 and report nothing_to_move. Angle, corner and group placement still use the composition seed as before.

## 2026-10-04 Retiring variation refinement

Variation refinement is retired. Following the 2026-10-14 removal of touch and reading, the current elements are color catalog and layout. The variation choice, notice, amplitude and seed allocation/input are removed. New drawing requests, results and saves carry no variation values. The compiler configuration omits `stage15_variation`, and `variation_pair_required` is no longer checked. A new work derived from a saved configuration removes the retired field from its copy; the original saved configuration remains intact.

Room schema 14 retains the `variation_amplitude` and `variation_seed` columns, their saved values, historical schemas and migrations. This retirement adds no database migration. New works leave the old columns NULL. Saved lineage edges of kind `variation` remain readable as “変奏（旧） / Variation (retired)”, while new saves cannot declare that kind. Generation information shows a recorded amplitude and seed with the retired label only when each value exists; works without these values have no corresponding rows.

The DDL authority and description-based creation messages use “work”. Work-version identifiers such as `pipeline_variation_id`, authority records and Score variation for line tremor retain their meaning. A remembered refinement choice of `variation` displays layout instead, without deleting the old setting or saved works. This supersedes the 2026-09-27 decision to keep the inactive variation choice and notice.

## 2026-10-04 Connect a personal ChatGPT plan

The shared core checks the callback path and duplicate parameters and drops empty values. Invalid callbacks are refused while the listener continues. The core also validates publication counts, IDs and purposes. Each registration can be deleted after confirmation in its row; it is signed out first, then the registration and its publication settings are removed. Deleting the selected registration clears the selection.

Android is a local single-user host and connects directly to a personal ChatGPT plan. Settings has an independent ChatGPT plan pane. Continue with ChatGPT opens Chrome on the phone for authorization, without a Mac transfer helper or an API key. Return to inku, acknowledge the first-use plan notice, then open Model settings.

Android may stop background network access, so the authorization callback is acknowledged first and the token exchange waits until inku is in the foreground, within the authorization deadline.

In Settings → Models → ChatGPT plan, Model selection explicitly fetches the personal catalog; select models and save. Fetching alone publishes nothing. Only published models present in that catalog enter the drawing picker, with one `chatgpt:<slug>` for both writing the instructions and completion. Retired publication references and saved work model IDs remain. Opening settings does not fetch models. This connection is excluded from API-key settings, bare-name ownership, camera-photo observation and demo instruction generation (Android has no colophon). Since 2026-10-24 the camera uses it through the shared core's image run (“The camera with a ChatGPT plan”). Published personal models may be used in model inspection and dedicated autonomous Vision advice.

Multiple registrations retain separate publication preferences and labels identifying the verified account and issued client ID. Users can select a registration, reauthorize, explicitly consent again, cancel authorization, disconnect and manage usage. The drawing screen also identifies the plan and registration in use. Identity alone does not authorize plan usage: the `chatgpt.tokens.use.direct` scope is required. Quota exhaustion stops more drawing calls; explicitly refreshing the catalog can check renewed availability. Disconnect removes local tokens first and reports unconfirmed remote revocation, retaining registration metadata and published models.

ChatGPT authorization, session and model publication decisions use the shared core. The host retains encrypted registration storage, browser and listener, HTTP, and cryptographic signature verification. Published models must support the selected purpose and remain available to the account; their purpose selections remain in the device's model settings. After a successful login, the app refreshes the personal model catalog in the background without delaying the login response.

Login and automatic catalog refresh failures write a single diagnostic line to Logcat with the stage, failure code, exception class and local source locations; an authentication HTTP response also includes its status. The diagnostic excludes credentials, callback values, URLs, response bodies, identity fields and exception messages.

OAuth opens a temporary `127.0.0.1` listener before the browser, using dynamic registration, PKCE S256, state and nonce. ID token signatures are verified against OpenAI JWKS, with issuer, audience and expiration checks. A host UUID stays in app storage and the issued client ID is reused for authorization and refresh. Refresh is serialized, retaining rotated refresh tokens and `earliest_refresh_at`. Tokens, identity and personal publications are encrypted through Android Keystore in an AtomicFile under `noBackupFilesDir`. URLs and tokens do not enter Logcat, work JSON or Room. Room14 and existing work data are unchanged.

The seven shared-pipeline effects (the laws and color stages were added on 2026-10-21) use dedicated Responses/SSE requests with `store:false`, `stream:true` and one required `inku.submit_pipeline_response` function; the shared core ends the body with the digest of the system prompt and response schema as `prompt_cache_key` (2026-10-25; for the writing and review stages, of the system prompt up to the end of its schema line, 2026-12-08, as in Server `SPEC.md`). The system prompt is the first `input` message, a `developer` one, rather than a top-level `instructions`, and the core's headers include `session-id` with the `prompt_cache_key` value, which the client sends as it sends the other core headers (2026-12-10; Vision requests too, as in Server `SPEC.md`). The shared core owns prompts, response schemas, composition reading, retry and fallback. There is no automatic API-key or device-model switch. Empty, null or missing terminal output can use a finalized function item; deltas or assistant text alone cannot. Only registration ID/generation is saved with an execution, preventing old results from surviving account switching, reauthorization or sign-out. A DDL without holes can render while disconnected when no model call is needed.

The connection follows the official [sign-in](https://developers.openai.com/siwc/token-sharing-open-source/sign-in), [models and inference](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference) and [profiles and sessions](https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions) contracts. Real OpenAI acceptance requires the user's Chrome authorization and remains distinct from local checks.

## 2026-10-03 Constrain on-device responses to their JSON schema (I-713, updated 2026-10-21)

LiteRT-LM uses version 0.17.1. The on-device provider passes `ModelRequest.tool.parametersJson` to `ResponseFormat.json(schema)`. Only requests with a response schema enable the conversation's `enableResponseFormat` and the message's `responseFormat` together, using the SDK's JSON Schema constraint. Plain-text requests and photo observations leave this constraint disabled.

Following the author's decision on 2026-10-21 to remove the core's underdrawing layer limit, the on-device `generate_normalized_ddl` schema no longer gains `properties.layers.maxItems` or a copied limit of eight. Fill the plan and the composition reading pass the shared core's schema to the SDK unchanged, with no Android layer limit. This replaces the 2026-10-04 decision to copy the core's limit of eight into the on-device schema.

The shared core supplies the prompt/schema and decides retries. GPU, the 4096-token window and existing sampling settings, including temperature 0.0, remain in place. On-device Gemma 4 E2B composition keeps `read: false` and uses the default reading.

The author's decision on 2026-10-04 sets `ExperimentalFlags.enableSpeculativeDecoding = false` before creating the Engine. The SDK reads it only at Engine creation, so it is disabled for the entire Engine, including schema requests, plain-text requests and photo observations. SDK 0.17.1 and response schema configuration remain in place.

## 2026-10-03 Composition and reading after the underdrawing

New configurations adopt the composition in shared SPEC §12.6.2. Cloud models set `composition: {"read": true}` and send `read_composition` after the underdrawing and before the visible DDL commit, using the drawing model and fill the plan's token limit and sampling (temperature 0.3 on OpenAI-compatible providers, aligned on 2026-10-06), then return `composition_read`. The shared core retries under `composition_retry`, which Android writes with the Stage 1 budget (the same value as `stage1_retry`), as the Server does (2026-11-28; before, it was not written and the core fell back to `catalog_retry`'s single 120 s attempt). On-device LiteRT Gemma 4 E2B sets `read: false`, following the author's decision: it sends no reading request and composes with the default reading.

Gemini response schemas write each object's `properties` in its `propertyOrdering`, with the thesis first, retaining any unnamed properties. When reading is unavailable or composition cannot be applied, the core uses the default reading or commits the printed underdrawing; the Android host continues. New snapshot fields and events remain shared-core records. The reading adds no progress display or prompt tab.

Composed layers save their numeric ranges as names and numbers in visible DDL. From 2026-10-05 new output omits `［構図］` / `[composition]` marks and instruction views fold the numbers. Replay preserves existing saved configurations, DDL and Scores. Old configurations without composition remain absent; a new execution that changes the model from a work with composition adjusts its cloud/device read setting. DDL and rendering-core versions and the Room schema remain unchanged. Reading a specifically named corner was outside the 2026-10-03 adoption.

## 2026-10-02 Unify saved instructions into one DDL

Saving, display, editing, and redraw use one DDL (SPEC §21, portable persistence contract v2). Room schema 14 retains nullable `history_items.normalized_ddl`, removes `expanded_ddl`, and adds nullable TEXT `ddl_source_origin`. Migration 13→14 copies explicit columns without resetting data. A DDL with a body wins verbatim; only an absent DDL body transfers the entire old expanded text and records `legacy_expanded`. If neither has a body, the original NULL, empty string, or whitespace remains. Body detection uses the contract's fixed Unicode White_Space set, without trimming, newline conversion, or Unicode normalization. U+001C and U+200B are body characters.

Migration calls no compiler, LLM, or renderer. Saved Scores/SVGs, IDs, versions, seeds, colors, permissions, lineage, pipeline links and authority, other values, tables, and indexes are preserved. The startup gate admits 13 for non-destructive Room migration and rejects unknown, future, or unreadable databases. The old reset boundary for versions 1–9 and the historical 12→13 migration and schema remain. The post-Room Saijiki v2 migration reads and writes only the unified DDL, retaining its existing completion marker, accepted transformations, and saved Scores/SVGs.

The instruction editor and redraw use the saved unified source, and drawing entrances are disabled without a body. The description never substitutes for DDL. Saved-Score replay and copying preserve the original NULL, empty string, or whitespace and its origin. New shared-pipeline drawings save their committed document.source and new authority. The transfer marker never reconstructs old input or authoring authority. Old expanded text is completion output from the old engine; 100% compatibility with the current engine is outside the guarantee.

Current work JSON (`inku.history_item`, format 0.2.0) and `inku.ddl-export.v2` output `ddl` and `ddl_source_origin`, without the retired two-text keys. JSON instruction import applies the same selection rule to old `ddl`/`normalized_ddl` and `expanded_ddl` and retains origin during codec round trips. Drawing imported instructions creates a new work without restoring old authority. Screens and text exports show NULL as an empty string.

## 2026-10-01 Store an absent DDL as NULL

Room schema 13 makes `history_items.normalized_ddl` and the summary field `HistoryListItem.normalizedDdl` nullable. Migration 12→13 rebuilds the work table and changes only an existing empty DDL to NULL. Nonempty DDL, descriptions, Scores, SVGs, seeds, thumbnail references, lineage, other tables, and indexes are preserved. Newly saved works without DDL also store NULL.

Screens, search, copying, the instruction editor, and text exports read NULL as an empty string without displaying the word `null`. At schema 13, instruction JSON exports carried an empty `ddl` and work JSON exports carried `normalized_ddl: null` (the current format is specified in the schema 14 section above). Display, export, and replay from saved Scores or SVGs remain available without DDL. Drawing, refinement, and forks from a description use the saved description. Replaying a saved Score never substitutes that description for an absent DDL.

## 2026-09-30 From a photo to a poetic description, with one model

After observing the photo, the same model receives the observation as text in an additional call and writes a short description for the painting. `camera-poetic-description-v1` follows inku's visual tanka and "present rather than proclaim": one focus, with two or three distinctive concrete anchors from the photo. Compression and juxtaposition of light, colors, shapes, material, repetition, and empty space carry the poetry. A shortened caption, stated feelings, judgements, personification, and invented objects or events are discouraged. The target is one to three sentences, about 60–120 Japanese characters or 20–50 English words. The finished description is drawn as a normal description and is saved as the work's description.

Photo reading, description writing, and every drawing send share one selected model. Studio and the camera preview change that same choice; the preview and dialog show only one model. The existing `model_selection` is the authority. The old `camera_vision_model` is no longer read, and Settings > Other no longer offers a separate description model. A choice confirmed over the preview reaches that capture; after the shutter, the run and drawing retry retain it.

Writing displays "Finding words for the painting" and accepts cancellation. Its output budget is 2048 tokens. An empty or failed reply, or a reply the provider reports as cut short by its output limit, stops with "Could not shape the description" rather than drawing from the observation. A drawing retry starts from the finished description without repeating photo reading or writing. `input_provenance` adds the optional pair `description_model_id` and `description_prompt_version`; older works require neither, and observation text, photos, and paths are not stored in this metadata. Room schema and the shared drawing core are unchanged.

Debug headless `image` input uses the same two calls. `skip_draw` stops after both, writing `observation.txt`, `description.txt`, and per-stage timings. The old `vision_model` extra is an alias for the model used throughout; `stage1_model` or `stage2_model` takes precedence when supplied.

## 2026-09-30 Provider request and response alignment with Server

Drawing and image descriptions call the shared core's `provider_wire.rs` through JNI for the same provider-kind request and response rules as Server. Android adds keys and owns HTTP transport.

- Anthropic: omit `temperature` for every model and use its default, including photo descriptions and demo descriptions. This fixes Sonnet 5.5 rejecting photo-description `temperature: 0.2` with HTTP 400. Offer the answer tool with `auto`; if called, read the `input` of exactly one requested tool. Read the JSON object when the answer is text. Join free-text blocks with newlines and ignore thinking.
- OpenAI-compatible: explicitly set `stream: false`. OpenAI's own API retains the output-limit, sampling, and reasoning fields equivalent to `openai_sampling()`. If the answer tool is called, read the arguments of exactly one requested tool; without a call, read the message text.
- Gemini: image thinking follows "Gemini thinking levels by model" above regardless of connection name, and the JPEG `inlineData` follows the description. All Gemini image, description, demo, and drawing requests omit temperature. A drawing response must contain exactly one requested function with an `args` object. Join free-text blocks with newlines and ignore thought parts.

Photo-description HTTP errors from remote models log the same redacted refusal used for drawing, from the common description boundary under Logcat tag `InkuProvider` with action `vision`.

## 2026-10-22 Edit a description while looking at the work

Studio keeps the work and its description together as a continuing workspace. Both a saved work's description edit and a newly drawn result retain the work, description field, and conditions for the next drawing. Narrow screens put the work outside the editor's scroll, keeping it visible when the keyboard opens. Wider screens place the work and editor side by side. The existing work display component provides full-screen viewing, generation information, and export. Its secondary controls return when the keyboard closes.

Studio in the bottom bar returns to the current description, displayed work, parent, and drawing conditions. New work explicitly starts an empty workspace. The draft and return destination from before a work edit remain separate; Back restores them. A description held by its DDL remains locked, with the existing explicit action to start a new work from that description. Confirmation before replacing edited DDL, discarding candidates, and lineage records remain in effect. This supersedes the September 30 rules that Studio returns to a separate draft and that description editing puts the input before the work.

## 2026-09-30 Navigation for writing, viewing, and refinement

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

Startup opens Studio for writing without automatically selecting a saved work. Recovery of unfinished runs remains available. The global Studio action closes the work context and returns to the authoring draft instead of restoring a completed work into the input. Settings uses a gear icon with a central hole.

Global bottom navigation offers Studio, Camera, Works, and Settings. Camera is a primary creative entrance on mobile: capture the reality in front of you and receive an abstract painting. Studio, Works, Settings, and work-editing screens start capture in one action without first moving to Studio. Camera is a capture action rather than a selected tab. New photo input uses camera capture only, with no Photo Picker or input-source dialog. Confirming a shot automatically continues through observation, poetic description writing, drawing, saving, and the finished work, without an intervening editor or stage selector. A shared model choice before capture is retained; development follows real processing stages, cancellation restores the prior screen and input, and failures retain the existing retry flow. Original photos, provenance, and replay remain available for works previously drawn from picked photos.

The work display, gallery viewer, and lineage open the same Refine menu on the selected work. Another composition, Another catalog, Change the description, Edit instructions, Redraw with or without sketch from life, and Change the model lead directly to existing operations. The Android-only Series name and destination are removed; lineage opens from a work action. Its origin, star, and trash operations remain, as do Studio's batch and instruction editing and Settings' demo. Server-only refinement operations are not added.

Description editing starts with the input field and names its target work. The authoring input, selected work, color catalog, and canvas are retained separately from the work being viewed or edited; closing a work edit returns to its entrance. Settings remembers its entrance and screens retain their scroll positions. Candidate generation, subview changes, target changes, closure, and saving keep their existing lifecycle. Navigation alone must not make another work's candidate the parent of a new drawing.

When packaging, Gradle's optional `inkuAndroidBuildFloor` supplies a minimum build number. Packaging advances the larger of that floor and the source value by one and writes it through the ordinary automatic `BUILD_NUMBER` mechanism. Compilation alone does not allocate a build.

Each Works card and the full-screen viewer menu shows “Lineage maximum-current” and opens the work's lineage. The shared core counts the deepest generation and the work's generation, with the origin at 1. A work without a lineage shows “Lineage 1-1”. With no work or while the count is pending, the label reads “Lineage”. A long press explains the label. In Works, counts are loaded only for visible cards. Following the server's presentation, the graph uses generation headings, work cards, parent-to-child arrows, a Displayed marker, and vertical or horizontal orientation. Paths leading to starred works are highlighted and edges adjoining deleted nodes are dashed. Card menus reach existing refinement and trash actions. Studio also returns from lineage to the authoring draft without reopening refinement.

## 2026-09-27 SVG rasterization and display cache

The vendored resvg `feTurbulence` reuses up to eight seed-specific lattice and gradient sets and prepares coordinates and interpolation weights per row, column, and octave. Coordinate tables are capped at 200,000 entries in total; larger tables fall back to the previous per-pixel path. Android executes rows sequentially on the calling render thread because shared row workers regressed Pixel 9 latency. Other targets process sufficiently large regions using one pool shared across renders with at most two workers. Random values, per-channel operation order, rounding, and resolution are preserved.

Android transfer copies Rust's premultiplied RGBA directly into an NDK `RGBA_8888` Bitmap according to its stride. It uses no intermediate Java pixel array or Kotlin per-pixel channel conversion, fixing the previous red/blue swap. Saved thumbnails are regenerated from their original SVG in small batches under versioned filenames, and the display cache includes the updated path in its key.

Work previews and refinement candidates share a 64 MiB image cache and coalesce simultaneous requests with the same hash, raster API version, and raster dimensions into one render. At most two requests run concurrently. The unrotated image is retained for orientation changes. When all waiting screens leave, a queued request is cancelled; a request already executing synchronously in JNI finishes but does not populate the cache.

## 2026-09-26 Current connections, drawing settings, and export

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

Each connection kind is sent in the shape the server's `pipeline_provider.py` uses. `openai-compatible` posts `/chat/completions` except for OpenAI API drawing, `gemini` posts `/v1beta/models/{model}:generateContent`, and `anthropic` (Claude API) posts `/v1/messages` with `x-api-key` and `anthropic-version: 2023-06-01`; a drawing answer is the `input` of a forced tool call, and a photo travels as a base64 image block. The exception is `anthropic`: as on the server, every Claude model is offered the answer's tool with `tool_choice` `auto` (Claude Opus 5.5 refuses a forced tool); a call of it is the answer, and an answer given as text is read from its first `{` to its last `}` (thinking blocks are not read; no object is `malformed_payload`). The built-in connections are the server's list: no ovms, and Ollama Cloud (`ollama-cloud`, `https://ollama.com/v1`, key required). Local Ollama (`ollama`, `http://127.0.0.1:11434/v1`) is not offered on Android (the author's ruling of 2026-09-27): no Ollama runs on the phone itself, and plain http to a LAN Ollama is refused. The candidates a connection's model picker offers before its list is fetched are the server's builtin models too (Gemini: `gemini-3.5-flash-lite` and `gemma-4-31b-it`; the 2.5 models refuse API accounts made after their retirement). An ovms or local Ollama row the author configured -- a key, a name, a base URL or a model list -- is kept as their own connection; one still as the catalog seeded it is removed at start-up. On `openai-compatible` a drawing answer is a forced function call, except on `ollama`, which asks for it through a JSON-schema `response_format`. Ollama reasoning and budgets follow the "Ollama reasoning and output budgets" section above. Drawing on host `api.openai.com` uses Responses; its reasoning and auxiliary requests follow "OpenAI API drawing and reasoning" above. When a provider refuses a pipeline call over HTTP, the pipeline keeps only the failure class; the provider's reason is logged to Logcat (tag `InkuProvider`) as one `provider_http_error` line, as the server logs it: the action, the model id, the status, and the error's `code`, `type`, `param` and `status` with a short message in which anything shaped like a key is masked. Built-in connections are only filled in at start-up: the service name and base URL the author changed are kept (the kind stays the catalog's, and the local connection's base URL is a marker that does not change). Delete service on a built-in connection does not remove the row: as on the server it is switched off, hidden from the list and its API key forgotten, and adding a service with the same id brings it back. A connection the author added is removed; the local connection cannot be deleted. API keys are typed masked with the password keyboard (no suggestions or learning), and Add AI service forgets what was typed when it closes. The note that a local LLM may work without a key is shown only for connections where a key is optional.

The Wild setting (on screen Lift the stroke limit, 筆致制限を外す in Japanese; lighting it lifts the limit, off by default; Generation Info says Lifted or Not lifted; renamed by the author on 2026-10-27, as on Web) is saved in `app_settings` as `render_wild` (`{"enabled":bool}`) and stated on every new drawing from a description (single, batch, demo, camera). A DDL drawn from a work keeps that work's Wild (`render_metadata.render_wild`), and refinement candidates keep the parent's (web's `targetWild` and `effectiveRefineWild`). The switch of the composition and sketch windows starts from the work's record (off when there is none); the chosen value goes to that one drawing only, and neither `render_wild` nor the studio's condition is read or changed. While a run made from a work waits on the studio for an approval or after a stop, the studio's condition shows that run's value, and its own returns when the run is saved or stopped or another work is opened (`withRunWild`, `withOwnWild`). Picking a work uses its color catalog (automatic for a work drawn with the automatic catalog) and canvas for the next drawing; at start-up a work on screen wins over the saved catalog and canvas. The history-selection canvas and color catalog settings and "save a DDL redraw as new history" had no processing behind them and are removed. Back and a tap outside the color catalog dialog cancel it, and Cancel also restores the saved value. The Works screen, full-screen stepping and search cover every work (previously only the newest 100).

The display SVG export is the saved SVG itself; the editable, compat and live SVGs (live has editable's structure with display's textures and touch, as the Web's "Live") are the saved Score drawn again in that profile with the work's colors, seeds and Wild (as the server's `GET /api/history/{id}/svg?profile=`). Files written to `cacheDir/exports` for sharing are removed by the next export once they are a day old.

While the keyboard is up before drawing, Draw for the description and Batch draw for the batch editor are pinned above it, with room of the same height at the end of the scroll. During drawing the bar and old progress and stop controls are hidden; the journal supplies Stop. Add AI service and a connection's model picker shrink for the keyboard. Back from an open Refinement closes it, and Back while revising a work returns to the work's result (the camera and the overwrite question keep Back when they are showing).

Refinement has two sub-views, Adjust and Model, and a lineage card offers Refinement elements, DDL edit and Model. The language comparison (Language) is not offered, as the web retired it on 2026-08-29; works saved as `language_comparison` still show Language on their lineage card. When the target changes or the refinement closes during a run, the stopped run leaves the new target's state alone when it ends.

A permanent delete, as the server's `HistoryPermanentDeleteWriter` does, turns the lineage node into a tombstone (no history or hashes, `deleted_at` recorded) and empties `metadata_json` of the edges touching it, in the same transaction. The edge of a child that stays keeps only the `moves` made by hand (`layout_change` only) and its laws records (`laws_layers`, `laws_basis`) (2026-12-25, `DeletedNodeEdges.kt`). Where the deletion would change the description lock of the works left, the edge of the nearest one below the deleted work also gets the mark `description_locked`, whether it was locked (`keepHoldsBelow` in `DescriptionLockRows.kt`, as the server's `keep_holds_below`). When parent and child are both deleted, in either order, it ends as `{}`. The thumbnail is removed unless another work with the same render hash still uses it. On the screens it is the trash's Permanently delete (the debug headless run with `save_history=false` uses it too), and it only acts on a work in the trash, as the server's `require_trashed`.

The trash offers web's history-manager trash one work at a time. Move to trash, last on a lineage card and drawn apart from the other entries, asks first, then raises `trashed` only -- the lineage node stays -- and says what it did on that screen for five seconds. A work in the trash is marked on its card, which offers no edits. A work on screen that goes to the trash stays on screen, marked, and cannot be revised (web keeps its current item with `trashed: true`). The Works screen's Trash (N) switches the list to the trash, where each work can be restored or permanently deleted, each after a question.

The newest work shown on opening is for display only and does not become the parent of the next drawing (web restores no work on opening); a work picked on the Works or lineage screen does. The start-up restore brings back only an execution still running or waiting on the author, or a completed one whose work was not saved -- never one that failed or was cancelled (web restores nothing on opening; this is for an app the system stopped mid-drawing) -- and does not run while a refinement is open or making candidates. An execution this device is already driving (a drawing started right after opening) is only read, not driven again: a second drive raced the first for the next model call, and the drawing came back mid-run. Presenting a drawing stops a refinement run. A refinement candidate that stops for the author's attention fails inside the refinement, as web's `failGrid`, and its execution is cancelled. New work while a waiting execution is shown cancels it. The export setting "Enable alpha channel on white background" has the web's wording and changes nothing visible, as the SVG carries a full background.

The shared model is chosen in the compose screen's model dialog, opened from the model button always shown under the description (2026-09-30, the author; it used to sit in the folded "Drawing settings" row, and the color catalog and canvas buttons share its row). The camera screen shows that same model over the top right of the preview, and "Model selection" changes it before the shutter; the choice is saved and used to read, write, and draw for that capture. Its readiness is checked again after the shutter. The settings screen's model-selection pane, which no screen opened, and the thumbnail strip below the canvas, which nothing called, are removed, as is the Android-only list of recommended models that only that pane used (the "(recommended for S1)" after a model's name). Works are chosen from the Works screen, the lineage, and the full-screen view. Web shows the server model catalog's recommendation (stars per stage), speed, and comment wherever a model is chosen; the Android dialog shows the model names only.

The running row shows the model call a drawing waits on, from the shared core's `providerAttempt`: "Awaiting reply (try 1/4)", and from the second attempt "Retrying (try 2/4)" in the accent colour (web `RunStatus`'s wording, the Server review's W4). The core gives the limit from each stage's retry policy; the host does not copy it. The wait before a retry already reads as a retry. Nothing is shown while refinement candidates are made.

For shared-pipeline drawings, the running row displays a journal of the model, finished stages and their usage, current work, attempt, elapsed time, received bytes and total. Totals with unreported sends are marked partly unknown; only current work is emphasized. Lines do not wrap and numbers are not truncated. A batch shows its line and time since batch start above the frame. If progress cannot be read, the previous row remains.

The on-device models (LiteRT-LM) are Gemma 4 E2B alone. Gemma 4 E4B, offered as the high-quality option, was withdrawn on 2026-09-26. A Pixel 9 ran short of memory with it: in May its first engine initialization ended the process, and on September 26 describing a photo brought system services down one after another and the app was killed in the foreground. At start-up, the `model_assets` row of an on-device model the catalog no longer offers is deleted, together with the model file it points at (a `.part` of an unfinished download included, and only inside `files/models`) and the LiteRT-LM caches whose names begin with that file's name (`cacheDir/litert-lm`); the model also leaves the on-device connection's published models. A stored drawing model (`model_selection`) or description model (`camera_vision_model`) of E4B is read as E2B. Works drawn with E4B keep showing the model name they were saved with.

## 2026-09-25 Current plugins (draw-system04)

The underdrawing's optional `plugins`, the installed-plugin section of the prompts that write the instructions, and name matching (DDL Spec 14, bundled `Nature.leaves` 2.1.0) are done by the packaged shared Rust core. The lock's optional `aliases` travel into Room unchanged.

The bundled `Nature.leaves` package is enabled or disabled under Settings > Other > Bundled plugins, the same granularity as the server's per-document switch. The value is stored in `plugin_settings` under `bundled:Nature.leaves:enabled` as `{"enabled":bool}`; a missing or corrupt value means enabled. When disabled, it is left out of `bundled_packages` in a new work's catalog resolution; saved works redraw with the definitions in their own config. The v2 names are written `｛若葉｝` / `{young leaves}`. Settings shows the core's pictures, primary and other names, kind, notes and examples.

A fork that rewrites instructions from a selected work's description builds its catalog from currently enabled plugins and imported definitions, while a fork preserving saved instructions uses the work's saved definitions.

When a work is saved with upstream diagnostics, the shared `explain_plugin_diagnostics` (JNI `NativePipelineBridge.explainPluginDiagnostics`) result is stored as `pipeline_diagnostics.plugin_diagnostics`. `enabled` and `disabled` hold definition identifiers; `plugin_names` carries every normalized word name, identifier and enabled state. A work's own definitions count as enabled. The save-time check requires the required channels exactly and also accepts the optional `plugin_diagnostics` array; older rows without it still read. Drawing diagnostics replace the upstream diagnostic for the same span with the reason (not installed, disabled, name mismatch with a suggestion, version mismatch) in the web's `pipelinePluginDiagnostic` wording.

A warning the render core raises without stopping (the drawing metadata's `render_warnings`: `invalid_color` with the color's name, for a color table value that is not `#rrggbb`, drawn in its default, and the seven `process_…` kinds of the making processes, each with its instruction number; see SPEC §13.5) is logged to Logcat (tag `InkuRender`) and shown among the work's drawing diagnostics in the web's `pipelineRenderWarning` wording. When there are any, they are also stored as the `pipeline_diagnostics.render_warnings` array, which the save-time check accepts as another optional channel. When a saved-Score replay (`renderSaved`) refuses, the core's refusal code is shown after "This Score cannot be drawn:" in the web's `renderRefusalReason` wording, and the core's `message` goes to Logcat only.

DDL export is "DDL (with plugin definitions)" in a saved work's export sheet: it shares `inku.ddl-export.v2`, carrying only definitions matching the saved locks' names and versions with their notes, and `exported_from` with the build and render engine, as `inku-<id>-<time>.inku-ddl.json`. Reading a v2 export with "Open" in the DDL editor puts the DDL into the editor and passes the definitions to the next new work's catalog resolution only, as leading candidates; they are not installed and never reach an edit of a saved work. A v1 export is refused with a request to export it again, leaving the editor unchanged. A name the device lacks gets the `imported_plugin_not_installed` catalog diagnostic, and one held with other content `imported_plugin_differs_from_installed`. Other files and old `inku.history_item` records retain their previous import behavior. An export carries no render seed or canvas, so an imported work draws the same composition (the same Score). The compose screen's DDL box could not open the DDL editor because its read-only text field took the taps; the whole box now receives them.

Once at startup, the shared core migrates old plugin spellings in saved instructions and the host updates works, variations and their linked digests in one transaction. Definitions, locks, Score, SVG and descriptions remain unchanged; refused and partial units are reported. The editor highlights and diagnoses plugin calls through the core and offers completion for enabled words. Work details show the saved plugin offers.

The server's `layer_versions.py` declares the DDL Spec and DDL engine versions; Android holds no version constants for them.

## 2026-09-25 Camera capture, observation, and drawing (September 30 takes precedence)

The September 30 contract above takes precedence for the shared model choice, poetic writing after observation, and removal of the Photo Picker entrance. The separate description-model setting below is a historical implementation record.

The bottom "Camera" opens an in-app camera (CameraX back-camera preview and shutter) that writes the photo straight to an app-owned temporary file under `cacheDir/camera/`. It no longer goes through the system camera app and its review screen. The first use asks for the `CAMERA` permission; if it is refused or CameraX cannot start, capture falls back to the system camera (`ActivityResultContracts.TakePicture`). The Photo Picker entry and the original-photo retention and deletion contract are unchanged.

The "description model" that turns a photo into a description is chosen in Settings > Other. The default is the on-device `local-litert-lm:gemma-4-e2b`; models from enabled remote providers can also be chosen. The value is stored as `camera_vision_model` in `app_settings`; a missing or corrupt value, or an on-device model no longer supported (Gemma 4 E4B), falls back to the default. It cannot be changed from Settings during a capture (the camera screen's "Model selection" can, and the capture uses it). With an on-device model the photo never leaves the device. Only when a remote model is chosen is the image sent to that provider, re-encoded with orientation applied, a 1280 px long edge, and JPEG quality 85, without the original EXIF or location. Gemini receives it as `inlineData` and OpenAI-compatible providers as an `image_url` data URI; the original file, URI, path, and display name are never sent. While a remote model is selected, the settings screen always shows where the photo goes and what is sent. Image requests through the Gemini kind use the lowest level in "Gemini thinking levels by model" above, as on Server (the default thinking more than doubled the time and could spend the whole output budget, leaving an empty answer). The description prompt is `camera-description-v4`: three to five sentences, about 180 Japanese characters or 70 English words, on layout, the main subjects with their simple forms and counts, colors by area with accents, light, time, season, and weather, and texture and repetition. An on-device model does not keep to a length in the prompt and its time grows with every character, so its generation stops at the last sentence end after 180 Japanese characters (450 in English), with no partial sentence kept.

Drawing from the description no longer uses the fixed NVIDIA NIM, `vivid_material`, sketch-off route. It uses the drawing settings at capture start (the drawing model, color catalog including auto, and sketch from life), fixed for the run and its retry. Before capture, the description model and the drawing models are checked: an on-device model must be downloaded, and a remote provider must be enabled with a Base URL and any required API key; otherwise capture does not start. An on-device description model starts loading while the camera screen is open. New works record `input_provenance.route` as `description_to_pipeline`, and `vision_provider_id` as the provider actually used. Works saved with the earlier `local_description_to_nim` / `local_ddl_to_nim_stage2` / `ddl_to_pipeline_stage2` values still display.

A photo always goes through a description to the normal writing of the instructions. The "Direct DDL" mode, in which the description model wrote DDL itself (`camera-ddl-v2`), is removed. Its prompt passed only the Stage 1 grammar and vocabulary, with no composition plan and no sentence limit. On the device, the remote `gemini:gemma-4-31b-it` repeated "中心に緑のコンピュータの塗りの四角を1個置く。" 112 times until the output limit cut it off (119 of 121 sentences at "center"; 270 seconds to the drawing), and the on-device E2B produced bracketed, broken DDL or lists of vocabulary. The mode choice is removed from Settings, and a stored `camera_vision_output_mode` is no longer read (a device that chose `ddl` draws from a description). The headless `vision_mode` extra is removed as well.

## 2026-09-25 Current color catalogs and saved works

Android's 13 fixed color catalogs have the same IDs, color maps, and `palette` entries as Server. The `white` value in `moss_bark` is `#f2efe8`. An ordinary draw resolves either a fixed choice or automatic selection from the description, and history stores the resolved ID and the requested `catalog_mode`. Older history rows may have a null `catalog_mode`; its absence does not establish whether the request was automatic or fixed. An existing Room schema 11 database is migrated to schema 12 at startup without rejection or reset.

When redrawing a saved work, its own `render_color_map` is the color authority and its drawn-with catalog ID is retained. A valid saved color snapshot allows redraw even when that ID has been retired. An older work without a color snapshot uses today's `default` catalog if its ID is no longer current. Historical ID aliases resolve history display names only; they do not change the render ID or saved colors. If the alias target is also retired, the saved name or original ID is displayed.

## 2026-09-25 Current sketch behavior (method A)

Under shared SPEC §12.6.1, the author chooses sketching for each draw. It is off by default; there is no automatic per-description decision. The start input and regenerate-from-description command accept `sketch` modes `off`, author-selected `on`, and `supplied` for author-edited or saved prose. Supplied prose bypasses the sketch provider.

For `on`, `generate_sketch` is an optional effect before writing the instructions, using the drawing model and prompt `inku.sketch-supplement-prompt.v1`. Its JSON response `{"sketch":"..."}` becomes `sketch_generated`, and that prose is passed into the underdrawing. The retry budget is `sketch_retry`, which Android writes with the Stage 1 budget as the Server does (2026-11-28; before, it was unset and fell back to `catalog_retry`). The run never waits for author confirmation. A provider failure becomes `fallback` and continues from the description alone; an empty response becomes `not_needed` and also continues from the description alone. Snapshot states are `pending`, `supplemented`, `not_needed`, `fallback`, and `supplied`. On save, `supplemented` or `supplied` prose is stored in `sketch_text` with null `sketch_grain`; `not_needed` and `fallback` save only their state, while the absence of a sketch record is `off`. `sketch_state` includes `supplemented` and `not_needed`.

The ordinary Android drawing setting offers off/on and defaults to off. Redrawing a selected work with or without sketching saves a child in lineage, reuses the existing `sketch_grain_change` derivation kind, and records `from_sketch_state` and `to_sketch_mode` metadata. Legacy `fine` and `coarse` values are retained only to display saved works and determine their redraw choice; they are not used for new sketch inputs or records.

This sketch pipeline's rendered output is produced by the packaged `core/crates/inku-render/` through the shared pipeline JNI. The packaged core reports the render engine version.

Gemini provider generation requests use the Gemini API `models/{model}:generateContent` endpoint. As on Server, `{model}` is the whole configured name percent-encoded: a leading `models/` is kept (`models/models%2F...`); only the model-list fetch removes it. The API key is sent as `x-goog-api-key` (the model-list fetch sends it the same way and reads every page), and structured responses for the shared pipeline use native function declarations and `functionCall.args`. A successful model-list fetch does not establish that generation requests work.

The shared core's `provider_wire.rs` builds shared-pipeline provider requests, and Android sends the returned body bytes unchanged. Core also owns the following temperature, thinking, schema and output-budget rules. For Gemini, no temperature is sent, thinking follows "Gemini thinking levels by model" above, `allowedFunctionNames` restricts the response to one function, and the core response schema is projected into the same Gemini-supported subset as on Server (`const` becomes a one-element `enum`; hole-completion `oneOf` variants are flattened; shared Rust performs the exact validation). OpenAI-compatible providers use temperature 0.3 for fill the plan (`generate_normalized_ddl`), the composition reading (`read_composition`), laws, colors, and the reading, composing, writing and review of drawing in words, and 0.0 for other requests. The answer budget is 2048 (`stage1_max_tokens`) for fill the plan, sketch from life, catalog selection, the composition reading, laws and colors; 8192 for the reading, composing, writing and review of drawing in words and for writing from a picture and picture review; and 2048 for hole completion. Gemini requests with a thinking level add 8192 as specified above.

The Room history cursor window is 160 MiB (32 MiB generated SVG + 32 MiB Score/snapshot + 64 MiB metadata/protocol + 32 MiB other-field headroom). Legacy rows above these bounds are not guaranteed unlimited reads. Execution BLOBs are read in 1 MiB chunks bound to one digest, then validated with SHA-256, without putting the complete BLOB into a cursor window. Latest-execution and execution-metadata queries omit the BLOB too. New host state keeps rendered data as a JSON object to avoid double escaping, while still reading legacy string encoding.

## 2026-09-24 Current bottom actions, photo entry, and Works scrolling

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

The translucent bottom action area contains Studio, Camera, Works, and Series. Camera is a capture action rather than a destination: tapping it opens the device camera directly, without a source chooser or an overwrite confirmation. Cancelling capture restores the previous screen and Studio content. The existing source chooser in Studio remains available for Photo Picker input.

A visible scrollbar on the right of the Works grid shows position and accepts taps and drags. The grid retains two columns at Pixel 9 width. The Production Tools control shows a disclosure arrow and exposes its expanded state to assistive technology.

Cancelling photo analysis stops the active run and model warmup, then releases the on-device Vision model. A later capture initializes it again when needed. The app does not control audio playback in other apps.

## 2026-09-24 Current photo input, processing display, and original-photo retention

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

This section is the current contract for new captures and Photo Picker selections. It replaces the no-photo-storage and no-photo-persistence restrictions in the historical 2026-08-26 and 2026-08-27 implementation entries with the app-private retention described below. Those implementation and acceptance records remain as history.

The display follows real processing states. It distinguishes photo preparation, on-device model loading, examining the photo, planning the composition, building colors and forms, finishing the performance, and saving the work. Each phase has a short explanation of the current activity. Photo effects operate on a display preview and never alter the input or retained original. Examining the photo shakes the preview and layers offset horizontal photo slices, scan lines, a moving light band, and intermittent signal noise over it. Finishing progressively stacks large overlapping geometric forms in varied colors. Form, color, and outline effects represent processing phases, not partial drawing results. Text and the source photo stay legible, without rapid full-screen flashes. There are no invented intermediate SVGs, percentages, remaining-time estimates, or delays added for presentation. Direct DDL omits the display of writing the instructions, which it does not execute. With system animations disabled, the same phases have static displays, and the actual work appears after saving completes.

The exact photo bytes received from capture or Photo Picker are retained under app-private `filesDir/original-photos/`. Retention does not resize, recompress, or strip metadata, so any original EXIF remains in that local copy. On-device Vision continues to receive the separately normalized photo with orientation correction, a 1280 px long-edge limit, and JPEG quality 85. NIM still receives text alone; photos, URIs, local paths, and EXIF are not sent to a remote model.

An original photo is associated with a successfully saved work from the camera route through an opaque filename derived from its history ID. No Room column, schema version, or migration is added, and photo bytes or local paths are not inserted into existing history metadata. The description screen shows a small preview of the associated original, including after selecting the work again. Display resizing and orientation correction apply only to the preview. Existing works are not backfilled; works without an original photo have no photo preview.

Capture and input files under `cacheDir/camera/` are managed separately from the app-private pending copy. Cancellation, failure, and retry boundaries retain or reclaim the input as needed, and a failed history save leaves no finalized photo unattached to a work. Permanently deleting a saved work also deletes its associated photo. The external source selected through Photo Picker is never modified or deleted.

## Fixed Decisions

- Native Android implementation in Kotlin and Jetpack Compose.
- Room is the official database layer.
- SQLite is stored inside the application sandbox.
- Single-user standalone package.
- The local model provider is the default provider.
- External providers remain available for compatibility with the web reference:
  OpenAI, Claude, Gemini, NVIDIA NIM, and Ollama Cloud.
- The normal Android pipeline uses the shared Rust authoring state machine:
  the model sends write the instructions as visible DDL, and compile turns them into
  typed meaning and a Score, then SVG. The routes and their stages are in the table after this list.
  Shared Rust decides stage transitions, finite vocabulary, parsing and meaning,
  known-hole completion, and Score compilation, coercion, and repair.
- JSON Score, render metadata, history import/export, color catalogs, canvas
  aspects, SVG profiles, and render hashes must remain compatible with the web
  implementation.
- Production Score-to-SVG rendering and performance metadata use the same
  `core/crates/inku-render/` in server and Android. Android calls the shared core
  through one native request boundary and does not keep a second canonical engine in Kotlin.
- Production paths including main preview, thumbnails, headless rendering,
  and DDL replay use SVG and metadata returned by Rust. Compose Canvas may remain a UI aid,
  but it does not mint a separate engine version or render identity.
- Saved SVGs are not rewritten during the cutover. Existing editions display their saved SVG;
  an explicit replay uses the latest Rust engine available at that time.
- The Kotlin host performs provider transport, camera image preparation and on-device Vision,
  atomic Room persistence, approval UI, and presentation. Shared Rust owns retry and timeout
  decisions for each provider action and selects the next stage.
- Gemma 4 E2B is the on-device model (Gemma 4 E4B was withdrawn on 2026-09-26).
- First launch downloads the selected local model after a license confirmation.
- Target device class is Pixel 9 or newer.

| Route | Stages, in order |
|---|---|
| In words (default) | [sketch from life (reading), on by default] → [composition reading, laws] → writing → [review] → [colors] → compile → drawing |
| With a plan | [sketch from life] → fill the plan → composition reading → laws → colors → (when holes remain) completion → compile → drawing |
| From a picture (the camera) | [picture color catalog] → writing from a picture → picture review → compile → drawing |

[ ] marks a stage that a switch or setting decides. The review in In words runs only when the drawing model can read images. The picture review is skipped when the written instructions cannot be drawn. When the color catalog is chosen from the description, every route first passes the color catalog. Plugin writing-down, the intermediate filter (formerly Stage 1.5) and the lowerer use no model and run inside compile. An on-device LiteRT model has only the plan route, without the composition reading, laws or colors (`read: false`).

Identifiers: the fields `stage1_model`, `stage2_model` and other `stage1_*` fields of settings and saved works, and the headless extras `stage1_model` and `stage2_model`, keep their names. `stage1_*` holds the settings of every send other than completion; `stage2_*` holds those of completion. Some sends keep their own answer limit (writing, review and the reading use the image limit; see the output budgets above).

## Current Implementation Status

The Android workspace currently contains a buildable standalone application
package with namespace `app.inku.mobile`.

As of 2026-09-13, Android includes the Rust binding, Cargo/Gradle packaging, arm64 native library,
shared Rust authoring pipeline, and Rust raster presentation. The list below records the post-cutover state.

Implemented:

- Gradle Android project with Kotlin, Jetpack Compose, Room, and KSP.
- `MainActivity` and `InkuApplication`.
- Room database named `inku.sqlite` in the app sandbox.
- Room entities and DAOs for:
  - history items
  - app settings
  - model assets
  - provider settings
  - color catalogs
  - plugin settings
  - export templates
- Repository and ViewModel layer for drawing, batch execution, demo execution,
  history selection, local settings, and placeholder model download state.
- Local model catalog and acquisition state management for Gemma 4 E2B:
  - official LiteRT-LM Hugging Face `.litertlm` URLs
  - SHA256 metadata
  - Room-backed license acceptance state
  - resumable `.part` downloads into the app sandbox
  - progress bytes, total bytes, ready, failed, cancelled, interrupted, and verifying states
  - SHA256 verification before finalizing the model file
  - recovery of a complete, already verified `.part` file without re-downloading
  - interrupted in-progress downloads are resumable from their `.part` files
  - resumed HTTP responses must return a valid `Content-Range` whose start byte matches the retained `.part` length
  - the received byte count must exactly match a declared total when the response ends
  - free-space reservation subtracts only the current download's retained `.part` bytes, not unrelated model files
  - cancellation retains job ownership and rejects a new download until cancellation cleanup completes
  - app-sandbox final storage and native model loading are restricted to canonical paths under `files/models/`
- Standalone host connection to the shared Rust authoring pipeline:
  - description, direct DDL, batch, demo, refinement, and camera output enter the same versioned snapshot
  - the Kotlin host transports each provider action once and returns control to shared Rust
  - visible DDL and authority revision are atomically saved in Room; known-hole patches commit only after author approval
  - raw Score, render metadata, opaque execution, and context for the selected history revision are retained
  - A description drawing stopped before its first work save retains its saved parent separately from the displayed selection. Repeated stops and redraws join that same parent; a drawing without a parent remains a new root. An unsaved stopped drawing is never used as the parent.
  - The first successful work save, including an early safe performance save, ends parent retention. Adopting a saved work, starting a new work, explicitly detaching the lineage, or starting another drawing operation also clears the previous retained parent.
- `AndroidRenderHost` serializes the coerced Score, resolved canvas and color map, catalog,
  profile, seeds, and `wild` into one canonical JSON request and calls the shared Rust render
  engine (the server's `inku-render`; its version is the one the binding reports) through `NativeRenderBridge`.
- `inku-svg-raster` uses the `resvg` pinned in `core/Cargo.toml` (0.50.0, vendored in `core/vendor/resvg/`) to convert saved/current SVG into explicit
  premultiplied RGBA8 pixels with width, height, and stride. Android performs only the
  mechanical conversion to Bitmap backing-byte order.
  The vendored `feTurbulence` shares coordinate and interpolation calculations across RGBA
  and stores the four channels' gradients contiguously. This speedup preserves random values,
  per-channel operation order, rounding, and output resolution. Where the noise is read, and the
  pixel grid of a filter in a turned or skewed group, follow the screens (Skia and Chrome). The
  patches and upgrade procedure are documented in `core/vendor/resvg/INKU_PATCHES.md`.
- Main and refinement previews use `AndroidDisplayRenderer` (shared Skia); history thumbnails
  and PNG export use `RustArtworkRasterizer`. Display cache keys include the SVG content hash,
  API version, dimensions, rotation and window, avoiding redraws for ordinary recomposition.
- Rust render and raster work runs on background coroutine dispatchers. Only unsupported
  Skia display returns to existing resvg.
- Normal Android rendering consumes visible DDL, typed meaning, Score, and diagnostics returned by
  shared Rust. The Kotlin host performs provider transport, requests SVG performance, generates the
  render hash, persists Room history, and applies UI side effects.
- Headless render execution for web/server comparison:
  - exported `HeadlessRenderActivity`
  - adb-startable run IDs and prompt/model/catalog/canvas extras
  - app-sandbox artifacts under `files/headless/<run_id>/`
  - extracted `result.json`, `normalized.ddl`, `score.json`, and `output.svg`
  - `INPUT_MODE=ddl` skips writing the instructions and sends an already-normalized DDL input
    directly to the shared core (completion when holes remain, compile and drawing). This isolates LLM variance when
    comparing DDL -> Score -> SVG behavior against the server.
  - The server CLI also supports `inku-cli paint --input-mode ddl`, which calls
    `/api/compose` for DDL -> Score -> SVG and saves through `/api/history`
    when `--save-history` is set.
  - `android/scripts/headless_render_compare.sh` as an `inku-cli`-equivalent
    local comparison runner
  - `android/scripts/headless_batch_compare.sh` for multi-prompt comparison,
    retry, and aggregate summary generation
  - when `COMPARE_WEB=1`, server-side generation is executed through
    `inku-cli paint`; the script must not call `/api/paint` directly for the
    comparison path
  - `android/scripts/headless_render_compare.sh` defaults
    `CLI_SAVE_HISTORY=true` so server-side CLI drawings are run with
    `inku-cli paint --save-history` and can be reviewed later in normal server
    history. `summary.json` and the batch aggregate summary include the
    server-side `history_id`.
- LiteRT-LM is wired as the default local provider for shared-pipeline model
  effects. The provider reads the selected Gemma 4 E2B `.litertlm` file path from
  Room, verifies that the model is in the `ready` state, initializes a cached
  LiteRT-LM `Engine`, sends the core-provided bounded prompt once through a
  `Conversation`, and renders the returned `Message` into text. Shared Rust
  decides timeout, retry, and subsequent actions; the Kotlin provider does not branch to its own fallback.
- Shared Rust constructs the finite vocabulary and provenance for writing the instructions, catalog selection,
  and visible-normalized-DDL schema.
- Shared Rust is authoritative for DDL parsing, typed meaning / the intermediate filter, known-hole detection
  and patch constraints (completion), Score compilation, coercion and repair, diagnostics, and resource policy.
- The former Kotlin Stage 1 / 1.5 / 2, Score coerce/repair, and deterministic fallback
  implementations were removed on 2026-09-14 (`03bbd686`) and are not kept for comparison.
- Kotlin owns provider and camera operations, Room and history, approval, and presentation host
  side effects. Shared Rust alone owns drawing geometry, materials, surfaces, strokes, and SVG serialization.
- The screens, viewing a work, refinement, the trash and Settings follow "2026-12-24 The phone screens" above.
- The DDL is called the instructions, as on the web; interpretation names only the act of
  reading a description into instructions, not a stage or the DDL (2026-09-28).
- Pixel 9 status bar and navigation bar safe-area handling.

Not implemented yet:
- Production-polished model download UX, including background continuation,
  notification progress, metered-network policy, and low-storage recovery.
- Full web feature parity for import/export, plugin management, advanced
  settings, user-management equivalents, and admin/server-only web features.
- Import from web-compatible JSON exports.

## Verified Device State

Latest verified device class:

- Device: Pixel 9 connected by USB.
- APK: debug build from `android/app/build/outputs/apk/debug/app-debug.apk`.

Verified on device:

- Five canonical Engine 41 cases match the server corpus byte for byte through the packaged
  `arm64-v8a` JNI library.
- Three current cases and one historical Engine 21 case match raw pixels, dimensions, stride, and
  SHA-256 at a 64-pixel target.
- Native identity reports default Engine `41`, renderer reference `11`, and core/raster API `0.1.0`.
- App installs and launches.
- Process remains running after launch.
- Draw action creates a new Room history item.
- Batch-generated and single-draw history entries persist in `inku.sqlite`.
- Latest checked history count: `4`.
- Latest checked render hash short: `6D8E`.
- Stored JSON Score and render metadata are visible through the JSON render tab.
- Main preview and history thumbnails rasterize saved canonical SVG through the shared Rust rasterizer.
- Star state updates are persisted to Room and reflected back into the selected
  history UI.
- JSON share export writes `inku-<render_hash_short>.json` into the app cache
  and opens the Android share sheet through `FileProvider`.
- Gemma 4 E2B/E4B model records are seeded into Room on launch.
- Gemma 4 E2B license acceptance persists as `ready_to_download`.
- No fatal Android runtime crash was observed in the checked logcat window.
- Headless Android render completed without opening the Compose UI. The checked
  run used NVIDIA Gemma 4 31B for Stage 1 and Stage 2, produced artifacts under
  `/tmp/inku-headless/codex-headless-test3/`, and reported render hash short
  `8097`.
- VPN connectivity to the local reference server was verified for web access
  through the frontend port. Direct CLI access to the backend API port waited
  without a response in this test, so the comparison used `inku-cli` through the
  frontend base URL.
- The latest Android-vs-server comparison was run with:
  - input: `青い背景に白い横線を三本引く`
  - Android device: Pixel 9 over USB
  - Stage 1: `nvidia:google/gemma-4-31b-it`
  - Stage 2: `nvidia:google/gemma-4-31b-it`
  - color catalog: `ink_porcelain`
  - canvas aspect: `square`
  - comparison runner: `android/scripts/headless_render_compare.sh`
  - server generation: `inku-cli paint` against the VPN-reachable frontend URL
  - artifacts: `/tmp/inku-headless/codex-cli-compare-vpn2/`
- The comparison completed, but parity was not achieved:
  - Android render hash short: `8097`
  - server/inku-cli render hash short: `77FE`
  - `same_render_hash`: `false`
  - `same_ddl`: `false`
- Observed parity gaps from that run:
  - Android normalized DDL duplicated the final clause:
    `黒い細い斜め線を右上がりに三本並べる。細かく震える。`
  - server/inku-cli normalized DDL did not contain that duplicate clause.
  - Android Score had 3 instructions.
  - server/inku-cli Score had 4 instructions, including a `color_cycle` repair
    and a white ellipse composition anchor.
  - Android render metadata reported `render_engine_version: 1`; the server
    reported `render_engine_version: 2`.
- A five-prompt comparison was run using generated 32-character Japanese
  seasonal instructions, Android headless CLI-equivalent rendering, and server
  `inku-cli paint`.
  - batch id: `season32-compare-003`
  - artifacts: `/tmp/inku-headless/season32-compare-003/`
  - prompt count: `5`
  - success count: `5`
  - error count: `0`
  - same render hash count: `0`
  - same DDL count: `1`
  - all input prompts were verified as 32 characters:
    - `春の雨に濡れた桜の影を白い余白へ淡く静かに散らす細い銀の線たちよ`
    - `夏の夜に光る海風を青い円と赤い点で遠く揺らす透明な波音として置く`
    - `秋の夕暮れに舞う落葉を金の線と黒い余白で斜めに重ねる細い影二本を`
    - `冬の朝に凍る池の息を白い弧と灰の点で静かに結ぶ細い影青く遠く残す`
    - `梅雨明けの雲間に虹の欠片を緑の弧と青い粒で軽く浮かべるそっと置く`
  - hash short comparison:
    - `season32-001`: Android `18E1`, server `FDCE`, DDL mismatch
    - `season32-002`: Android `5BF6`, server `CAA0`, DDL mismatch
    - `season32-003`: Android `588C`, server `E2BC`, DDL mismatch
    - `season32-004`: Android `2033`, server `2357`, DDL mismatch
    - `season32-005`: Android `E590`, server `5D2D`, DDL match
  - `season32-001` showed large Android/server divergence in numeric
    extraction from natural language.
  - `season32-002` was semantically close, but Android added material details
    such as `細筆` and `鉛筆`.
  - `season32-003` produced the unnatural Android phrase `二本数を二本並べる`.
  - `season32-004` diverged in background color, placement, count, and whether
    an additional line was added, showing a large Stage 1/1.5 parity gap.
  - `season32-005` matched DDL but still produced a different render hash,
    leaving renderer / metadata / SVG generation parity unresolved.

The latest local verification screenshot was written to:

```text
/tmp/inku-android-workbench.png
```

## Data Source of Truth

The Room database is the source of truth for local history and settings.
Generated SVG, JSON export files, and PNG files are derived artifacts.

Heavy user-visible exports should use Android's Storage Access Framework.
Internal model files and app-owned artifacts live in the app sandbox.

## Compatibility Boundary

The Android app has no multi-user authentication. Web user-scoped records map to
one implicit local user. User-management and admin-only features should be
represented as local settings where they still make sense, but they should not
add login or role handling.

Server-only web features are kept out of the Android runtime unless they have a
clear local single-user equivalent.

## Web/Server Master Policy

The Android UI, host orchestration, and persistence use `web/` and `server/` as their reference.
The meaning of the pipeline lives in shared Rust (`core/crates/inku-pipeline/`, `inku-ddl`, `inku-score`,
`inku-render`): the vocabulary and prompts for writing the instructions, the intermediate filter, known-hole completion, the Score compile,
coerce/repair, diagnostics and resource policy, and SVG output with its performance metadata come from the
same core on Server and Android. Kotlin holds only the host's duties and does not copy the core's rules;
a rule the core already has (description labels, word seeds) is called through JNI rather than copied.

Whenever web/server changes, the corresponding Android parity surface must be
checked in the same change unit. The host duties correspond as follows.

| Duty | Server / Web | Android |
| --- | --- | --- |
| Driving a run, performing effects, saving snapshots | `pipeline_api.py` / `pipeline_candidate.py` / `pipeline_product.py` | `SharedPipelineHost.kt` / `AndroidWorkPipeline.kt` / `RoomSharedPipelineStore.kt` |
| Configuration and input handed to the core | `pipeline_product.py` (`prepare`) / `pipeline_settings.py` / `pipeline_defaults.py` | `AndroidWorkPipeline.kt` (`prepare`) / `SharedPipelineConfigBuilder.kt` |
| Provider transport | `pipeline_provider.py` / the shared core's `provider_wire.rs` / `chatgpt_provider.py` | `RoutingModelProvider.kt` and the providers / `SingleAttemptModelEffectProvider.kt` |
| Drawing | `render_engines/default/adapter.py` | `AndroidRenderHost` → `NativeRenderBridge` (legacy 9:5 paper), the shared pipeline's `Render` and `renderSaved` |
| Rasterization | `shared/src/inku_analysis/rasterizer.py` | `RustArtworkRasterizer` (`inku-svg-raster`) |
| `rh3` / `dh1` / seed normalization / canonical JSON | `inku-pipeline::identity` (Server also calls its binding) | `AndroidWorkPipeline` / `CoreIdentityJson` → `NativePipelineBridge` → shared core |
| Instruction-language normalization/detection | `inku-ddl` (Server also calls its binding) | `InstructionLanguages` → `NativePipelineBridge` → shared core |
| History persistence | `pipeline_product.py` (`save_result`) / `api_core/rendering.py` | `InkuRepository.kt::saveResult` / Room entities |
| Description lock | `persistence/description_lock.py` | `data/lineage/DescriptionLock.kt` |
| Headless | `inku-cli paint --save-history` | `HeadlessRenderActivity.kt` |

When Server's pipeline or persistence changes, check the matching row in the same change unit.
Android-specific UI, Room, LiteRT-LM, and provider routing may be native implementations, but the
user-visible behavior of the generated DDL, Score, SVG, render metadata, and history persistence
prefers parity with web/server.

Saijiki parity is held by generation. The Android UI word groups are not copied
by hand: `server/scripts/gen_saijiki_kt.py` bakes `SaijikiGenerated.kt` out of
`saijiki.py` (10 categories and 73 words in each language) and the screen reads
that. `server/tests/test_saijiki_kt_is_current.py` keeps it fresh. The vocabulary
for writing the instructions and Score coerce/repair run in shared Rust; Android keeps no saijiki
repair of its own.

## Web Component Porting Matrix

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

All web components under `web/src/lib/components/` are considered for the
Android port. The Android implementation may use mobile-native layout, but the
button action, state transition, and persistence target must match the web
component unless marked as a local single-user equivalent.

| Web component | Android status |
| --- | --- |
| `AppRail.svelte` | Mapped to top header and bottom navigation. Settings and app state entry points remain visible. |
| `AuthPanel.svelte` | Local single-user equivalent. No login UI; the local user has admin-equivalent settings access. |
| `ProfileModal.svelte` | Local single-user equivalent. Account/password editing is intentionally not shown. |
| `InputPanel.svelte` | Ported to Compose mode tabs, prompt input, canvas/catalog/model buttons, clear/draw action, batch and demo panels. |
| `PaintButton.svelte` | Ported to primary draw buttons. |
| `StopButton.svelte` | Ported to active draw/batch/demo stop action backed by cancellable jobs. |
| `BatchPanel.svelte` | Ported as local batch text execution, progress message, selected latest result, Room history save. |
| `DemoPanel.svelte` | Ported as one-shot local demo generation with persisted local settings planned for interval loop parity. |
| `CanvasAspectPlugin.svelte` | Ported as the Canvas settings panel and plugin enable flag persisted to Room settings. |
| `ColorCatalogModal.svelte` | Ported as the color catalog selection panel with cancel/confirm semantics. |
| `DdlEditor.svelte` / `DdlEditPanel.svelte` | Ported as inline DDL editor, editor dialog, auto-repair toggle, drawing again from the DDL, and stop action. |
| `SaijikiInline.svelte` | Ported as the inline Saijiki panel using the same word groups. |
| `SaijikiDrawer.svelte` | Mobile equivalent is the inline Saijiki panel; drawer layout is not used on Android. |
| `CanvasPanel.svelte` | Ported for `artwork`/`prompt`/`score` tabs, star, hash copy, render metadata, zoom/pan controls, SVG share, and PNG share. |
| `OutputTabsContent.svelte` | Ported as prompt and JSON views from the saved Room history item. |
| `HistoryStrip.svelte` | Ported as a thumbnail strip below the canvas, then removed on 2026-09-26 after it was no longer shown. Works are chosen from the Works grid, the lineage, and the full-screen view. |
| `HistoryManager.svelte` | Ported for thumbnails/list modes, search, starred filter, selection, trash, restore, and permanent delete. |
| `HistoryThumbnail.svelte` | Ported through `ArtworkPreview` in history tiles and list rows. |
| `ConfirmDialog.svelte` | Ported for DDL overwrite and destructive history operations. Non-history destructive settings confirmations remain in the parity test backlog. |
| `SettingsModal.svelte` | Ported for model connection settings, plugin setting, DB status, export templates, and misc settings (model selection is the compose screen's dialog). Server-only logs/output-save are represented as local-only equivalents. |
| `IncuMascot.svelte` / `YuragiMascot.svelte` | Ported as MascotWidget and IncuMascotView / YuragiMascotView with 5x5 pixel grid and animations in pure Kotlin / Compose Canvas. |

## Implementation Order

Completed or substantially implemented:

1. Project skeleton, Room schema, and compatibility data models.
2. Local settings, model download state placeholders, and provider abstraction.
3. Retired the Kotlin renderer through engine `35` and cut over to shared Rust Engine 41 plus Rust raster presentation.
4. Stage 1 / Stage 1.5 / Stage 2 pipeline shape with deterministic fallback.
5. Compose UI for single drawing, batch, demo, history, settings shell, render
   previews, prompt view, and JSON view.

Remaining next order:

1. Verify LiteRT-LM inference end to end on Pixel 9 with the downloaded Gemma 4
   E2B/E4B `.litertlm` model files and expose provider failures in the UI/log
   surface instead of silently falling back.
2. Harden model download UX with a foreground service or WorkManager,
   notifications, metered-network policy, and user-visible storage recovery.
3. Expand the JSON Score parser to cover the full web surface. Do not expand drawing algorithms in Kotlin.
4. Extend export compatibility from current single-item share export to full
   history import/export flows with Android Storage Access Framework.
5. Complete destructive confirmations for every non-history settings operation
   and add automated parity coverage for the Android UI state transitions.

## 2026-05-07 Server Parity Fix Record

Server CLI and Android CLI comparisons from the same DDL showed that DDL
normalization was broadly aligned, while JSON Score and SVG output still
diverged. The main causes were Android-side differences in the Stage 2 user
message, Score tool schema, coerce chain, renderer seed/hash behavior, and
Android-only support layers.

This update treats the server implementation as the master for Android logic
that is not hardware-dependent:

- Stage 2 user messages now match `server/src/inku_server/composer.py`
  `_build_user_message()`. DDL input mode sends only the DDL when the original
  text and normalized DDL are identical.
- Stage 2 tool schema no longer uses the Android-only simplified schema.
  Android now uses `ServerScoreSchemaJson`, generated from the server
  `_score_tool_schema()`.
- Stage 2 Score repair reconnects the server `coerce_score()` stage order:
  material hint, variation hint, DDL coverage, color delivery, shape delivery,
  complex motif, composition diversity, structural duplicate repair, context
  energy, presence auxiliary repair, density governor, motion energy, and
  density budgets.
- Material and variation hints now use the same markers and defaults as the
  server `_with_material_hint()` and `_with_variation_hint()`.
- Android-only repairs that were not present in the server were removed,
  including treating `震える` as an extra motion-context trigger and adding an
  automatic membrane-haze support layer.
- Arrangement expansion, scatter/path/clustered placement, `preserve_space`
  margins, density radius, cluster axis/bend/jitter, and renderer seeding were
  aligned with `server/src/inku_server/renderer.py`.
- Renderer seeds are derived from an `Instruction.model_dump_json()` equivalent
  field order and default/null representation. Line variation uses the same
  seed source.
- Variation and material jitter signed hashes now follow the server SHA-256
  plus little-endian signed 64-bit behavior.

Verification:

- `gradle :app:compileDebugKotlin` succeeded.
- `gradle :app:assembleDebug` succeeded.
- The debug APK was reinstalled on Pixel 9 and headless DDL render comparison
  was rerun.
- Final check run:
  `/tmp/inku-headless/history-ddl5-after-final-parity-fix-20260507/history-ddl5-final-002`
  - `same_ddl: true`
  - `same_render_hash: false`
  - Remaining differences were identified mainly as LLM Stage 2 output
    variation in `variation.dimensions` and `arrangement.density`.

Future comparisons should classify same-Score drawing differences as renderer
porting issues. If the Score differs, compare Stage 2 model response, tool
schema, and the coerce chain against the server source in that order.

## Local Commit Record

- `f34852b feat: add android headless render comparison`
  - Added the Android headless render entry point and adb-driven comparison
    script.
  - Added OpenAI-compatible provider routing, encrypted local provider API key
    storage, and web-compatible Stage 1 / Stage 1.5 / Stage 2 prompt and tool
    support.
  - Added Android-side tests for the web DDL expander port.
  - Updated the Pixel 9 UI, model/provider selection, batch/history/settings
    flows, and renderer support as part of the same Android parity checkpoint.
  - Verified with `gradle :app:compileDebugKotlin` and
    `bash -n android/scripts/headless_render_compare.sh`.

The commit intentionally excludes local-only artifacts, concrete device IDs,
local server addresses, downloaded models, and API keys. Unrelated `manual/`
files were left untracked.

## Build And Deployment Notes

Known working debug build command from the repository workspace:

```sh
cd android
GRADLE_USER_HOME=/tmp/inku-gradle-home JAVA_HOME=/Applications/Android\ Studio.app/Contents/jbr/Contents/Home gradle :app:assembleDebug
```

USB deployment commands use the target device serial from the local environment.
Do not commit concrete local device IDs:

```sh
adb -s "$ANDROID_SERIAL" install -r android/app/build/outputs/apk/debug/app-debug.apk
adb -s "$ANDROID_SERIAL" shell am force-stop app.inku.mobile
adb -s "$ANDROID_SERIAL" shell am start -n app.inku.mobile/.MainActivity
```

Room uses WAL. When inspecting the database from the connected debug device,
pull the main database and WAL files together:

```sh
adb -s "$ANDROID_SERIAL" exec-out run-as app.inku.mobile cat databases/inku.sqlite > /tmp/inku-android.sqlite
adb -s "$ANDROID_SERIAL" exec-out run-as app.inku.mobile cat databases/inku.sqlite-wal > /tmp/inku-android.sqlite-wal
adb -s "$ANDROID_SERIAL" exec-out run-as app.inku.mobile cat databases/inku.sqlite-shm > /tmp/inku-android.sqlite-shm
```

## 2026-05-07 Pixel 9 UI / Canvas Interaction Update

The Android draw tab UI was updated based on the Claude Design DDL4 S1 Compose
reference. As a mobile UI rule, horizontal scrolling is prohibited; choices,
chips, and menus must use wrapping rows or vertical layout instead.

UI requirements from this update:

- The draw tab prioritizes the S1 Compose writing flow: canvas, condition
  chips, prompt input, and normalized DDL should be easy to inspect in order.
- Controls and menus must not be overlaid on top of the work preview.
  - Star, render hash, and zoom controls are placed above the image.
  - `Artwork` / `Prompt` / `Json` / SVG / PNG controls are placed below the image.
  - SVG / PNG expanded choices are shown inline below the image, not as
    popups covering the work.
- Tapping the image itself has no action.
- The image gesture surface is used only for pinch zoom and panning while
  zoomed.
- Existing buttons for tabs, settings, history, saijiki, model selection,
  color catalog selection, and related flows must always be wired to a
  transition or real action. Visual-only buttons are not acceptable.
- Japanese IME behavior must remain supported: input fields should keep the
  bring-into-view and IME padding behavior so focused fields are not hidden by
  the keyboard.

SVG / PNG sharing behavior:

- SVG / PNG / JSON sharing must not run heavy file generation on the main
  thread.
- PNG generation rasterizes SVG and encodes PNG on a background dispatcher,
  then opens the Android share sheet after completion.
- SVG export exposes profile choices with the same intent as the server/web
  implementation:
  - display SVG
  - editable SVG
  - compatible SVG
- PNG export exposes at least the server/web template Y-axis sizes:
  - 1080px
  - 2160px
  - 4320px
- Android uses the system share sheet instead of a browser download, but the
  user-facing SVG / PNG menu role should match the web version.

Verification:

- `gradle :app:compileDebugKotlin` succeeded.
- `gradle :app:assembleDebug` succeeded.
- The debug APK was installed and launched on Pixel 9.
- Screenshots confirmed that controls and menus are not overlaid on top of the
  work.
- PNG 1080px export opened the Android share sheet.
- logcat after PNG export did not show `FATAL EXCEPTION`, `ANR in`, or
  `Input dispatching timed out`.

## 2026-05-07 Explicit Android History Differences From Server/Web

The Android app remains a native single-user Pixel 9+ application whose
development master is the server/web implementation. However, management flows
that are unnecessary or too heavy for the mobile UI are intentionally removed
when specified here.

For the History screen, the following are explicit Android differences from the
server/web implementation:

- The trash feature is not exposed in the Android UI.
  - The History screen does not provide a Trash view switch.
  - It does not provide a button to move history entries to Trash.
  - It does not provide a restore-from-Trash button.
  - It does not provide a permanent-delete button.
  - It does not show confirmation dialogs for trash operations.
- The list layout is not exposed in the Android UI.
  - History uses the S4 History-style three-column thumbnail grid as the
    default and only layout.
  - The thumbnail/list layout toggle is not shown.
- Multi-select actions whose purpose was trash management are not exposed in
  the Android UI.
  - The select-all button is not shown.
  - History cards do not show checkboxes.
- The remaining History screen actions are limited to search, starred-only
  filtering, selecting a history item, Star / unstar for the selected item, and
  JSON sharing.

These removals are intentional Android-specific product differences, not
unfinished implementation gaps.

## 2026-05-07 LiteRT-LM MTP And Gemma 4 Re-Download Flow

This section records the MTP setting at that time. From 2026-10-04, the I-713 section above governs Engine configuration and disables speculative decoding.

The Android LiteRT-LM integration requires the GPU backend. It must not fall
back to CPU. For local Gemma 4 E2B / E4B execution, LiteRT-LM speculative
decoding / Multi-Token Prediction (MTP) is enabled.

Implementation requirements:

- Set `ExperimentalFlags.enableSpeculativeDecoding = true` before initializing
  the LiteRT-LM Engine.
- Keep the backend as `Backend.GPU()`.
- If GPU initialization fails, stop drawing and surface the error to the user.
- Do not add CPU fallback.
- Engine initialization logs should make it possible to confirm the GPU backend
  and speculative decoding state.

Gemma 4 model download UI:

- The LiteRT-LM / Gemma E2B / E4B panel in Model Settings provides a
  `Re-download` action in addition to the existing license acceptance and
  download flow.
- `Re-download` deletes the finished `.litertlm` file and any interrupted
  `.part` file from the device, then downloads from the same Hugging Face URL
  from the beginning.
- Models whose license has not been accepted cannot be re-downloaded.
- Re-download is disabled while the model is queued, connecting, downloading,
  or verifying.
- Re-download progress uses the same Room `model_assets` state as normal
  downloads.

Model file handling:

- Gemma 4 LiteRT-LM files downloaded before 2026-05-05 may predate MTP support,
  so users must be able to refresh them with the `Re-download` action.
- As of 2026-05-07, the Hugging Face `x-linked-etag` values for E2B and E4B
  match the SHA-256 values stored by the Android implementation.
- Therefore the current policy keeps the same download URLs and SHA-256 values,
  and refreshes old on-device files by deleting and downloading them again from
  the same URLs.

Verification:

- `gradle :app:compileDebugKotlin` succeeded.
- `gradle :app:assembleDebug` succeeded.
- The debug APK was installed and launched on Pixel 9.

## 2026-05-08 Android-Specific Swipe History In Compose Preview

As an explicit Android difference from the server/web implementation, the
Compose screen lets users switch the currently displayed history item by
swiping directly on the rendered image.

- Swiping right on the rendered image moves one history item backward.
- Swiping left on the rendered image moves one history item forward.
- Tapping the image remains a no-op.
- Pinch-in / pinch-out zoom and panning while zoomed remain supported.
- While zoomed, image manipulation takes priority over history swiping.
- In normal view, history swipes are active only inside the displayed drawing
  image area.
- Short-term repeated history switching is throttled so one horizontal swipe
  does not jump across multiple history items.
- The ViewModel keeps the history summary list active from startup so swiping
  works immediately after the latest history item is restored at launch.

This gesture is an Android-specific mobile usability addition and is not a
server/web parity requirement.

Verification:

- `gradle :app:compileDebugKotlin` succeeded.
- `gradle :app:assembleDebug` succeeded.
- The debug APK was installed on Pixel 9, and left / right swipes on the
  Compose preview image were verified to switch history items.

## 2026-05-08 Android-Specific Unified Model Selection

The Android model-selection UI prioritizes mobile simplicity. It exposes a
single drawing-model choice instead of separate Stage 1 and Stage 2 selectors.

- The Compose model-selection dialog and Settings model-selection panel show
  one drawing-model selector, not separate Stage 1 / Stage 2 selectors.
- The Compose model-selection dialog prioritizes fast mobile selection and does
  not show explanatory text about preserving server/web-compatible metadata.
- The Compose model-selection dialog should stay compact, containing only the
  provider selector, model list, OK, and cancel controls required for the
  unified selection flow.
- When the user selects a model, Android writes the same model id to both
  `selectedModelId` and `selectedStage2ModelId`.
- Persisted settings keep the existing `model_selection.stage1_model` and
  `model_selection.stage2_model` fields, always equal. Since the author's
  decision of 2026-09-30, one model draws both stages.
- Drawing, refinement and model comparison use the request's Stage 1 model
  (the Stage 2 one when it is blank) for both stages, and the work records that
  one model in both fields (`PaintRequest.drawingModel`). Works drawn with two
  models before the decision keep their records; refining one draws with its
  Stage 1 model. Model comparison draws both stages with each chosen model; the
  "Stage 1 fixed" and "Stage 2 fixed" modes are removed.
- History DB records, JSON display, JSON export, and render metadata continue
  to include server/web-compatible `stage1_model` and `stage2_model` fields.
- Repository and pipeline calls continue to receive `stage1ModelId` and
  `stage2ModelId`; Android passes the unified UI selection to both arguments.
- If old settings contain different Stage 1 and Stage 2 values, Android
  normalizes the UI selection on restore by preferring the Stage 1 value.

This is an Android UI-specific difference. It does not change the
server-compatible storage format or history metadata.

## 2026-05-08 Android-Specific Presentation View

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

On Android, double-tapping the drawing image opens a presentation view.

- Presentation view hides the app UI around the drawing and expands the image
  area to the full screen.
- The drawing is centered, and its scale is automatically chosen as the largest
  size that still keeps the entire image visible.
- Android determines the displayed drawing's real aspect ratio from the SVG
  `viewBox`, or from SVG `width` / `height` when no viewBox is available.
  Only when SVG dimensions cannot be read does Android fall back to the saved
  history `canvas_aspect` resolved through `CanvasAspects`.
- Landscape canvases are rotated 90 or 270 degrees on Pixel 9 portrait screens
  so the work's long edge always aligns with the screen's long edge.
- While presentation view is active, Android detects the device's physical
  up/down orientation and dynamically adjusts the work's visual up direction
  to match. For a landscape work, long-edge alignment takes precedence, so the
  rendered rotation remains either 90 or 270 degrees.
- The presentation-view margin background follows the displayed SVG's
  background `rect fill`, treating that fill as the drawing's dominant
  background color.
- If the drawing background is white-ish, the margin background switches to the
  Android dark-mode background.
- If the drawing background is black-ish, the margin background switches to the
  Android light-mode background.
- For non-white and non-black drawing backgrounds, Android classifies the
  extracted drawing background by luminance.
- Non-white/non-black light backgrounds use the Android dark-mode background as
  the margin color, and dark backgrounds use the Android light-mode background.
- While presentation view is active, pinch and pan transforms are disabled.
  Double-tapping returns to the normal view.
- In presentation view, double-tap and left/right swipes are active across the
  whole presentation surface, including margins outside the displayed work.
- Presentation-view left/right swipes are interpreted relative to the current
  physical device orientation. Even though `MainActivity` remains portrait
  locked, holding the device sideways or upside down changes which screen-axis
  movement counts as device-relative left or right.
- In presentation view, a right swipe advances one history item and a left
  swipe moves back one item. This intentionally reverses the normal image-area
  swipe mapping to favor fullscreen viewing/page-turn behavior on Android.
- Matching the server/web `CanvasPanel.svelte` presentation controls, Android
  shows a control strip at the bottom of presentation view. The strip provides
  the same user-facing roles: move one history item backward, jump to the latest
  history item, move one history item forward, show current position / total
  count, star / unstar, toggle instruction captions, and close presentation
  view.
- Instruction captions use the displayed history item's original user input,
  not the internally expanded Stage 1 prompt. Captions are overlaid near the
  lower part of the presentation surface with horizontal margins.
- The caption toggle is disabled when there is no original instruction text to
  display.
- Normal pinch zoom, pan, and left/right history swipes remain available outside
  presentation view.

This is an Android-only mobile viewing behavior. It does not change history DB
records, SVG/PNG export output, or render metadata.

## 2026-05-08 Render Metadata Canvas Ratio

As a shared server/android metadata change, render metadata now includes
`render_canvas_aspect_id` and `render_canvas_aspect_ratio` in addition to the
existing `render_canvas_aspect` field.

- `render_canvas_aspect` remains for compatibility.
- `render_canvas_aspect_id` is the explicit canvas aspect identifier and is
  included in new Android render metadata, JSON display, and headless results.
- `render_canvas_aspect_ratio` is the actual rendered canvas width/height ratio,
  such as `square=1.0`, `oban=0.666666...`, and `wide=2.35`.
- Android render-hash calculation includes `render_canvas_aspect_id` and
  `render_canvas_aspect_ratio`, matching the server metadata contract.
- For old Android history entries without the new fields, the UI derives them
  from the saved `canvas_aspect` / `render_canvas_aspect` value.

Ratio source:

- On the server, `render_canvas_aspect_ratio` is calculated from `ratio_w` /
  `ratio_h` in the system `canvas_aspect` plugin definition.
- On Android, the migrated `CanvasAspects` table is the only source for canvas
  ratio values, and the ratio is calculated as `ratioW / ratioH` for the same
  aspect identifier.
- JSON display, history records, headless results, and render hashes must use
  the definition value that corresponds to the selected
  `render_canvas_aspect_id`.
- If old history records or external inputs do not contain the ratio value,
  Android derives it from the saved identifier using the same definition table.
- Android must not append independent canvas ratio values that are not present
  in the server plugin definition.

## 2026-05-08 Canvas Selection Entry Point In The Drawing Panel

On Android, the drawing panel exposes canvas selection from the zoom-control row
above the image preview.

- The canvas button is placed immediately to the right of the zoom-percentage
  display.
- The button label uses the selected canvas name and shortens long names so the
  drawing panel remains usable on Pixel 9 width.
- Pressing the button opens the canvas-size selection dialog.
- Selecting a canvas saves the setting and closes the dialog.
- This entry point is available from both Compose and Batch drawing panels and
  updates the `canvas_aspect` setting.
- Server/web has no standalone Canvas settings tab. Canvas aspect selection is
  performed from the input panel `CanvasAspectPlugin`.
- Android removes `Settings > Canvas` and consolidates canvas selection into
  drawing / writing screen buttons that open the shared selection dialog.
- The server/web plugin enable/disable setting is a server operations and plugin
  management feature and is not migrated to the single-user Android app.

## 2026-05-09 Color Catalog Selection Entry Point

Android aligns color catalog selection with the server/web `InputPanel` and
`ColorCatalogModal` flow by opening a shared dialog from the writing / drawing
screen buttons instead of the Settings menu.

- Server/web has no standalone Color Catalog settings tab.
- Android removes `Settings > Color Catalog`.
- The color catalog selection dialog remains available from the writing /
  drawing screen color catalog button.
- `Choose from description` appears before the thirteen fixed catalogs. The
  `auto` sentinel is saved and restored through the existing `color_catalog`
  setting, while history stores only the real catalog ID resolved for a draw.
- Auto sends the description once per ordinary draw, batch line, or demo cycle
  to the selected Stage 1 model with the same catalog card, temperature 0.3,
  and 200-token ceiling as the server. JSON is read before a known ID in bare
  text; blank, failed, or unknown answers fall back to `default`.
- When the sketch layer produced prose, ordinary drawing selects from that
  prose. Fixed selection, direct DDL drawing, replay of a saved work, and
  refinement add no selection call. The NIM API is free; other external
  providers may incur provider charges.
- Room schema, render-metadata format, JSON display, render hashes, and the
  render maps and color codes of the existing thirteen catalogs are unchanged.
- The setting that controls whether history selection applies the history color
  catalog remains under Display settings, matching the server/web behavior.

## 2026-05-08 Model Settings Provider UI

The Android model settings panel follows the server/web model-provider settings
shape by rendering each service as an independent provider panel.

- English section headings such as `AI SERVICE CONNECTIONS` are not shown.
- Each provider panel shows `変更` on the right side of the panel title. It opens
  the service-name edit dialog. The body does not repeat a `サービス名` label or
  duplicate value.
- Connection type is selected from a dropdown. Android uses the server
  `openai_compatible`, `anthropic`, and `gemini` kinds and adds the
  Android-specific `litert-lm` kind.
- `Base URL` is shown as a read-only row with an adjacent `編集` button that
  opens a URL edit dialog.
- `APIキー` follows the server/web state transition: when a key is already set,
  Android does not show the stored key and exposes a single `削除` button; when
  no key is set, the same action slot becomes `追加` and opens the new-key dialog.
- The panel shows the models published to the user and provides a `モデル選択`
  button that opens the model picker.
- The model picker follows the server/web flow with model-list fetch, select all,
  clear all, search, checkbox model rows, and save / cancel actions.
- The model-list fetch button retrieves the latest model list from the selected
  provider service and reflects it in the publishable model candidates.
- Fetch-in-progress and fetch-result status is shown at the bottom of the model
  picker dialog.
- The model search field requests an ASCII-oriented keyboard because model ids
  are generally searched in Latin characters.
- After fetching a model list, Android follows the server/web selection rule:
  only models that existed before the fetch and were already selected remain
  selected; newly fetched candidates are not auto-selected.
- Fetched model candidates are stored separately from the models published to
  the user. The drawing model picker shows only saved published models and must
  not include unselected fetched candidates.
- If an old Android build stored the initial candidate list as published models,
  startup normalization removes that migration artifact only when the saved list
  exactly matches a known legacy default candidate list.
- The bottom row of each provider panel contains `サービス削除` and `保存`.
- Because Android is single-user, published models from this panel are reflected
  directly in the drawing model choices available to that user.
- The LiteRT-LM download-cancel button is not shown in the model settings panel.

## 2026-05-08 Demo Panel S3 Layout And Random Color Catalog

The Android Demo panel follows the DDL4 `S3 — Demo` layout for the content below
the image preview: status, generated prompt, seed phrase, demo settings, and
start / stop action.

- Header elements above the image preview, such as the S3 `inku` label, are not
  migrated because Android keeps its existing navigation structure.
- After demo start, Android runs the same conceptual loop as the server/web
  client: generate instruction, render, wait for the configured interval, and
  repeat.
- The model used for demo instruction generation follows Android's main model
  selection. The Demo panel does not show a separate prompt-generation model
  settings area.
- Demo rendering keeps random color catalog selection always enabled as an
  Android-specific behavior. The Demo settings panel does not show a control for
  this option, and Android chooses a random color catalog immediately before
  each `repository.paint` call.
- The interval row is displayed in `-`, `xx sec`, `+` order.
- Double-tapping the image enters presentation mode. Demo rendering continues in
  presentation mode, and the bottom-right corner shows the remaining display
  time for the current image.
- LLM status text says `指示文生成/Stage1/2共通` to show that Android's single
  model selection is shared by instruction generation, Stage 1, and Stage 2.
- Even if an older `demo_random_color_catalog` setting exists, Android restores
  Demo random color catalog behavior as always enabled.
- The seed phrase and interval are also saved as demo settings and restored on
  restart.
- Demo renders continue to use the existing Android behavior of saving to normal
  history, with a `[demo] ` prefix in the saved input.

## 2026-05-08 Drawing Panel SVG / PNG Export Menus

The Android drawing panel follows the server/web `CanvasPanel` export behavior
by making the `SVG` and `PNG` controls menu buttons rather than direct actions.

- The SVG button is labeled `SVG ▾` and opens a menu.
- The SVG menu contains `表示用SVG`, `編集用SVG`, and `汎用SVG`.
- `表示用SVG` exports through the Android share sheet with `svg_profile=display`.
- `編集用SVG` exports with `svg_profile=editable` and includes metadata and ids
  for vector editing.
- `汎用SVG` exports with `svg_profile=compat`.
- The SVG menu includes a help entry, matching the server/web intent of making
  each SVG format's purpose visible.
- The PNG button is labeled `PNG ▾` and opens a menu.
- The PNG menu is populated from Room `export_templates` instead of hard-coded
  size rows.
- The default templates match server/web: `PNG 1080px`, `PNG 2160px`, and
  `PNG 4320px`.
- Each PNG menu row shows the template name and description. The selected
  template's `height_px` is used as the PNG output Y-axis pixel size.
- Selecting an SVG or PNG item opens the Android share sheet. History DB,
  render metadata, and render hash are unchanged.
- The older Android UI that expanded export choices as horizontally arranged
  chips is no longer used.
- `Settings > Output Files` is removed because server/web has no equivalent
  user-facing settings tab and Android does not maintain separate file-save
  settings for it.
- SVG / PNG / JSON sharing remains available from the drawing panel menus. PNG
  background and PNG template management are consolidated under
  `Settings > Export`.
- The server/web `server_misc` output auto-save setting is a server operations
  feature and is not migrated to the single-user Android app.

## 2026-05-09 Android Version / Build Management

The Android app has Android-specific version and build metadata that is
separate from the web/server `web/BUILD_NUMBER`.

- `android/VERSION` is the source of truth for Android `versionName`.
- `android/BUILD_NUMBER` is the source of truth for Android `versionCode` and
  the in-app build number. It is managed as a monotonically increasing integer.
- `android/app/build.gradle.kts` reads both files instead of hard-coding
  `versionName` or `versionCode`.
- The initial v1.48-generation Android values are
  `versionName=1.48.0-android.1` and `versionCode=148001`.
- Every `assemble*`, `bundle*`, or `install*` Android app build task increments
  `android/BUILD_NUMBER` by 1 during Gradle configuration. The incremented
  value is used by that same build as both `versionCode` and
  `BuildConfig.BUILD_NUMBER`.
- Compile-only verification tasks such as `compileDebugKotlin` do not increment
  `android/BUILD_NUMBER`.
- Update `android/VERSION` when Android follows a new server/spec generation or
  when DB schema, history JSON, render metadata, or export compatibility
  changes.
- The Settings menu includes a Version Information panel showing
  `versionName`, `versionCode`, build number, build type, application id,
  and render engine version. The fixed source spec label (`inku v1.48`) was
  never updated and disagreed with the actual versions, so it was removed
  (2026-09-25). The DDL Spec and DDL engine versions are declared by the
  server's `layer_versions.py`; Android keeps no version constants for them.
- Version/build metadata must not contain API keys, device IDs, local server
  details, or personal environment paths.

## 2026-05-09 Model Settings Panel Cleanup

The Android Model Settings panel now treats connection kind as a creation-time
service property.

- Existing service panels no longer show or edit `接続形式`.
- Existing service kind remains stored as `provider.kind` and is preserved when
  saving service name, Base URL, API key, or published models.
- The per-service `保存` button is removed because it only saved connection
  kind changes.
- The service-add button is shown at the end of the provider list. Its dialog
  collects service id, service name, connection kind, Base URL, and API key.
- `有効` / `無効` status text is removed from provider panels because it only
  reflected DB `isEnabled`, not a live connection check.
- The `サービス削除` button is compact and right-aligned at the bottom of each
  provider panel.

## 2026-05-09 Mobile Vocabulary Editing UI For DDL Dialog

The Android DDL edit dialog has a mobile-specific vocabulary editing UI so that
users can edit DDL directly while referencing saijiki terms on a limited screen.
This is an intentional Android difference from the server/web UI.

- Saijiki terms in the DDL body are shown as chip-like highlights with
  category-specific colors. The body remains dense and readable, with minimal
  padding and only slight corner rounding.
- The inline highlight color and candidate chip color use the same category
  color so terms in the body and vocabulary candidates are visually linked.
- Body taps do not rely on Android-side coordinate estimation. After Compose
  `BasicTextField` resolves the caret position, Android converts that caret to
  a vocabulary selection when it lands inside a saijiki term. This avoids offset
  drift caused by wrapping, IME, scrolling, or font-size changes.
- The selected term is shown explicitly above the body box and in the material
  bar, making it clear that tapping a candidate will replace that term.
- Candidate taps replace the selected range when a term is selected. If no term
  is selected, the candidate is inserted at the current caret position.
- When a term is selected, the candidate row prioritizes alternative terms from
  the same saijiki category. The selected term itself is excluded, and terms
  already present in the body follow without duplicates.
- When the material panel is opened, the selected term's category is moved to
  the top and labeled as alternative candidates.
- This UI affects only Android editing ergonomics. It must not change
  server/web-compatible DDL, Score, SVG, history persistence, or JSON metadata.

## 2026-05-09 Compose Auto-Repair State And IME Return Flow

The Android compose screen defines the following mobile-specific input-state
behavior.

- The `補正` button controls whether DDL auto-repair / Stage-1.5-style DDL
  expansion is allowed.
- New installs default `補正` to OFF.
- The `補正` state is saved in Room setting `ddl_auto_repair` and restored after
  app restart.
- When `補正` is OFF, Android does not run `expandIntermediateDdl()` after Stage
  1 or during DDL-to-render execution, so Android does not append additional
  phrases to the displayed DDL.
- When `補正` is ON, Android uses the server/web-compatible DDL expansion and
  repair path.
- The compose-screen `新規作成` action clears both the prompt and the instructions
  (DDL), and resets `ddlEditedAfterGeneration` to false.
- When the IME opens, focused input fields retry `bringIntoView()` at multiple
  timings instead of relying on a single focus-time scroll. This keeps input
  areas visible after Japanese IME candidate rows or keyboard height changes.
- When drawing finishes, Android clears input focus, hides the IME, and scrolls
  the compose screen back to the image area.

## 2026-05-09 Pixel 9 Landscape Safe Canvas

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

As an Android-specific canvas option, Android adds
`pixel9_landscape_safe` for Pixel 9 landscape display.

- The measured Pixel 9 physical display is `1080 x 2424 px` in portrait,
  `2424 x 1080 px` in landscape, with density `420 dpi` and density scale
  `2.625`.
- The camera hole is centered at the portrait top edge and becomes a side-edge
  avoidance area in landscape. The measured display cutout is
  `Rect(485, 0 - 595, 173)` in portrait coordinates, so the landscape side
  intrusion is about `173 px`.
- To avoid the camera hole and rounded corners with comfortable room, this
  canvas assumes about `240 px` side margin on both landscape sides.
- The usable landscape area is `2424 - 240 * 2 = 1944 px` by `1080 px`, so the
  largest practical safe ratio is `1944:1080 = 1.8`.
- Android represents this as the simple `9:5` ratio:
  `id=pixel9_landscape_safe`, `label=Pixel 9 Landscape Safe`, `ratioW=9.0`,
  and `ratioH=5.0`.
- This is an Android-only display optimization and does not exist in the
  server/web canvas aspect plugin. History, JSON, render metadata, and render
  hashes still record it through the standard `render_canvas_aspect_id` and
  `render_canvas_aspect_ratio` fields.

## 2026-05-09 Demo Settings Panel

On Android, demo seed phrase editing is removed from the main Demo screen and
moved to `Settings > Demo Settings`.

- The main Demo screen focuses on the image, status, generated prompt,
  start/stop action, and display interval.
- `Settings > Demo Settings` allows editing the seed phrase and display
  interval.
- The seed phrase is saved in Room setting `demo_seed_phrase` and restored after
  app restart.
- After Demo starts, each render cycle sends the seed phrase to the currently
  selected main LLM and displays that response in the `生成された指示文` box.
- The LLM response shown in `生成された指示文` is used directly as the normal
  prompt for Stage 1 DDL generation, Stage 2 Score generation, and rendering.
- The older Android implementation that assembled demo prompts from fixed local
  templates is no longer used.
- Demo rendering always uses the Android-specific `pixel9_landscape_safe`
  canvas aspect and does not follow the canvas selected on the normal Compose
  screen.
- Demo rendering always picks a random color catalog for each render cycle and
  does not follow the color catalog selected on the normal Compose screen.
- The metadata shown at the bottom of the Demo screen displays the actual color
  catalog name used for that render cycle. When showing an existing history item
  after app startup, the display name is resolved from the color catalog ID saved
  in history.
- The `Canvas` metadata on the Demo screen shows the user-facing
  `CanvasAspects` label instead of the internal ID. `pixel9_landscape_safe` is
  displayed as `Pixel 9 Landscape Safe`.
- The default seed phrase is:

```text
世界の人と動物、自然と都市を主題として96文字の短文を作って。感情豊かに、季節や、人生と人のつながり、人生、世代、神。色々な観点から。
```

- A `デフォルト値に戻す` button restores the seed phrase to that default after
  editing.

## 2026-05-10 LiteRT-LM 0.11.0 Pinning And Performance Logs

The Android LiteRT-LM path manages its dependency version and runtime logs
explicitly to improve benchmark reproducibility and investigation quality.

- The LiteRT-LM Android dependency must not use `latest.release`; it is pinned
  to `com.google.ai.edge.litertlm:litertlm-android:0.11.0`.
- Stage 1 / Stage 2 system prompts are not concatenated into the user prompt.
  They are passed through LiteRT-LM `ConversationConfig(systemInstruction=...)`.
- `Conversation.sendMessageAsync()` receives only the stage user prompt. This
  avoids duplicate prompt wrapping and follows the LiteRT-LM conversation API.
- The existing policy remains unchanged: GPU backend is required, CPU fallback
  is not allowed, and speculative decoding / MTP is enabled.
- The LiteRT-LM provider emits the following `InkuPerf` log events:
  - `litert_request_start`: `model_id`, `prompt_chars`, `system_chars`,
    `max_tokens`, and `engine_max_tokens`
  - `litert_engine_init`: `model_id`, `backend`, `speculative_decoding`,
    `engine_init_ms`, and `max_tokens`
  - `litert_request_done`: `model_id`, `elapsed_ms`, and `output_chars`
- The pipeline emits the following `InkuPerf` log events:
  - `paint_start` / `paint_done`: selected models, prompt length, catalog,
    canvas, total elapsed time, and render hash
  - `stage1_start` / `stage1_done` / `stage1_failed`
  - `stage2_start` / `stage2_done` / `stage2_failed`
  - `stage2_invalid`: why the first Stage 2 output was retried, response
    length, whether `instructions` existed, and a short preview
  - `render_start` / `render_done`
- LiteRT-LM Stage 2 system prompts explicitly forbid whitespace inside JSON
  numbers because Gemma can emit malformed values such as `0. 0`, `0. 01`,
  or `50 0`.
- Stage 2 JSON ingestion tries strict parsing, JSON object substring parsing,
  and parsing after LiteRT-LM numeric-whitespace repair. If `org.json` accepts
  malformed numbers as strings, keys and string values are trimmed, only
  number-like strings are normalized back to `Int` / `Long` / `Double`, and
  whitespace/newline corruption inside keys is normalized to schema-compatible
  snake_case.
- These logs are for performance investigation only. They must not change the
  server/web-compatible history JSON, Score, SVG, or render metadata formats.
- `engine_init_ms`, `stage1_ms`, `stage2_ms`, `render_ms`, `model_id`, and
  `prompt_chars` are collected from adb logcat and may be saved outside the
  repository when needed. Performance logs are not committed.

As of 2026-05-10, Pixel 9 device measurements with the same prompt,
`ink_season`, `pixel9_landscape_safe`, GPU backend, and MTP enabled show:

- E2B: `engine_init_ms=6741`, `stage1_ms=18422`, `stage2_ms=89507`,
  `render_ms=13`, total `107956ms`. Stage 2 retried.
- E4B: the first run, `perf-litert-e4b-003`, exited during Stage 1 engine
  initialization. The rerun, `perf-litert-e4b-004`, completed with
  `engine_init_ms=12011`, `stage1_ms=29937`, `stage2_ms=41931`,
  `render_ms=47`, total `71933ms`. Stage 2 retried.
- `ConversationConfig(systemInstruction=...)` reduces user-side `prompt_chars`
  to about 31 for Stage 1 and 132 for Stage 2, but the system prompt is still
  passed separately. Total latency therefore remains strongly affected by model
  output length and retry behavior.
- With Stage 1 prompt optimization enabled, E2B, and the same prompt,
  `perf-litert-e2b-opt-002` produced malformed Stage 2 JSON on the first pass:
  numeric whitespace such as `0. 0`, `0. 01`, and `50 0` caused
  `stage2_invalid reason=json_extract_failed` and triggered retry.
- After adding the numeric-whitespace prohibition to the prompt and the JSON
  ingestion repair path, the same condition in `perf-litert-e2b-opt-004`
  completed without retry: `engine_init_ms=3644`, `stage1_ms=10223`,
  `stage2_ms=28124`, total `38466ms`, render hash short `DCB9`.
- The same prompt was also run through server-side `inku-cli paint` with
  `nvidia:google/gemma-4-31b-it`, `ink_season`, and server-supported canvas
  `wide` as `server-stage2-retry-001`. The server result had
  `compose_retry_count=0`, `compose_retry_reasons=[]`,
  `compose_fallback_used=false`, `elapsed_stage2_ms=26060`, and
  `tokens_out_stage2=351`; no server-side Stage 2 retry occurred.
- Therefore the observed retry is treated as a localized Android LiteRT-LM /
  Gemma E2B free-text JSON output issue, not a shared server Stage 2 contract
  issue. The repair remains in the provider-independent Score ingestion layer
  so it also protects against equivalent malformed JSON from other providers.

## 2026-05-10 LiteRT-LM Stage 1 Prompt Optimization Option

As an Android-specific feature, the `Settings > Model Settings > LiteRT-LM`
panel provides a `プロンプト最適化` checkbox.

- The setting is saved in Room `app_settings` as
  `litert_stage1_prompt_optimization` and restored after app restart.
- The default is OFF.
- Even when enabled, it applies only when the Stage 1 model starts with
  `local-litert-lm:`. It must not affect non-local providers such as OpenAI,
  Claude, Gemini, NVIDIA, Ollama, or OVMS.
- When enabled, Stage 1 uses a LiteRT-LM-specific compressed system prompt
  instead of the large web/server Stage 1 prompt, passed through
  `ConversationConfig(systemInstruction=...)`.
- The compressed Stage 1 prompt keeps the following contract:
  - output only normalized DDL text
  - preserve Saijiki vocabulary, attribute retention, concrete counts,
    explicit placement, random-word prohibition, no forced true circles for
    dots/particles/stars/rain/snow/sand/petals, no concrete human/face/animal
    rendering, background contrast preservation, and gray-background
    prohibition
  - include only a small number of Stage 1 examples selected for the input to
    reduce prompt size
- DDL, Score, SVG, history JSON, and render metadata persistence formats are
  unchanged.
- Headless rendering also reads this setting. If the CLI/ADB extra
  `litert_stage1_prompt_optimization` is provided, that value takes precedence.
- Unit tests verify that the compressed prompt is substantially shorter than
  the normal Stage 1 prompt and that key fixture example outputs remain
  aligned.

## 2026-05-10 Prompt Tab Display And LiteRT-LM Compressed Prompts

The `Prompt` tab in the draw screen and history screen generally follows the
server/web `/api/prompts` display behavior.

- For non-LiteRT-LM renders, Android does not persist the exact system prompt
  string used at render time in the history DB. At display time, it reconstructs
  the current normal Android Stage 1 / Stage 2 system prompts.
- This normal display path does not branch the Stage 2 prompt by history model
  kind and does not reselect Stage 1 examples from the input text. Like the
  server/web `OutputTabsContent`, it displays the normal Stage 1 input, Stage 1
  system, Stage 2 input, and Stage 2 system sections.
- As an Android-specific behavior, a history item whose `stage1_model` or
  `stage2_model` starts with `local-litert-lm:` is treated as a LiteRT-LM
  render, and the `Prompt` tab displays LiteRT-LM prompts.
- For LiteRT-LM renders, the Stage 2 system prompt always displays the
  LiteRT-LM-specific compressed Stage 2 prompt.
- For LiteRT-LM renders, the Stage 1 system prompt reflects the current
  `litert_stage1_prompt_optimization` setting at display time. If enabled, the
  LiteRT-LM-specific compressed Stage 1 prompt is displayed; if disabled, the
  normal Stage 1 system prompt is displayed.
- This is an Android-specific display difference only. It must not change DDL,
  Score, SVG, history JSON, render metadata, or render hash persistence formats.

## 2026-05-10 Stability And Security Hardening

The Android app implements the following stability and local-data protection
rules.

- `HeadlessRenderActivity` remains externally launchable in debug builds because
  Android development and external verification require it. In release builds,
  a manifest placeholder sets it to `exported=false`, so normal distribution
  builds cannot be launched by other apps.
- Debug builds keep `HeadlessRenderActivity` externally launchable, but the
  activity does not proceed to rendering unless the caller passes the debug-only
  random token stored in app-internal `files/headless-auth-token` as either the
  `auth_token` or `headless_auth_token` extra.
- `app.inku.mobile.permission.HEADLESS_RENDER` is declared as a signature
  permission for `HeadlessRenderActivity`. Release builds attach this
  permission to the activity.
- Headless `run_id` accepts only `[A-Za-z0-9._-]{1,80}` and the canonical output
  path must remain under `files/headless/<run_id>`.
- Headless `text_file` must not read arbitrary filesystem paths. Input may be
  passed directly through the `text` extra, or by using
  `app:headless-inputs/<file>` to read only from the app-internal dedicated
  input directory.
- Headless input is limited to 250,000 characters. `text_file` input is read
  with an explicit limit instead of using unbounded `readText()`.
- Headless artifacts remain under `files/headless`. At launch, old runs are
  pruned to at most 50 run directories and at most 7 days of retention.
- Headless failure logging records only the exception class and a redacted
  detail capped at 240 characters; it never passes the raw Throwable to Logcat.
- App backup is disabled. The database, history, provider settings, encrypted
  API keys, local model state, and headless outputs are excluded from cloud
  backup and device transfer.
- Remote provider Base URLs must use HTTPS, except for device-local loopback
  HTTP (`localhost`, `127.0.0.1`, or `::1`). User information, queries,
  fragments, and URLs without a host are rejected so credentials cannot be
  embedded in the unencrypted Base URL field. Network Security Config denies
  base cleartext and permits only those three exact loopback destinations. This
  preserves local Ollama / OVMS verification while preventing plaintext
  prompt/API-key transmission to LAN or external HTTP endpoints. Validation is
  performed both when saving a provider setting and when opening a request.
- Remote provider requests do not follow automatic redirects, so an
  `Authorization` header configured for one provider origin is never replayed
  to a redirect target.
- Remote provider HTTP error bodies are redacted before display. Bearer tokens,
  NVIDIA API keys, OpenAI keys, Google API keys, and values that look like
  `api_key`, `authorization`, or `token` are hidden.
- Remote provider HTTP response bodies are not read without limit. Successful
  responses are capped at 2,000,000 characters; error responses are capped at
  16,384 characters and are truncated for display. `HttpURLConnection` is always
  disconnected in `finally`.
- Headless results and remote-provider error display share redaction for API
  keys, Bearer tokens, and internal device data paths.
- Provider and platform exception text crosses the same final redaction boundary
  before it is surfaced in interactive status or export errors.
- The LiteRT-LM provider exposes an explicit `close()` and closes the cached
  Engine when the ViewModel is destroyed and after headless rendering finishes.
  ViewModel destruction must not block the UI thread with `runBlocking`; close
  runs on the Application-scope IO coroutine.
- Draw, DDL render, batch, and demo jobs carry a run id so stale completion or
  failure callbacks from older jobs cannot overwrite the current drawing state.
- Batch execution is limited to 100 items. Inputs above 100 non-empty lines are
  rejected before execution.
- Demo execution is limited to 100 cycles per start and stops when the limit is
  reached.
- Under the 2026-08-24 author ruling, Room v1–9 is intentionally reset once for
  this transition only. Before starting the normal Room singleton, a reset
  coordinator classifies `inku.sqlite`; only the v1–9 allowlist closes open
  handles, removes the database and its journals through the Android database
  API, and removes the derived `files/thumbnails` tree. Old rows are not
  migrated, exported, or retained. The existing bootstrap owner then starts a
  fresh v10 database normally. A missing or zero-byte DB creates fresh v10,
  while an existing v10 DB opens normally without deletion. Downloaded model
  files under `files/models/` are outside SQLite and are not deleted by this
  reset. Version 11 or later, non-empty version 0, and unreadable SQLite DBs
  fail closed without changing database, thumbnail, or model bytes, and show
  only a safety explanation and retry. Retry repeats classification only; it
  never clears or deletes. Schema changes after v10 require an explicit Room
  migration or a new author ruling, and no generic destructive fallback is
  used.
- Local model downloads carry `ModelDownloadSpec.maxDownloadBytes`, and
  downloads are aborted both when `Content-Length` is too large and when the
  streamed byte count exceeds the limit.
- History thumbnail decoding is allowed only for canonical paths under
  `files/thumbnails`, preventing unexpected file decoding if the DB is damaged.
- Compose work-preview and history-thumbnail caches are limited by estimated
  bitmap bytes rather than entry count.
- PNG export recycles its raster Bitmap in `finally` on success and failure and
  removes a partial cache file when encoding or FileProvider URI creation fails.
- Android build number increments only for package-producing tasks such as APK,
  bundle, and install tasks. Avoid running assemble/install for checks that need
  a clean worktree.

## 2026-05-10 Android Performance Optimizations

The Android app implements the following optimizations to improve Pixel 9
history browsing, work previews, and first local-model render latency.

- The history grid loads a `HistoryListItem` DTO and does not select
  `display_svg`, `expanded_ddl`, `score_json`, or `render_metadata_json` for
  list rendering.
- Operations that need the full history payload, such as detail selection,
  replay, JSON display, or Prompt display, lazily load `HistoryItemEntity` by
  history id.
- History thumbnails are persisted at render-save time as 384px WebP files in
  app-internal storage. Room `history_items` stores `thumbnail_path`,
  `thumbnail_width`, and `thumbnail_height`.
- Existing history rows without thumbnails are backfilled at startup, up to 100
  rows per startup pass.
- This schema change uses Room version 2 and `MIGRATION_1_2` to add the three
  thumbnail columns. No destructive migration was used for this historical v2
  change.
- Main work previews in Compose and History reuse bitmap output through an
  `LruCache` keyed by history item, display size, and presentation rotation,
  instead of re-rendering SVG on every recomposition.
- The renderer hot path avoids unnecessary JSON stringify/parse deep copies
  while applying colors. This must not change the server/web-compatible meaning
  of Score, SVG, render metadata, or render hash.
- When a selected LiteRT-LM model is already downloaded and in `ready` state,
  Android attempts a background Engine warmup after settings restore, model
  selection, and model download completion.
  - Warmup is only a latency optimization. It does not change render success
    semantics or the GPU-required/no-CPU-fallback policy.
  - A warmed Engine is reused by the normal render path.
- Settings restore loads `app_settings` in one pass instead of issuing many
  sequential `getSetting()` calls during startup.
- PNG share/export is capped at 4320px height and an estimated 128MB bitmap
  allocation. Oversized exports fail before bitmap creation to avoid OOM.
- These changes are Android-internal performance optimizations. They must not
  change DDL, Score, SVG, history JSON, render metadata, or render hash
  compatibility with server/web.

## 2026-05-10 Android Performance Optimizations, Phase 2

The Android app implements the following additional performance improvements.

- Room DB is upgraded to version 3 and adds composite history indexes for
  `trashed, created_at` and `starred, trashed, created_at`. The schema change is
  handled by `MIGRATION_2_3`; no destructive migration was used for this
  historical v3 change.
- `HistoryListItem` exposes a precomputed lower-case search string so history
  filtering does not rebuild and lowercase the same fields on every query
  change.
- The history Flow is no longer collected at the app root for every tab. It is
  collected only while the History tab is displayed, reducing unnecessary
  compose work during Compose, Demo, and Settings interactions.
- Render save writes the history row first and schedules 384px WebP thumbnail
  generation on a repository IO coroutine. The history list updates after the
  thumbnail columns are written.
- Startup thumbnail backfill runs in small batches of 8 rows with spacing,
  instead of rendering up to 100 thumbnails in one burst.
- Renderer and pipeline hot paths replace several `JSONObject(item.toString())`
  stringify/parse deep copies with top-level JSON object copy helpers. This
  must not change server/web-compatible Score semantics.
- LiteRT-LM streaming response merging uses `StringBuilder` to reduce repeated
  string copies for long Stage 2 outputs.
- Stage 1 system prompt generation has small LRU caches for both the normal
  prompt and the LiteRT-LM compressed prompt, avoiding repeated example
  selection and large string reconstruction for equivalent inputs.
- Model settings UI parses published model IDs through a small LRU cache, so
  identical `publishedModelsJson` values are not reparsed repeatedly.
- PNG export displays a progress indicator and status text so large PNG exports
  do not appear unresponsive.
- These are Android-internal performance optimizations. They do not change
  saved DDL, Score, SVG, history JSON, render metadata, or render hash
  compatibility.

## 2026-07-23 Catching Up With web/server v2, Phase 1 (Score schema / coerce / hash parity)

Android is at generation `1.48.0-android.1` with render engine version `2`, while the
master web/server implementation has reached v2.4.2 and engine 10. The gap corresponds to
`### v1.49` through `### v2.4.2` in `CHANGELOG.ja.md` and includes a change of method in
the drawing core (absolute px replaced by proportional units; closed-shape outlines,
fills, and arcs redrawn as hand strokes) as well as the additions of variation, plugins,
lineage, and tenkei.

The catch-up proceeds in phases. **Phase 1 is limited to letting the Score carry the new
information; it does not touch how anything is drawn.**

Author's rulings (2026-07-23):

- The drawing core (Score schema / coerce, then the renderer) comes first; lineage and UI
  follow.
- **`render_engine_version` keeps reporting `"2"` until engine 10 is reached.** Reporting
  an intermediate value mid-port would change `render_hash`, breaking history
  compatibility and the meaning of the work edition ID.
- Parity between server and Android is required only up to visual equivalence for now;
  byte-identical SVG is a decision to make once parity tests exist. **The Score (JSON) and
  the hashes, however, must match structurally and by value.**
- `android/VERSION` moves to the `2.x` series when engine 10 is reached; until then it
  stays `1.48.0-android.1`.

### Ported in Phase 1

- **Stage 2 tool schema** (`ServerScoreSchemaJson.kt`): `cloudform` added to the
  primitives; `burin` and `drypoint` added to the weights and `rope` removed; `mode`
  (`additive` / `carve`), `carve_depth`, `at` (a placement region resolved at render
  time), `relation` (`along` / `not_touching` / `cutting` / `between` / `touching`, with
  `contact: both_ends`), and `surface` added to instructions; `layout="grid"` with `rows`,
  `cols`, and `jitter` added to arrangements, with the count ceiling raised to 2000 for
  grids; `canvas` now accepts `{aspect, ground}` as well as an ID string.
- **Unknown fields are rejected**: following the server change that added
  `ConfigDict(extra="forbid")` to every Pydantic schema (v1.86.1), every object in the
  schema carries `additionalProperties: false`, and `ServerScoreCoercer` holds the set of
  permitted instruction keys and drops anything outside it. That set matches the
  `Instruction` fields in the server's `schema.py`.
- **Coercion**: normalization for `surface` and `relation` (defaults, range clamping, and
  keeping `contact` only for `touching`), clamping of grid `rows` / `cols` (1-64) and
  `jitter` (0.0-1.0), and required-field repair for `cloudform`.
- **Vocabulary detection** (`ServerScoreSemantics.kt`): `burin` and `drypoint` added to
  weight detection, the removed `rope` dropped, and `cloudform` treated as a shape with a
  `center` and a `size`.
- **Hashes** (`LocalFallbackPipeline.kt`):
  - `dh1` (description identity) follows `identity.py`: NFC normalization, `\r\n` and `\r`
    folded to `\n`, surrounding whitespace stripped, then `"dh1:" + sha256(...)`.
  - `render_hash` is redefined as `rh2`. The payload holds the same eight fields as the
    server's `db.render_hash_for_item` — `version`, `score`, `render_seed`, `vary_seed`,
    `render_build_number`, `render_engine_id`, `render_engine_version`, and
    `render_color_catalog_id` — and the result is `"rh2:" + sha256(canonical_json)`, where
    canonical JSON means sorted keys, `(",", ":")` separators, and no ASCII escaping.
  - **Seed canonicalization**: the server passes `render_seed` and `vary_seed` through
    `_canonical_seed`, which coerces them to integers before hashing, so the string
    `"12345"` and the number `12345` produce the same hash. Android now has an equivalent
    `canonicalSeed`.

### Not ported in Phase 1 (Phase 2 onward)

The Score accepts and preserves the fields above, but **the renderer does not draw them**.
The following belong to Phase 2 and later:

- `surface` texture rendering and `canvas.ground` ground rendering
- grid (tiling) cell expansion
- `cloudform` contour generation (1/f base curve plus a 49-point closed Bezier)
- the `carve` subtractive compositing order (ground → additive → carve → plate tone)
- minor-arc reconstruction for `touching`, and the region/relation resolution order
  (including the double-arc fix from v1.94)
- the proportional-unit rework (engine 7) and the stroke work that follows (engines 8, 9,
  and 10)

### Verification

`app/src/test/java/app/inku/mobile/pipeline/ServerScoreParityTest.kt` was added.

- **The repair path**: the 15 cases from `server/tests/fixtures/stage2/` are carried in
  with their origin noted, and each is fed to `ServerScoreCoercer` as **the kind of
  unpolished Score an LLM emits** — numbers as strings, `position` used in place of
  `center`, unknown fields mixed in — and the result is checked against the fixture's
  `expected.json`. The comparison covers `center`, `position`, `from`, `to`, `radius`,
  `size`, `style`, `weight`, `color`, and `variation` as well as `primitive`, and
  multi-instruction fixtures are checked in full.
- **Hash values**: pinned against values measured on the server.
  - `中心に円を置く。` → `dh1:4acea64b6cec1944e40896dbf6c167322850bd8a2c15938651ffd3275101da99`
  - `上から1/3に横線を引く。` → `dh1:31d1445b92e140db68a8528022f299325eb9cd1e4c873361d5c94b9bcff6e618`
  - `score` = a centered circle of radius 0.1, `render_seed` = `"12345"` (given as a
    string), `vary_seed` = null, `render_build_number` = `"689"`, `render_engine_id` =
    `"default"`, `render_engine_version` = `"2"`, `render_color_catalog_id` =
    `"sumi_traditional"` → `rh2:b96d71a1af99a98373fd47b093b12bd836f9af33a0da0546a1312fdc253adb99`
    (short `DB99`)

    Passing the seed as a string and still matching is what confirms `canonicalSeed` works.

`gradle :app:testDebugUnitTest` passes all 11 tests and `gradle :app:assembleDebug`
succeeds. `android/BUILD_NUMBER` is `148069`; `android/VERSION` remains
`1.48.0-android.1`.

## 2026-07-23 web/server v2 Alignment Phase 2a (Geometry Variation & Wave Phase Seed Tracking)

In accordance with contract `antigravity-android-phase2-renderer.md` §4/§5, Phase 2a of the renderer alignment was completed.
`render_engine_version` remains `"2"` as decreed in ruling 1.

### Scope Ported

- **Geometry Variation (`ServerRendererGeometry.kt`)**:
  - `wavePhase(seed: Int)`: `_hash01(0, seed, "wave-phase") * 2 * Math.PI` derives the noise phase nonlinearly from `seed` when `wave` quality is requested.
  - `periodicValueNoise1D`: Added periodic noise helper for closed contours ($t \in [0, 1)$) to ensure seamless boundary loop continuity.
  - `variedCirclePoints`, `variedEllipsePoints`, `variedPolygonPoints`, `variedArcPathD`:
    Applies variation noise according to `quality` (`wave`, `perlin`, `pink`, `white`) and `dimensions` (`position_x`, `position_y`, `radius`) for circle, ellipse, polygon, rect, and arc primitives.
- **Material Seed Dependency (`ServerRendererMaterial.kt`)**:
  - `seedToInt` normalizes `render_seed` to ensure 100% deterministic output for material lines and powder specks.
- **Renderer Integration (`DefaultSvgRenderer.kt`)**:
  - Evaluates `variation` presence for `circle`, `ellipse`, `square`, `triangle`, `polygon`, and `arc`, outputting distorted `<polygon points="...">` or `<path d="...">` elements accordingly.

### Verification

`app/src/test/java/app/inku/mobile/render/ServerRendererGeometryTest.kt` was added.

- **Wave Phase Seed Dependency**: Verified that seeds 111 and 222 yield distinct wave phases and sample offsets, while identical seeds yield 100% deterministic points.
- **Geometry Distortion & Determinism**: Verified that circle, arc, and polygon variations distort accurately and reproduce identically for identical seeds.

`gradle :app:testDebugUnitTest` (all 15 tests) and `gradle :app:assembleDebug` succeed.
`android/BUILD_NUMBER` is `148070`; `android/VERSION` remains `1.48.0-android.1`.

## 2026-07-23 web/server v2 Alignment Phase 2a′ (Exact Server Alignment of Variation Primitives)

In accordance with contract `antigravity-android-phase2-renderer.md` §8, Phase 2a′ exact alignment of variation primitives (`_hash01`, `_hash_to_unit`) was completed.

### Explicit Separation & Specification of Two Hash Functions

1. **`_hash01(i, seed, salt)`**:
   - String format is **`"{seed}:{salt}:{i}"`** (yielding `"{seed}::{i}"` when `salt` is empty).
   - Extracts the first 4 bytes of SHA-256 digest as a little-endian unsigned 32-bit integer, divided by `0xFFFFFFFF` (4294967295) to produce a float in $[0.0, 1.0]$. Used for `wavePhase` etc.
2. **`_hash_to_unit(i, seed)`**:
   - Has a completely independent arithmetic structure from `_hash01`. String format is **`"{seed}:{i}"`** (no salt).
   - Extracts the first 8 bytes of SHA-256 digest as a little-endian **signed 64-bit integer** (`Long`), divided by $2^{63}$ (`9223372036854775808.0`) to produce a float in $[-1.0, 1.0]$.
   - Used as the foundation for `valueNoise1D` (Perlin lattice) and `white` noise.

### Verification

Added `testReferencePrimitivesExactParity` to `ServerRendererGeometryTest.kt` to assert against `renderer_variation_primitives.json`.

- All items for `wave_phase` (3 cases), `hash01` (6 cases), `hash_to_unit` (5 cases, including negative $i$), `value_noise_1d` (5 cases), `periodic_value_noise_1d` (5 cases), `sample_offset` (36 samples), and `sample_offset_periodic` (36 samples) match server measured values 100% within **tolerance 1e-9**.

`gradle :app:testDebugUnitTest` (all 16 tests) and `gradle :app:assembleDebug` succeed.
`android/BUILD_NUMBER` is `148071`; `android/VERSION` remains `1.48.0-android.1`.

## 2026-07-23 web/server v2 Alignment Phase 2b (Full Proportional Scale Rework of px Constants)

In accordance with contract `antigravity-android-phase2-renderer.md` §9, absolute px constants were refactored into a proportional scaling system based on `canvas.unit` and shape representative sizes (aligning with engine 7 / v2.1.0).

### Explicit Differentiation of Scaling Systems

1. **`canvas.unit` System (`min(width, height)`)**:
   - Stroke width $\text{strokeWidthPx}$ ($\text{base} \times \frac{\text{unit}}{1000}$), segment target length ($\text{unit} \times 0.01$), stroke sample target ($\text{unit} \times \frac{1}{49}$), and material outline offset floor ($\text{unit} \times 0.0035$).
2. **Shape Representative Size $\text{representativeSizePx}$ System**:
   - `circle` / `polygon` / `arc`: Radius $r \cdot \text{unit}$
   - `ellipse`: Geometric mean of 2 radii $\sqrt{r_x \cdot r_y}$
   - `square` / `triangle` / `cloudform`: Half of short side ($\min(w, h) / 2$)
   - `line`: Line length $\text{hypot}(dx, dy)$
   - Lower clamp $\text{clampedRepresentativePx}$: $\max(\text{rep}, \text{unit} \times 0.02)$
   - Variation amplitude `amplitudePx` (ratios 0.025/0.08/0.18, max $0.40 \times \text{rep}$), blur std `blurStdPx` (ratios 0.009/0.03/0.07, min $\text{unit} \times 0.0005$).

### Verification

Added `ServerRendererProportionalTest.kt` to assert against `renderer_proportional.json` across 4 aspect ratios (`square`, `wide`, `pillar`, `vertical`).

- `representative_size_px` (28 cases), `amplitude_px` (84 cases), `blur_std_px` (84 cases), and `stroke_width_px` (40 cases) match 100% within **tolerance 1e-9**.
- Integer rounding items `segment_count` (20 cases), `stroke_sample_count` (20 cases), and `speck_count` (60 cases) match 100% via Banker's Rounding (`Math.rint(...).toInt()`).

`gradle :app:testDebugUnitTest` (all 17 tests) and `gradle :app:assembleDebug` succeed.
`android/BUILD_NUMBER` is `148072`; `android/VERSION` remains `1.48.0-android.1`.

## 2026-07-23 web/server v2 Alignment Phase 2b′ (Wiring Proportional Scale to Render Pipeline & Resolving Unimplemented Items)

In accordance with contract `antigravity-android-phase2-renderer.md` §10, proportional scale functions added in 2b were fully wired into the rendering pipeline (`DefaultSvgRenderer.kt`, `ServerRendererGeometry.kt`, `ServerRendererStyle.kt`, `ServerRendererMaterial.kt`), removing all hardcoded legacy absolute functions and default parameters.

### Wiring & Resolution of Unimplemented Requirements
1. **Complete Removal of Legacy Functions & Defaults**: Removed `ServerRendererGeometry.getAmplitudePx` in favor of `amplitudePx`. Removed default parameter `= 1000.0` from `ServerRendererStyle.strokeAttrs` and `strokeWidth`.
2. **Full Propagation of Canvas `unit` (`min(width, height)`)**: Threaded `unit` down from `DefaultSvgRenderer` to all geometry, material, and style calls.

## 2026-07-25 render engine 12 Catch-up Phase 4b′ (Material Outline Layer Re-implementation & Exact Parity Verification)

In accordance with contract `antigravity-android-engine12.md` §9, re-implemented the material outline layer (`<polyline class="material-outline">`) and added exact string parity assertions for `points` and `stroke-dasharray`.

### Implementation & Parity Fixes
1. **`ServerRendererMaterial.kt` Direct Port Fixes**:
   - Fixed redundant `scale` multiplication in `outlineOffsetPx` to match `_outline_offset_px`.
   - Formatted seed in `hash01` as `${seed.toULong()}:$salt:$i` (unsigned uint64 decimal representation).
   - Unified `variedDashPattern` (3 decimal places) and `scaleDash` (`fmt` 6 decimal places) formats with Python implementation.
2. **`DefaultSvgRenderer.kt` Pipeline Fixes**:
   - Passed normalized 64-bit uint64 seed (`seedLong`) derived via `seedForInstruction` to `ServerRendererMaterial.lineGroup` via `instructionSeed`.
   - Bound `materialCenterline` to `centerline` (varied centerline) when `ins.variation` is present.
3. **Exact String Parity Tests (`DefaultSvgRendererPhase2fTest.kt`)**:
   - Added `testMaterialOutlinePointsAndDashArrayExactParity` verifying exact string parity (`assertEquals`) of `points` and `stroke-dasharray` against reference SVGs for `02_line_brush`, `09_line_white`, `14_region_then_relation`, and `15_line_brush_wild`.
4. **Mutation Sensitivity Verification**:
   - Verified that adding a `1e-6` perturbation (`0.003500001`) to `outlineOffsetPx` floor causes `testMaterialOutlinePointsAndDashArrayExactParity` to FAIL.

### Verification Results
- All 68 unit tests PASS 100% (`PASS 68 / Failures 0 / Errors 0 / Skipped 0`).
- `android/BUILD_NUMBER` is **`148088`**.
3. **Dynamic Blur Filter Aggregation**: Replaced static `blur-fine / blur-medium / blur-broad` with dynamic `filter_id = "blur-${amp}-${int(std*10)}"` aggregation computed from `blurStdPx` and outputted to `<defs>`.
4. **Proportional Texture Filters**: Updated `baseFrequency` to be inversely proportional to `unit` (`base * (1000.0 / unit)`) and displacement scale to be proportional to `unit`.
5. **Material Constraints**: Applied material outline offset floor `0.0035 * unit` (preserving sign via `Math.copySign`), outline opacity floor 0.5 (capped at 1.0), speck opacity floor 0.4 (capped at 1.0), and perimeter-proportional speck counts.

### Verification
Added `ServerRendererProportionalWiringTest.kt` to assert rendered SVG output across 4 dimensions:
- **Stroke Width Scaling**: 9 weights across `square` (unit 1000) and `pillar` (unit 200) match reference fixture `stroke_width_px` within 1e-9 tolerance.
- **Variation Amplitude Scaling**: Wave variation radius deviation ratio between square and pillar equals 5.0 (±5% tolerance) and remains within upper bounds (16.0 for square / 3.2 for pillar).
- **Blur Scaling**: `<feGaussianBlur>` `stdDeviation` dynamically scales (6.0 for square / 1.2 for pillar).
- **Material Scaling**: Speck counts and outline offset floor (0.7px for pillar) are accurately reflected in rendered SVG elements.

`gradle :app:testDebugUnitTest --rerun-tasks` (all 21 tests) and `gradle :app:assembleDebug` succeed.
`android/BUILD_NUMBER` incremented to `148073`.

## 2026-07-23 web/server v2 Alignment Phase 2c (Creation of `ServerStrokeEngine.kt` & Verification)

In accordance with contract `antigravity-android-phase2-renderer.md` §8, `server/src/inku_server/stroke_engine.py` (438 lines) was fully ported to Kotlin as new file `ServerStrokeEngine.kt` and verified with `ServerStrokeEngineTest.kt`.

### Key Design Rationale & Algorithm Details

1. **`_unit` Hash Construction**:
   - Distinct from `_hash01` and `_hash_to_unit`, the hash format string is **`"{seed}:{label}:{index}"`**.
   - Extracts the first 8 bytes of SHA-256 as an **Unsigned Little-Endian 64-bit integer (`ULong`)**, divided by `2^64 - 1` (`18446744073709551615.0`) to produce a float in $[0.0, 1.0]$.
2. **Separation of Integrators in `synthesize_stroke` and `synthesize_along`**:
   - `synthesize_stroke` (straight line) and `synthesize_along` (arbitrary centerline) use different integration formulas.
   - `synthesize_along` feeds forward the intended step vector (`step`), leaving the spring tracker to carry only the residual deviation to prevent radial shrinkage on curves. The two integrators are kept strictly separate.
3. **Negative Indexing, Seam Ramping & Event Window**:
   - Centerline normal calculations handle negative indices via `(index - 1 + count) % count` for closed contours.
   - `_arc_length_parameters` includes the seam segment in `total` for closed loops but not in `running`, ensuring `parameters.last() < 1.0`.
   - `_event_map` scans window `3 until (count - 3)` and caps at 2 events max via early `break`.
   - `polygon_path` / `ring_path` path generation applies Python-compatible HALF_EVEN rounding.

### Verification

`ServerStrokeEngineTest.kt` was created to perform exact parity testing against 4 server reference JSON fixtures:

- `stroke_engine_primitives.json`: `grammars` (10 weights exact match), `unit` (56 cases, 1e-12 tolerance), `smooth_noise` (24 cases, 1e-12 tolerance), `event_map` (16 cases exact match), `centerline` (3 cases, 1e-12 tolerance).
- `stroke_engine_latent_energy.json`: 3 seeds × 21 samples (1e-6 tolerance).
- `stroke_engine_synthesize_stroke.json`: 9 cases for `samples` (1e-6), `outline` (1e-6), `event_count`, `burr_side`, `burr_opacity` (1e-9), and `path_d` (exact string match).
- `stroke_engine_synthesize_along.json`: 5 cases for `samples`, `left`, `right` (1e-4 tolerance), and `path_d` (exact string match).

`gradle :app:testDebugUnitTest --rerun-tasks` (all 25 tests) and `gradle :app:assembleDebug` succeed.
`android/BUILD_NUMBER` incremented to `148074`. `android/VERSION` remains `1.48.0-android.1`.

## 2026-07-23 web/server v2 Alignment Phase 2d (Line Expressive Rendering `stroke-engine-v1`)

In accordance with contract `antigravity-android-phase2-renderer.md` §8, non-`rotring` `primitive == "line"` rendering was routed to `ServerStrokeEngine.synthesizeStroke`, emitting `<g class="stroke-engine-v1 controls-N events-M">` containing variable-width outline `<path>` elements (`rotring` lines remain geometric `<line>` / `<polyline>`).

### Implementation & Seed Calculation Synchronization

1. **Expressive `line` Rendering in `DefaultSvgRenderer.kt`**:
   - Delegates non-`rotring` line rendering to `renderHandStroke` to construct `stroke-engine-v1` groups.
   - For lines with variation (`needsPathVariation`), the first `synthesizeStroke` pass (39 samples) determines the group `class` attribute (`controls-39 events-M`), while the second `synthesizeStroke` pass (`centerline.size` samples) provides per-sample widths to `outlineForCenterline` for the variable-width band.
2. **Key & Seed Parity with Python `_seed_for_instruction`**:
   - `serverInstructionJson` matches Python Pydantic `model_dump(mode="json")` exact key order, `from_` key alias, `variation` filtering (`null` for lines without variation), and default `null` fields (`center`, `radius`, `at`, `relation`, `surface`, etc.).
   - Appends `:render:{renderSeed}` and interprets SHA-256 digest bytes as Little-Endian Unsigned 64-bit integer (`ULong`).
3. **64-bit Seed Formatting & Variation Hash Repairs**:
   - `ServerStrokeEngine.kt` `unitHash` formats `$seed` as unsigned 64-bit string (`seed.toULong().toString()`), matching Python's `f"{seed}:{label}:{index}"`.
   - `ServerRendererGeometry.kt` replaces 32-bit truncation `seedToInt` with `seedToLong`, maintaining 64-bit seed values across `hash01`, `signedHash`, `sampleOffset`, and `xorSeed` (`seed ^ 0x9E37`).

### Verification

`DefaultSvgRendererPhase2dTest.kt` was created to perform exact parity validation against server reference SVG fixtures:

- `02_line_brush.svg`: `stroke-engine-v1 controls-39 events-2` class attribute and `path d` coordinate string **match reference SVG exactly**.
- `09_line_white.svg`: `stroke-engine-v1 controls-39 events-0` class attribute and varied centerline band `path d` coordinate string **match reference SVG exactly**.
- `05_circle_rotring.svg` (Rotring Verification): Does not create `stroke-engine-v1` group and renders geometric `<line>` correctly.

`gradle :app:testDebugUnitTest --rerun-tasks` (all 28 tests) and `gradle :app:assembleDebug` succeed.
`android/BUILD_NUMBER` incremented to `148075`. `android/VERSION` remains `1.48.0-android.1`.

## 2026-07-23 web/server v2 Alignment Phase 2e (Closed Shape Expressive Outline `contour-stroke-v1`)

In accordance with contract `antigravity-android-phase2-renderer.md` §8, closed shape primitives (`circle`, `ellipse`, `square`, `triangle`, `polygon`) with non-`rotring` weights were migrated to single-stroke ring bands (`contour-stroke-v1` with `fill-rule="evenodd"` 2-subpath `<path>`). `rotring` shapes maintain their original geometric elements.

### Implementation & Seed Calculation Synchronization

1. **64-bit Seed Truncation Elimination**:
   - Completely removed `seedToInt` (32-bit truncation) across `ServerRendererGeometry.kt`, `ServerRendererMaterial.kt`, and `DefaultSvgRenderer.kt`, preserving 64-bit seed values (`Long` representing unsigned 64-bit bit patterns) throughout.
   - Added parity test in `ServerRendererGeometryTest.kt` verifying `renderer_seed_range.json` reference values (`stroke_engine_unit`, `renderer_hash01`, `renderer_hash_to_unit`, `instruction_seed`), proving 100% deterministic seed calculation matching Python server.
2. **`contour-stroke-v1` Band Generation in `DefaultSvgRenderer.kt`**:
   - Non-`rotring` closed shapes use `usesHandStroke(weight)` (`weight != "rotring" && weight in GRAMMARS`) to synthesize `contour-stroke-v1` bands.
   - Non-varied shapes sample contours based on `strokeSampleCount`.
   - Varied shapes sample contours based on `segmentCount` and apply per-edge seeds (`seed + (i + 1) * 7919`) and representative dimension amplitude `amp` for polygons.
   - Base shape elements update `fill` and `stroke` according to `region_fill` (`false` if `surface` specified), scaling `stroke-width` by 0.42 for non-`solid` styles.
   - `drypoint` shapes render burr polygons using per-sample normals `centerlineNormals`.

### Verification

`DefaultSvgRendererPhase2eTest.kt` and `ServerRendererGeometryTest.kt` were created and expanded to validate structural and exact string parity against reference server SVGs:

- `01_circle_pen.svg`, `07_circle_wave.svg`, `08_circle_perlin.svg`: `contour-stroke-v1` class attribute and `<path d="...">` coordinate strings **match reference SVGs exactly**.
- `05_circle_rotring.svg`: Does not create `contour-stroke-v1` band and renders plain `<circle>`.
- `03_square_filled.svg`, `06_surface_hatch.svg`: `contour-stroke-v1` class attributes match reference SVGs.

`gradle :app:testDebugUnitTest --rerun-tasks` (all 35 tests) and `gradle :app:assembleDebug` succeed.
`android/BUILD_NUMBER` incremented to `148076`. `android/VERSION` remains `1.48.0-android.1`.

## 2026-07-23 web/server v2 Alignment Phase 2f (Surface Texture & Hatch `surface-stroke-v1` + Arc `arc-stroke-v1` Full Parity)

In accordance with contract `antigravity-android-phase2-renderer.md` §8, full Android rendering synchronization for surface textures / hatches (`surface-stroke-v1`) and arc strokes (`arc-stroke-v1`) was completed.

### Implementation Details

1. **Surface Texture & Hatch Rendering (`renderSurfaceVectors`)**:
   - Renders hatch lines and stipple groups when `surface` is specified, applying `class="surface-stroke-v1 hatch-spacing-..."` directly to child elements (`<path>` or `<line>`).
   - For non-`rotring` weights (`pencil`, `pen`, `marker`, `crayon`, etc.), converts hatch segments to hand-drawn strokes (`hatchStroke`) via `ServerStrokeEngine.synthesizeAlong` and outputs them using `contourStrokePath`.
   - Implemented shape-specific scanline intersection algorithms (`surfaceScanlineSegments`) for `circle`, `ellipse`, `square`, `triangle`, `polygon`, `arc`, and `cloudform` bounding boxes and scanline clips.
2. **Arc Expressive Stroke Rendering (`renderArcHandStroke`)**:
   - Generates expressive hand strokes (`arc-stroke-v1`) for `arc` primitives, emitting intent lines (`polyline` / `path`) and outline band paths (`contourStrokePath`) in exact sequence.
   - Fully synchronized `arcPointsWithVariation` endpoint pinning contract (`basePoints[0]` and `basePoints[last]` pinned, parameterized via `i / last`).
3. **Material Outline Profile (`ServerRendererMaterial.kt`)**:
   - Added `class="material-outline"` to `circleOutline`, `ellipseOutline`, `rectOutline`, and `arcOutline` elements, aligning with Python `s1` material intensity level (`offsetGain = 2.8`, `opacityGain = 1.8`, `offsetFloor = 0.0035 * unit`, `opacityFloor = 0.50`).
4. **Seed & Field Serialization Alignment**:
   - Strictly aligned with Pydantic JSON field aliases: `serverInstructionJson` uses `"from_"` (matching Python `model_dump(mode="json")`), while `surfaceSeed` uses `"from"` (matching `model_dump_json(by_alias=True)`).
   - `synthesizeAlong` pins open stroke endpoints (`samples[0]` and `samples[last]`) to `points[0]` / `points[last]` when `closed = false`.

### Verification

Created and expanded `DefaultSvgRendererPhase2fTest.kt` to validate structural and exact string parity against 10 reference server SVGs:

- **Reference SVG Parity**: All 10 reference SVGs (`01_circle_pen.svg`, `03_square_filled.svg`, `04_arc_crayon.svg`, `05_circle_rotring.svg`, `06_surface_hatch.svg`, `07_circle_wave.svg`, `08_circle_perlin.svg`, `10_arc_wave.svg`, etc.) match 100% in structure (element count, order, `class` attributes) and `<path d="...">` coordinate strings.
- `gradle :app:testDebugUnitTest --rerun-tasks` (all 44 unit tests) passes 100%.
- `gradle :app:assembleDebug` succeeds, incrementing `android/BUILD_NUMBER` to `148077`. `android/VERSION` remains `1.48.0-android.1`.

## 2026-07-23 web/server v2 Alignment Phase 2g (Cloudform Contour, Touching Reconstruction, Region/Relation Ordering & 2f Remediation)

In accordance with contract `antigravity-android-phase2-renderer.md` §8, the final Phase 2 stage (Phase 2g) covering cloudform contour generation, minor-arc reconstruction for `touching`, region/relation resolution ordering, and 2f leftover remediations was completed.

### Implementation & Remediation Details

1. **2f Leftover Remediation (⓪)**:
   - Replaced 11 invalid color catalog ID references (`"sumi"`, `"sumi_traditional"`) in test code with valid `"default"`, verifying all tests pass.
   - Documented decision on unknown catalog IDs: retained deterministic fallback to `"default"` via `ColorCatalogs.get()` to preserve Android native application stability and robust UI rendering.
   - Corrected 2f section documentation errors in `ANDROID_SPEC.ja.md` and `ANDROID_SPEC.md` regarding reference SVG enumeration, structural vs path coordinate parity distinctions, engine 10 arrival, and `2.0.0-android.1` version numbering.
2. **Cloudform Contour Generation (`ServerRendererGeometry.kt`)**:
   - Ported `generateCloudformContour`, `sampleClosedCatmullRom`, 1/f harmonic bases, 49-point closed Bezier curves, and self-intersection / curvature / clearance bounding constraints from `cloudform.py`.
3. **`touching` Reconstruction & Performance Resolution Order (`DefaultSvgRenderer.kt`)**:
   - Integrated `resolvePerformanceScore` into `DefaultSvgRenderer` preprocessing pipeline, enforcing region placement (`resolveAtRegion`) prior to relation resolution (`resolveRelation`: `touching`, `along`, `cutting`, `between`, `not_touching`) to match server v1.94 ordering.
   - Synchronized contact-preserving minor arc reconstruction via `minorArcDelta` and `arcFromEndpointsAndSagitta`.

### Verification

XML test result aggregation (`app/build/test-results/testDebugUnitTest/*.xml`) confirms all 45 unit tests pass 100% (including all 10 reference SVG structural/class parity checks, non-band rotring behavior, and cloudform determinism).
`render_engine_version` remains `"10"`.
`gradle :app:assembleDebug` succeeds, incrementing `android/BUILD_NUMBER` to `148078`. `android/VERSION` remains `2.0.0-android.1`.

## 2026-07-23 web/server v2 Alignment Phase 2g′ (Cloudform, Arc Geometry Flags, Touching Sagitta & Reference SVG Parity)

In accordance with contract `antigravity-android-phase2-renderer.md` §8 Phase 2g′, parity alignment between Python reference implementation (`renderer_cloudform_and_relations.json` and reference SVGs 11–14: `11_cloudform_pencil.svg`, `12_cloudform_rotring.svg`, `13_touching_arcs.svg`, `14_region_then_relation.svg`) and the Android rendering engine was executed.

### Implementation & Parity Details

1. **Minor Arc Geometry Alignment (`ServerRendererGeometry.kt`)**:
   - Synchronized `arcPathD` formula with Python server `renderer.py:3493-3504` (`minorArcDelta` and `sweep = 0` if `delta > 0.0` else `1`).
   - Consolidated `energyLateral` lookup to `GRAMMARS[weight]` constant table.
2. **Hand Stroke, ID Hierarchy & `touching` Orientation (`DefaultSvgRenderer.kt`)**:
   - Fixed Y-coordinate subtraction sign (`cy - r * sin(rad)`) in `performedArcSagitta` and `canvasEndpointGeometry` for screen coordinates, resolving `touching` arc curvature inversion.
   - Appended `<path class="cloudform contour-v1 stroke-engine-touch" ...>` attributes for `cloudform` primitives.
   - Emitted top-level `<g id="instruction_...">` and `<g id="mark_...">` hierarchy when `svgProfile == "editable"`.
3. **Test Infrastructure (`ServerRendererCloudformAndRelationsTest.kt`)**:
   - Updated regex pattern `d="([^"]+)"` to `\bd="([^"]+)"` to eliminate false attribute matches on `<metadata id="...">`.
   - Injected `render_seed` into `score` object in `renderFromIndexEntry`.

### Verification

All 54 unit tests pass 100% via `gradle :app:testDebugUnitTest --rerun-tasks`.
`gradle :app:assembleDebug` succeeds, incrementing `android/BUILD_NUMBER` to `148079`. `android/VERSION` remains `2.0.0-android.1`.

## 2026-07-24 web/server v2 Alignment Phase 2g″ (Cloudform Normal Direction Sign, Test Tolerance Tightening & 2g′ Doc Correction)

In accordance with contract `antigravity-android-phase2-renderer.md` §8 Phase 2g″ (Remanded Revision), the cloudform contour normal vector sign condition was fixed, and test tolerances were tightened to exact requirements.

### Implementation & Remediation Details

1. **Cloudform Normal Direction Sign Fix (`ServerRendererGeometry.kt:881`)**:
   - Inverted the normal direction reversal condition from `if (nx * towardCenterX + ny * towardCenterY > 0)` to `if (nx * towardCenterX + ny * towardCenterY < 0)` (matching `server/cloudform.py:229`). This fixed waist displacements to deform inward (waist/concave) rather than expanding outward (convex).
2. **`DefaultSvgRenderer` Cloudform Seed Derivation (`DefaultSvgRenderer.kt:327`)**:
   - Updated `performanceSeed` argument in `generateCloudformContour` from `renderSeed` directly to `seedForInstruction(ins, renderSeed)`.
3. **Test Tightening & Negative Failure Proof (`ServerRendererCloudformAndRelationsTest.kt`)**:
   - Removed `0.05` tolerance in `testCloudformContourParity`, enforcing `1e-9` point tolerance and exact `<path d>` string equality across all 14 cases.
   - Added exact `<path d>` equality checks for `11_cloudform_pencil.svg` and `12_cloudform_rotring.svg` in `testReferenceSvgParity11To14`.
   - Verified that prior to the sign fix, the tightened assertions failed as expected on `testCloudformContourParity` (hair-plain Point 11: `expected:<0.531388453> but was:<0.53138964464791>`) and `testReferenceSvgParity11To14` (`11_cloudform_pencil` path d mismatch).
4. **Documentation Correction**:
   - Corrected SVG filenames (`11_cloudform_pencil.svg`, `12_cloudform_rotring.svg`, `14_region_then_relation.svg`) and parity scope descriptions in the Phase 2g′ section.

### Verification

- `render_engine_version` remains `"10"`.
- XML test aggregation (`app/build/test-results/testDebugUnitTest/*.xml`) confirms 54 unit tests across 12 files pass 100%.
- `gradle :app:assembleDebug` incremented `android/BUILD_NUMBER` to `148080`. `android/VERSION` remains `2.0.0-android.1`.

## 2026-07-24 web/server v2 Alignment Phase 3a (Stage 1.5 Expander Core, Profile, Composition Family & Deterministic Selection)

In accordance with contract `antigravity-android-phase3-expander.md` §8 Phase 3a, the Stage 1.5 DDL expander core (`_expand_ja` / `_expand_en`), filter profiles, dynamic focus replacement, category planning, candidate selection, and composition family application were ported to Android.

### Implementation & Parity Details

1. **Expander Core & Filter Profiles (`WebDdlExpander.kt`)**:
   - Expanded parameter signature for `expandIntermediateDdl` to accept future Phase 3b/3c/3d parameters (`tenkei`, `focus`, `variationAmplitude`, `variationSeed`, `variationReport`, `enablePlugins`, `pluginInstructionsPresent`).
   - Ported deterministic profile resolution (`_profile_ja` / `_profile_en`) for `intensity`, `tags`, and `mode`.
   - Replaced static center keywords in DDL (`画面中央`, `near the center`, etc.) with hash-derived focus ids (`_reframe_static_center_ja` / `_reframe_static_center_en`).
2. **Deterministic Candidate Selection & Hash Parity**:
   - Implemented Python `_seed`-compatible SHA-256 Big-Endian 64-bit unsigned integer (`ULong`) hashing function.
   - Fixed 64-bit unsigned integer string formatting using `java.lang.Long.toUnsignedString` for `varySeed` to prevent values >= 2^63 from printing negative values.
   - Synchronized category counts (`_category_plan`, `_cap_category_plan`), deterministic selection (`_select_category`, `_category_pool`, `_pick`), and composition family text rewrite (`_apply_composition_family_ja`, `_apply_composition_family_en`).
3. **Phase 3a Corpus Test Infrastructure (`WebDdlExpanderPhase3aTest.kt`)**:
   - Dynamically loaded reference corpus `ddl_expand.json` and verified exact string equality (`assertEquals`) for the 7 Phase 3a corpus cases (`A-base-ja`, `A-base-en`, `B-context-differs`, `B-context-none`, `B-vary-seed-0`, `B-vary-seed-12345`, `B-vary-seed-9223372036854775809`).

### Verification

- `render_engine_version` remains `"10"`.
- XML test aggregation (`app/build/test-results/testDebugUnitTest/*.xml`) confirms 58 unit tests across 13 files pass 100%.
- `gradle :app:assembleDebug` succeeded, incrementing `android/BUILD_NUMBER` to `148081`. `android/VERSION` remains `2.0.0-android.1`.









## 2026-07-24 web/server v2.4.8 Alignment Phase 2h (Master Grid, Render Engine 11)

Following the contract `antigravity-android-phase2h-master-grid.md`, Android now writes
every number on the **master grid** that web/server declared at engine 11: six decimal
places, fixed. **No geometry changed. Only the places that turn a number into a string.**

### Implementation

1. **Declaring the grid (`ServerRendererGeometry.kt`)**:
   - `MASTER_GRID_DECIMALS = 6` as a constant; `fmt` moves from `"%.3f"` to
     `"%.${MASTER_GRID_DECIMALS}f"` with an explicit `Locale.US`. **Trailing zeros are kept.**
   - `-0.000000` collapses to `0.000000`, matching the signed-zero case that
     `master_grid.py` handles explicitly on the server.
2. **Removing the duplicate (`DefaultSvgRenderer.kt`)**:
   - `fmt3` was an identical second implementation and is gone. **A duplicate lets a
     missed call site pass in silence.**
   - `class="hatch-spacing-%.3f"` stays at three digits: it is an identifier, not a
     coordinate (same as `renderer.py:2190`).
3. **Forcing the grid at one point (`DefaultSvgRenderer.kt`)**:
   - `applyMasterGrid` runs once over the assembled SVG, mirroring
     `renderer.py::_apply_master_grid`, with the same three exempt attributes
     (`version` / `class` / `id`).
   - **Kotlin's `Double.toString()` emits exponent forms such as `1.0E-5`** when a value
     is interpolated directly, so without this pass those numbers would sit off the grid.
4. **Stroke coordinates (`ServerStrokeEngine.kt`)**: `formatCoord` drops
   `BigDecimal.setScale(3, HALF_EVEN)` in favour of `ServerRendererGeometry.fmt`, so
   `path d` lands on the same grid.
5. **Cloudform contours (`ServerRendererGeometry.kt`)**: `closedCatmullRomPath` keeps a
   local three-digit format because **the server quantises there too**
   (`cloudform.py:134,143`); `applyMasterGrid` then pads it to six. Writing six digits
   directly here would diverge from the server by one digit.
6. **Version claim**: `render_engine_version` moves from `"10"` to `"11"`.

### Verification

- Counting `app/build/test-results/testDebugUnitTest/*.xml` by hand: **61 tests,
  0 failures, 0 errors** (58 baseline + 3 discriminating). All 12 tests that were red at
  the start are green, and **not one of their assertions was rewritten**.
- **Each discriminating test was shown to fail under a targeted perturbation**:
  (1) `MASTER_GRID_DECIMALS` 6 -> 5 fails `testEveryEmittedNumberSitsOnMasterGrid`;
  (2) gridding integers as well fails `testIntegersRemainIntegers`;
  (3) dropping `Locale.US` fails `testLocaleIndependence`.
- **Formatting fidelity measured**: `String.format(Locale.US, "%.6f", v)` was compared
  against `BigDecimal(v).setScale(6, HALF_EVEN)` — which is what Python's `f"{v:.6f}"`
  means — over two million random values in 0..1000, with **zero mismatches**. Within
  that range the JVM formatter does not diverge from Python.
- `android/VERSION` stays `2.0.0-android.1` and `android/BUILD_NUMBER` stays `148081`.
  Only `android/` changed; server, web, cli and shared are untouched.

## 2026-07-24 web/server v2 Alignment Phase 3b (Stage 1.5 Variation Alignment)

In accordance with contract `antigravity-android-phase3-expander.md` §8 Phase 3b, the Stage 1.5 variation feature (`build_variation_plan`, `_variation_ranked_axes`, `_variation_base_offset`, `_shift_*`, `_apply_count_axes`, `_variation_moved_axes`, `_resolve_focus_id`) was fully ported to Android.

### Implementation & Parity Details

1. **Variation Structure & Constants (`WebDdlExpander.kt`)**:
   - Ported `VariationPlan` data class, amplitude ranks (`small`, `medium`, `large`), 7 axes (`type_swap`, `count`, `touch`, `focus`, `color`, `composition`, `type_family`), tier definitions, and amplitude axis range mappings.
   - Deterministic plan generation implemented via `buildVariationPlan`, `variationRankedAxes`, and `variationBaseOffset`.
2. **Unsigned 64-bit Hash Key Consistency**:
   - Standardized seed string key generation (e.g. `$amplitude:${java.lang.Long.toUnsignedString(seed)}`) using `java.lang.Long.toUnsignedString` to prevent unsigned 64-bit integers >= 2^63 from printing negative values and causing key misalignment.
3. **Effective Variation Plan & Decision Point Shifts**:
   - Ported `effectiveVariationPlan` to dynamically verify actual output string diffs and fall back or shift axes deterministically.
   - Applied shifts at decision points (`AXIS_COLOR`, `AXIS_TOUCH`, `AXIS_COMPOSITION`, `AXIS_TYPE_SWAP`, `AXIS_COUNT`, `AXIS_TYPE_FAMILY`, `AXIS_FOCUS`) via `shiftChoice`, `shiftCategoryCount`, `shiftCategoryFamily`, and `resolveFocusId`.
4. **Dynamic `variation_report` Generation**:
   - Implemented `variationMovedAxes` to record only axes that caused visible output changes, populating `moved_axes` and `resolved_focus` in `variationReport`.
5. **Phase 3b Corpus Test Suite (`WebDdlExpanderPhase3bTest.kt`)**:
   - Automated testing against 16 Phase 3b corpus cases (`A-variation-*` 8 cases, `B-variation-*` 3 cases, `B-focus-*` 5 cases) in `ddl_expand.json`, verifying exact output string matching (`assertEquals`) and `variation_report` parity.

### Verification

- `render_engine_version` remains `"11"`.
- XML test aggregation (`app/build/test-results/testDebugUnitTest/*.xml`) confirms 62 unit tests pass 100% (0 failures, 0 errors).
- `gradle :app:assembleDebug` succeeded, incrementing `android/BUILD_NUMBER` to `148082`. `android/VERSION` remains `2.0.0-android.1`.


## 2026-07-25 web/server v2 Catch-up Phase 3d (Built-in Nature Plugin Expansion)

Per contract `antigravity-android-phase3-expander.md` §8 Phase 3d, the built-in nature
plugin expansion (`Nature.風` / `Nature.うねり` / `Nature.無風` and the English spellings
`wind` / `undulation` / `stillness` / `calm`) was ported to Android.

### Implementation Details

1. **Nature Plugin Regex and Term Extraction (`WebDdlExpander.kt`)**:
   - Defined `NATURE_PLUGIN_RE` (`Nature.(風|うねり|無風|wind|undulation|stillness|calm)`) and
     `naturePluginTerms`, which deterministically maps the matched keywords onto the category
     tag set `"wind"`, `"undulation"`, `"stillness"`.
2. **Sentence Removal and Macro Composition**:
   - `dropNaturePluginSentences` removes every sentence matching `NATURE_PLUGIN_RE` and
     recomposes the remainder with the language-appropriate terminator handling (`joinSentences`).
   - `applyNaturePluginMacros` deterministically inserts the natural-language macro that
     corresponds to the extracted tags and the language.
3. **Wiring into the Expansion Entry Point**:
   - `expandIntermediateDdl` calls `applyNaturePluginMacros` at its head (right after `sanitized`
     is produced), expanding only when `enablePlugins=true` and passing the text through untouched
     when it is `false`. This matches the server order
     (sanitize → avoid gray background → nature macros).
4. **Phase 3d Corpus Tests (`WebDdlExpanderPhase3dTest.kt`)**:
   - Verified exact output string equality (`assertEquals`) against the three Phase 3d cases of the
     reference corpus `ddl_expand.json` (`A-plugin-enabled`, `B-plugin-instructions-present`,
     `A-plugin-disabled`).
   - Added `testNaturePluginMacroSensitivityToAvoidTautology`, which asserts that the output for
     `A-plugin-enabled` changes when `enablePlugins=false`, so the corpus test cannot pass vacuously.

### Verification

- `render_engine_version` remains `"11"`; this phase is Stage 1.5 and does not touch the drawing layer.
- XML test aggregation (`app/build/test-results/testDebugUnitTest/*.xml`) confirms 64 unit tests pass
  (62 existing + 2 new), 0 failures, 0 errors, 0 skipped.
- `gradle :app:assembleDebug` succeeded, incrementing `android/BUILD_NUMBER` to `148083`.
  `android/VERSION` remains `2.0.0-android.1`.

## 2026-07-25 render engine 12 Catch-up Phase 4a (De-regularization of `ServerStrokeEngine`)

Per contract `antigravity-android-engine12.md` §4a, the de-regularization of `ServerStrokeEngine.kt` (envelope replacement, addition of `gesture` to `ToolGrammar`, centerline gesture synthesis, length-based correction events, addition of `wild` parameter) and `ServerStrokeEngineTest.kt` parity updates were completed.

### Implementation Details

1. **ToolGrammar & Tool Extensions (`ServerStrokeEngine.kt`)**:
   - Added 10th field `gesture: Double` to `ToolGrammar` and updated all 10 tool grammars with engine 12 values.
   - Defined `WILD_GAIN = 3.5` and `GESTURE_EDGE = 0.16`.
2. **De-regularization Primitive Functions**:
   - `smoothNoiseSalted`: 4th hash noise stream using explicit salt and frequency parameters.
   - `edgeWindow`: Raised-cosine endpoint window (replacing fixed central sine bulge `max(0, sin(pi t))`).
   - `swell`: Low-frequency modulation of maximum width position.
   - `gestureWave`: Low-frequency 2D centerline wander wave.
3. **Stroke Synthesis Updates (`synthesizeStroke`, `synthesizeAlong`)**:
   - Added `wild: Boolean = false` to `synthesizeStroke` to scale `gestureAmp`.
   - Replaced envelope with `edgeWindow(t) * swell(t, seed)` (`synthesizeAlong` closed loops use `swell(t, seed)`).
   - Changed `correction` event amplitude perturbation from sample index modulo `i % 5` to length-based `correction-kick` hash.
4. **Unit Tests & Mutation Verification (`ServerStrokeEngineTest.kt`)**:
   - Updated parity tests (`testPrimitivesParity`, `testSynthesizeStrokeParity`, `testSynthesizeAlongParity`) for engine 12 primitive samples, constants, and `wild` option.
   - Added `testWildPairingDivergenceAndIdentity` to verify `rotring` identity and `pencil` divergence under `wild`.
   - Verified mutation response: introducing `1e-6` offset to `swell` causes all 3 target parity tests to fail as expected.

### Verification

- `render_engine_version` remains `"11"` (to be bumped to `"12"` at the final commit of 4c).
- XML test aggregation (`app/build/test-results/testDebugUnitTest/*.xml`) confirms 64 out of 65 unit tests pass, 1 failure (SVG structure parity, resolved in 4b), 0 skipped. `ServerStrokeEngineTest` passes 5/5 (100%).
- Changes restricted to `android/`.

## 2026-07-25 render engine 12 Catch-up Phase 4b (Material Outline Layer Port & Full Parity)

Per contract `antigravity-android-engine12.md` §4b, the material outline layer (replacing `<line>` elements with `<polyline class="material-outline">`, gesture centerline tracking, variable dasharray generation, wandering offset, non-uniform specks) was fully ported to the Android renderer.

### Implementation Details

1. **Material Outline Layer Extensions (`ServerRendererMaterial.kt`)**:
   - Ported `valueNoise1d` (1D value noise) and `hash01` (SHA-256 4-byte uint) random stream generators.
   - Implemented `offsetPolyline` (tracking gestured centerline) and `variedDashPattern` (spanning line without repeating cadence).
   - Migrated straight line texture rendering from 3 `<line>` elements to 3 `<polyline class="material-outline">` elements.
2. **Renderer Wiring (`DefaultSvgRenderer.kt`)**:
   - Connected `materialCenterline` (gestured stroke samples) from `renderHandStroke` to `ServerRendererMaterial.lineGroup`.
   - Maintained `rotring` (`05_circle_rotring`) and cloudforms (`11_cloudform_pencil`, `12_cloudform_rotring`) as clean geometric primitives, maintaining byte-level identity.
3. **Full Parity for Reference SVG Test Suite**:
   - All 11 reference SVG tests that failed at baseline (including `testAllReferenceSvgStructureParity` and `testReferenceSvgParity11To14`) returned to 100% green.
   - Verified `class="material-outline"` appears strictly on `<polyline>` elements and never on `<line>` elements.

### Verification

- `render_engine_version` remains `"11"` (to be bumped to `"12"` at 4c final commit).
- XML test aggregation (`app/build/test-results/testDebugUnitTest/*.xml`) confirms 65 out of 65 unit tests pass (100% PASS / 0 failures / 0 errors / 0 skipped).
- `gradle :app:assembleDebug` succeeded, incrementing `android/BUILD_NUMBER` to `148085`.

## 2026-07-25 render engine 12 Catch-up Phase 4c (Wild Wiring & Engine Version 12 Promotion)

Per contract `antigravity-android-engine12.md` §4c, the `wild` flag wiring (`line` primitive only) and `render_engine_version` promotion to `"12"` were completed.

### Implementation Details

1. **`wild` Flag Pipeline Wiring (`DefaultSvgRenderer.kt`)**:
   - Read `render_wild` / `wild` from `score` JSON and wired it through `renderInstruction` → `renderHandStroke` → `ServerStrokeEngine.synthesizeStroke(..., wild = wild)`.
   - Scoped strictly to `line` primitives, ensuring closed contours, hatches, and arcs remain unaffected.
2. **`render_engine_version` Promotion**:
   - Promoted `render_engine_version` in `DefaultSvgRenderer.kt` metadata from `"11"` to **`"12"`**.
3. **Discriminating Pair Tests (`DefaultSvgRendererPhase2fTest.kt`)**:
   - Added `testWildPairingDivergenceAndIdentity`.
   - Verified that `15_line_brush_wild` diverges from `02_line_brush` (`assertNotEquals`), while `16_circle_pen_wild` maintains **exact byte identity** with `01_circle_pen` (`assertEquals`).

### Verification

- XML test aggregation (`app/build/test-results/testDebugUnitTest/*.xml`) confirms 66 out of 66 unit tests pass (100% PASS / 0 failures / 0 errors / 0 skipped).
- `gradle :app:assembleDebug` succeeded, incrementing `android/BUILD_NUMBER` to `148086`.

## 2026-07-25 render engine 12 Catch-up Phase 4d (rh3 Migration, Room Database & UI Integration)

Per contract `antigravity-android-engine12.md` §4d, the edition ID migration to `rh3`, Room schema extension, and UI toggle integration were completed.

### Implementation Details

1. **Edition ID Migration to `rh3` (`LocalFallbackPipeline.kt`)**:
   - Updated `renderHash` method to `rh3` format.
   - Standardized payload to 7 keys in ascending order (`render_color_catalog_id`, `render_engine_id`, `render_engine_version`, `render_seed`, `render_wild`, `score`, `version`).
   - Verified zero occurrences of `rh2` in the codebase via `grep_search`.
2. **`rh3` Fixed Reference Parity Tests (`ServerScoreParityTest.kt`)**:
   - Updated `testRenderHashParity` to assert all 4 reference expectation strings specified in §3.5:
     - `render_wild` unset: `rh3:44cf760dc769c1e04ea8187d602120401c29cdea58d6a3bcc08ea428179e9694`
     - `render_wild = false`: `rh3:44cf760dc769c1e04ea8187d602120401c29cdea58d6a3bcc08ea428179e9694`
     - `render_wild = true`: `rh3:842f46d67af6a696001f90ccd29367a8b65888cd8ea922e67ecb4d82f7c139e2`
     - `render_wild = false` / engine `"11"`: `rh3:d1b1c9e25a031429e931ae6d8575dbda538bb78e8862a7ace337d2077799e8b6`
3. **Room Schema Extension & Migration (`HistoryItemEntity.kt`, `InkuDatabase.kt`)**:
   - Added `renderWild: Boolean? = null` column to `HistoryItemEntity`.
   - Bumped `InkuDatabase` to `version = 4` and registered `MIGRATION_3_4` (`ALTER TABLE history_items ADD COLUMN render_wild INTEGER`).
4. **UI Toggle Integration (`InkuViewModel.kt`, `InkuApp.kt`)**:
   - Added `renderWild: Boolean = false` state and `setRenderWild` handler to `InkuViewModel`.
   - Added "暴れる（演奏上限の解除） / Wild (unleashed performance)" toggle switch (default OFF) in settings panel.

### Verification

- XML test aggregation (`app/build/test-results/testDebugUnitTest/*.xml`) confirms 66 out of 66 unit tests pass (100% PASS / 0 failures / 0 errors / 0 skipped).
- `gradle :app:assembleDebug` succeeded, incrementing `android/BUILD_NUMBER` to `148087`.

## 2026-07-25 render engine 12 Catch-up Stage 4b′ (re-porting the material outline layer, and exact-match verification of `points` / `stroke-dasharray`)

In accordance with contract `antigravity-android-engine12.md` §9, completed the re-porting of the rejected material outline layer (`<polyline class="material-outline">`) and the exact string comparison tests for the `points` coordinate sequence and the `stroke-dasharray` dash values.

### Implementation and catch-up detail

1. **Straight port and bug fixes in `ServerRendererMaterial.kt`**:
   - Removed the `scale` that was applied twice inside `outlineOffsetPx`, matching the `_outline_offset_px` formula exactly.
   - Corrected the seed stringification in `hash01` to `${seed.toULong()}:$salt:$i` (unsigned uint64, decimal representation).
   - Unified the formatting of `variedDashPattern` (3 decimal places) and `scaleDash` (`fmt`, 6 decimal places) with the Python implementation.
2. **Seed and path propagation fixes in `DefaultSvgRenderer.kt`**:
   - In `renderHandStroke` and `materialLineGroup`, propagated the normalized 64-bit uint64 seed (`seedLong`) derived from `seedForInstruction` as the `instructionSeed` parameter.
   - When a `variation` (tremor or wave) is present, bound the `centerline` (the waved centre line) to `materialCenterline`.
3. **Added exact-match comparison tests for `points` and `stroke-dasharray` (`DefaultSvgRendererPhase2fTest.kt`)**:
   - Added `testMaterialOutlinePointsAndDashArrayExactParity`.
   - For the four cases `02_line_brush`, `09_line_white`, `14_region_then_relation` and `15_line_brush_wild`, verified with `assertEquals` that the `points` coordinate string and the `stroke-dasharray` array of `<polyline class="material-outline">` match the reference SVG exactly.
4. **Mutation testing (discriminating power)**:
   - Confirmed that perturbing the `floor` coefficient `0.0035` in `outlineOffsetPx` by `1e-6` (to `0.003500001`) does make `testMaterialOutlinePointsAndDashArrayExactParity` **FAIL**.

### Verification

- Self-aggregation of `app/build/test-results/testDebugUnitTest/*.xml` shows all 68 unit tests passing (**PASS 68 / Failures 0 / Errors 0 / Skipped 0**).
- `android/BUILD_NUMBER` incremented to **`148088`**.

## 2026-07-26 render engine 14 Catch-up Stage 5a/5b/5c/5d (stroke_engine terms, grid quantization, raster bleed, performed outline, touch vocabulary alignment)

In accordance with contract `antigravity-android-engine14.md`, completed Android implementation catch-up for render engine 14, `rh3` hash verification, and Saijiki touch vocabulary alignment (10 terms).

### Implementation & Adaptation Details

1. **`stroke_engine` Jitter Terms & Grid Quantization (§5a)**:
   - Added `WILD_JITTER_GAIN = 1.35` and `WILD_QUANTIZE_STEP = 0.018` in `ServerStrokeEngine.kt`.
   - Implemented wild jitter amplification and grid quantization (`step = 0.018`) when `wild = true`.
2. **`renderer` Grid, Raster Bleed, & Performed Outline (§5b)**:
   - Defined `gridStepPx` and `RASTER_BLEED_OPACITY = 0.45` in `DefaultSvgRenderer.kt`, adding `<rect class="raster-bleed">` grid background rendering.
   - Added `offsetPerformedPath` and `performedOutline` to `ServerRendererMaterial.kt`, outputting `<path class="performed-outline">` from `renderContourHandStroke` / `renderArcHandStroke` when `wild = true`.
3. **Full Propagation of `wild` Flag & Bump `render_engine_version` to `"14"` (§5c)**:
   - Bumped `render_engine_version` default to `"14"` in `DefaultSvgRenderer.kt` and `LocalFallbackPipeline.kt`.
   - Propagated `wild` flag across contour, fill, arc, and surface vector rendering calls.
4. **Saijiki Touch Display Vocabulary (10 terms) Alignment & `rh3` Hash Verification (§5d)**:
   - Synchronized `saijikiGroups` "てざわり" in `InkuApp.kt` to exactly 10 canonical terms (pencil, pen, rotring, crayon, chalk, thin brush, thick brush, burin, drypoint, computer).
   - Added `computer` weight support in `ServerScoreSchemaJson.kt`, `ServerScoreCoercer.kt`, `ServerScoreSemantics.kt`, and `WebDdlSpec.kt`. Retained `hair` for backward compatibility playback, while completely removing `rope` (`縄`).
   - Verified `rh3` hashes for engine `"14"` in `ServerScoreParityTest.kt`:
     - `render_wild` unset / engine `"14"`: `rh3:49909b323b19dd6931ebe4c417050793671b26fbf0ecfa458b360c9b760b379b`
     - `render_wild = true` / engine `"14"`: `rh3:2e344afb5426b5418763add9a6c23adae3361fb33a74382821fc11c804cc98b0`
     - `render_wild = false` / engine `"12"`: `rh3:44cf760dc769c1e04ea8187d602120401c29cdea58d6a3bcc08ea428179e9694`

### Verification Results

- All 71 unit tests passed cleanly via `gradle :app:testDebugUnitTest` (**PASS 71 / Failures 0 / Errors 0 / Skipped 0**).

## 2026-08-05 Catch-up for the limits becoming settings, Stage 5 (v2.10.0 / android `2.1.4-android.7`)

The bare `240` that `clusterCount()` carried in `LocalFallbackPipeline.kt` now points at a named
constant, **`LITERAL_COUNT_THRESHOLD`**.

- **It was deliberately not pointed at `MAX_EXPANDED_PER_INSTRUCTION`.** Both are 240 at the
  defaults, but they are **different fields on the server** (`literal_count_threshold` and
  `max_expanded_per_instruction`), and aiming at one would assert an identity that does not exist.
- **The `120` and `500` in the same function stay bare.** The `120` equals the server's
  `represented_count_max` but is not the same rule. **Being the same number does not make it the
  same rule.**
- **Android has no settings UI for this.** The on-device pipeline has no settings route, so the
  limits run at their defaults, and it neither sends nor reads the server's `render_limits` — a
  decision, not an omission.
- The server's own `_cluster_count` still carries a bare 240 / 500 / 120 (**[I-136]**). **Android
  went first here, so on this one point the two sides have different shapes.**

### Verification Results

- `gradle :app:compileDebugKotlin` **BUILD SUCCESSFUL** (zero `^e: ` lines).
  **No visual check was made on the Pixel 9.**

## 2026-08-05 A caller that writes to the lineage tables ([I-068] / v2.10.0 / android `2.1.4-android.8`)

The node and edge tables had been ported, but **nothing on the save path ever wrote to them**.
`InkuRepository.saveResult` now writes **one node per save** and **one edge only when a derivation
was declared**.

- **`LineagePlanner.kt` (new) is the pure function that decides what to write**, copied one
  condition at a time from `db.py:2030-2138`. **The decision is made before any row is created, so a
  refusal leaves no history row either.**
- **Three things were added only to copy the conditions**: ① `isTruthy` (Python truthiness; `or {}`
  turns an empty list into `{}`); ② a save that declares a parent but no kind is refused as
  **`invalid lineage derivation kind`**, not as "a parent is required"; ③ `canonicalJson` (the
  recursion of `sort_keys=True`, separators without spaces, `ensure_ascii=False`, and sorting by
  **code point**).
- **The write is node then edge in one transaction** (SQLite's foreign key requires the child node
  first — the same order as the server).
- **The derivation kinds now match the server's sixteen** (they were eleven, in declaration order).
  **The list is read out of the baked fixture.**
- **Two things the server has and Android does not**: the `history_visibility` column (the judgment
  is ported, but **only the `normal` path is reachable on the device**) and a `user_id` column on the
  lineage tables (**one device, one user**, so the server's same-user condition has no counterpart).

### Not yet wired (for whoever touches this next)

**The UI call sites were not wired to pass a parent.** The three entry points on `InkuRepository`
merely have the `LineageDeclaration` parameter; `InkuViewModel` and `InkuApp` still call with the
default. **On a real device today a node is written every time and no edge is ever written.** There
is no UI that shows lineage either.

### Verification Results

- **JVM unit 143 / 0 failures** (38 classes) and **instrumented 21 / 0 failures** (Pixel 9; no
  emulator).
- **All five perturbations aimed at production code, and no stage came out at zero.**
  **Under P2 (cut the wiring) all 143 JVM tests stayed green** and only five instrumented tests went
  red — **a suite of pure functions cannot be the acceptance for a save path.**


## 2026-08-05 The staffage level folded away ([I-139] / android `2.1.4-android.8`, unchanged)

Following the contract `android-folds-away-the-staffage-level.md`, the staffage level
(tenkei) that the server **folded away as an axis** in v2.11.0 (`05c62206`) is gone from
Android too. **The server is the source of truth and Android is the port**, so what was
carried across is not the same *result* but the same *judgement*.

### What was dropped

- **`WebDdlExpander.kt`** — the `tenkei` parameter and the nine conditions counted in
  section 2.2 of the contract. `expandJa` / `expandEn` now **resolve the focus, return
  `reframeStaticCenter*`, and stop.** Focus is the only variation axis left; the six
  others (type swap, count, touch, colour, composition family, type family) and the
  structural / musical / painterly candidate sentences they wrote are gone.
  `contextText` and `varySeed` **remain as parameters but no longer move the output**
  (the server keeps them the same way).
- **`InkuPipeline.kt` / `LocalFallbackPipeline.kt` / `InkuRepository.kt`** —
  `PaintRequest.tenkei` and its hand-off, plus the three signatures of `paint`,
  `interpret` and `composeFromDdl`. **The parameter was removed, not pinned to a default.**
- **`InkuApp.kt` / `InkuViewModel.kt` / `data/model/Tenkei.kt`** — the picker and its
  state. `Tenkei.kt` was deleted outright.

**Android never had a stored column or a wire field for `tenkei`**, so nothing corresponds
to the server-side ruling that keeps the DB column and shows it on old works in developer
mode. No column and no screen were added for the port.

### What was not dropped

**Whatever the server kept was kept.** `DdlFilterProfile`, `DdlFilterCandidate` and `pick`
have no caller after the fold, but the server still carries `_FilterProfile`,
`_FilterCandidate` and `_pick`, so the shapes match. **The client does not decide that its
own way is better.**

### Verification Results

- **JVM unit 156 / 0 failures** (37 classes, 0 skipped). The starting point was 143 with 4
  red. The arithmetic is **143 − 3 (staffage-only tests deleted) + 16 (gates T-1..T-7) = 156**.
- **Instrumented 20 / 0 failures** (Pixel 9; no emulator). One staffage test was removed
  from the starting 21.
- **The six tests named in section 1.3 of the contract were re-pointed, not deleted.** Each
  now asserts something that is true after the fold and false before it, and says so in its name.
- **All 30 reference cases match exactly — but that is a regenerated record, not a property
  test.** The re-bake left only **14 distinct outputs (47%)**, so a port that ignored its
  input would go green on 16 of the 30. **The discrimination is carried by T-2**, the focus control.


## 2026-08-06 The run's colour catalogue is decided in one place ([I-103] / android `2.1.4-android.9`)

**Five places decided which catalogue a run used** — the draw, DDL, demo, batch and
repeated-run paths each read `InkuUiState.selectedCatalogId` on their own. That is why
**the acceptance that shipped with [I-081]** (the removal of the demo path's random pick)
**held nothing**: it asserted against a **private helper of the test's own** that returned the
same field, so **putting the random pick back into production code left all 118 tests green**
([I-103]).

**This follows the server** (§2-4). There, a paint resolves its catalogue through
`_resolved_paint_catalog_id` (`api_core/routers/render.py`) called **once**, and the acceptance
**drives the real `/api/paint` with only `_ask_model` replaced**. Both halves were copied.

### The decider

- **`data/model/CatalogSelection.kt` (new)** — `resolvedCatalogIdForRun` is the one decider, and
  the five call sites in `InkuViewModel` go through it. **The now-unused `kotlin.random.Random`
  import went with them.**
- **One difference from the server is kept**: given an id that is not in the list, **the server
  answers 422 while this client falls back to the default catalogue**, so a setting saved by an
  older build cannot stop the app from drawing. **This is an Android-specific circumstance
  (backward compatibility of stored settings), not a client-side invention.**
- **At the time of this section only `fixed` of the server's three modes (`fixed`, `auto`, `random`) existed here** (`auto` arrived on 2026-08-25 and since 2026-09-13 is chosen inside the shared pipeline with `catalog_mode: "auto"`; the refinement-only `random` does not exist here) — the catalogue is
  the setting, and the demo path's random pick was removed in [I-081]. The KDoc records that
  **should a mode arrive, it belongs inside this function** rather than at a call site.

### Acceptance

- **`ColorCatalogSelectionDeterminismTest`** now drives `resolvedCatalogIdForRun` instead of a
  helper of its own.
- **`CatalogSelectionWiringTest` (new, instrumented)** drives the draw, DDL, demo, batch and
  repeated-run paths **on the device against a real repository**, and **reads the catalogue back
  out of what was saved**. The model provider echoes the prompt it is given: what the server gets
  by monkeypatching a module, this client gets by taking the collaborator as an argument.
- **⚠ Four of the five call sites are covered** — **the draw path's `interpret` argument reaches
  nothing but a log line**, so perturbing it changes no drawing at all (**an argument with no
  consumption point is invisible to any test**; see [I-142]).

### Results

- **JVM unit 159 / 0 failures** (37 classes), from a baseline of 156.
- **Instrumented 25 / 0 failures** (physical Pixel 9), from a baseline of 20.


## 2026-08-06 Seeing that the description travels untouched ([I-134] / android `2.1.4-android.10`)

**[I-114]** removed the `emotionHint` concatenated onto `description`, **but nothing watched the
removal**. **No JVM unit test constructs an `InkuRepository`** (it needs a context and a
database), so **putting the concatenation back into production code turned only 0 of 136 tests
red** (measured 2026-08-05).

### Where it is observable

`description` and `originalText` leave as two fields of one `PaintRequest`, but **they surface in
different places**.

- **`description` becomes the Stage 1 prompt itself** — `LocalFallbackPipeline` sets
  `prompt = request.description` and **wraps it in no template**, so the assertion can be
  **exact equality against the recorded prompt**.
- **`originalText` travels through `PaintResult.originalInput` into
  `history_items.originalInput`.**

### The gate (`DescriptionPassthroughTest`, instrumented)

A **real Room database and a real `InkuRepository`**, with **only the model replaced** — matching
the server, whose description gates are written to run **through the routes, not through the
predicates**.

| | Entry point | What it reads |
|---|---|---|
| T-1 | `paint` | the Stage 1 prompt |
| T-2 | `interpret` | the Stage 1 prompt and **the returned `originalInput`** |
| T-3 | `paint` | the stored `originalInput` |
| T-4 | `composeFromDdl` | the stored `originalInput` |
| T-5 | `renderFromScore` | the stored `originalInput` and `normalizedDdl` |
| T-6 | `paint` × 2 | **the other way round** — two descriptions arrive as two texts, so a constant cannot pass |

### One gate was deliberately not placed

**`composeFromDdl`'s `description` is not gated.** That entry point **takes the DDL as its own
argument and reads `request.description` nowhere**, so **any assertion about it would be green
whatever the repository did** (the shape of **[I-142]**: an argument with no consumption point).
Its `originalText` is observable and T-4 covers it.

### Discriminating power, measured by perturbation

**Four entry points × two fields = eight enforcement points, each perturbed on its own.**

| Enforcement point perturbed | Red |
|---|---|
| `paint.description` | **2** (T-1, T-6) |
| `paint.originalText` | **2** (T-3, T-6) |
| `interpret.description` | **1** (T-2) |
| `interpret.originalText` | **1** (T-2) |
| `composeFromDdl.description` | **0** (no consumption point, as above) |
| `composeFromDdl.originalText` | **1** (T-4) |
| `renderFromScore.description` | **1** (T-5) |
| `renderFromScore.originalText` | **1** (T-5) |

**⚠ `interpret.originalText` was zero at first** — that entry point saves nothing, so the field
surfaces **only in what it returns**. **The perturbation that hit nothing is what exposed the gap
in the acceptance**, and T-2 was extended to cover it.

### Results

- **Instrumented 31 / 0 failures** (physical Pixel 9, from 25).
- **JVM unit 159 / 0 failures** (37 classes, unchanged). **No production code changed.**

## 2026-08-08 The sketch layer (Stage 0.5) reaches the client ([I-138] series 5/5 / android `2.1.4-android.16`)

**The layer that rewrites a description into "the language of things" before Stage 1 reads it is now
on the client too.** The last of the five-part series, ported under the rule that **the server is
canonical and the client is where it is carried to** (development conventions §2-4).

### There are two normalisation functions with the same name

**This is the easiest thing to get wrong in this port.** The server and the web client each hold a
function of **the same name with different behaviour**.

| Function | Origin | On unknown or missing | Role |
|---|---|---|---|
| `normalize_sketch_grain` | server `sketch.py:43` | **`fine`** (rounds to the default) | resolves the grain that was **requested** |
| `normalizeSketchGrain` | web `sketch.ts:82` | **`null`** | reads the grain a stored work **recorded** |

**The port gives them different names** — `Sketches.normalizeGrain` (the server one) and
`Sketches.recordedGrainOf` (the web one). **Comparison against a parent uses the latter. Using the
former inverts both answers.**

| Parent's `sketch_grain` | Control | `recordedGrainOf` (chosen) | `normalizeGrain` (wrong) |
|---|---|---|---|
| `null` (a work older than the column) | `Off` | `null` vs `null` → **replay** | `fine` vs `null` → **grain change** |
| `null` (a work older than the column) | `Fine` | `null` vs `fine` → **grain change** | `fine` vs `fine` → **replay** |

**A work older than the column is not "a work drawn at the default" — it is a work drawn before
there was a grain to record.** `off` carries no grain either, so **absence equals absence, and
redrawing with the layer switched off stays a replay.**

### The sixth state is the absence of a value, not `off`

There are five recorded states (the server's `sketch_state`), but **an empty column carries a sixth
meaning**. `MIGRATION_7_8` **backfills nothing** — backfilling would turn **a work drawn before the
layer into a work drawn with the layer switched off**.

### A fallback row records no sketch prose (**author's ruling 2026-08-08, matching the server**)

The contract asked that a fallback run leave `sketch_text` non-empty, but **the server writes
neither `sketch_text` nor `sketch_grain` on a fallback row** (`render.py:1917-1922`). **What a
fallback carries is the description itself**, and writing that into the sketch column would make
**a work that never passed through the layer indistinguishable from one that did.** **An empty
column with only the state set to `fallback` is the whole reason the state column exists.**

### Sketching is non-deterministic, and reproduction means sending it again

`SketchFromLife.call` **passes no seed**. There is therefore **no test asserting that the same
description and grain sketch the same way twice.** Reproduction works **not by sketching again but
by sending the stored `sketch_text` again** — a redraw whose description and grain both stand still
carries the parent's sketch prose.

### The temperature still diverges from the server ([I-159])

**The sketch layer was set to the server's 0.3, but Android's Stage 1 is 0.2 and Stage 2 is 0.1.**
**That divergence predates the sketch layer** and was not touched here. **It is recorded as pending
a ruling on [I-159].**

## 2026-08-08 Waiting for the write before the close ([I-150] / android `2.1.4-android.17`)

### What was broken

**A save hands the thumbnail write to `thumbnailScope` and does not wait for it.**
`InkuRepository.close()` was one line, `thumbnailScope.cancel()`.
**`cancel()` requests cancellation; it does not wait for it.** A write already inside
`updateThumbnail` keeps running, so when the caller closes the database next,
**the database disappears from under the write.**

**The throw lands on the background coroutine rather than on the caller.** It is therefore
**not recorded as a failing test: the process dies and the remaining tests never run.**
**This shape arrives as "the rest did not run", not as "one test is red",** so it is invisible
unless the XML is counted. **Five of twelve runs were truncated.**

### The fix — join, then tear down

```kotlin
suspend fun close() {
    thumbnailScope.coroutineContext.job.children.toList().joinAll()
    thumbnailScope.cancel()
    localLiteRtProvider.close()
}
```

**⚠ Not `cancelAndJoin`.** Cancelling first abandons the write, so the thumbnail never lands and
**no assertable property is left, which means no gate can be placed.** Joining first means that by
the time `close()` returns, the write is on disk and nothing holds the database.

### Four classes only closed the repository asynchronously

**Twelve** instrumented classes build an `InkuRepository`. **Four**
(`CatalogSelectionWiringTest`, `LineageDeclarationWiringTest`, `LineageScreenTest`,
`SketchLineageWiringTest`) closed it only through
`store.clear()` → `onCleared` → `applicationScope.launch { repository.close() }`,
**and leaned on `delay(500)`.** They now close it directly. **The sleep stays**, because it also
guards the other work the view model starts; for the thumbnail it is now a belt rather than the
guarantee.

### Two gates, on two different surfaces

| T | Surface | What it watches |
|---|---|---|
| T-1 | Instrumented (Pixel 9 hardware) | Save, `close()`, and the row already carries `thumbnail_path`. **A contrast asserts that the save alone does not write it** — without it the assertion would hold vacuously if the save ever finished the thumbnail itself |
| T-2 | The server's pytest | Every `database.close()` is covered by an earlier `repository.close()`. **Stated as a running count rather than as adjacency**, because one class still keeps a settle between the two and the settle is not what is being asserted |

**T-2 lives on the server side because pytest runs in every acceptance cycle while Gradle runs only
in the cycles that touch `android/`.** Four tests already read the Kotlin sources from pytest. It
skips on a missing `android/` (the tree is absent on the deployed server).

### The shipping app never closes the database

**`database.close()` is called only from the instrumented tests.** This is therefore a defect in the
test scaffolding rather than something a user can see; in production the worst case is one lost
thumbnail write as the app goes away. **The production code was still changed, because a `close()`
that does not wait is claiming something untrue.**
---

## 2026-08-08 Naming what the app draws with (UI redesign, stage A / android `2.1.4-android.18`)

**The app can now name its drawing materials by what they are for, not by their value.** Not one
pixel moved.

### Every literal lived in one file

Before the move, the materials **sat as literals inside `ui/InkuApp.kt`** — colours in **89 places
(57 values)**, `.dp` in **429 places (54 values)**, `.sp` in **8 places (5 values)**. Across 5,773
lines, none of those 526 numbers carried the name of a role. `Color(0xFF34302B)` appears four times
as the hairline around a card, and **nowhere said so.**

**The other 68 files held zero literals of all three kinds.** Not because the discipline held, but
because **only one file drew screens.**

### Three files under `ui/theme/`

| file | what it holds |
|---|---|
| `Color.kt` | `InkuColors` (9 roles) plus **65 tokens naming the 57 values by their use** |
| `Dimens.kt` | **new**. The **53 dp values** except `0.dp` (plus 3 aliases) |
| `Type.kt` | The **5 hand-set sp values**, and a record of which M3 steps the screens use |

**Colours are named for their role** — `CardHairline`, not `Ink34302B` — the rule the web side
follows with `--action-bg` / `--accent`. **Two roles that share an ARGB were given two names**
(`background` and `PresentationDarkBackground` are both `0xFF11100F`, but they are **two decisions
that only currently agree**). That is why there are 65 tokens rather than 57: **gaining is normal,
losing is the regression.**

### No value moved

The 53 dp values are not on a 4dp grid — **22 of them sit off it**. **The pull to tidy them is
real, and was not acted on.** If stage A and stage B (the navigation work) both move pixels in the
same round, **there is no way to tell which one moved them** — the same reason the engine versions
are kept on a single line. Pulling the values onto a grid belongs to stage B, where the screens get
rebuilt anyway.

### Zero gets no token

**"No padding" is not a measurement.** The **20** occurrences of `PaddingValues(0.dp)` stay literal,
and **that is the only exception.** (Counting them has a trap: `grep -c '0\.dp'` also matches the
tail of `10.dp` and `20.dp`, which in this file returns 68 false hits against 20 real ones. **Match
the whole literal.**)

### The gates live in the server's pytest

**The extraction happens once; literals come back every round.** Each new screen makes writing
`12.dp` on the spot faster than looking up `Dimens.spaceXl`. **With nothing guarding it, a token
layer is at its most consistent on the day it is built.**

The six checks (T-4..T-9) are in `server/tests/test_android_names_what_it_draws_with.py`. **The
server's pytest runs in every acceptance round; Gradle only runs in rounds that touch `android/`.**
Following the four existing precedents, they skip on the absence of the `android/` **directory**.

**T-7 freezes the zero across every Kotlin file outside `theme/`.** If T-4..T-6 watched only
`InkuApp.kt`, **a round that built a new screen in a new file would sail straight through** — a hole
shaped like guarding one file instead of guarding the rule.

### What goes to Claude Design

`android/design/gen_design_preview.py` reads the three Kotlin token files and bakes
`design/preview/*.html`. **It parses source and needs neither Gradle nor the Android SDK** — **a
generator CI cannot run defeats the point of baking the files at all**, since a check nobody runs
reports a stale preview as green. Each page carries an `@dsCard` marker on its first line, and a
third job in `reference-corpus.yml` **requires byte identity**.

**T-8 is a regenerated record, not a check of a property.** It says nothing about whether the tokens
are right. **That is why it sits paired with T-4..T-7** — one side holds "literals do not come
back", the other holds "the Claude Design copy does not go stale". **Neither one alone is enough.**

## 2026-08-08 Putting the work first (UI redesign, stage B / android `2.1.4-android.19`)

**The work sat in the fourth band of the screen.** The first held model and condition chips, the
second magnification, the third the switch tabs — **seeing what you had drawn always took a scroll.**
Stage A gave the values names; **this stage uses those names to rebuild the layout and the
wayfinding.** Judgement stays server-conformant; what moved is placement and wayfinding.

### Three families

| Family | What | Where |
|---|---|---|
| **Work information** | hash, favourite, lineage, the drawing / Prompt / JSON switch, the way into full screen | around the canvas |
| **Drawing settings** | model, sketch from life, canvas ratio, color catalog, the description/batch switch | one place, directly above the description |
| **Export** | three SVG profiles, PNG template, template editing | one entry → bottom sheet |

**There were three ways into the model selector.** Separate composables each opened the same screen,
so every one of them landed in the same place. **A count of entry points is not a count of choices** —
they were folded into one.

**⚠ `DDL` was not added to the work-information switch.** The contract's family table listed
"drawing / Prompt / JSON / DDL", but DDL is readable from the `interpretation` field and the DDL
editor. **A fourth tab would be adding vocabulary**, so whether to add it is left as a ruling.

### The mascot became a state display

**The condition for showing it is web's `RunStatus` condition — "something is running"** (a single
drawing, a batch, the demo, the DDL editor, the lineage). When nothing runs, the row disappears
entirely. **Choosing the mascot (Incu / Yuragi) stays in settings** — that is a preference, not a
state display.

**`uiMode` (full / simple) means something different now.** The only differences used to be the
mascot and a duplicated chip row, and **this stage removes both, so the distinction was empty.**
Simple now folds away `interpretation` (the DDL field and drawing from DDL). **The contract did not
specify this; it is the implementation's judgement.**

### Viewing gathers in the full-screen view

Pinch 0.25×–10×, pan, double tap to toggle fit ⇄ actual size, back key to leave, and a button in the
top-right corner as the way in. **Zoom in the normal view was removed, condition and all** — vertical
scrolling and a one-finger drag were competing for the same gesture.

**Swipe direction is unified as right = previous, left = next.** Only the full-screen view had it
reversed, so **the same finger movement meant two different things in two states of one screen.**

**Double tap computes "actual size" from the work itself** (SVG `viewBox` width ÷ the width actually
drawn), dropping to 2.0× when the work is already at or beyond actual size — **a double tap that does
nothing reads as broken.**

### The main action sits above the IME

While the description has focus, **Paint is pinned directly above the IME** and the description field
moves upward. **Nothing is bound to the IME action key** — in Japanese input the return key confirms
a conversion, so **the drawing would start on a keystroke meant to confirm text.**

The DDL editor, model search, and work search dialogs use edge-to-edge windows and their existing `imePadding` to make room for the IME.

### ⚠ "Visible above the IME" cannot be measured under instrumentation

The contract wrote T-11 as "while the IME is up, Paint **is displayed**". **That form never went
green.**

| What was measured | Result |
|---|---|
| `ComponentActivity` + `setContent { InkuApp() }` | the bar sits at **y=2269** in a 2424px window (behind the keyboard) |
| switching to the shipping `MainActivity` | **same y=2269** |
| waiting on the IME inset via `ViewCompat.getRootWindowInsets` | **same y=2269** |

**Compose pins window insets to 0 while instrumented** (the mechanism that makes tests
deterministic), so `imePadding()` lifts nothing. **The gate stayed red whether the perturbation was
applied or not** — it was measuring the test host, not the product.

**The re-seated form** (author's ruling) is three claims: **① the main action exists exactly once
② it sits outside the scroll ③ the bottom bar has yielded its place.** All three hold with a 0 inset,
and all three fail when the focus wiring is cut. **That it clears the keyboard is evidenced by a
screenshot from the real device** — what instrumentation cannot measure is not restated in a form
instrumentation can and then called settled.

**Two facts that occur only under instrumentation came out of this** (both left as comments in the
test): **a work arriving on the canvas takes focus away from the description**, and **focus travels
through the ViewModel's flow into composition, so `waitForIdle` does not wait for it.**

### Dimensions and type

**Three heights** (56 / 40 / 32), **two corner radii** (card 16dp and pill), **four spacing steps**
(4 / 8 / 16 / 24), **smallest type 12sp**. `Dimens` goes from **56 `Dp` declarations to 41**, and
**literals off the 4dp grid from 22 to 0** (the 1dp hairline is the one exception). **Cross-family
borrowing was undone** as well (`radiusCard = spaceXxl` and friends now carry their own values).

**⚠ Folding the declarations does not fold the call sites.** With the radii apparently reduced to
two, 18 call sites still passed `RoundedCornerShape(Dimens.spaceXs)` and 16 more `(Dimens.spaceM)`,
so **there were really four (4 / 8 / 16 / pill)**. **The gate was extended to count call sites** —
**a check that reads only the token list waves through every way of not using the tokens.**

### Items still carrying no gate

**Where the back key goes, the 48dp touch target, spacing being exactly four steps, and the canvas
being topmost** have **no T in the contract and no observation point in this stage** (they were
confirmed by eye). **The spacing claim can be seated as "the `Dimens` spacing family holds four
values"** — today's T-7 goes no further than the grid.

## 2026-08-22 Representation bands follow device-local integer ratios (android `2.1.4-android.47`, [I-271])

`LocalFallbackPipeline` now computes density boundaries as `3/2` and `2/3` of the representation maximum, and cluster boundaries as `25/6`, `2/1`, and `1/1`. Cluster bands also use integer scaling from the shipping maximum of 120. With the shipping 80–120 pair, density boundaries remain 180/80 and cluster boundaries and values remain 500/240/120 and 9/7/5/3.

Android does not transport server settings, so this stage provides only the deterministic calculation seam for device-local limits. The server's fixed 24-marks-per-cluster cap was excluded by the 2026-08-22 author ruling because it changes shipping output for counts 73–119 from 3 to 4/5. No server-setting synchronization, UI, persistence, network, or API path was added.

## 2026-08-23 Showing each refinement candidate's turn (android `2.1.4-android.48`, [I-348])

While four refinement candidates are being generated, one row keeps a lane for each candidate: completed candidates show a check, the current candidate shows the mascot opposite the selected one, and candidates not yet started show a middle dot. Numbers one through four stay in fixed positions. Android generates candidates sequentially, so only one mascot moves at a time; the row does not imply that Web's parallel fan-out was ported. The row is absent for a single candidate and whenever generation is not busy.

The display is derived only from the existing `refinementCount`, `refinementCandidates.size`, and `refinementBusy` values. No ViewModel, repository, pipeline, rendering, persistence, server, Web, or shared path changed.

## 2026-08-23 Keeping history beside the canvas (android `2.1.4-android.49`, [I-349])

The ordinary Compose screen now places a horizontal strip of existing history thumbnails directly below the canvas. A selection ring marks the current work, taps use the existing history-selection path, and changing the selected work scrolls the strip to its position. The strip is absent with no history, in presentation/full-screen, or when controls are hidden; selection is disabled while drawing or refining.

Only the thumbnail-selection route from Web's `HistoryStrip` is adapted. Android's existing History screen, search, and starred filter remain canonical. No ViewModel, repository, Room query or schema, history count or ordering, replay generation, or persistence changed.

## 2026-08-23 Naming the model in the history strip (android `2.1.4-android.50`, [I-350])

Each history-strip thumbnail now carries the Stage 1 model name already present in its saved summary. The provider prefix is removed and long names use the existing fourteen-character compact rule. Old history with a null or blank model omits the label row entirely instead of reserving empty space.

The I-349 selection ring, tap behavior, scrolling to the selected work, interaction lock during drawing or refinement, and history order are unchanged. No new producer or summary field was added, and no ViewModel, repository, Room query or schema, pipeline, rendering, persistence, server, Web, or shared path changed.

## 2026-08-23 Removing order-dependent guesses from model routing (android `2.1.4-android.51`, [I-351])

A model provider is now resolved in three steps: an explicit prefix naming a configured provider, exact ownership by exactly one enabled provider, then the default-local provider. If multiple providers publish the same model, or none owns it, routing no longer chooses the first list entry and proceeds to default-local. Disabled providers do not count as owners; an explicit prefix naming a disabled provider keeps that identity and stops before execution instead of redirecting elsewhere.

Prefix-like unknown words and colons inside model IDs remain unchanged. OpenAI-compatible requests remove only their own leading provider prefix. No per-stage provider setting, `ModelRequest`, provider catalog, Room schema or migration, pipeline, rendering, persistence, server, Web, or shared path changed.

## 2026-08-23 Starring a work directly in the history strip (android `2.1.4-android.52`, [I-354])

Each thumbnail in the ordinary Compose history strip now has a `★` or `☆` control at its upper-right corner for starring or unstarring the work in place. The Star control is a separate tap target from selecting the thumbnail, so starring does not replace the work shown on the canvas. The existing drawing and refinement lock disables both actions.

The UI uses only the existing `HistoryListItem.starred` state and `toggleStar(HistoryListItem)` action. I-349's selection ring, tap, scrolling, and visibility rules and I-350's model label are preserved. No new state producer, ViewModel action, repository or DAO query, Room schema or migration, persistence, pipeline, rendering, server, Web, or shared path changed.

## 2026-08-23 Copying the visible Prompt or JSON (android `2.1.4-android.53`, [I-355])

The Prompt and JSON tabs on the ordinary Compose screen and the existing Canvas panel now have a `Copy` control. Prompt copies the complete Stage 1 and Stage 2 input and system-prompt text shown on screen; JSON copies the complete rendered-information text shown on screen. Display and clipboard share the same computed string, and no control appears for the `Artwork` tab or with no selected work.

The UI uses only the existing `LocalClipboardManager` and `renderPromptText` or `renderJsonText`. Tab switching, body text, hash copying, export, and canvas messages are preserved. No new ViewModel state or action, producer, generation rule, repository or DAO query, Room schema or migration, persistence, pipeline, rendering, server, Web, or shared path changed.

## 2026-08-23 Reading saved provenance (android `2.1.4-android.54`, [I-356])

The ordinary Compose screen and the existing Canvas panel can now open a read-only `Provenance` sheet for the selected work. Saved sketch state, Stage 1 and Stage 2 models and languages, seeds and variation, color catalog, canvas, render hash and engine, creation time, and elapsed time are arranged under Sketch from life, Interpretation, Performance, Identity, and Run. Null, blank, or malformed render metadata is shown as `—` without crashing the sheet.

The sheet reads only the existing `HistoryItemEntity` and `renderMetadataJson`. Generation, derivation, comments, batch data, and tokens have no current Android producer and were not added. No ViewModel state or action, repository or DAO query, Room schema or migration, persistence, lineage fetch, token collection, SVG analysis, pipeline, rendering, server, Web, or shared path changed.

## 2026-08-23 Showing the color map saved on the work (android `2.1.4-android.55`, [I-357])

The Performance section of the Provenance sheet now includes a `Color map` row. It shows each color word, the code saved in the work's `render_color_map`, and a swatch for that code, ordered by color word. The row is absent when the map is missing or empty or the metadata is malformed. An invalid code falls back to a neutral swatch while its saved string remains visible.

The UI uses only the existing `workColorSnapshot(renderMetadataJson)` and never recalculates the assignment from the current color catalog. No producer, color-code rewrite or normalization, ViewModel state or action, repository or DAO query, Room schema or migration, persistence, SVG analysis, pipeline, rendering, server, Web, or shared path changed.

## 2026-08-23 Showing the color-catalog name saved on the work (android `2.1.4-android.56`, [I-358])

The existing `Color catalog` row in the Provenance sheet now shows a non-blank catalog name from a valid saved color snapshot together with the ID from that same snapshot as `saved name (catalog-id)`. It keeps the prior ID-only display when the name is missing or blank, the snapshot is absent, the map is empty, or the metadata is malformed, and it does not duplicate equal names and IDs.

The UI uses only the existing `workColorSnapshot(renderMetadataJson)` and does not consult current `ColorCatalogs` or a rename table. It does not show `catalogSub`, preserving the Web decision that removed the fixed tagline. No producer, ViewModel state or action, repository or DAO query, Room schema or migration, persistence, pipeline, rendering, server, Web, or shared path changed.

## 2026-08-23 Inspecting both saved models from the history strip (android `2.1.4-android.57`, [I-359])

Long-pressing or pointer-hovering the existing compact Stage 1 label in the ordinary Compose history strip now shows the work's saved Stage 1 and Stage 2 model IDs, including provider prefixes, in a two-line tooltip. A missing Stage 2 value is shown as `—`; a work with no Stage 1 value retains the prior behavior of having neither a label row nor a tooltip target.

The visible fourteen-character Stage 1 label, thumbnail dimensions, work selection, Star control, selected-position scrolling, and interaction lock during drawing or refinement are preserved. The UI uses only the existing `HistoryListItem` and Material tooltip; no new state, model resolver, repository or DAO query, Room schema or migration, pipeline, rendering, server, Web, or shared path changed.

## 2026-08-23 Showing saved time and color-catalog ID in the history-strip tooltip (android `2.1.4-android.58`, [I-360])

I-359's model tooltip now also shows the work's saved time and saved color-catalog ID. The timestamp uses the same ISO-8601 UTC representation as the Provenance sheet and the existing `Created` and `Color catalog` labels. A non-positive or unconvertible timestamp or a blank catalog ID is shown as `—`.

The UI reads only the existing `HistoryListItem.createdAt` and `colorCatalogId` and never looks up a name from the current color-catalog list. I-359's complete model IDs, missing-Stage-2 marker, no-Stage-1 omission, fourteen-character visible label, thumbnail dimensions, work selection, Star, scrolling, and interaction lock are preserved. No new state, repository or DAO query, Room schema or migration, pipeline, rendering, server, Web, or shared path changed.

## 2026-08-23 Showing the work hash and canvas in the history-strip tooltip (android `2.1.4-android.59`, [I-361])

I-360's model tooltip now also shows the work's saved short render hash under the existing `Provenance hash` label with the established `F` prefix and its saved `canvasAspect` under the existing `Canvas` label. A blank value is shown as `—`.

The UI reads only the existing `HistoryListItem.renderHashShort` and `canvasAspect`. It neither loads the full item nor recalculates from current canvas options. I-360's model IDs, saved time, color-catalog ID, no-Stage-1 omission, fourteen-character visible label, thumbnail dimensions, work selection, Star, scrolling, and interaction lock are preserved. No new state, repository or DAO query, Room schema or migration, pipeline, rendering, server, Web, or shared path changed.

## 2026-08-23 Wiring the VersionInfoPanel instrumentation test to product compatibility constants (android `2.1.4-android.60`, [I-318])

`VersionInfoPanelTest` now builds its expected render-engine text from the same `CompatibilityConstants.renderEngineId` and `renderEngineVersion` used by the product instead of retaining the stale literal `default 26`. The test now checks that VersionInfoPanel is wired to the product compatibility values; it no longer independently freezes the current engine number.

No production Kotlin, visible text, Gradle dependency, runner, Espresso stub, persistence format, Room, pipeline, rendering, server, Web, or shared path changed. The first instrumentation attempt failed before the Compose hierarchy because the device screen was off behind the keyguard, so private task I-362 added a read-only display preflight. After unlock, fail-first failed only on the old literal; the same one test passed after implementation and at the branch tip. Every run used the APK-retention flag and a database evacuation, preserving two history rows, two lineage rows, schema version 9, and 1,239 thumbnails. I-064 remains unchanged and open.

## 2026-08-23 Toggling a work Star in place from the history grid (android `2.1.4-android.61`, [I-363])

Every work card in the history screen now keeps a visible `★` or `☆` control at its upper right, reflecting the saved Star state. Tapping that control calls only the existing `toggleStar(HistoryListItem)` path and does not select the card. Existing card taps, long-press Star toggling, selection rings, thumbnails, work titles, search, Star-only filtering, ordering, and counts are preserved.

The change uses only the existing `HistoryListItem.starred`, toggle action, and `HistoryBadge`. It adds no state producer, ViewModel action, repository or DAO query, Room schema or migration, i18n, pipeline, rendering, server, Web, or shared path. The focused JVM test failed before production editing only on the two unresolved references to the planned helper, then passed during implementation and at the branch tip.

## 2026-08-24 Editing saved DDL from a lineage card (android `2.1.4-android.62`, [I-364])

Every lineage card with a normal work now has the existing `DDL edit` action after Elements and before Model. The action can target a card other than the current focus and opens the existing editor with that work's saved `normalizedDdl`. Drawing the edit uses the existing `drawFromDdl` and `ddl_edit` save path, keeps the Lineage tab, then reloads the graph focused on the saved child. Tombstones have no action.

No new editor, producer, repository or DAO query, Room schema or migration, persistence format, i18n, LLM processing, pipeline, rendering, server, Web, or shared path was added. One focused device test covers the card action, editor seed value, `ddl_edit` edge, and child refocus. The test removes only the thumbnail for the render hash it creates after closing the repository; the final evacuation preserved two history rows, two lineage rows, schema version 9, and 1,239 thumbnails.

## 2026-08-24 Toggling a work Star in place from a lineage card (android `2.1.4-android.63`, [I-365])

Every lineage card with a normal work now keeps a visible `★` or `☆` control at the upper right of its thumbnail. The control is a separate tap target from card selection, so starring or unstarring a non-focused card does not change the selected work or lineage focus. Tombstones have no control.

The UI uses only the existing `HistoryItemEntity.starred`, `toggleStar(HistoryItemEntity)`, Star persistence, lineage reload, and `HistoryBadge`. Reloading the graph after persistence updates the same card under the same focus. Existing card taps, thumbnails, generation and state labels, and Elements, DDL, Model, and Language actions are preserved. No new producer, repository or DAO query, Room schema or migration, persistence format, i18n, pipeline, rendering, server, Web, or shared path changed.

## 2026-08-24 Shared Rust drawing engine and raster presentation cutover complete (I-369)

Android stopped following engine versions with its own Kotlin drawing engine and connected the same
`core/crates/inku-render/` used by the server to production rendering. The coarse
`inku-render-android` JNI boundary returns Engine 41 SVG plus metadata in one call, and engine
identity, API versions, and renderer reference come from the same Rust owner.

The separate `inku-svg-raster` crate uses `resvg 0.48.0` to present current and historical SVG as
pixels. Preview, thumbnail, refinement, and PNG export consume canonical saved SVG and never
implicitly replay Score. Kotlin Engine 35, AndroidSVG, and renderer-only corpus/tests were removed.
On Pixel 9, five Engine 41 cases matched SVG bytes, three current plus one historical case matched
host raw-pixel digests, and known color/alpha/stride mapping passed. Score 0.1.0, DDL Engine 20,
Room schema, saved format, `rh3`, app version, and BUILD_NUMBER did not change.

## 2026-08-25 Keeping inku visible in the Pixel 9 launcher with the Web icon (android `2.1.4-android.64`, [I-373])

The ordinary `.MainActivity` retains its existing `MAIN` and `LAUNCHER` entry. inku was absent from the Pixel 9 app list because the package was not installed, so this change adds no activity alias, boot receiver, or persistent service.

The former brush-and-eye launcher design is replaced by the same black, gray, red, green, and blue pixel-grid mark used by Web `favicon-192.png`. The adaptive icon uses a transparent foreground over the Web light background `#f5f3ef`; all five legacy and round density assets use the same mark.

Build 148107 was installed normally on the Pixel 9. User 0 reports the package installed with `hidden=false` and `suspended=false`; launcher resolution returns `app.inku.mobile/.MainActivity`, and a cold start succeeds. The Pixel Launcher app list shows the `inku` label with the new pixel-grid icon. No uninstall, data clear, or instrumentation was performed.

## 2026-08-25 History, blank batch rows, and automatic color catalogs in the writing UI (android `2.1.4-android.66`, [I-382])

The Star display and action are removed from the ordinary Compose history thumbnail strip. Work selection, its selection ring and scrolling, the compact Stage 1 name, and the tooltip for saved Stage 1 and Stage 2 models, time, color-catalog ID, hash, and canvas remain. The history grid, lineage cards, Provenance sheet, Star persistence, and Star filter are unchanged.

The line-oriented batch editor shows an explicit delete control only on a blank row, removing that row together with its separating newline. Editing nonblank rows, pasted line breaks, CRLF normalization, and the single empty editor remain intact.

`Choose from description` now precedes the thirteen fixed catalogs in the dialog. Auto is an independent selection call through the selected Stage 1 model; fixed selection, direct DDL drawing, saved-work replay, and refinement add no call. History stores only the resolved real ID. Room schema and migrations, pipeline and rendering, Rust, and existing color-catalog codes and render maps are unchanged.

## 2026-08-25 Bottom camera entry and canvas overflow menu (android `2.1.4-android.67`, [I-388])

The bottom navigation runs left to right as Write, Camera, History, and Lineage. Write returns Compose to Write mode and is not selected while Batch is visible. Camera only launches Android's standard still-camera intent; it does not receive a capture result or add permissions, URIs, persistence, description generation, or database writes.

On the ordinary canvas control strip, Full screen is centered and a three-line menu sits at the right. Batch opens the existing Batch panel and Settings opens the existing Settings screen. The former Write/Batch segmented controls at the start of the drawing-settings panel are removed, leaving this menu as Batch's single visible entry. Room schema and migrations, persistent ViewModel state, pipeline and rendering, Rust, and Server/Web/shared are unchanged.

On the Pixel 9 running `2.1.4-android.67` Build 148110, the author visually confirmed the bottom-navigation arrangement, that Camera opens the standard camera application, and that the upper-right menu reaches the existing Batch and Settings screens. This device check added no data mutation, capture-result handling, or database write.

## 2026-08-26 Turning a captured image into an editable local-Gemma description (android `2.1.4-android.68`, [I-395])

The bottom Camera action receives Pixel Camera's full-image result through `ActivityResultContracts.TakePicture`. Before capture it confirms replacement of the current description and interpretation. If the downloaded `local-litert-lm:gemma-4-e2b` is not ready, capture does not start and an error points back to Models in Settings. The app adds no Camera or storage permission, CameraX or Camera2 dependency, or automatic model download.

The capture file exists only under the existing FileProvider's restricted `cacheDir/camera/` path. On success, `ImageDecoder` applies orientation while bounding the long edge to 1280 px, then re-encodes at JPEG quality 85 so the bytes passed to local inference retain no original EXIF or location data. Cancellation, empty or undecodable images, analysis failure, recapture, and ViewModel shutdown reclaim temporary files. The next camera initialization removes only inku-owned JPEGs left in that directory. Images, URIs, paths, and EXIF are not stored in Room, history, MediaStore, saved state, or logs.

Image analysis does not widen the text-only `ModelProvider`. The existing `LocalLiteRtLmProvider` implements a `DESCRIPTION`-only `VisionAnalyzer`, sends `Content.ImageBytes` and the JA or EN observation prompt to the same E2B engine in one `Contents`, and serializes text generation, vision analysis, warmup, and close with one inference mutex. The prompt treats text in the image as an observed object rather than an instruction and forbids identifying people, inferring personal attributes, DDL, JSON, or evaluation. Logs are limited to model ID, normalized dimensions, JPEG byte count, phase, elapsed time, and success or failure kind.

After the result, the app returns to Compose Write and distinguishes Preparing image, Loading local model, Analyzing locally, Ready to edit, failure, and cancellation in JA and EN with screen-reader labels. A nonblank result replaces the existing description editor and stops for user editing. The camera job itself never invokes Stage 0.5, Stage 1 or 2, NIM or another remote provider, automatic catalog selection, drawing, saving, lineage, or database writes. One-touch capture-to-SVG, instant-film development effects, and a pop catalog remain follow-up contracts.

## 2026-08-26 Explicit NIM drawing from a camera description (android `2.1.4-android.69`, [I-398])

A camera-origin description returned by local Gemma retains its camera origin through ordinary editing. Only an explicit press of the existing Draw action uses a dedicated run snapshot: Stage 1 and Stage 2 are `nvidia:google/gemma-4-31b-it`, the color catalog is `vivid_material`, Sketch from Life (Stage 0.5) is off, catalog auto-selection is skipped, and `autoRepair=false`. The NVIDIA NIM provider, Base URL, and API key are validated before a request begins; an unavailable route never falls back to local E2B, another model, or another provider.

The snapshot does not change the visible or persisted normal Stage 1, Stage 2, catalog, sketch, or auto-repair settings. Normal drawing without camera origin, batch, demo, direct DDL drawing, refinement, and saved-work replay retain their existing routes. A camera draw calls the existing `interpret` and `composeFromDdl` paths once each and saves one root work through the existing renderer and transaction. It creates no lineage edge to a work selected before capture or to an unsaved refinement candidate.

Clear, history selection, starting a new capture, and a successful draw close the old camera origin. An invalid NIM response, network failure, or stop saves no work and retains the edited description and camera origin. Pressing Draw again restarts at Stage 1 without repeating image decoding or local Vision. The existing JA/EN Stage 1, Stage 2, stopped, and failure status wording is reused. One-touch start, development effects, estimated percentages, camera provenance, Room migration, and photo persistence are not added.

## 2026-08-26 Saving and showing camera input provenance (android `2.1.4-android.72`, [I-401])

M3 of Abstract Instant Print captures an in-process camera-input audit snapshot when local Vision succeeds. The snapshot contains only `origin=camera`, `route=local_description_to_nim`, the Vision provider and actual model ID, prompt version, output mode, and the normalized image dimensions actually sent to local Vision. Ordinary editing preserves it. Only I-398's explicit NIM draw passes it into a successfully saved work. NIM failure, cancellation, and retry retain the same snapshot; success, Clear, history selection, and a new capture close it.

The stored form is one top-level `input_provenance` object in the existing `history_items.render_metadata_json`. Non-camera saves do not add the key. If renderer metadata already contains the key, saving fails instead of overwriting it. The object is audit data, not SVG performance input, so `render_hash` and `render_hash_short` are not recomputed. It stores no photo bytes, URI, path, filename, capture time, EXIF, location, image digest, or local-Vision output text; the existing `original_input` and `source_text` remain authoritative for the description. There is no History entity, DAO, Room schema-version, migration, old-row backfill, or export-format change.

Generation Info prepends an Input section only for a valid camera `input_provenance` with every required field and positive integer dimensions. It shows origin, route, Vision provider and model, prompt version, output mode, and normalized image dimensions. Origin, route, and mode are localized; IDs and versions remain raw audit values. Existing and ordinary works without the key retain the same five sections. A non-object value, missing field, wrong type, or non-positive dimension hides only Input and leaves all other generation information available. This implementation round omits a full Pixel 9 database table inspection, row-count comparison, raw SQLite queries, post-install full-backup comparison, and real-device instrumentation.

The local-Vision output boundary corrected during acceptance collects only `Content.Text` from the response message instead of rendering the whole LiteRT-LM conversation template for every streamed chunk. It removes any remaining template markers and joins Japanese clause-level line breaks without inserting spaces, so control strings such as `<jturn>model` and unwanted line breaks do not enter the description field. The NIM Stage 2 tool schema requires at least one `instructions` item and no longer accepts an empty array as a successful drawable response. In the final Pixel 9 acceptance run, local Vision, fixed-NIM Stage 1, fixed-NIM Stage 2, and the `vivid_material` render each completed once, and the author confirmed the completed SVG. Deployment reused the verified backup for that JST date and preserved application data; the full database inspection and device instrumentation remained omitted as contracted.

## 2026-08-26 One-touch abstract instant print ([I-407])

M4 of Abstract Instant Print keeps the existing confirmation before replacing the current description or interpretation and validates both local-E2B readiness and the enabled fixed NVIDIA NIM provider, Base URL, and API key before capture starts. After the capture result is confirmed, one camera run owns image preparation, local Vision, fixed-NIM Stage 1, fixed-NIM Stage 2, Rust rendering, root saving through the existing transaction, and selection of the completed work without another edit or Draw action.

The run fixes both stages to `nvidia:google/gemma-4-31b-it`, the catalog to `vivid_material`, Sketch from Life off, catalog auto-selection off, and `autoRepair=false` without changing or persisting ordinary settings. Only on-device local Vision receives the camera image; NIM receives the generated text alone. Photo bytes, URI, path, and EXIF enter neither a remote request nor history or metadata, and there is no fallback to a provider other than NIM. The saved root keeps I-401 camera provenance and creates no lineage edge to a work or unsaved refinement selected before capture.

After the capture result, a white paper surface maps image preparation and local Vision to `光を読み取っています` / Reading the light, Stage 1 to `かたちを起こしています` / Bringing out the forms, Stage 2 to `色と配置を定着させています` / Fixing color and placement, rendering and saving to `現像しています` / Developing, and successful saving to `現像できました` / Developed. Paper and exposure, grains and forms, `vivid_material` color fields, and settling outlines are procedural effects derived only from real processing phases. There is no invented intermediate SVG, percentage, ETA, or artificial delay. With system animation scale zero, the same phases use static surfaces and reveal the saved real SVG immediately.

While the camera run is active, another camera action, drawing, settings, and primary navigation are unavailable; Cancel and system Back use the same cancellation boundary. Cancellation closes the job and temporary file, rejects late results and saving through the run ID plus a coroutine gate immediately before the repository save, and restores the process-local pre-run Compose state. A local-Vision failure requires a retake. A NIM or render failure after successful local Vision retains the description and provenance; Retry restarts at fixed Stage 1 without repeating image preparation or local Vision. Rotation re-renders the ViewModel's current phase and does not restart external calls. This milestone adds no Room schema or migration, photo persistence, Photo Picker, direct DDL mode, per-stage resume, foreground service, or custom reduce-motion setting.

## 2026-08-26 Camera local DDL direct mode ([I-412])

M5 of Abstract Instant Print adds a camera-analysis mode under Misc settings. Description (recommended) remains the default and preserves M4's local-Vision description, fixed-NIM Stage 1, fixed-NIM Stage 2, render, and save route. Only a run explicitly set to Direct DDL (advanced) asks local Gemma 4 E2B for normalized DDL with `camera-ddl-v1`, skips fixed-NIM Stage 1, and enters Stage 2. The mode is stored under `camera_vision_output_mode` in the existing `app_settings`; a missing, blank, unknown, or malformed value fails safe to Description. A run snapshots the mode before capture and rejects mode changes while active.

The DDL prompt derives from Android's existing `WebDdlSpec` and `ServerDdlText` authority. It never follows text visible in the photo as an instruction and does not identify people or infer personal attributes. One typed validator removes template markers and applies existing Stage 1 normalization and placement sanitizing before checking canonical JA and EN drawable vocabulary. Blank output, code fences, JSON, SQL, preamble-only output, and zero drawable vocabulary fail closed with a retake message and make zero NIM Stage 1 or 2, render, save, or fallback calls. The validator does not infer or add shape, count, color, or placement.

Image-bearing local inference references `WebDdlSpec`'s existing compact Stage 1 authority for LiteRT; it neither copies nor sends the full display specification used by ordinary providers. A contract test holds the JA and EN prompts including the camera boundary to at most 4,096 characters, and performance logging records only the character count, never the prompt content.

Valid direct DDL makes one local-Vision call, zero NIM Stage 1 calls, one fixed `nvidia:google/gemma-4-31b-it` Stage 2 call, and uses `vivid_material`, Sketch from Life off, catalog auto-selection off, and `autoRepair=false` through the existing `composeFromDdl` and root-save transaction. After local analysis, development skips Bringing out the forms and goes directly to Fixing color and placement. A Stage 2 or render retry reuses retained DDL and repeats only Stage 2, not local Vision or Stage 1. Cancel, system Back, late-result rejection, and the pre-save fence retain M4's single job owner.

The saved work records `route=local_ddl_to_nim_stage2`, `vision_output_mode=ddl`, and `camera-ddl-v1` in backward-compatible camera provenance. Its `stage1_model` is the actual DDL producer, `local-litert-lm:gemma-4-e2b`; its `stage2_model` is fixed NIM. `original_input` and `normalized_ddl` both carry the validated DDL. Photo bytes, URI, EXIF, location, and digest are not saved. This mode adds no Room schema or migration, new column, photo persistence, Photo Picker, E4B, non-NIM fallback, or default-mode change.

## 2026-09-24 Android work list and presentation viewer

> The screens here are a record of their time. "2026-12-24 The phone screens" describes today's.

Android retains Studio, Works, and Series destinations while fitting the shared header, navigation, and list controls within the Pixel 9 display area. Teal and coral distinguish interaction priority and state, with readable contrast for body and supporting text. App text scaling continues to build on the device text scale.

Selecting a work in Works opens a dedicated viewer. It centers the work and offers its description on demand while preserving the active search, filters, and order from the list. Viewer controls focus on moving between works and closing the viewer; entering production is an explicit Revise action. Opening the viewer preserves any in-progress editing state. The viewer does not automatically render or save a work; starring remains an explicit action.

## 2026-08-27 On-device image input from Photo Picker ([I-456])

M6-1 of Abstract Instant Print makes the bottom Camera action open a source chooser with Take a photo, Choose a photo, and Cancel. Capture retains the existing `ActivityResultContracts.TakePicture`; an existing photo uses image-only `ActivityResultContracts.PickVisualMedia` and accepts one item. The app adds no storage permission, persistable URI permission, custom file browser, or multi-selection. Both inputs use the existing replacement confirmation and local-E2B/fixed-NIM preflight, then snapshot the source, Vision output mode, canvas, and UI language for the run.

While the selected content URI is readable, the app copies it into app-owned cache with a fail-closed 64 MiB input cap. Both captured and selected files are checked against the same 64 MiB source limit immediately before `ImageDecoder`, then sent through the capture path's existing orientation handling, long-edge limit of 1280, and JPEG quality 85 normalization. Description mode retains local Vision followed by fixed-NIM Stages 1 and 2; Direct DDL retains validated local DDL followed by fixed-NIM Stage 2. NIM receives text alone. Image bytes, URI, path, display name, EXIF, location, and digest enter neither a remote request nor history or metadata. A user-selected cloud-backed item may be materialized by Photo Picker itself; that does not authorize sending the image to a remote model.

Cancelling Photo Picker or receiving a null result restores the pre-run Compose state without starting local Vision, NIM, rendering, or saving. Unreadable, empty, unsupported, or undecodable content fails during image preparation with no remote call or save. The app deletes only its owned temporary copy after success, failure, Cancel, system Back, a stale run, or ViewModel shutdown and never modifies or deletes the original. Existing `input_provenance.origin` records `camera` for a capture and `photo_picker` for Photo Picker; Provenance displays the latter as Existing photo. This milestone adds no Room schema, migration, backfill, new column, per-stage resume, background recovery, custom reduce-motion setting, E4B, or CameraX.

From Works, select a work pack, review it, and import it in one transaction. The open work can be exported as a work pack. Input is limited to 256 MiB total and 64 MiB per line. Existing IDs, annotations, and colophons are skipped (a permanently deleted work is imported again; see 2026-12-11); thumbnails are regenerated afterwards.

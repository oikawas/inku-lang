# Manual Revision History

## 2027-01-02 — The exhibition on Mac and iPad

Section 7.2, "View a work in the exhibition", of "Creating Images" now says that the Mac and iPad app opens it too, and how it differs from the Web.

## 2026-12-26 — The place of groups and alternating rows, dotted lines, and 黄色い

Section 3.13 of the "DDL Grammar and Saijiki Reference" now says that a group, or shapes that alternate or repeat in order, can begin with one point or two points (DDL 42), and how a range, two points and one point are read. The continuity section explains how 点線を引く is read, and its example of a dotted circle, which is not drawn dotted, is now a dotted line. The color section adds 黄色い.

## 2026-12-26 — How the Web exhibition shows a work

Added section 7.3, "View a work in the exhibition", to "Creating Images". It covers the three choices of `Show as` in `Viewing settings`, what happens during a change, and the effect on the backdrop and films.

## 2026-12-25 — Moving things in the picture on the Web

Added section 8.7, "Move Things in the Picture", to "Creating Images". It covers how to start, `Choose from a list`, keeping the result, the works where things cannot be moved, and the refinements a kept work can take. The passages on the held description (section 6), the places in `Composition and laws`, and the `Derived by` row in the lineage and the provenance now cover works whose things were moved.

## 2026-12-24 — Reorganized Web settings

The settings described in "Creating Images" (sections 14, 16 and 18) and the settings table in "Server Configuration" now follow the Web's four groups and fourteen pages. They say where the batch retry count, the source-note choices for images, and `Clipboard` went, and which settings are saved when chosen and which wait for `Save`.

## 2026-12-24 — Adding the Android app page

Added [Using the Android app](android-app.md). It follows the new screens in the order you use them: the library, creating, watching the drawing, viewing a work, instructions and the saijiki, refining, exhibiting and sharing, the trash, and settings. What Android does not offer is listed as what to do on Mac, iPad, or the Web. It also covers moving things in the picture with your finger.

## 2026-12-24 — Rewriting the iPhone app page

[Using the iPhone app](iphone-app.md) now follows the new screens in the order you use them: creating, watching the drawing, viewing a work, instructions and the saijiki, refining, exhibiting and sharing, the trash, and settings. What the iPhone does not offer is listed as what to do on Mac, iPad, or the Web. It also explains how to move things in a picture with your finger.

## 2026-12-22 — Technical pen

Added the Saijiki v5 technical pen, its `technical-pen` spelling and the incompatible bleeding diagnostic to the DDL guide, and updated the tools and free-line explanation in Creating Images.

## 2026-12-19 — Aligning API and inku-cli references with current implementation

Updated the [CLI reference](cli-reference.md) and [AI guide](cli-reference-for-ai.md) for v2.15.639 (Build 1731). Moved the introduction above the feature sections, added `reposition`, `onpu`, and `watermark-inspect` to the command table, and removed the retired Vision evaluation note from `review`. Aligned `models --vision-model` (also used by `colophon`), `models --color-catalog`, `logout` config removal, exit codes, `paint --image` flag conflicts, `--placement` behavior under `--defaults web`, and `refine save` CLI argument validation with the implementation.

## 2026-12-19 — Following Saijiki v5

The word tables and grammar of the [DDL reference](ddl-reference.md) now follow Saijiki v5 (81 words in 13 categories). The angle, place, proportion and size words and the relation words other than mirrored are gathered in a short section on the words of v4 and earlier, with the diagnostic (`unresolved_clause`) a direct input receives. Positions are written as quoted position phrases, and sizes and directions as numbers and two points; paths of three or more points, the width of a crescent and the range of a group were added. The 50 examples in chapter 5 were rebuilt in the v5 grammar and every one was compiled and passed. [Creating Images](image-creation.md) fixes the joint phrases, the word table, the direction of a free line, the position gaps of completion and the rounding of the rotation handle. The baseline of each page is now v2.15.628.

## 2026-12-16 — Editing range words

[Creating Images](image-creation.md) explains placement for unquoted ranges and the order of calls when completion is also needed.

## 2026-12-14 — Path phrases

Added open paths and loops to the [DDL reference](ddl-reference.md).

## 2026-12-14 — Placement phrases on the Web

Added placement labels, marks and repositioning to [Creating Images](image-creation.md).

## 2026-12-14 — Placement in words and repositioning in the CLI

Added `--placement` and `reposition` to the [CLI reference](cli-reference.md) and [AI guide](cli-reference-for-ai.md).

## 2026-12-13 — Pausing and resuming Onpu on the Web

[Creating Images](image-creation.md) now describes how to pause and resume Listen, and how to use the seek icons and see the current playback position in developer mode.

## 2026-12-12 — Onpu on the public Web

[Creating Images](image-creation.md) now describes Listen and looping WAV export in public releases.

## 2026-12-12 — Exporting Onpu

Added the looping WAV export in Web development builds and the CLI's Onpu JSON export.

This file records revisions to user and operations documents under `manual/`. See `SPEC.ja.md` for the detailed product change history.

## 2026-12-12 — Listening to the Onpu

[Creating Images](image-creation.md) gained 7.2 "Listen to the Onpu (trial)": `Listen` and `Stop` at the lower right of the work, what the Onpu is, that it appears only on the development server (`vite dev`) for now, when the sound stops, the messages and what to do about them, and `10 seconds before the seam` in developer mode. macOS, iOS and Android do not have it yet.

## 2026-12-05 — Model labels and assessments replaced

Following the replacement of model labels and assessments (Builds 1556 to 1558), the paragraphs of [Server Configuration](server-configuration.md) on published-model selection, assessment editing, a member's `Model selection` and Sign in with ChatGPT assessments, and the description of the drawing-model buttons in [Creating Images](image-creation.md), were rewritten.

- There are three labels: `Measured`, `Unmeasured` and `End of life`. The descriptions of `Older model`, `Paid plan only`, `No response when measured` and `Not supported` were removed. Only `End of life` is folded away, and it cannot be chosen. `Measured` and `Unmeasured` are badges only.
- Assessments are rewritten as two kinds of stars, `Fast & cheap` and `Drawing quality` (three tiers; `N/A` for a model without measurements). The values come from the surveys of 12-02 and 12-05.
- An Ollama Cloud fetch calls `/api/show` only and labels a model `End of life` on HTTP 410. Sign in with ChatGPT assessments use the values of the OpenAI API model of the same ID.

## 2026-11-28 — Catching up with recent features and checking the CLI reference

- The index (README) now bases the Web screen descriptions on v2.15.410 (Web Build 1486).
- [Creating Images](image-creation.md) covers the 3D view (experiment), the batch's `Est. left` and `Est. end` and the `Can resume from here` note under the stop button, the `Output limit` row of the generation information, the lineage tab's generation title, how `Lift the stroke limit` is taken when a work is opened and when instructions are edited or the layout changed, that the refinement window does not close while drawing, redrawing works imported from a work pack, ChatGPT models in the demo's description model list, `Save again` when saving the drawing defaults fails, and what to do when an answer is cut at the output limit.
- [Server Configuration](server-configuration.md) rewrites the Sign in with ChatGPT connection as one connection per member with one action for its state, and adds the `Model selection` display, `INKU_API_PORT`, and the defaults of a member who has not saved drawing defaults. [Application Installation](application-install.md) adds `compose.https.yaml` and `INKU_API_PORT`.
- [Using the iPhone App](iphone-app.md) follows the bottom tabs (Making, Library, Settings), the library grid and menu, where the camera is, the settings list, and how to return from 3D to 2D. The [DDL reference](ddl-reference.md) points to Saijiki v4.
- The [CLI reference](cli-reference.md) and the [CLI reference for AI](cli-reference-for-ai.md) were checked against the commands, flags and defaults and corrected.

## 2026-11-22 — HTTPS reverse proxy and export folders

- [Application Installation](application-install.md) and [Server Configuration](server-configuration.md) now explain HTTPS reverse proxies, listen addresses, and CA setup.
- [Creating Images](image-creation.md) now explains when the browser can choose an export folder. The [CLI reference for AI](cli-reference-for-ai.md) covers `ca_file` and `INKU_CA_FILE`.

## 2026-11-21 — The iPhone app guide

- [Using the iPhone App](./iphone-app.md) — Added instructions for home, drawing, viewing, sharing, importing work packs, Settings, and the Making screen.

## 2026-11-15 — The provenance button on the lineage tab

- "Creating images": the provenance button at the bottom right of the lineage tab, and following a lineage card's selection.

## 2026-11-15 — The model in refinement windows

- "Creating images": the `Model` row in the windows of `Change the description`, `Redraw with or without sketch from life` and `Change the composition and laws` (it starts at the painting model of the next work's conditions, and a model chosen again applies to that window only).

## 2026-11-14 — Drawing with a fixed thesis

- "Creating images": `What to change` in `Change the composition and laws` gains `Thesis` (`Write the thesis yourself`, `Have the AI propose other theses`); the lineage's `Derived by` shows the heads of both theses, and the generation info adds `(written by the author)` or `(proposed by the AI)`.

## 2026-11-13 — Places for a thing (Another composition)

- "Image Creation": in a child whose layout changed, `Parent's composition` shows a moved thing at its place now, with "(moved by changing the layout)".
- "Image Creation": `Another composition` on a work drawn in words now moves one chosen thing to one of nine places (each press adds an option, nothing is sent, its shape and size stay, the reasons a place cannot be taken, the saved child's description is held, the `Derived by` wording, the button in `Composition and laws`).

## 2026-11-13 — Change the composition and laws

- "Image Creation": `Change the composition form` is now `Change the composition and laws`; it describes choosing the form or the main law in `What to change`, the main law's tiles, `Stays` and `Decided again`, both laws' names in Lineage's `Derived by`, and `(chosen by the author)` in the generation info.

## 2026-11-13 — The Library's "By description"

- "Image Creation": the Library's `Group by` gains `By description` (the works of one description in columns by form; numbers and notes make no difference; works drawn from a picture are left out; the mark on a child that shows its parent's composition).

## 2026-11-13 — Children show the parent's composition; model-change children keep a record

- "Image Creation": §4 now says that a child drawn without reading the description again shows its ancestor's composition and laws marked `Parent's composition`. §9 "Change the model" now says that the options are drawn the way the target was drawn, that a saved child keeps its composition record, and that generations are counted per option drawn.

## 2026-11-13 — Things joined to the drawing, instructions and caption

- "Image Creation": §4's `Composition and laws` now describes that pointing at a thing in its row, on the drawing or in a line of the instructions shows it in the others, that pressing a row sends the instructions to its chunk, and how a thing with no position and a work fitted into its paper behave.

## 2026-11-13 — Refinement options name their composition

- "Image Creation": the section on `Change the composition form` now describes the target's `Now` (form, main law and thesis) and the forms' figures, the chips and thesis on the option cards of the refinements that read the description again, that a pressed option sits beside the target, and that Lineage's `Derived by` names both forms.

## 2026-11-13 — Where the composition and laws can be read

- "Image Creation": §4 now describes the `Thesis` line on the Work tab and the left panel's section `Composition and laws` on the Description tab (the thesis and names shown folded, what opens, `No composition` and `No record`, and that the fold is kept), and that laws are shown by name with their codes only inside the `Details` of Generation Info. The left panel is headed "Sketch from life, composition and instructions of the displayed work".

## 2026-11-13 — Removal of Juxtapose and the autonomous refinement process

`Juxtapose` and `Autonomous refinement process` left the work-editing menu (the author's decision), so they were taken out of the Web operation and administration documents.

- "Creating Images": "8.7 Juxtapose" and "9. Autonomous Refinement" were removed. With §9 gone, the sections from §10 on move up by one, and the section references in the text (§15, §18, §14, §16.1) were corrected. The work-editing menu in §8 now has three groups. §8 now says that children made by AI refinement before then keep their lineage edges, the AI move in `Details` on their lineage card, and their held description. Vision refinement was removed from where §18 says ChatGPT plan Vision models appear.
- "Server Configuration": removed `INKU_AUTONOMOUS_RUNS_DB_URL`, the autonomous-refinement run DB among the backup targets, autonomous-refinement records among those execution-record retention deletes, `Most sentences to choose from` of `Juxtapose` in `Other (server)`, and Vision refinement from where ChatGPT plan Vision models appear.
- "CLI Reference": `activity` no longer returns autonomous refinement, so its description was removed.

Dated past records keep the wording of their time.

## 2026-11-07 — Align operation and administration guidance with the source

Treating the source as authoritative, the operation and administration documents were brought in line with the current implementation. The target version is now v2.15.329 (Web Build 1405).

- "Creating Images": the sketch-from-life choice and default (off when omitted by the Server and CLI; the Web starts from its shipped default), the order of `Conditions of the displayed work`, the Library list columns, the name of the review contact sheet, the DDL (with plugin definitions) export item, the English animation setting names, the batch card for drawing failed rows and the conditions an old batch record lacks, where the batch retry count is kept (this browser), the lineage tab operations, individual sharing, copying to the clipboard, and when arrow-key navigation does not apply were corrected to the screen wording.
- "Server Configuration": single-user mode is on by default in the source-build `compose.yaml` but the released-image `deploy/compose.yaml` uses sign-in. `INKU_LEARNED_FILE` and `INKU_LLM_BACKEND`, which the source does not read, left the tables; `INKU_ANYIO_THREAD_TOKENS`, `INKU_AUTONOMOUS_RUNS_DB_URL`, `INKU_IMAGE_DDL_MAX_TOKENS`, `INKU_DB_BACKUP_DIR` and the four ChatGPT plan variables were added. Also corrected or added: which 500 responses hide exception details, when a current password is required to change a password, `inku-admin reset-password --user-id`, DB compaction and execution-record retention (§3.4), and the autonomous-refinement run DB among the backup targets.
- "Application Install": the single-user default is now stated as that of the source-build `compose.yaml`, and `--base-url` of `inku-cli` now follows the subcommand. "Server Configuration" also says that the batch retry count under `Making` in Settings is a setting of this browser only, and the same source-build / released-image distinction is applied to the steps for restoring local sign-in and to the security baseline for single-user mode.
- "CLI Reference": the operations `plugin` has (list, validate, preview), the config file and environment variables, and when `user update --password` works.
- Templates: removed the nonexistent `INKU_LEARNED_FILE`.
- "Server Configuration": unexpected failures now omit exception details from responses regardless of `INKU_ENV`; check the logs for details.
- The released-image Compose file now passes `INKU_SINGLE_USER` (default `0`); the local sign-in recovery instructions set `1` in `.env` temporarily and restore it afterward.

This allocates no new version and makes no deployment claim.

## 2026-11-05 — Order and place of the displayed work's conditions

- Section 7 of "Creating Images" now places `Conditions of the displayed work` on the row of the Work and Lineage tabs, in the top-to-bottom order of the next work's conditions on the left.

## 2026-11-05 — Drawing defaults and the strip of the displayed work's conditions (v2.15.316–v2.15.320 / Build 1392–1396)

- Sections 2, 7 and 19 of "Creating Images" now describe the per-tab conditions and `Settings` → `Drawing defaults`, `New` returning to them, and opening a work copying its record into the input tab (an unrecorded on/off choice becomes off, any other the tab's default). Section 7's "reading a work preview in the library does not change the next conditions" had become wrong and was corrected.
- Section 7's `Conditions of the displayed work` now lists the strip's items, `N/A` for an unrecorded one, and what it shows during and right after a drawing.
- The default for `Lift the stroke limit` is now chosen in `Drawing defaults` rather than per browser in Display and operation, and refinement, lineage and instruction edits start from the original work's record (sections 7 and 9). The painting model chosen in section 6's instruction dialog also becomes the input tab's current choice.
- Editing the sketch or the reading had been removed in v2.15.316, so "edit and draw again" in sections 4 and 21 was corrected.
- Section 17 (Batch) now says `New` asks before removing a resume panel and that a picture folder keeps its progress.
- The settings table in "Server Configuration" gains `Drawing defaults`, with the shipped defaults and the old per-member canvas not being carried over.

## 2026-11-04 — Stages named by what they do, not by number

The numbers `Stage 0.5`, `Stage 1`, `Stage 1.5` and `Stage 2` no longer describe today's flow, which has grown into the sketch from life, reading, composition reading, laws, writing, review, colors and completion, so the documents now name each stage by what it does (the author's decision).

- The flow diagram at the start of "Creating Images" became a table of stages for each route (`In words`, `With a plan`, painting from an image), with what the earlier numbers stood for.
- In "Creating Images", the heading of section 4, the instructions section in section 6, the model and canvas in section 7, and the Provenance table in section 11 now use the stage names and today's screen names (`Writing the instructions`, `Instructions model`, `Completion model` and so on). Section 7's "the stage that builds the composition (Stage 2)" was wrong, since that stage now only completes holes; the canvas reaches the stages that write the instructions.
- The numbers in the "CLI Reference", the "CLI Reference for AI", "Server Configuration" and the "DDL Reference" also became stage names. Names such as `--stage1-model` and `INKU_LLM_STAGE1_*` keep their names, and the text says what they apply to.
- Dated records of the past keep their original wording.

## 2026-11-04 — Tool words, words not kept as written, and the language of image instructions (v2.15.314 / Build 1390)

- Sections 4 (`In words`) and 16 (Paint from an Image) of "Creating Images", in Japanese and English, now say that the model writes one tool word in each sentence that draws a shape (I-728).
- After the completion paragraph in section 6 of the same document, a paragraph describes `Words not kept as written`, shown at the approval of a completion proposal (I-695; Web, macOS and Android).
- Instructions written from an image now follow the requested language or the UI language instead of always Japanese, so section 16 and `--image` in the "CLI Reference" were rewritten (Server, Web, CLI and macOS).
- Render engine 99 (how a shallow arc's extent is measured) changes no manual text.

## 2026-10-27 — The chunk move's check before drawing

The chunk move now checks the instructions a move made before drawing them and asks again naming the lines that would not be drawn, so the paragraph on checks in section 9 of "Creating Images" gains a sentence, in Japanese and English.

## 2026-10-27 — The chunk move of autonomous refinement

Autonomous refinement has a third move, the chunk move, which takes a move on a chunk the title lines divide the work into, so section 9 of "Creating Images" describes, in Japanese and English, its six moves, the works it can be taken from, its checks and asking again, that no child is dropped for too little change, that it needs a direction, that it cannot be chosen with the other two moves, how its progress shows, and the AI move a lineage card's `Details` show. The held-work list of section 6 says that chunk moves can be taken too.

## 2026-10-27 — Title lines (DDL 27)

DDL now has title lines, a line of only a quoted name such as `"lighthouse"` that names a chunk of sentences, and a work drawn `In words` with `Composition, laws, colors` passed gets each thing's title, so section 3.1 of the "DDL Reference" describes the title line with an example and the table of finite grammar outside the Saijiki lists it, in Japanese and English. The `--file` row of the "CLI Reference" says that a batch with `--input-mode ddl` makes no work of a title line.

## 2026-10-26 — A purpose that gave no response can be chosen, framed in red

The `LLM` or `Vision` button of a purpose measured without a response can now be pressed, framed in red, and a model labelled `No response when measured` can be published as not recommended, so the model publication and assessment paragraphs of "Server Configuration" say so in Japanese and English.

## 2026-10-26 — The catalog choice and a picture's three in the prompt tab

The provenance drawer's prompt tab now also shows the color catalog chosen `From the description` and a work from a picture's three requests (the catalog choice for the picture, the writing from it and the review beside it), so section 11 of "Creating Images" says so in Japanese and English.

## 2026-10-25 — The picture upload warning

Painting from a picture now first warns, once after each sign-in, that the picture data is uploaded to the AI, so section 16 of "Creating Images" describes the warning and when it stops appearing, and `Other (server)` in "Server Configuration" describes the `Picture upload warning` switch.

## 2026-10-25 — A folder of pictures in the Batch tab

The Batch tab gained a switch between `Descriptions` and `Pictures` and can paint the pictures of a folder one by one, so section 17 of "Creating Images" gained 17.1 "A folder of pictures": choosing the folder, which files and in what order, the Image tab's conditions, why there is no path field, stopping and continuing, pictures that failed, and the folder history (ten folders, this browser only).

## 2026-10-24 — Painting from an image with the CLI

`inku-cli paint --image` now paints from an image and the CLI reference gained "Drawing from an image (paint only)", so section 16 of "Creating Images" says how to paint from the CLI and points to that section.

## 2026-10-24 — Painting from an image

The Image tab (v2.15.241) paints from an image file instead of a description, so "Creating Images" gains section 16, "Paint from an Image", and Batch and the sections after it become 17 to 21. Section 16 covers choosing the source note, the image file, the Vision model, `Choose from image automatically` and `Use image aspect ratio`, the steps the indicator names, fitting into the paper, that the image is not saved, and painting a child from `Instructions before review`. The opening and its vocabulary table, section 6 (held descriptions), 7 (input tabs and color catalog), 11 (provenance), 12 (lineage), 14 (history), 19 (model selection) and 21 (when a work does not come out) also mention the Image tab.

## 2026-10-23 — The aspect ratio under じ

The saijiki screens moved `aspect ratio` from the display-only category がめん / aspect to the end of じ / grounds, so the DDL reference's category list drops the がめん row, and the じ row and 4.9 say that the aspect ratio declaration is shown there.

## 2026-10-23 — The aspect ratio declaration

With DDL 26 a DDL declares the ratio it was laid out in with `Aspect ratio W:H.`, so the DDL reference gains 3.27, and the four places that said a canvas format is not written in DDL now say that the app chooses the paper and the DDL declares the ratio. The category list gains the display-only がめん / aspect. Section 7 of "Creating Images" describes the declaration a new instruction set begins with and the question asked when it is drawn on a paper of another ratio (`Fit it in` / `Draw to this paper`), and the lineage gains the `Fit` derivation. The canvas table of section 7 gains the missing SD Monitor and HD Monitor, eleven in all, and the CLI reference's `--canvas-aspect` follows the CLI, which now takes all eleven.

## 2026-10-23 — The width of a thick sweep band

With render engine 92, a thick or extra-thick sweep line's or arc's band adds to three default widths only what the thinness word adds to a round mark, so the DDL reference's sweep table and description now say so (for example, an extra-thick thick-brush sweep is 66 per 1000 of the short side, not 150).

## 2026-10-23 — Correct DDL reference constraints and examples

Clarified connection and touching targets, default placement for one mark, precision limits for numeric ranges and two-point coordinates, and constraints on relations to a prior point. Complex example 5.30 now specifies the crossing line's length. Older relation descriptions in SPEC were also aligned with the current implementation.

## 2026-10-23 — DDL syntax and vocabulary reference

Added a guide to writing DDL, checked against the current shared Rust implementation. Grammar principles, introductory examples, a grammar and Saijiki reference, and 50 complex examples explain the syntax and constraints people and AI need to assemble instructions. Japanese is canonical; the English version covers the same scope.

## 2026-10-21 — The Server takes the autonomous refinement

With the autonomous refinement taken by the Server, and its moves now the laws move and the juxtaposition move, section 9 of Creating Images was rewritten: the two moves, how turns go and when the refinement stops, that only a child that looks different from its parent is kept, the dialog's fields, how the progress shows, how to stop it, that it goes on after the dialog is closed, and how to open the last kept child. That a work whose description is held takes laws moves only was written in the held-work list of section 6. The color-catalog and composition rounds and the Vision observations were removed.

## 2026-10-20 — The color stage as a default

With the color stage now a default of drawing from a description, the laws paragraph in Creating Images no longer says that it is being tried: it says which colors the stage keeps, which it chooses again, how a work is settled when no colors can be laid, and that a refinement drawn from a work saved before the default does not take it. The waiting indicator `Choosing the colors…` is no longer described as one of a trial run.

## 2026-10-20 — The color stage after the laws (a trial)

With a color stage, which chooses a work's colors by laws of color after the laws stage, now open to trial, the laws paragraph in Creating Images says that the stage exists and that the default drawing does not take it yet. The waiting indicator in a run that tries it (`Choosing the colors…`) and the color stage in the Prompts tab are described too.

## 2026-10-20 — Another composition and the color words

With DDL now writing fades and colors that shift through the marks, and Another composition choosing again a sentence with color words, its paragraph in Creating Images says that a sentence whose colors alternate, repeat or shift in order, or whose marks fade, keeps those words and has only its range chosen again.

## 2026-10-20 — Another composition and the laws' layers

With Another composition now choosing again the works the laws stage drew, its paragraph in Creating Images is revised: the layers the laws placed stay and only the others are chosen again, the reason shown when the laws placed every layer, what happens when you rewrite a laws sentence, and works from before 2026-10-20.

## 2026-10-20 — The laws stage after the composition

With the laws stage added after the composition for works the Server draws, the flow at the start of Creating Images now includes it, and a new paragraph explains how the laws are chosen and how the layers they change are rewritten in numbers. The waiting indicator (`Choosing the laws…`), the laws stage in the Prompts tab, and that `Another composition` does not choose again a work with a sentence the laws wrote in numbers are described too.

## 2026-10-15 — The free line among the shapes

With the free line added to the shapes (an instruction word from v2.15.147, and chosen from descriptions from v2.15.149), section 3 of Creating Images lists it in the table and adds a paragraph on how its path is decided, its default length, when it is chosen from a description, and the angle the composition writes. The table now also lists point and cloudform, which it had left out. Joint phrases in section 6 now say that a free line takes only the relations connected and touching.

## 2026-10-15 — Align operation guidance with the Build 1223 baseline

Aligned the target version to v2.15.147 / Web Build 1223 and updated sketch off/on and editing, direct instruction editing, shared-model ratings and selection, demo start intervals, and the history strip's three-field maximum. Added Library search and UUID guidance, lineage thumbnails requiring two matches after filtering, replay with a provisional seed and child saving, Provenance following history-strip selection, and height-based PNG templates. Clarified that autonomous refinement uses direction for Vision advice without adding it to drawing text. Installation, settings, and CLI guidance now describe current paths, separately from older settings and saved-work compatibility. This allocates no new version and makes no deployment claim.

## 2026-10-14 — Change the touches: the ways and the options

At the author's request, section 8.6 of Creating Images names the ways Same tool
for every sentence and A different tool for each sentence, says that opening the
dialog draws nothing, and that each press of Make four options replaces the
options shown with four new ones.

## 2026-10-14 — Change the touches

Section 8.6 of Creating Images now describes the work-editing menu's Change the
touches action: One touch for all or Per sentence, and the touch words in a
saved option's instructions.

## 2026-10-14 — Another reading and Edit drawing parameters removed

`Another reading` and Edit drawing parameters in the work-editing menu are gone,
so sections 6 and 8 of Creating Images (the refinement table, and autonomous
refinement's elements, direction and color generations), the CLI Reference and
the CLI reference for AI (`refine --kind reading` and `--interpretation-seed`),
and section 6 of Server Configuration (`interpretation_seed`) were revised.

## 2026-10-14 — Another performance removed

`Another performance` and the `Touch` element of autonomous refinement are gone,
so sections 2, 6 and 8 of Creating Images, the CLI Reference and the CLI reference
for AI (`--seed-text` and `refine --kind touch`), and section 6 of Server
Configuration (`seed_text`) were revised. Edit drawing parameters is now said to
be absent for a work drawn from DDL and unavailable for one held by its
instructions.

## 2026-10-14 — Change the ground

Section 8.5 of Creating Images now describes the work-editing menu's Change the
ground action: options on each ground the work is not on (6, or 7 when it names
none), and the saved option's ground sentence.

## 2026-10-14 — Switch color options one page of 8 at a time

Section 8.4 of Creating Images now follows the author's correction: Next 8
options switches the displayed page and clears earlier options and selections.

## 2026-10-14 — Change colors within the same catalog

Section 8.4 of Creating Images now describes the work-editing menu's Change the color arrangement action: 8 distinct options and the next page, keeping earlier options and selections, reaching the end of the combinations, and replaying saved color choices.

## 2026-10-13 — The composition reading in the running indicator

The running indicator now reads `Reading the composition…` while the composition is being read, so the paragraph on the wait in section 2 of Creating Images in both languages is corrected. It now also says, as the screen behaves today, that a single drawing with `Paint` shows `Interpreting your words…` until it is done, and that the layer names switch for the candidates refinement makes, the demo, and batches.

## 2026-10-13 — One model catalog, and labels

Model information now comes from one catalog the server ships (`model_catalog.json`), and models carry labels that file them into six folds, Not measured among them. The folds paragraph of Section 5.0 of Server Configuration and its ChatGPT plan paragraph say so.

## 2026-10-13 — Older models in publication selection

Publication selection now files models of an older generation the provider has superseded into the first fold, Older models, where they can still be published. Section 5.0 of Server Configuration says so, and that the bulk selection takes a fold only while it is open.

## 2026-10-13 — The sketch and the composition reading in the Prompts tab

The provenance drawer's Prompts tab now shows the system prompts of the sketch (Stage 0.5) and the composition reading, with the input actually sent, in the order a work calls them. Section 11 of Creating Images in both languages is corrected.

## 2026-10-13 — Model assessments, SVG limit, completion ranges, retrying failed batch works

Brought in line with the work since 10-06. Section 5.0 of Server Configuration gains the four folds of models that cannot be published (Paid plan only, No response when measured, Not supported, End of life) and the handling of 402, assessment editing (three-tier recommendations, cost, mean seconds, purposes without a response), the hover card, and ChatGPT plan publication and assessments (`chatgpt_models`; `model_metadata` is refused with 422). Section 5.1 gains the `SVG limit` of `SVG output` (`max_generated_svg_mib`, 12 MiB by default, 1–32 MiB), and the group names follow the screen: `Drawing volume`, `Count representation`, `Safety limits`. In Creating Images in both languages, section 6 gains the numeric ranges the completion writes and its single re-ask, the three states of completion ranges (`completion`, `numbers edited`, `words edited`), and writing joint phrases yourself with the fixed phrases and the notice when a relation is dropped; section 16 gains `Retry failed works`; section 18 gains the hover card, ChatGPT plan candidates and the `SVG limit`.

## 2026-10-06 — Full instruction editing, discarding edits, range names that follow, completion originals and reasons

This day's revision went unrecorded and is added here. Section 6 of Creating Images in both languages describes editing the full instructions in the Describe box, `Discard edits`, a range name following to `the chosen place` when its numbers leave the table, and showing the original text and reason for each gap that could not be completed on Web and Android.

## 2026-10-13 — Joint phrases

The composition now writes how the description says things meet as a joint phrase in the instructions (`resting on the previous shape` and so on), and `Another composition` reads the sentences that carry one. Section 6 of Creating Images in both languages gains the item "Joint phrases", and the paragraph on `Another composition` in section 8 says that a sentence with a joint phrase keeps its range and its phrase.

## 2026-10-04 — Variation retired

Variation is retired (the author's decision), so its row leaves the refinement table of Creating Images in both languages and 8.1 now tells of the retirement. Variation is also gone from the refinement elements, autonomous refinement, held works, provenance, lineage, and the troubleshooting table, and the held work's button reads `Start a new work from this description`. Works made by an earlier variation keep a "Variation (retired)" edge and the variation seed and amplitude of that time.

## 2026-10-01 — Locking writes to the database

Administrators can now lock writes to the database in `Other (server)`. The output section of Server Configuration describes the switch and what still works while writes are locked.

## 2026-09-30 — The words of Saijiki v2

Following Saijiki v2 (handling, sweep, and the sways loosely, tightly and bleeding), the word table of Creating Images (place, surfaces, handling, sway), its examples, and the paragraph on `Surface: sweep` and bleeding are corrected in both languages.

## 2026-09-30 — A form is named only when the description is close to it

The meter below the description names a verse form only when the description is close to one, judges Japanese by its phrases as well (haiku or senryū, and dodoitsu, are added), uses syllables counted with a pronouncing dictionary for English, and can be switched off per language in `Other (server)`. The input field's description in Creating Images and the output section of Server Configuration are corrected in both languages.

## 2026-09-30 — Change the description, and the verse form in the meter

`Edit the description` in the work-editing menu is now `Change the description`, and the meter below the description names the nearest form: in sounds for Japanese (haiku, katauta, tanka, sedōka, bussokuseki-ka, chōka) and in lines for English (couplet to sestina). The input field's description and the item's name where DDL-edited works are described are corrected in Creating Images in both languages.

## 2026-09-30 — Change models becomes Change the model

`Change models` in the work-editing menu is now `Change the model`. As in Another catalog, the options it draws are chosen with `+` and saved together, and mascots show the progress while they are drawn. Chapter 10 of Creating Images in both languages is rewritten, and the item's name is corrected where DDL-edited works are described. The description of saving one result at a time with `Adopt` or a star is removed. Later the same day the model list went back across the top of the dialog, so where the models are picked now reads "across the top" instead of "on the left".

## 2026-09-28 — The instructions' language is shown

The instructions headings now read `Instructions (Japanese DDL)` or `Instructions (English DDL)`, so chapter 6 of Creating Images in both languages explains what it means and that a single hiragana, katakana, or kanji character has instructions read as Japanese.

## 2026-09-27 — Another catalog moves to the work-editing menu

`Another catalog` left the refinement elements for the work-editing menu, where a dialog of its own lays out every other color catalog, so its row is removed from the refinement table of Creating Images in both languages and 8.3 is added.

## 2026-09-27 — Refinement options' way out, and one export menu

Refinement options now keep the dialog until they are saved or discarded, and the export menu is the saved work's alone, so 8.2 (Save Options), 15 (Export Images) and the troubleshooting table of Creating Images are corrected in both languages. The passage on continuing from an unsaved option and the row on options lost by switching the target are gone.

## 2026-09-27 — Variation and Another composition as they work now

Center and middle are no longer read as a focus (DDL engine 50), so the refinement table and 8.1 of Creating Images in both languages are corrected. Variation moves nothing now and its option shows `Moved: nothing`. Another composition only picks again the tilt angles and corners the instructions name, gives the same picture for every option on a work placed only at the center, and calls the Stage 2 LLM only when the instructions still have gaps to fill. The table of axes per strength is gone.

## 2026-09-26 — API seeds come back as strings

The API's JSON answers now carry `render_seed` and `composition_seed` as decimal strings, so the Renderer and Replay section of Server Configuration in both languages says why, and that a seed is sent back as it came.

## 2026-09-26 — Live SVG, and three troubleshooting rows

The Web export gained `Live`, so the export table in Creating Images in both languages has a row for it, and Live joins the formats drawn again from the Score. The same document's troubleshooting table also gained three rows: a running indicator that says `Retrying (try 2/4)` means an earlier attempt timed out or its answer could not be used; a reason whose parenthesis says the model did not answer within the time limit means the model is not answering in time; and "Cannot reach the server" means the API is stopped or restarting, and the page reopens by itself once it answers.

## 2026-09-25 — System prompts in the Prompts tab

The Stage 1 and Stage 2 system prompts return to the provenance drawer's `Prompts` tab, so Creating Images in both languages now says three things: they are the ones actually sent when the work was drawn, they differ from work to work with the plugins, the sketch, and retries, and a stage that called no model or a work drawn before the record began says so instead.

## 2026-09-25 — Remove the CLI's `--trace`

`--trace` left the CLI's `paint` and `batch`, so the Observation section of the CLI reference and the `paint --trace` section of the AI-facing reference (formerly 0.7) are removed in both languages. "Beware the silent sender" becomes 0.7. The RAW trace recorded the Python layers and had returned nothing since the switch to the shared pipeline (2026-09-14).

## 2026-09-22 — Align Web UI instructions with v2.15.15 (Web Build 1091)

Updated Creating Images in both languages and the Web UI procedures in the administration and installation guides to match the current interface. This documentation update changes no product behavior or version.

- Distinguished the next drawing's conditions from those of the displayed work, and clarified writing and editing instructions, the Saijiki, Refine, and Lineage.
- Documented the Library entry point, display formats and grouping, thumbnails grouped by Lineage, and export actions.
- Added layer animation for one work, batch interruption and resume with its limitations after reload, and Demo's new location in settings.
- Updated settings categories, Standard and Detailed views, model settings, rendering limits, export, and user administration. Display and operation now documents the five text-size steps—90, 100, 110, 120, and 130%—with immediate preview, account saving, reset, and retry after a save failure.

This revision covers Web UI instructions. Earlier revision entries retain their historical wording.

## 2026-08-18 — v2.13.42 unreleased baseline (Web Build 929)

The thirteen places that name a version were updated to v2.13.42 / Build 929. **A fault that stopped the
distributed (docker) web UI right after login was fixed.** The screen said `Failed to fetch`, but **the login
had in fact succeeded and only the loads after it were failing** -- the web container's proxy returned a body
it had itself decoded while still labelling it compressed. **Running from source is unaffected.** **The
v2.13.40 and v2.13.41 images carry the fault.** Not one line of the body text was changed.

## 2026-08-18 — v2.13.41 unreleased baseline (Web Build 928)

The thirteen places that name a version were updated to v2.13.41 / Build 928. **A way back for an administrator who
forgot the password was written in**: `inku-admin reset-password` sets one account's password from inside the
server's own environment (Server Configuration 2.2). **Nothing was added to the screen, the CLI or the settings**
(there is no new environment variable), and **the entry point widens no authority** — running it needs the container
or the files, and both already carry the database.

**The same day, the way to change a password you still know was written in as well**: `Changing your own
password` in chapter 1 of Creating Images (`Profile`, with both the current and the new one), and, in chapter 4
of Server Configuration, the path by which an administrator or a `leaders` member changes someone else's.
**Both were already on screen; only the manual was missing them.**

## 2026-08-17 — v2.13.40 unreleased baseline (Web Build 927)

The thirteen places that name a version were updated to v2.13.40 / Build 927. **Nothing changes for a reader.**
Inside the server, the words used to judge a description were gathered into one place (the screen, the CLI,
the settings and the output are all as they were, and the same description still draws the same picture).
Not one line of the body text was changed.

## 2026-08-17 — v2.13.39 unreleased baseline (Web Build 926)

Updated the thirteen places that name a version to v2.13.39 / Build 926. **Added that the indicator shown while a work is being painted now names the layer that is working** (`sketching from life…` / `interpreting your words…` / `writing the score…` / `performing…`). **It no longer guesses the next layer ahead of time: each name is switched by a signal the server sends when that layer finishes.** With `Sketch from life` set to `Off`, the wait does not open on `sketching from life…`. No settings were added.

## 2026-08-17 — v2.13.38 unreleased baseline (Web Build 925)

Updated the thirteen places that name a version to v2.13.38 / Build 925. **Added that a work drawn after composition (Stage 2) fell back now carries a mark, and that refining from a marked work asks once before it runs.** Also recorded that `Score fallback` in the generation details answers `yes`, `no`, or `no record`, and that **`no record` does not mean it did not fall back**.

## 2026-08-17 — v2.13.37 unreleased baseline (Web Build 924)

Updated the thirteen places that name a version to v2.13.37 / Build 924. **That the bake following a save moved into a child process, so the server keeps answering other requests while it runs, was written in.**

- **Saving a heavy work no longer stalls other requests for seconds.** Measured, the slowest request went from 4.65 seconds to 255 ms, and **no request takes over a second**. **The bake itself is no faster** -- it simply no longer stops anything.
- **`INKU_THUMBNAIL_WORKERS` starts having an effect in this version.** Until now the bake ran inside the same process, and the rasterizer holds one core, so any number of workers finished one image at a time. **Written into `Server Configuration`.**
- **The first bake after a server start waits 0.32 s for the child to come up.** No bake after that pays it.
- **A light work becomes very slightly slower** (measured 7.2 -> 12.4 ms), the round trip of handing the SVG to the child and taking the PNG back. **When a thumbnail is late, the listing draws the work's own SVG.**
- **No settings were added.** Neither a new environment variable nor a new administrative setting.

## 2026-08-17 — v2.13.36 unreleased baseline (Web Build 923)

Updated the thirteen places that name a version to v2.13.36 / Build 923. **That a work now carries a third mark -- sharing -- was written in.**

- **Raising the share mark lets the members of your own organisation group read that work.** Raise it with `Mark for sharing` at the top right of the canvas on the work tab, and press it again to lower it. **An administrator may aim it at another organisation group.**
- **Lowering the mark keeps the destination.** Marking the same work again returns it to the same recipients.
- **What widens is reading only.** A work shared to you cannot be starred or moved to trash by you. Lineage nodes follow the mark, but **the colophon does not**.
- **A `Shared only` filter was added to both the history strip and `History management`.** It combines with starred and revision, leaving only the works that carry every mark asked for. **Written into `Creating Images` §14.**
- **`inku-cli` gained `--for-share`** (on `history` and `history-export`). **Written into the `CLI Reference`.**
- **Nothing changes for works that already exist.** The mark is down by default, so no work changes who can see it on the day this version goes in.

## 2026-08-17 — v2.13.35 unreleased baseline (Web Build 922)

Updated the thirteen places that name a version to v2.13.35 / Build 922. **That a wash named on a line or an arc is now drawn as a broader, paler band was written in.**

- **`Surface: wash` on a line or an arc now stays there and is drawn as a broad, pale band.** Three times the width at 0.35 of the darkness. **Until now a wash named on a line or an arc was drawn nowhere at all** -- it was moved onto the closed shape before it, or dropped where there was none. **Written into `Creating Images` §3.**
- **A wash is not about the sheet.** `Surface: grain` and `Surface: bleeding` make the sheet work harder; a wash is how the ink was diluted, so what changes is the band itself rather than the paper.
- **The other six surface words (paper grain, hatching, cross-hatching and the rest) are unchanged.** They move to the closed shape before them, and are dropped where there is none.
- **The thick brush alone puts about 2.10 times the ink on the sheet for three times the width.** The taper of the bristle and where the sheet cuts do not scale with the width; every other tool lands between about three and four times.

## 2026-08-17 — v2.13.34 unreleased baseline (Web Build 921)

Updated the thirteen places that name a version to v2.13.34 / Build 921. **That the reader chooses what the history strip prints, that history search takes a whole render hash, and that the model picked for AI refinement also draws, were written in.**

- **What is printed under each history thumbnail is chosen under `Other` in `Settings`.** Up to two of generation, model, engine version and file size, and **choose none and the strip shows only the pictures**. A third choice is refused rather than allowed to evict an existing one, and the limit is shown. **Written into `Creating Images` §14 and §18.**
- **File size is the size the server reports for the stored work.** The listing that fills the strip does not carry the picture itself, so counting what arrived reports every work as nothing.
- **History search takes a whole render hash.** Only exactly four characters were recognised as a hash before. The last four still work as they did. **Written into `Creating Images` §14 and `Application Installation` §12.**
- **The model chosen for autonomous refinement with Vision now draws each generation, not only observes it.** The choice reached the single advice call and nothing else before. **Written into `Creating Images` §9.**
- **The empty canvas was redrawn as three strokes — a mountain, water and a moon.** A change to what is on screen only; no operation or setting moves.

## 2026-08-16 — v2.13.33 unreleased baseline (Web Build 920)

Updated the thirteen places that name a version to v2.13.33 / Build 920. **That thumbnails fold texture into runs while baking was written in.**

- **At thumbnail widths (256px, and 512px for HiDPI) the texture of marks drawn in a row with one tool is folded into a single run before rasterizing.** It cuts how many times the filter is applied and raises the area it covers, so it only pays while the width is small; the 2160px PNG export default and browser display widths are not folded. **Written into `Server Configuration` §3.1.**
- **The stored SVG does not change by a single byte.** The fold happens only at bake time, so neither the identity of a work nor the drawing engine version moves.
- **⚠ Thumbnails already baked are not rebaked.** Staleness is decided from the hash of the stored SVG, and that SVG does not move. What gets faster is what is baked from now on, plus an explicit rebuild from the admin UI.

## 2026-08-16 — v2.13.32 unreleased baseline (Web Build 919)

Updated the thirteen places that name a version to v2.13.32 / Build 919. **That a raised limit now reaches the page, and that the total says what its count weighs, were written in.**

- **A raised value reaches the page.** A description that names no count expands as far as `max_expanded_primitives` allows, and the boundaries that decide how dense a group reads and how many clusters it is split into are held as ratios of `represented_count_max`. The cap on how many clusters a group may be split into moves by the same ratio, so raising the ceiling keeps roughly the same amount of ink in one cluster. **At the default settings all of these land on the values they had before.** **Written into `Server Configuration` §5.1.**
- **The `Marks actually drawn` row now says roughly how many megabytes that count is.** The per-mark cost is measured on the server and shown as a range from a fine stroke to a thick one (about 5.2–6.5 MB at the default of 400 marks). **The other eight rows carry no such figure** — they are per-instruction bounds, legibility thresholds and typo guards, and none of them decides the size of the file.
- **No seconds are shown.** That measurement was CLI round-trip wall clock, not drawing time.

## 2026-08-16 — v2.13.31 unreleased baseline (Web Build 918)

Updated the thirteen places that name a version to v2.13.31 / Build 918. **That a sheet called by name changes how the mark runs, and that two surface words now stay on a line, were written in.**

- **Naming a sheet with `Ground:` changes how the mark runs.** Each of the seven supports carries its own absorbency and tooth, so the same description with the same settings leaves a different mark on washi than on canvas. **How much it shows depends on the tool: a pen picks up almost nothing from the sheet.** **Written into `Image Creation` §3.**
- **`Surface: grain` and `Surface: bleeding` now stay where they are when they land on a line or an arc.** These two say how the mark runs rather than how an inside is, so they make that one instruction work the sheet harder (**up to three times**). **Until now these two were not drawn at all on a line.**
- **The other seven surface words (wash, paper grain, hatch, and the rest) are unchanged.** They move to the closed shape before them, and are dropped where there is none.

## 2026-08-16 — v2.13.30 unreleased baseline (Web Build 917)

Updated the thirteen places that name a version to v2.13.30 / Build 917. **How the limits take effect, and the path that counts rasters, were written in.**

- **When a work is redrawn, the limits it was drawn under are the ones that apply.** Today's settings are used only for an older work whose row recorded no limits; lowering the settings does not change a work already painted. **Written into `Image Creation` §18 and `Server Configuration` §5.1.**
- **When a limit takes effect and drops marks, it says under the drawing which limit did it, by name.** It appears in the same place as the plugin warnings.
- **The CLI gained `--limits KEY=VALUE`** (on `paint` and `render-score`). **It can only lower a limit.**
- **The CLI gained `measure-raster`**, which counts the raster measurements of a folder of PNGs. **It counts the image it was handed, at the width it was handed, and declares no width or scale flag.** To read at another width, burn at that width with `rasterize --width` first.
- **`render_limits_source` and `render_limit_notes` in the JSON artifacts are now documented in the `inku-cli Reference`.**

## 2026-08-16 — v2.13.29 unreleased baseline (Web Build 916)

Updated the thirteen places that name a version to v2.13.29 / Build 916. **The canvas controls moved.**

- **The bar under the drawing is gone, and the tools now stand on the drawing.** The marks a reader puts on a work (star, refinement target) are at the top left; the hash, replay, provenance, saijiki, export and fullscreen are at the top right.
- **`SVG`, `PNG` and `Share card` merged into one `Export` button.** The order is what it was (SVG, PNG, card); the choice is now in the menu the button opens. **The table in §15.2 was rewritten.**
- **In the simple UI, `Export` becomes a card-only button.** One press exports the card with no menu in between. SVG and PNG belong to the `refinement, comparison, export, and work actions` group and are not offered, but the card stays: it is how a work goes to someone else.
- **Saijiki words are now offered in the language of the instructions, not of the interface.** Someone writing in English is no longer handed Japanese words. The prose about a word's effect stays in the reader's language; the examples are in the word's language.
- **The band above the canvas now states the SVG's size** (to the left of the creation time). The generation drawer remembers where it was left, per tab.
- **Numbers are shown with thousands separators.** The separator is fixed to `en-US` rather than following the UI language, so that the same drawing's numbers do not read differently in different interfaces.
- **Nearby works are shown in the `Lineage` tab rather than over the drawing.**

## 2026-08-16 — v2.13.28 unreleased baseline (Web Build 915)

Updated the thirteen places that name a version to v2.13.28 / Build 915. **The families in the settings `Limits` tab were renamed. Not one of the numbers changed.**

- **The three families the nine numbers fall into were renamed.** `How much is actually drawn` became `What this machine can draw`, `How a stated number is honoured` became `Where counting by eye stops`, and `Ceilings on reading and validation` became `Guards against a typing mistake`. **Each family now has a tooltip saying what to look at when deciding its values.**
- **⚠ Do not link `Where counting by eye stops` to the hardware.** A faster machine does not make an eye faster. What that family holds constant is not the threshold digits but how much ink sits in one cluster.
- **The instruction ceiling changed families.** It moved from `How much is actually drawn` to `Guards against a typing mistake`, because it is a runaway guard (production has never exceeded 27 instructions, median 4, so the default of 64 has never bound a real work).
- **Defaults, behaviour, and what each work records are all unchanged.**
- No word you can write in a description was added or removed.

## 2026-08-16 — v2.13.27 unreleased baseline (Web Build 914)

Updated the thirteen places that name a version to v2.13.27 / Build 914. **No screen interaction changed. What changed is how `surface: wash` is drawn.**

- **`surface: wash` is now a field rather than stripes.** Paper used to be left between one sweep and the next, so about a fifth of the inside of a shape stayed white. The sweeps are now as wide as the pitch they sit at, which closes the gaps.
- **The ink is at the same level as before.** Closing the gaps would darken the wash, so each single sweep is correspondingly lighter and the two cancel out. A work drawn from the same description comes out neither darker nor lighter than before.
- **The pitch, the layer count and the sweep angles did not change at all.** What stopped it reading as stripes is the width of the sweeps.
- **Works you have already saved look exactly as they did.** A saved work carries the SVG of the version it was drawn in, so reopening it shows what it always showed. **Only newly drawn works get the new wash.**
- No word you can write in a description was added or removed.

## 2026-08-16 — v2.13.26 unreleased baseline (Web Build 913)

Updated the thirteen places that name a version to v2.13.26 / Build 913. **No screen interaction changed. What changed is which APIs answer without a session.**

- **The APIs that answer without logging in went from six to three.** What is left is `/health`, `/api/info`, and `/api/auth/login`.
- **`/api/prompts`, `/api/color-catalogs`, and `/api/auth/config` now need a session.** They had been public because the login screen was said to need them, but the login screen was measured and receives none of them.
- **Do not pass `--no-auth` when calling them from the CLI.** It answers 401 if you do. Signed in, the usual form still works.
- **The Web UI looks the same.** The color catalogs and the prompts are now read again at the moment you sign in.
- No word you can write in a description was added or removed.

## 2026-08-16 — v2.13.25 unreleased baseline (Web Build 912)

Updated the thirteen places that name a version to v2.13.25 / Build 912. **No screen interaction changed. What changed is the wait when a heavy work is opened.**

- **Opening a heavy work no longer freezes the page.** A work with many elements used to leave the page unusable for several seconds. The drawing is now placed as an image, so the page keeps responding.
- **Zoom and the presentation view look the same.** The drawing stays sharp at high zoom.
- **Less travels over the network.** The server now compresses a work on the way out, which is about a quarter of the size for a large one. Images that are already compressed, such as photographs, are still sent as they are.
- **The progress shown while a drawing is being made still changes stage by stage.** This was checked against the new compression.
- **⚠ The wait before the drawing appears is still there.** The page no longer stops responding, but a very heavy work still takes time to show.
- No word you can write in a description was added or removed.

## 2026-08-16 — v2.13.24 unreleased baseline (Web Build 911)

Updated the thirteen places that name a version to v2.13.24 / Build 911. **No screen interaction changed. What changed is how a surface texture is drawn.**

- **`surface: hatch` and `surface: crosshatch` are now drawn only inside the shape.** Until now the lines ran past the shape as well, and more than six tenths of the ink laid fell outside it.
- **How the lines are drawn has not changed.** The angle, the spacing, and the density gradient are the same; only the part that ran past the outline is gone.
- **On a concave shape such as a cloudform, no line crosses the hollow any more.**
- **The export format makes no difference.** All three formats keep the texture inside the shape.
- No word you can write in a description was added or removed.

## 2026-08-15 — v2.13.23 unreleased baseline (Web Build 910)

The thirteen places that name a version were updated to v2.13.23 / Build 910. **The `Details` pane of the provenance gained two rows, so chapter 11 of "Create an Image" was revised.**

- **The weight of a drawing is now printed as three quantities.** Next to the existing `SVG size` (the amount of data) there are now `SVG objects` (how many shapes the SVG holds) and `SVG points` (how many points those shapes are drawn from).
- **None of the three stands in for the others.** Two works of the same 220 KB can hold 158 objects and 680 objects. What makes a drawing heavy is usually the number of points, and that breakdown can now be read.
- **A work opened from the history shows the same three rows.**
- No operation, button, default setting, environment variable, or CLI flag changed.

## 2026-08-15 — v2.13.22 unreleased baseline (Web Build 909)

Updated the 13 places that name a version to v2.13.22 / Build 909. **A description can use seven new words, so a `Grounds` row was added to the vocabulary table in "Creating Images".**

- **The ground — the canvas itself — can now be named.** The seven words are `paper`, `washi`, `ink-wash ground`, `charcoal ground`, `canvas`, `drawing paper`, `mezzotint`. Write them as `Ground: washi.` (separate from `Surface:`, which says how the inside of a shape is).
- **There used to be four grounds, and they barely arrived from the description.** Of 3,086 stored works, none was drawn on washi even when the description asked for it.
- **Exporting the same work now gives the same ground in every format.** The ground used to be built differently for the on-screen and editable forms.
- **The picture itself does not change by a single pixel for a work with no ground.**
- No operation, label, default setting, environment variable, or CLI flag changed.

## 2026-08-15 — v2.13.21 unreleased baseline (Web Build 908)

Updated the 13 places that name a version to v2.13.21 / Build 908. **Two batch operations changed, so the matching sections of "Creating Images" were added to.**

- **Batch description history now keeps fifty entries** (twenty before that). The list is no longer a `<select>`: it uses up to half the window height and scrolls when it does not fit. Clicking outside it or pressing `Esc` closes it.
- **`Resume where it stopped` now sits to the left of `Paint`.** A batch that stopped part-way can be carried on, painting only the lines that have no work yet and keeping the line numbers of the original description. The button appears only when the last batch work painted is not the last line of the newest description in the history.
- **The models, color catalog, sketch, wild and canvas for a resume follow the record of the last work painted.** A setting with no record is left as it is now.
- **A batch painted with `From the description` resumes with `From the description`.** Until now the row kept only the resolved catalog, so whether the automatic choice had been asked for could not be read, and the resume pinned itself to whatever catalog the last line chose. **Works older than this record carry no value** (no value means "not recorded", not "was not automatic").
- No environment variable or CLI flag changed.

## 2026-08-14 — v2.13.20 unreleased baseline (Web Build 907)

Updated the 13 places that name a version to v2.13.20 / Build 907.

**The only user-visible change is how reliably a fill asked for in words arrives.**

- **Writing `面: 塗り。` now fills the interior more often.** A fill used to travel a different road from the other surface words, arriving 2 times out of 4 in Japanese and 0 out of 14 in English. It now travels the road the other eight words use. **English `Surface: flat.` still does not arrive** (0 of 4 after this change; the cause is being measured).
- **The drawing itself does not change.** Works already saved look the same, and so does the touch of a fill from here on.
- No operation, label, default setting, environment variable, or CLI flag changed.

## 2026-08-13 — v2.13.19 unreleased baseline (Web Build 906)

The 13 places that name a version were updated to v2.13.19 / Build 906. **⚠ The previous entry (v2.13.18 / Build 905) states that it updated those 13 places, but all 13 still read v2.13.17 / Build 904.** They are aligned here.

**One change is visible to a reader, and it is in the picture.**

- **A pair placed by a saijiki plugin now repeats as a pair.** For a word like `Nature.若葉`, which places an arc together with an arc touching it at both ends, the second mark of each pair used to touch whichever mark happened to precede it rather than its own partner. The unit now repeats whole, so the two marks of each pair touch each other.
- No operation, label, default setting, environment variable, or CLI flag changed.

## 2026-08-13 — Unreleased v2.13.18 Baseline (Web Build 905)

The 13 places that name a version were updated to v2.13.18 / Build 905. **Five things changed that a user can see, so the matching sections of "Creating a Work" were updated.**

- **The UI mode can now be switched from the icon on the rail, and the number of dark bars is the mode that is on** (one simple, two custom, three full). The menu is listed in the same order. The previous icon drew the same picture for all three modes.
- **The settings dialog now opens either `Standard` or `Detailed`.** The `Plugins`, `Limits`, `Unread Word Ledger` and `Other (server)` tabs appear only in `Detailed`.
- **The eleven `Surface` words in the saijiki now carry a drawing of how the face is, along with a note.**
- **`Details` in the provenance now has six sections** (`Sketch` was added), and `Performance` gained a row for the colour words this work was drawn in. **The catalogue tagline row and the sketched-prose row were removed** (the first is a constant of the catalogue, the second is already in the description panel).
- **`Editable` and `Compat` exports are now drawn again with the performance that was saved.** The only difference from the stored SVG is how far the drawing engine has moved on.
- No default setting, environment variable or CLI flag changed.

## 2026-08-13 — Unreleased v2.13.17 Baseline (Web Build 904)

The 13 places that name a version were updated to v2.13.17 / Build 904. **One thing changed in what a drawing looks like, so a paragraph was added to "Writing a Description".**

- **A description that states a size, such as "a small circle", is now drawn at that size.** Until now the default size was used on the runs where the machine handed the mark over without a size, so the same description produced marks four times apart.
- **It takes effect when the clause stating the size settles on one group.** Where several clauses share the same shape and it is not settled, the size is left alone — the same reasoning as for counts.
- **Where the clause states the value itself, such as `radius 0.02`, that value is used.** A description that states no size keeps the default size.
- No operation, label, default setting, environment variable or CLI flag changed.

## 2026-08-13 — Unreleased v2.13.16 Baseline (Web Build 903)

Updated the 13 places that name a version to v2.13.16 / Build 903. **One thing about opening the application changed, and only that is recorded here.**

- **Opening the application now shows a dark ground with the word `inku`, which becomes the workspace.** Until now the screen was white until the application had been built (a consequence of fixing rendering to the browser in v2.13.15).
- **The wait itself is unchanged.** What changed is what is visible during it. Measured, the time until anything appears went from a median of 712 ms to 106 ms (measured against the development server).
- **A user who has chosen the light theme moves from the dark curtain to a light screen** (the theme is stored as that user's setting and is read after the screen has been built).
- No step, label, default, setting, or CLI flag changed.

## 2026-08-13 — Unreleased v2.13.15 Baseline (Web Build 902)

Updated the 13 places that name a version to v2.13.15 / Build 902. **No step, label, default, setting, or CLI flag visible to a creator or an administrator changed, so no line was added to the body.**

- This version changed **where authorization is enforced**, **how the reference corpus is written out**, **where the canonical look of a shared button lives**, **the decision that the app is drawn in the browser**, and **the automatic checks that were added**. None of them change how the screens are operated or how the CLI is used.
- **The app is drawn in the browser.** Nothing on screen ever came from a server-side render, and that boundary is now stated as a setting. **A browser with JavaScript disabled does not build the screen** (it could not be used after login before either).

## 2026-08-13 — Unreleased v2.13.14 Baseline (Web Build 899)

Updated the 13 places that name a version to v2.13.14 / Build 899, and **added a paragraph to §7 of `Creating Images` now that the canvas you choose also reaches the stage that builds the composition**.

- **The composition is now told which paper it is for.** Until now the canvas ratio only sized the frame and never reached the side that builds the composition. The same description is laid out differently on a pillar than on a folding screen.
- **Only size and placement move with the paper.** A number the description states is drawn as stated.
- **A size the description states is not changed to suit the paper.**
- **Redrawing an old work is unchanged.** A past work reads the paper it was drawn on from its own row.

## 2026-08-12 — Unreleased v2.13.13 Baseline (Web Build 898)

Updated the 13 places that name a version to v2.13.13 / Build 898, and **added a sentence to §7 of `Creating Images` now that a cluster and a path keep their shape whatever the canvas ratio**.

- **One clump of a cluster scatter is now the same shape on every ratio.** It used to come out as a narrow vertical stripe on the pillar and a wide one on CinemaScope: the same description drew a different figure on different paper.
- **The swing of a path (wave, diagonal, top to bottom) is measured the same way.** A wave swung 220 pixels on the square canvas and 44 on the pillar.
- **How far along the paper a path travels is unchanged.** How much of the paper is used is not a shape.
- **Nothing changes on a square canvas** (the short and long edges are the same length, so the old and new rules are the same arithmetic).

## 2026-08-12 — Unreleased v2.13.12 Baseline (Web Build 897)

Updated the 13 places that name a version to v2.13.12 / Build 897. **The Saijiki gains `Surfaces`, so a description can say how the inside of a shape is** (a row was added to the vocabulary table in §3 of `Creating Images`).

- **`Surfaces` holds eleven words for how the inside of a closed shape is:** empty, flat, pale ink wash, grain, stipple, hatch, crosshatch, bleeding, aquatint, dense, and faint. The default is `empty`.
- **The words are state nouns, not actions.** Write "flat", not "to paint".
- **`Dense` and `faint` are relative.** They stand alone or attach to another surface word, as in "pale ink wash (dense)".
- **Paper grain does not belong to `Surfaces`.** It is a quality of the support, so the ground still takes it.
- **A surface attached to a line now moves to the closed shape before it,** and is dropped where there is none. Until now a surface on a line or an arc was never drawn at all.

## 2026-08-12 — Unreleased v2.13.11 Baseline (Web Build 896)

Updated the 13 places that name a version to v2.13.11 / Build 896. **The describe panel folds differently and a plugin word looks different in the Saijiki** (explanations were added to §4 and §5 of `Creating Images`). The CLI gains one flag (`CLI Reference`).

- **`Sketch from life` and `Instructions` each fold.** Folded, the heading and `Edit` stay, and pressing `Edit` while folded opens the section.
- **The fold is saved on the account.** Another machine opens it the same way. The sketch starts open and the instructions start folded.
- **Plugin words now look like built-in words.** The explanation is in the preview above rather than under the word, and the preview carries four parts: name, effect, example, and picture.
- **A plugin document can ship a picture per word.** A word without one gets the same fallback picture a built-in word gets.
- **`inku-cli` gains `--fires-on`.** In `--input-mode ddl` it supplies the prose a plugin expansion fires on; without it, a DDL that spells a plugin word expands to nothing.
- **The empty-canvas graphic no longer distorts on a long, narrow canvas.**

## 2026-08-12 — Unreleased v2.13.10 Baseline (Web Build 895)

Updated the 13 places that name a version to v2.13.10 / Build 895. **Nothing on screen moved, but the counts you write in a description are read differently** (one sentence was added to the count explanation in §7 of `Creating Images`).

- **A numeral in an English description is now read.** Until now a numeral standing next to the kanji of a plugin word was dropped.
- **When the phrase naming a plugin states no count, the sentence is read instead.** A count in the phrase still wins.
- **A numeral with no counter is a count inside a phrase that names a plugin** (`緑のNature.下草を50散らす。` asks for fifty).
- **Numbers that name a direction, a kind, a degree, a row or a column are not counts** (the four of `four directions`, the thirty of `30 degrees`), and neither are decimals (`0.11`).

## 2026-08-12 — Unreleased v2.13.9 Baseline (Web Build 894)

Updated the 13 places that name a version to v2.13.9 / Build 894, and rewrote the UI mode description in §3 of `Creating Images` now that the Simple UI keeps its history.

- **The history is available under the Simple UI.** A work can be looked at again afterwards and taken out as one sheet with `Share card` (the card has two doors: the canvas toolbar and the history panel).
- **The canvas toolbar stays in every mode.** Under the Simple UI, `Share card` is the only control on it.
- **The history strip gained `Oldest` and a `for revision` filter.**
- **During a batch run the input area becomes the one line being painted**, with the sketch below it.
- **A four-way generation shows its progress as four lanes, one per candidate.**
- **Copying from a lineage hands over the digest alone** (64 hex characters); the scheme name (`rh3` and the like) is shown in the heading.

## 2026-08-12 — Unreleased v2.13.8 Baseline (Web Build 893)

Updated the 13 places that name a version to v2.13.8 / Build 893, and added a sentence to §7 of `Creating Images` now that an arrangement of marks no longer depends on the canvas ratio either.

- **The shape an arrangement makes is measured against the canvas's short edge too.** A ring laid out radially is drawn as round on every ratio, and a region stated as a square is treated as a square (render engine 31).
- **Placement, and a region's centre, still spread with the ratio.** "Upper right" is the upper right of any canvas.
- **The margin of the arrangements that spread to the frame (scatter, horizontal, vertical) is unchanged.** Reaching the frame is what those arrangements mean.
- **Nothing changes on the square canvas** (the short and long edges are the same length, so the old and new rules are the same arithmetic).

## 2026-08-11 — Unreleased v2.13.7 Baseline (Web Build 892)

Updated the 13 places that name a version to v2.13.7 / Build 892, and added a line to §14 of `Creating Images` now that the words for moving agree everywhere.

- **The words for moving are now `newer` and `older` throughout.** On the canvas, the strip and history management alike, left is newer and right is older, and **`prev`, `next` and `first` are gone from the screen** (`← newer` / `older →` / `Latest` / `Oldest`).
- **`First` became `Oldest`.** The button jumped to the oldest page, so its name now matches what it does.
- **The canvas navigation works when no work is selected.** Changing a setting while a work was displayed used to disable all three.
- **`Latest` now means the latest work everywhere.** Sitting at the top of a page no longer disables it.
- **The canvas navigation is held during a demo run, too.**

## 2026-08-11 — Unreleased v2.13.6 Baseline (Web Build 891)

Updated the 13 places that name a version to v2.13.6 / Build 891, and added a sentence to §7 of `Creating Images` now that a mark's size no longer depends on the canvas ratio.

- **A mark's size is measured against the canvas's short edge.** The same description draws the same shape on any ratio, and an ellipse written wide stays wide on the pillar canvas (render engine 30).
- **Placement still spreads with the ratio.** The aspect decides where a mark sits, not what shape it is.
- **Nothing changes on the square canvas** (the short and long edges are the same length, so the old and new rules are the same arithmetic).

## 2026-08-11 — Unreleased v2.13.5 Baseline (Web Build 890)

Updated the 13 places that name a version to v2.13.5 / Build 890, and rewrote §15.2 of `Creating Images` now that the share card has two doors.

- **Added `Share card` to the toolbar under the canvas.** It sits to the right of PNG, and one press exports a card of the work on the canvas. Nothing has to be checked or selected first.
- **`Share card` in history management is unchanged** (enabled only when exactly one work is checked). Both doors follow the same layout and seal settings.
- **A work that has not been saved yet has no card, so the button under the canvas cannot be pressed.**
- **Renamed the button from `Card` to `Share card`** (both languages).

## 2026-08-11 — Unreleased v2.13.4 Baseline (Web Build 888)

The 13 version markers were moved to v2.13.4 / Build 888, and **a subsection was added to §15 of `Creating Works`** now that a work can leave as a single card (§15.2 Shareable Card; the former §15.2 Animation is now §15.3).

- **A work can be exported as a single card.** The drawing, the headnote, the last four digits of the render seed, and the seal are composed into one sheet, in a square layout (1080×1080) or a portrait one (1080×1350). It is exported from history management, and layout and seal live under `Export` in the settings.
- **A work with no headnote becomes a card of the drawing alone**, and a work with no render seed shows no seed line. A long headnote shrinks the frame around the drawing, and anything past six lines is cut with `…`.
- **The server composes the card and bakes it with a bundled font**, so the characters are the same whatever fonts the viewing machine happens to have.
- **The same card comes out of the CLI** with `inku-cli export-card` (`--out`, `--layout`, `--no-seal`).
- **The `Export` row of the settings table now names the card's layout and seal** (both languages).

## 2026-08-11 — Unreleased v2.13.3 Baseline (Web Build 887)

The 13 version markers were moved to v2.13.3 / Build 887, and **a subsection was added to §6 of `Creating Works`** now that an unregistered plugin name is shown on screen.

- **A plugin name that does not exist shows up while you type.** A `namespace.word` such as `Nature.青葉` is marked in the plugin color only when that qualified name is registered on this server. An unregistered name takes a different color and the reason is listed under the editor.
- **When the word is a firing word, the editor says how to drop the prefix.** `Nature.菖蒲` reads `Remove "Nature." and it fires as "下草"`. Otherwise it reads `This name is not registered`.
- **⚠ A qualified name that does not exist costs the whole sentence.** That was already true; what changed is that **the author is now told**. **The same warning stays under the work after it is painted.**
- **⚠ A valid qualified name looks different too.** `Nature.青葉` used to colour only `青`; the qualified name is now taken as one word, so the whole of it shows as a single plugin token.
- **A word without a dot is unchanged.**

## 2026-08-11 — Unreleased v2.13.2 Baseline (Web Build 886)

The 13 version markers were moved to v2.13.2 / Build 886, and **a row was added to the subcommand table in `CLI Reference` for the new `history state` in `inku-cli`**.

- **`inku-cli history state` is new.** It returns only the number of works and the newest work's timestamp and ID. **It reads no picture bytes at all**, so you can ask whether anything changed before re-fetching the listing. With `--bytes` it adds the byte count the response actually arrived in.
- **The strip of works no longer re-fetches everything every twelve seconds.** It asks what changed first and does nothing when the answer is nothing. **What you see and how you work are unchanged.**
- **Returning to the tab now goes through the five-second floor too.** Only that path skipped it, so moving between tabs carried the listing each time.

## 2026-08-11 — Unreleased v2.13.1 Baseline (Web Build 885)

The 13 version markers were moved to v2.13.1 / Build 885. **How a plugin reference is counted changed; the manual does not document plugin-reference syntax, so nothing was added to explain it.**

- **Write "three" beside a plugin and three are placed.** Any number used to give one. What a plugin hands over is one whole unit, and a count stated in the same phrase says how many of those units to place (**what one unit becomes is settled by the plugin document's own declaration and the seed**).
- **⚠ The count is read inside the phrase that names the macro.** A number written in another phrase of the same sentence does not reach it (`、` or `,` ends a phrase).
- **A count the work has no room for is declined, not trimmed.** If the stated number times one unit exceeds the work-wide budget, the single unit stands and the work records that it was declined. **Knowing a number was not drawn beats drawing a number nobody chose.**
- **⚠ In an English description, a plugin whose name contains CJK is not counted by an Arabic numeral** (`Place 12 Nature.青葉 marks.` places one, `Place twelve Nature.青葉 marks.` places twelve). A numeral with CJK beside it is left to the Japanese path, and **that case is undecided**.

## 2026-08-11 — Unreleased v2.13.0 Baseline (Web Build 884)

The 13 version markers were moved to v2.13.0 / Build 884, and **`Server Configuration` §2.1 and §3.1 were revised now that the thumbnail parallelism is an administration setting**.

- **How many thumbnails a rebuild bakes at once is entered by an administrator**, as `workers` on `PUT /api/settings/thumbnails` (1..16, default 4). **⚠ The rebuild request no longer takes a body** — there is one place to decide this now, so an older request carrying `{"workers": N}` has its body ignored.
- **⚠ The machine is not asked for its core count.** In a container the host's count is the wrong answer, so **whoever enters the number has to know what this machine or container actually has**.
- **A child process that is killed no longer stops the rest.** That is the first thing that happens when memory is capped, and the number that could not be baked is now shown.

## 2026-08-11 — Unreleased v2.12.5 Baseline (Web Build 883)

The 13 version markers were moved to v2.12.5 / Build 883. **Only the way thumbnails are baked changed; nothing an operator does is different.**

- **Rebuilding thumbnails now uses more than one core.** The previous version could only use one, so the rebuild's `workers` made no difference to how long a rebuild took. **Now it starts as many child processes as are asked for.** (**⚠ Baking straight after a save is unchanged, and `INKU_THUMBNAIL_WORKERS` still makes no difference to how long that takes.**)
- **One work that cannot be baked no longer stops the rest.** The previous version abandoned the remaining works on the first failure and still reported itself finished with no failures. **The number that could not be baked is now shown.**
- **A run that stopped short says so.** The rebuild status gained a "left unfinished" flag.

## 2026-08-11 — Unreleased v2.12.4 Baseline (Web Build 882)

The 13 version markers were moved to v2.12.4 / Build 882, and **`Server Configuration` §2.1, §2.3, §3.1 and §7 and the history section of the `inku-cli Reference` were revised now that a listing shows baked images rather than the drawings themselves**.

- **A listing now shows images baked from the stored drawings.** They live in `thumbs.db` beside the canonical database, and **deleting that file loses no work** — the listing draws from each work's own drawing again.
- **⚠ The picture does not change.** Baking turns a stored drawing into an image; it does not draw it again, so **a work made under an older version becomes an image of that version's picture**.
- **Administrators can rebuild the thumbnails from the settings screen.** The remaining count is visible, and **the old image keeps being shown while a new one is built**. **High resolution (HiDPI) can be turned on and off**; turning it off asks for confirmation and removes only the 2x images.
- **`inku-cli history` gained `--no-svg`.** With it, the listing carries no drawings and `svg` comes back empty. **Without it, the drawings arrive as they always did.**
- Three environment variables were added (`INKU_THUMBS_DB_URL`, `INKU_THUMBNAIL_WORKERS`, `INKU_THUMBNAIL_QUEUE_LIMIT`).
- **⚠ This has nothing to do with the artifact saving setting.** Thumbnails are baked even when artifact saving is off.

## 2026-08-11 — Unreleased v2.12.2 Baseline (Web Build 879)

The 13 version markers were moved to v2.12.2 / Build 879, and **`Server Configuration` §4 and the history and administration sections of the `inku-cli Reference` were revised now that a work can be handed to another person**.

- **A work can now be shared one at a time, with a chosen recipient.** Each recipient gets either `read` (they can open it) or `write` (they can also star, trash and delete it), and the same person may hold different permissions on different works.
- **Only the owner of a work and `admins` may share it.** Being able to read a work is not permission to hand it on, so a recipient cannot pass it along.
- **What a member may do (the permission group) and what a member may see are now separate axes.** By default `admins` see everything, `leaders` see their own organisation's works, and `users` see their own — plus whatever has been shared with them.
- **⚠ A member holding `leaders` can see their organisation's works from the moment this version is installed.** For everybody else nothing changes until somebody shares something.
- **A lineage may now cross owners.** Any readable work of another member can be a parent, so **the number of visible nodes in one group differs per viewer**. A work you cannot read appears with its content withheld, telling `deleted` apart from `private` in words.
- **Renaming a member or an organisation keeps the sharing intact** (it is remembered by internal ID). **Deleting an account and recreating it under the same name does not restore it.**
- **`inku-cli` gained `history share`, `history unshare`, `history acl`, `history peers`, `single-user show` and `single-user set`.**

## 2026-08-11 — Unreleased v2.12.1 Baseline (Web Build 878)

Updated the 13 places that name a version to v2.12.1 / Build 878, and **revised `Creating Images` §3 for the wider reach of a written number**.

- **A written number now reaches up to 239, where it used to stop at eleven.** Numbers written as "thirty" or "two hundred and thirty-three" are drawn as written.
- **The boundary is the same value as `Stated counts` in `Server Configuration` (240 by default).** No new setting was added; moving that boundary moves the reach of a written number with it.
- **The condition is unchanged.** It applies only when the sentence points to a single group; where the sentence does not settle on one, the count is left alone.
- **When the number asked for would cross the limit for one work or for one group, it is not drawn part of the way.** It is left as it is, because **a partial count is neither the number written nor the number of a crowd.**
- **Treatment of 240 and above is unchanged** (the work is shown as a crowd).

## 2026-08-10 — Unreleased v2.12.0 Baseline (Web Build 877)

Updated the 13 places that name a version to v2.12.0 / Build 877, and **revised `Server Configuration` §2.2 and §4, the `inku-cli Reference`, and `Application Installation` §7 for the new way permission is decided**.

- **What a member may do is now decided by the permission groups they hold, not by a role.** There are three groups — `admins`, `leaders`, and `users` — and no more can be created.
- **One member may hold several groups.** Someone holding both `admins` and `leaders` is treated as the stronger of the two, `admins`.
- **Existing roles move one-to-one at startup.** `admin` becomes `admins`, `group_lead` becomes `leaders`, and `user` becomes `users`. **Nothing has to be set up again.**
- **An `inku-cli` flag changed.** `user create --role` is no longer accepted; pass **`--permission-group {users,leaders,admins}`**, repeating it if you need more than one.
- **User groups — the organisational unit — are unchanged.** They are a separate thing from permission groups: one per member, and independent of permission.
- **Restoring from a backup works as before.** The `role` column stays on the user row, written by the machine from the memberships. **Nowhere is it read to decide what somebody may do.**

## 2026-08-10 — Unreleased v2.11.20 Baseline (Web Build 876)

Updated the 13 places that name a version to v2.11.20 / Build 876, and **added how a written count is treated to `Creating Images` §3**.

- **A number from one to eleven is now drawn as written.** Until now only an emphatic form such as "three lines only" held a number; **a count written the ordinary way — "place three circles" — could be overwritten by downstream guesswork.**
- **It takes effect only when the sentence points to a single group.** If several groups share the same shape, colour and weight so that the sentence does not settle on one of them, the count is left alone. **Applying an ambiguous match would break the number some other sentence stated.**
- **Numbers of twelve and above are unchanged.** (`Stated counts` in `Server Configuration` still governs them.)
- **Cloud forms are now read as a shape.** Writing "cloud form" could previously be treated as a line.

## 2026-08-10 — Unreleased v2.11.19 Baseline (Web Build 875)

Updated the 13 places that name a version to v2.11.19 / Build 875, and **revised the body for single-user mode**.

- **The distribution can be used without writing a single environment variable.** A server started with `INKU_SINGLE_USER` (the distributed compose default is `1`) settles on one person and signs them in automatically. **The sign-in screen never appears.**
- **`INKU_BOOTSTRAP_ADMIN_PASSWORD` is handled differently.** It used to be required, and `docker compose up` stopped before startup without it. **Compose no longer checks this value** — it is unnecessary while single-user mode is on, and Compose interpolation cannot express that condition. **If you set `INKU_SINGLE_USER=0`, set this value yourself.**
- **"This first setting cannot be skipped" now describes single-user mode being off.** (`Application Installation` §7)
- **In single-user mode the sign-out control is hidden**, because using it would only sign you back in. **Changing the password and managing users stay visible** — under the distribution default the account's password is a value nobody knows, so that is the only way back from single-user operation to ordinary operation. The settings panel states this in one line.
- **`inku-cli` now sends requests without having run `login`.** Against a single-user server they go through; against any other server the familiar message appears.
- **Added `INKU_SINGLE_USER` to the environment variable table.** (`Server Configuration` §2.2)

## 2026-08-10 — Unreleased v2.11.18 Baseline (Web Build 874)

Updated the 13 places that name a version to v2.11.18 / Build 874. **The manual body is unchanged** — no screen operation, setting, or response key moved.

- **The drawing changes.** When a description names only one color, **that color now goes to every member of a group**. Until now a color the description never named could join the color cycle, so **the named color reached only half the members**.
- **A description asking for many colors is untouched.** When words such as "colorful" are present, the color cycle stays as it is. The same holds when the description names two or more colors.
- **The background color does not count as a mark color.** "Fill the background with black. Draw white lines" is read as a description naming one color, white.
- **`--trace` now works for a batch run with `--input-mode ddl`.** Until now that combination accepted the flag and returned no intermediates, doing nothing silently.
- **No operation was added.** Neither the way descriptions are written nor any flag changed.

## 2026-08-09 — v2.11.17 unreleased baseline (Web Build 873)

The 13 places that name a version were updated to v2.11.17 / Build 873. **No manual text changed** — no screen action, CLI flag, setting or response key moved.

- **The drawings do change.** The fray — the part of a stroke drawn only where the tool meets the paper — is computed differently, so **the edges of strokes drawn with the six tools that carry a material layer (pen, pencil, thick brush, crayon, chalk, thin brush) shift slightly**. The shape and position of the stroke itself do not move.
- **The same work now draws the same picture on any machine.** Until now the same input could differ **very slightly depending on the server's operating system**. Lengths are counted the same way everywhere, and that difference is gone.
- **Drawings made with the five tools that carry no material layer (rotring, drypoint, silverpoint, computer, burin) do not change by a byte.**
- **Nothing was added to the interface.** How you write a description, and every flag, are unchanged.

## 2026-08-09 — v2.11.16 unreleased baseline (Web Build 872)

Updated the 13 places that name a version to v2.11.16 / Build 872, and **added one sentence to "Input and output" in the `inku-cli` reference**.

- **The JSON artifacts the CLI writes now name the version of the DDL layer that drew the picture.** They carry `ddl_version` and `ddl_engine_version`, so **the JSON alone tells you which interpretation drew the picture**. Until now only the render engine was named.
- **Older works leave the values empty.** Exporting a work made before these versions were recorded gives you the keys with nothing in them.
- **⚠ `render-score` stops against an older server.** When the server will not say which versions it used, the CLI **stops rather than write an artifact that names no version**.
- **Nothing was added to the interface.** No flag and no screen step changed.

## 2026-08-09 — v2.11.15 unreleased baseline (Web Build 871)

The 13 places that name a version were updated to v2.11.15 / Build 871. **No manual text changed** — no screen action, CLI flag, setting or response key moved.

- **The drawings do change.** When a description names two or more colors, **how they are handed out** changes. Colors go to the elements one at a time in turn, so **there is no first color and no ranking**. Two kinds of order were being added anyway.
- **Mixing an old color with a new one no longer loses the new one.** Writing something like "red and yellow" — **any of white, black, blue, red, green, gray together with any of yellow, orange, purple — used to drop the latter entirely**. Both now arrive.
- **Naming the same color twice no longer gives it twice the elements.** How much extra weight it got **depended on how many colors happened to be in the cycle**, so it never meant what was written.
- **A color the description asks for reaches a primary stroke within the same drawing.** It used to need a second pass over the same description, so **one input produced two different results.**
- **Nothing was added to the interface.** How you write a description is unchanged.

## 2026-08-09 — v2.11.14 unreleased baseline (Web Build 870)

Updated the 13 places that name a version to v2.11.14 / Build 870, and **added two flags to "Input and output" in the `inku-cli` reference**.

- **`--ddl-text DDL` and `--ddl-file PATH`** — both are `render-score` only and **hand the instructions to coerce**. With them, the same repairs that run in paint (a stated count, a stated relation) run here too. `--ddl-file -` reads standard input, and naming both is an error. **Omit them and nothing changes.**
- **Redrawn pictures change.** "Change the touch by words" and "redraw with another catalog" **were already sending the description to the server, which was not reading it**. Now it does, so **a redraw is repaired the same way the first drawing was**.
- **Nothing was added to the interface.** The Web UI steps are unchanged.

## 2026-08-09 — v2.11.13 unreleased baseline (Web Build 869)

The 13 places that name a version were updated to v2.11.13 / Build 869. **No manual text changed** — no screen action, CLI flag, setting or response key moved.

- **The drawings do change.** Render engine 28 makes **the sway of a line and the tool's tone read how thick that tool's mark is**.
- **How far a line sways no longer depends on how large the figure is.** It used to be a fraction of the figure's representative size, so **a thin pen drawing a large arc left its own line by eleven times its width, and the arc stopped looking like an arc**. It is now **a multiple of that line's width** (0.35 fine, 0.6 medium, 2.0 broad). **A small figure and a large one both sway by about as much as they are thick.**
- **The tool's tone (the material outline) now follows the ink that was drawn.** It used to be taken from where the figure was meant to be, so when the ink swayed the tone was left behind. **The distance from the tone to the ink falls from 16.1 px to 3.2 px on a large arc.**
- **The fray looks different.** It used to be an evenly spaced dashed line; now the stroke is drawn **only where it crosses a field standing for the paper's tooth**. **How much of a stroke each tool touches is unchanged** — a pen stays nearly continuous and a pencil keeps its gaps.
- **The tone's weight was fitted to the tool.** A layer is **never thicker than 0.33 of that tool's mark** and **never sits inside the mark**. The heaviness seen with the thicker brush settles down.
- **Nothing was added to the interface.** How you write a description is unchanged.
- **Redrawing the same description with the same seed changes the drawings made with the six hand tools** (pencil, pen, crayon, chalk, thin brush, thick brush). The other five — rotring, silverpoint, computer, burin and drypoint — carry no material outline and do not change by a pixel.

## 2026-08-09 — v2.11.12 unreleased baseline (Web Build 868)

Updated the 13 places that name a version to v2.11.12 / Build 868, and **corrected the logging guidance and the bundled templates**.

- **Rewrote the logging section of `Server configuration`.** The log policy in the admin UI (enabled / retention days / interval / compression) is **executed by the application itself**. Files are written under `INKU_LOG_DIR` (`~/.local/share/inku/logs` by default, `/data/logs` in the container distribution), and the application rotates, compresses and prunes them. **No logrotate configuration is needed any more.**
- **Removed the two `StandardOutput=journal+append:` lines from the two bundled systemd templates.** **That specifier does not exist in systemd**; it was ignored on every start. File output is the application's job now, so no systemd directive is required.
- **Retired the `logrotate example` template and removed its link from `README`.**
- **Output to stdout is unchanged.** `journalctl` and `docker logs` work as before. In the container distribution, `compose.yaml` now caps what the daemon collects from stdout.

## 2026-08-09 — v2.11.11 unreleased baseline (Web Build 867)

The 13 places that name a version were updated to v2.11.11 / Build 867, and **two passages changed**.

- **One paragraph was added to `Creating Images` §7.** **Redrawing an older work now draws it in the colors it was drawn in, not in today's definition of its catalog.** It still draws if the catalog has been renamed, and it still draws if the catalog has been retired. The catalog name in the status area carries `Retired` when the catalog is gone, and `No record of its colors` for an older work that has none.
- **One flag was added to "Performance and color" in the `inku-cli Reference`** — `--from-work WORK_ID`. It is for `render-score` only and draws in the colors that work was drawn in. It cannot be combined with `--color-catalog` / `--catalog-id`.
- **Nothing changed in how a new work is painted.** Only the source of the colors for a redraw moved.

## 2026-08-09 — v2.11.10 unreleased baseline (Web Build 866)

The 13 places that name a version were updated to v2.11.10 / Build 866. **No manual text changed** — no screen action, CLI flag, setting or response key moved.

- **The drawings do change.** Render engine 27 **widens the swing within a group drawn with a hand tool**. Each member's size now varies by 35% either way instead of 25%, and each member's angle by **27 degrees** either way instead of 12. **No rule changed** — only how far the hand swings.
- **Rotring and computer stay exactly as they were.** A machine repeating itself precisely is kept deliberately, as those two tools' signature.
- **What did not turn still does not turn:** lines and circles, grids, single-member groups, and any group whose angle the description states. **A circle looks the same turned.**
- **Nothing was added to the interface.** How you write a description is unchanged.
- **Redrawing the same description with the same seed changes only groups that state repetition and are drawn with a hand tool.** A work that states no repetition is identical to the pixel.

## 2026-08-09 — v2.11.9 unreleased baseline (Web Build 865)

The 13 places that name a version were updated to v2.11.9 / Build 865. **No manual text changed** — no screen action, setting or response key moved.

- **Eight older works could take the whole server down when exported as PNG.** A fault in the rasterizer used for drawing (resvg) **stopped the server the moment the export was requested, taking any other work in progress with it.** This is fixed.
- **Eight of 2,769 works were affected, all of them painted long ago.** None of the 1,065 works painted by recent drawing engines are affected. **It was never a problem for pictures you paint today.**
- **No picture changes by a single pixel.** The same works were burned before and after the fix, and the images are identical — on the development server and on the Mac alike.

## 2026-08-09 — `rasterize` was added to the CLI (still v2.11.8 / Web Build 864)

**The 13 places that name a version were not touched.** Nothing in the web interface or the server's responses changed, and no version was numbered. **One line of manual text changed.**

- **`inku-cli rasterize` is available.** Point it at a folder of SVGs and it burns them all to PNG. `--width` sets the pixel width; leave it out and each SVG is burned at the width it declares. `--workers` sets how many run at once.
- **A file that cannot be burned leaves no output at all.** A truncated or 0-byte PNG would be counted and looked at like any other picture. **What could not be burned is printed, with a count and a reason.**
- **One process per file.** If a single picture fails, the rest are still burned to the end.
- **No drawing changes.** The rule for burning a picture is the same one as before, now kept in a single place. **The same SVG gives the same PNG** — across the development server and the Mac, all 24 test pictures matched to the byte.

## 2026-08-08 — v2.11.8 unreleased baseline (Web Build 864)

The 13 places that name a version were updated to v2.11.8 / Build 864. **No manual text changed** — no screen action, CLI flag, setting or response key moved.

- **The drawings do change.** Under render engine 26, **every member of a repeated group finds its own angle.** The previous version gave each member its own size, but they all still faced the same way; **with a hand tool each one now differs, within 12 degrees either side.**
- **Rotring and Computer still repeat at exactly one angle.** Keeping the machine's repetition exact — in angle as well as in size and stroke — is deliberate: it is those two tools' signature.
- **A description that states an angle is drawn exactly as stated.** A group whose rotation you name never wavers. **That includes stating zero degrees.**
- **Lines and circles, grids, and groups of one are unchanged.** Turning a line makes a different line, turning a circle changes nothing you can see, and a tiling's point is that the cells match.
- **No new action was added.** "Several of this shape" was always the instruction; **reading it as "all of them facing the same way" was the drawing side's addition. Nothing about how you write a description changes.**
- **Redrawing the same description with the same seed changes only the groups that state repetition with a hand tool.** A work that states no repetition does not move by a pixel.

## 2026-08-08 — v2.11.7 unreleased baseline (Web Build 863)

The 13 places that name a version were updated to v2.11.7 / Build 863. **No manual text changed** — no screen action, CLI flag, setting or response key moved.

- **The drawings do change.** Under render engine 25, **every member of a repeated group gets its own size.** The N copies in a group used to be drawn exactly the same size; **with a hand tool each one now differs, within 25% either side of the stated dimension.**
- **Rotring and Computer still repeat at exactly one size.** Keeping the machine's repetition exact — in size as well as in stroke — is deliberate: it is those two tools' signature.
- **Grids and groups of one are unchanged.** A tiling's point is that the cells match.
- **No new action was added.** "Several of this shape" was always the instruction; **reading it as "all of them the same size" was the drawing side's addition. Nothing about how you write a description changes.**
- **Redrawing the same description with the same seed changes only the groups that state repetition with a hand tool.** A work that states no repetition does not move by a pixel.

## 2026-08-08 — v2.11.6 unreleased baseline (Web Build 862)

The 13 places that name a version were updated to v2.11.6 / Build 862. **No manual text changed** — no screen action, CLI flag, setting or response key moved.

- **The drawings do change.** Under render engine 24 a group's fade reaches every member. Saying "it fades from the centre to the edge" previously drew the whole group at one density; **now the nearer marks are darker and the farther ones paler.**
- **No new action was added.** The fade declaration already existed; only the side that draws it could not receive it. **Nothing about how you write a description changes.**
- **Redrawing the same description with the same seed changes only the groups that declared a fade.** A work that never declared one does not move by a pixel.

## 2026-08-08 — v2.11.5 unreleased baseline (Web Build 861)

The 13 places that name a version were updated to Build 861. **The application version is unchanged** (still v2.11.5), and **neither the screen nor the drawings change.**

- **The API reference description of `composition_seed` now states what the seed does under engine 23.** The descriptions on `/api/paint` and `/api/compose` still read "Stage 1.5 composition variation seed" and **did not say that from engine 23 this seed also decides where the marks are placed**. Only `/api/render-svg` carried the correct wording. **This text is what a direct API user reads, so all three now say the same thing.**
- Only the descriptions changed. **The accepted keys, their defaults and the responses are identical**, and the 36 fields of `/api/paint` and the 19 of `/api/compose` neither grew nor shrank.

## 2026-08-08 — v2.11.5 unreleased baseline (Web Build 860)

The 13 places that name a version were updated to v2.11.5 (Build 860).

- **`Another performance` now keeps the composition.** Until this version, changing only the touch also **moved where the marks were placed**, because one seed decided both. From this version the placement is decided by `composition_seed`, so a new touch seed leaves the composition where it was. **The action now behaves the way its own description said it did.**
- **`inku-cli --composition-seed` now actually draws at the placement you asked for.** It used to record the value in the output metadata and in the identity hash while **never drawing with it**. The flag's description in the `inku-cli Reference` was corrected as well.
- **Existing works look exactly as they did** (a stored SVG is returned unchanged). Redrawing the same description also gives the same picture as before unless you set a composition seed.
- The render engine goes 22 to 23. Section 6 of `Server Configuration` now states how the placement seed is resolved: it follows the performance seed when omitted, and `0` is a seed rather than "not given".

## 2026-08-07 — v2.11.4 unreleased baseline (Web Build 859)

The thirteen places that name a version now read v2.11.4 (Build 859). No explanatory text changed.

- The only thing this version moved is **how a fill is drawn** (render engine 21 to 22). **Nothing about the controls changed** — no item was added to or removed from the Web UI, the CLI, or the server settings. Filled shapes look different: the strokes now sit on an underlay that holds the field, and a thin tool leaves rubbings rather than scan lines. **Existing works are unaffected** (their saved SVG is returned as it was); redrawing the same description produces the new appearance.

## 2026-08-06 — v2.11.3 unreleased baseline (Web Build 858)

The thirteen places that name a version now read v2.11.3 (Build 858).

- Section 12 of `Creating Images` (Follow the Lineage) now names the **sketch grain**. Redrawing at a grain different from the parent's used to **fail to save at all** -- the server did not know the derivation kind, so no work, no history entry and no lineage edge was written. From this version the save succeeds and the relation is recorded. **The same kind covers switching the sketch layer on or off, not only changing the grain.**

## 2026-08-06 — v2.11.2 unreleased baseline (Web Build 857)

The thirteen places that name a version now read v2.11.2 (Build 857). No prose changed.

- The only thing this version moved is the internal structure of the Android app (the place that decides a run's colour catalogue is now a single one). Nothing visible to creators or administrators changed in the Web UI, the CLI, or server configuration.

## 2026-08-06 — v2.11.1 unreleased baseline (Web Build 856)

The thirteen places that name a version now read v2.11.1 (Build 856). No prose changed.

- The nine numbers on the `Limits` tab now use the same **stepper with `-` and `+`** as the DB backup tab. **How they are changed is unaffected** (the administration UI or `inku-cli config update`), so section 5.1 of `Server Configuration` still holds.

## 2026-08-05 — Unreleased v2.11.0 Baseline (Web Build 854)

Caught up across 51 versions from v1.85 (Build 564). Both languages were brought onto the same chapter structure.

- Updated the eleven places that name a version to v2.11.0 (Build 854). `manual/README.md` alone had been older still, at v1.82 (Build 563).
- Rewrote Creating Images against the current Web UI. Added **Sketch from life (Stage 0.5)**, **Variation**, **Wild**, `From the description` for the color catalog, **UI mode**, the revision mark, `Replay`, contact sheets, animation export, search by the last four hash characters, and the ten settings tabs.
- Grew the chapter structure from fifteen sections to twenty. **Language comparison was dropped: it is not in the current UI** (`language_variation` survives as a derivation kind on stored works).
- Aligned the vocabulary with the current UI: instructions (normalized DDL), the `Paint` button, the `Work` and `Lineage` tabs on the right, and provenance as `Details` / `Prompts` / `JSON`.
- Corrected the canvases from six to **nine** (Square, Golden, A4, B4, Pillar, Oban, Wide, Byobu, Vertical).
- Added the **six commands that were missing** from the inku-cli Reference: `plugin`, `reference`, `colophon`, `user`, `group`, and `config`.
- Grouped the `paint` and `batch` flags into tables by purpose. **Twenty-six flags were undocumented**, among them the three sketch flags, the two variation flags, `--wild`, `--catalog-mode`, and `--interpretation-seed`. Stated that **an omitted flag paints under the server default**, and that **the server default is not always the Web UI default**.
- Added the **nineteen environment variables that were missing** from Server Configuration. Nothing documented had been retired. Added §2.5 for layers and plugins, moving providers to §2.6.
- Added §5.1 for the limits: the nine values, their defaults, and the rounding rule. Stated that **the environment variables only seed the first value and the DB settings are canonical thereafter**.
- Corrected the render hash from `rh2:` to **`rh3:`**, with the canonical payload and why its key names must not be renamed.
- Added Stage 0.5, plugin expansion, and coerce to the pipeline table. Stated that the sketch reaches three consumers, and that an absent `sketch_state` is not `off`.
- Corrected the Application Installation prerequisite from **Python 3.10 or newer to 3.12 or newer** (`requires-python` is `>=3.12`). Brought the acceptance checks onto the current UI.
- Corrected the description of `--kind reading` in the AI reference: it is **Stage 1, not Stage 1.5**, and Stage 1.5 is not an LLM. Added the `derivation_kind` mapping.
- Added §0.8, "Beware the silent sender", to the same document. **Variation takes effect only when both flags are given, so having passed a flag is not evidence it took effect.**
- Repaired a sentence in which Japanese and English had been spliced together, in the `refine perform` description.
- Added painting concurrency, the per-stage hard timeouts, sign-in methods, the plugin directory, the learned-word file, and Redis to the environment variable template.

## 2026-07-22 — Stated the Bootstrap Administrator Premise

- Documented in Server Configuration 2.2 and Application Installation 7 that inku has no self-service registration, that starting an empty DB without a bootstrap administrator leaves no way to sign in, and that setting the password and restarting recovers it.
- Documented that a blank `INKU_BOOTSTRAP_ADMIN_PASSWORD` counts as unset, so blanking the line and deleting it are equivalent after initial creation.
- Noted in Application Installation 16 Container Deployment that Compose refuses to start without a value.
- Added the same note to the bootstrap administrator section of the environment variable template.

## 2026-07-15 — Unreleased v1.85 Baseline (Web Build 564)

- Added inku-cli api for permission-aware access to every public API and documented every CLI command.
- Added Compose deployment for a non-root API, production Node Web service, and persistent data volume while retaining the existing development setup.
- Documented request-body limits, login rate limiting, CORS, renderer concurrency, and Idempotency-Key.
- Clarified trash confirmation, lineage tombstones, retry deduplication, and user scope.
- Reflected English Title Case consistency and the iPad-width layout baseline.

## 2026-07-15 — Unreleased v1.82 Baseline (Web Build 563)

Full revision.

- Aligned Creating Images with the current Web UI, including automatic instruction-language detection, color/model/canvas controls, and normalized-DDL editing.
- Added Refine Adjust, Model comparison, Language comparison, and deterministic word-based touch variation.
- Added Provenance Details, Prompts, and JSON, including per-stage languages, seeds, hashes, and derivation metadata.
- Added work lineage, intermediate works, promotion to regular history, Nearby works, and Timeline/By lineage History Manager modes.
- Rewrote Application Installation around lockfiles, pre-migration backup, reference systemd deployment, acceptance checks, and rollback.
- Rewrote Server Configuration around configuration boundaries, current environment variables, DB migration, four identities, authentication scope, language resolution, Renderer replay, backup, monitoring, and security.
- Aligned the environment, systemd, and logrotate templates with the current reference deployment and permission policy.
- Kept Japanese and English manuals on the same chapter structure and feature boundaries.

## Revision Policy

- Treat `SPEC.ja.md` as the canonical product specification.
- Update the Japanese manual first, then carry the same intent into English.
- Record the relevant Web Build whenever UI behavior changes.
- Never record real hostnames, IP addresses, user names, secrets, or local service details in the manuals.

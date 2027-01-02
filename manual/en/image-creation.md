# Creating Images

The Web instructions in this guide use inku v2.15.628 (Build 1720) as their baseline. A description becomes visible instructions, passes through any needed completion and Rust compilation, and is performed from Score.

Each route has the model pass these stages in order to make the instructions ([ ] marks a stage that a chip or setting decides):

| Route | Stages, in order |
|---|---|
| `In words` (default) | [sketch from life (reading), on by default] → [composition reading, laws] → writing → [review] → [colors] → compile → drawing |
| `With a plan` | [sketch from life] → fill the plan → composition reading → laws → colors → (when holes remain) completion → compile → drawing |
| Paint from an Image (§15) | [picture color catalog] → writing from a picture → picture review → compile → drawing |

The review in `In words` is attempted with every drawing model. The picture review is skipped when the written instructions cannot be drawn. When the color catalog is set to `From the description`, every route first chooses the color catalog. Plugin writing-down and the Rust compile (including the intermediate filter) use no model; the compile makes JSON Score from the instructions, and that is drawn as SVG. In earlier documents and the records of older works, `Stage 0.5` is the sketch from life, `Stage 1` is the stage that writes the instructions (fill the plan, writing), `Stage 2` is completion and `Stage 1.5` is the intermediate filter.

The description is the work's score; the SVG is one performance. The same description may produce a different work when its models, sketch, composition seed, or render seed change.

You can also paint from an image file instead of a description (v2.15.241). On the `Image` tab a Vision model reads the image, writes the instructions directly, and those instructions are painted. The sketch, fill the plan, composition reading, laws stage and color stage are not used. See §15 for the steps.

In the laws stage after the composition, the model chooses the laws for the work (their number is not fixed) from 19 laws of painting, design and music (the golden section, equal repetition, principal and subordinate, patterns, jo-ha-kyū and others). Only the layers a law changes are rewritten in the instructions, in numbers (`at horizontal 0.381966, vertical 0.381966`, `from horizontal 0.118, vertical 0.5 to horizontal 0.882, vertical 0.5` and the like). The laws' names do not appear in the instructions. When no law can be laid, the work is settled as the composition left it. After the laws stage comes a color stage, which chooses the work's colors by laws of color (contrast of hue, harmony of analogous colors, masses of light and dark and others, 18 in all), a default since 2026-10-20. It keeps the colors of the layers the description names and a ground color the description names; where the description names none, the color stage may choose the ground's color too. Estimating how the drawing looks, it chooses again a color that would not show from the ground or with which the law would not hold. When no colors can be laid, the work is settled as the laws stage left it. A refinement drawn from a saved work (Change the description, Change the model and the like) follows the settings the work was drawn with, so a work saved before the color stage became a default does not take it.

Completion fills holes remaining in the visible instructions; the shared Rust compiler produces JSON Score. Relations come only from the author's instructions or explicit definitions. The old Stage 1.5 (intermediate filter) and coerce are not layers that invent relations, and the old `Auto-repair` switch is retired. Layer and fallback names retained in older works' provenance describe their historical execution.

The vocabulary used in the UI is as follows.

| Term | Meaning |
|---|---|
| description | The poetic input the author writes. The topmost layer of a work |
| Source note | The image's source or a note, written on the Image tab. Saved with the work and not used for painting |
| Sketch from life | The stage that keeps the description and adds prose about place and light. In `In words` it makes the reading of the description |
| interpretation | Reading the description and, when enabled, its sketch supplement into instructions. Fill the plan does it in `With a plan`; writing and review do it in `In words` |
| instructions (normalized DDL) | Drawing instructions in DDL written by AI from the description. They reflect the AI's individuality |
| score (JSON Score) | An intermediate representation produced when the Typed Compiler processes the instructions. Deterministic |
| performance (SVG) | Picture data drawn from the score. The drawing changes when the drawing engine changes |

## 1. Sign In and Choose the Display Language

1. Open the inku Web UI.
2. Enter your user name and password.
3. Press `Sign in`.

The left app rail provides settings, profile, theme, UI display language, the tooltip toggle, and sign-out controls. The tooltip toggle also covers the windows, such as the settings, the Library and the refinements. The rail can be expanded or collapsed. Its logo remains visible in Simple UI and opens About inku-lang.

The rail's `Help` opens, in a new tab and in the display language, the guide from installation to the first work, refining and the share card (the same pages as the [Help](https://oikawas.github.io/inku-lang/help/)). `Help` in the About inku-lang window opens the same page.

The UI language and the description language are separate. Ordinary painting detects the description language from the entered text, including English text in the Japanese UI and Japanese text in the English UI. Only text with no usable language signal falls back to the UI language. Ordinary Web input always uses automatic detection and has no language selector; explicit API language settings are separate.

`UI mode`, under `Display` in Settings, chooses how much of the screen is shown.

| UI mode | Contents |
|---|---|
| Simple UI | Shows the essential items and the history |
| Custom UI | Adds the items you choose to the essential ones |
| Full UI | Shows every available item |

The UI mode can also be switched from the icon on the left of the rail. **The number of dark bars is the mode that is on**: one for simple, two for custom, three for full. The menu is listed in the same order (simple, custom, full).

The user menu, settings, one description and Paint action, and the canvas are always visible. Open history and the library when needed. Custom UI can add seven groups: picture and batch input tabs; model, color, sketch, and canvas settings; view and edit instructions; timing, tokens, and provenance; refinement, comparison, export, and work actions; history and work navigation; theme, language, and work information.

This manual assumes Full UI. Under Simple UI some of the operations described here are not on screen.

`Examples` and `New` remain available on the Describe tab in Simple UI. `New` clears the displayed work and description and restores the drawing defaults. The composition and laws record remains visible; `Change the composition and laws` and `Change the layout` are hidden.

Before drawing, a notice appears if the chosen model is unavailable or its connection lacks an API key. Choose another model, or an administrator can open connection settings and enter the key. The Draw button remains available.

### Changing your own password

1. Press the person icon in the left app rail and choose `Profile`. When the rail is expanded, your user name appears beside the icon.
2. Fill in both `Current password` and `New password`. **One without the other changes nothing** (leave both empty when you only mean to correct the email address).
3. Press `Save`.

The new password must be at least eight characters. **It does not change unless the current password is right.**

**⚠ If you have forgotten it and cannot sign in, this screen is out of reach.** The way back is `inku-admin reset-password` on the server, described in 2.2 of Server Configuration. An administrator can change another person's password from `Users` in the settings, which does not ask for the current one.

## 2. Paint the First Work

1. Open the `Describe` tab.
2. Write a short sentence in the description area, or choose one from `Examples`. Choosing starts a new work, as `New` does, with the text in the box. Painting does not start.
3. Under `Conditions for the next work`, set `Model`, `Color catalog`, `Drawing`, `Steps` (`Sketch from life` and `Composition, laws, colors`), and `Canvas` if needed. They start from `Drawing defaults` in `Settings` (§18); `New` clears the input and returns to them.
4. Press `Paint`.
5. Confirm that the performance appears in the `Work` tab and is saved to history.

While you wait, progress lists the finished stages and current work in order as a log. It shows input and output tokens for each stage and a total on the last line; retries count toward their stage. Requests that did not report token counts are distinguished too. While receiving a Sign in with ChatGPT response, it also shows the amount received. The current work may be reading the composition, choosing laws or colors, or final rendering. The stages used depend on the drawing method and conditions.

The first work is the source work.

Examples:

```text
The moon rises beyond the mountain
```

```text
A blue chalk line undulates loosely
```

```text
Place three small red circles in the upper right of a white margin
```

Below the input field, at the right, the description's length is shown, and the name of a verse form only when the description is close to one. Japanese is counted in sounds: close to haiku or senryū (5-7-5), katauta (5-7-7), dodoitsu (7-7-7-5), tanka (5-7-5-7-7), sedōka (5-7-7-5-7-7), bussokuseki-ka (5-7-5-7-7-7) or chōka (5-7 at least three times, closed by 7), it reads as in `Sounds 17/17 (haiku or senryū)`; the sounds cannot tell haiku from senryū, so both are named. Set out in phrases (line breaks, spaces, 、), a description is judged by them: each phrase and the total within two sounds of the form's (extra or missing sounds). Written as one run, the total decides, within two sounds, and 38 names both sedōka and bussokuseki-ka. Near no form, only the count is shown, as in `Sounds 52`. The Server counts the sounds by looking up each kanji's reading in a dictionary, so a classical or poetic reading, or a word it does not know, can be counted differently from the way it is read aloud; a character it cannot read adds `about`. For the moment before the count comes back, characters are shown. English is counted in lines, as in `Lines 3/3 (haiku)`: one line is no form; 2 lines a couplet; 3 lines a haiku at 17 syllables or fewer and a tercet above; 4 a quatrain; 5 a cinquain when the lines are near 2-4-6-8-2 syllables; 14, 19 and 39 lines (one either way) a sonnet, villanelle and sestina. The Server counts syllables with a pronouncing dictionary (CMUdict). All are guides, not limits. The work-editing menu's `Change the description` shows the same meter. An administrator can switch the Japanese and the English judgement off separately in Settings > `Other (server)` (shown only when `Display mode` is `Detailed`); a language switched off shows only its character or line count.

## 3. Write a Description

For stable results, write observable physical instructions one sentence at a time.

```text
color + size + shape + count + place + motion
```

Example:

```text
Fill the background with white.
Draw three thin blue lines from lower left to upper right.
Place three small red circles in the upper right.
```

| Kind | Examples |
|---|---|
| Shape | circle, ellipse, triangle, square, line, arc, free line, point, cloudform, polygon, semicircle, crescent |
| Color | white, black, blue, red, green, gray, yellow, orange, purple |
| Motion | place, line-up, fill, scatter, draw, tile |
| Order | alternating, in order |
| Touch | silverpoint, pencil, pen, chalk, oil pastel, gouache, watercolor, oil paint, painting knife, etching, digital, technical pen |
| Continuity | solid, dashed, dotted |
| Surfaces | empty, flat, sweep, brushmarks (on a closed shape or painted outline), grain, stipple, hatch, crosshatch, mezzotint |
| Handling | dense, moderate, faint, bleeding |
| Texture | fine-grained, coarse-grained, packed, sparse, underpainted (on the texture of a closed shape or painted outline) |
| Thickness | very thin, thin, thick, very thick |
| Processes | scraped, reserved, restated |
| Grounds | paper, washi, ink wash ground, charcoal ground, canvas, drawing paper, mezzotint, aspect ratio |
| Sway | narrowly, broadly, loosely, tightly, swaying, undulating |

The table lists Saijiki words (13 categories). Places (top, center, bottom right and the like) and sizes (small, large and the like) can be written in a description as free sentences, but they are not Saijiki words. When drawing, a place becomes a numeric range and a quoted position phrase (words with numbers attached, such as `at "top" (horizontal 0 to 1, vertical 0 to 1/3)`), and a size becomes numbers such as a radius, a diameter, or a width and height.

No layer adds what the description does not ask for. What is written is performed as far as it can be.

**Naming a sheet with `Ground:` changes how the mark runs** (v2.13.31). Each of the seven supports carries its own absorbency and tooth, so the same description with the same settings leaves a different mark on washi than on canvas. How much it shows depends on the tool: a pen picks up almost nothing from the sheet. **`Surface: grain` and the handling word `bleeding` now stay where they are when they land on a line or an arc** (also v2.13.31; Saijiki v2 moved bleeding from the surfaces to the sways). These two say how the mark runs rather than how an inside is, so they make that one instruction work the sheet harder (up to three times). **`Surface: sweep` stays there too** (v2.13.35; Saijiki v2's word for the retired pale ink wash, which becomes `faint sweep`). A sweep is not about the sheet but about the stroke (a broad sweep of the brush), so instead of working the sheet it **draws that one mark as a broader band** (three times the width, at 0.8 of the tool's opacity); for a paler band, add the handling word `faint`. **Before v2.13.35, a wash named on a line or an arc was drawn nowhere at all.** Words that lay a face are left out on lines, arcs, and free lines.

**A `free line` is a line whose path between its start and its end the drawing decides** (v2.15.147). Write it as you write a line, as in `Draw one black pen free line`; place, draw, scatter, and line up work as they do for a line. Its direction is shown with two points, as for a line. The path is built from three to seven parts (straight runs, arcs, and free bends), and the tool decides how: tools that draw with a fine point (silverpoint, pencil, pen, etching, digital, technical pen) use only straight runs and arcs, while tools that draw with a tip or a face (chalk, oil pastel, gouache, watercolor, oil paint, painting knife) use free bends too. The bends turn away from the edges of the paper and from the shapes drawn before it (lines and free lines aside). With no size written, it is 0.55 of the short edge long (about twice a line). One sentence that draws several gives each its own path. **When drawing from a description** (v2.15.149), the fill-the-plan stage of `With a plan` is told to choose a free line only when the description names one, or when what it describes is a line without a set shape, such as a track left behind or a path something took. If no direction is written, the composition reading writes two numeric points joining the ends of the chosen range from how the layer moves (rising, falling, flowing).

An explicit count is retained in the meaning of the instructions. The current drawing budget does not silently substitute a representative count. If a single primitive exceeds the budget, the permitted prefix is drawn and diagnostics report the requested and performed counts. Older count rewriting and representation belong to saved-format compatibility. See [Server configuration](server-configuration.md) for details.

A written size is treated the same way. Where the clause states the value itself, such as `diameter 0.12`, that value is used. It takes effect when the clause stating the size settles on one group; if several clauses share the same shape so that it is not settled, the size is left alone. A description that states no size is drawn at the default size, as before.

Leading serial numbers and bracketed annotations belong to the writer, not to the drawing. If nothing but numbers and annotations remains, painting reports that there is nothing left to draw.

## 4. Sketch from Life

`Sketch from life` keeps the original description and adds prose about place and light for interpretation. Choose it with the chip `Sketch from life` under `Steps` in the next-work conditions of the Description and Batch tabs; lit means the sketch runs.

| Choice | Contents |
|---|---|
| Off (unlit) | Skip the sketch and send the description to interpretation |
| On (lit) | Add a supplement about place and light to the description (lit by default as shipped; changeable under `Drawing defaults` in `Settings`; not used in the Image tab) |

`Fine` and `Coarse` on older works record the sketch method used at the time. They are no longer current choices.

After painting, the result appears under `Sketch from life` on the left, for reading; it has no editor. Drawing again with the same description and the sketch on sends the sketch on screen to interpretation as a supplement. Changing the description generates a new sketch; switching the sketch off omits the supplement.

If the layer does not answer, the description goes to interpretation unchanged and the work records that. A work painted with the layer off carries the same kind of record.

`Sketch from life` folds from the triangle in its heading. This state is saved on the account and starts open. The instructions box stays visible. Folding numeric ranges within its editor is separate from collapsing the whole box.

### The Drawing and the Steps It Passes (With a Plan, In Words)

When drawing with a plan, the underdrawing gives the words and numbers for places in the description. Composition chooses the remaining places and writes joints as points or pairs of endpoints.

`Conditions for the next work` in the Describe and Batch tabs has three lines: `Drawing`, `Steps` and `Flow`.

| Line | What it holds |
|---|---|
| Drawing | `In words` (the default, which starts with the sketch lit) or `With a plan`. In words, the model writes the instructions itself and corrects them once beside the drawing. With a plan, the model fills the fields of a fixed plan and the program writes the instructions from it |
| Steps | The chips `Sketch from life` and `Composition, laws, colors`. A press lights one (passed); another press turns it off. Their names and hints are the same on both drawings. The colors come with the composition and laws and cannot be left out alone. With a plan always passes all three, so that chip stays lit with a lock |
| Flow | The steps the current choices pass, in their order, on one line, such as `Description › Sketch from life › Composition and laws › Writing › Review › Colors › Picture`. A step a chip added is colored |

With a plan passes the sketch (when lit), the plan, then the composition reading, the laws stage and the color stage. The rest of this section is about In words. With `In words`, the model reads the description from the speaker's eye, writes what that eye sees as instructions, and corrects them once beside their drawing before the work is made. When writing and correcting, the model is given what mark each texture word in the Saijiki makes, and writes one tool word (pen, watercolor, gouache, chalk and so on) in each sentence that draws a shape (from 2026-11-04; a sentence drawn with a pen also says `pen`). The composition reading, the laws stage and the color stage of With a plan are not passed through. The work stays a description's work and can be drawn again from its description or an edited reading. Editing it in the instructions box or the `Instruction editor` holds its description, as it does for any work.

| Sketch | Meaning with `In words` |
|---|---|
| Passed | The description is read before the instructions are written. Choosing `In words` lights the sketch |
| Not passed | The instructions are written from the description alone, without a reading |

Only the reading reads what the description's bracketed labels hold (such as `[Ki no Tomonori / Kokinshū]`). The choice is not kept as a setting. Opening a work from the history sets it to the way that work was drawn.

While it waits, the display names the step at work.

| Display | What happens |
|---|---|
| `Reading the description…` | With the sketch on. The speaker, the viewpoint, the core images and the images of words quoted from the description are read |
| `Writing the instructions…` | The instructions are written from the reading, or from the description when the sketch is off |
| `Revising the instructions…` | When lines would not draw as written, the model is asked once to write again, with the reasons |
| `Correcting the instructions beside the drawing…` | The model is shown the drawing of its instructions and corrects them once. If the review fails, the work uses the original instructions and records the reason in its information |
| `Saving the work…` | The committed instructions are drawn and saved |

The reading appears under `Sketch from life (reading)` in the description panel, for reading; it has no editor. Drawing the same description again writes from the reading on screen without asking for a new one. `In words` in Generation Info shows the reading, the items dropped because neither the description nor a label holds them, each round (writing and review, with the people drawn), and the instructions before the review. When only instructions that draw nothing could be written, the run stops with the reason.

With `In words`, the `Composition, laws, colors` chip can be lit or left off (off by default). Lit, after the reading, a composition (its thesis, form, things and laws) is decided first from the description (and its reading), and the instructions are written toward it. The tool measures the written instructions against the laws thing by thing, moves a thing that is a little off into place, and has one far off written again; it builds the things that are patterns, rows and scatters. While it waits it shows "Deciding the composition and laws…". When no composition and laws can be decided, the instructions are written without them. After the review and before the commit, the colors (the colors and the ground) are chosen while the drawing's shapes and places stay ("Choosing the colors…"). When the colors cannot be applied, the instructions before them are committed. `Composition and laws` in Generation Info shows what was decided, the last measure, the pairs that did not fit, the cards, the colors, and the thing each sentence draws. Opening a work sets the chip to whether the work was drawn with the composition and laws passed.

A work drawn with the composition and laws can be read without opening Generation Info (2026-11-13).

- On the Work tab, a `Thesis` line sits under the condition strip: the thesis, and on its right the names of the form and the main law. A long thesis is cut with an ellipsis; resting the pointer on it shows all of it. A work without a thesis has no line.

### Title

A work can have a title. It need not have one (2026-11-28).

1. On the Work tab, press `Add a title` over the thesis line. On a work that has a title, press the title.
2. Write the title in the line and press Enter or `Save`. It is one line of up to 100 characters, not counting the spaces around it. Escape or `Cancel` leaves it as it was. If another work is shown while you type, your text stays as `Title of the previous work`, and is saved to the work you opened it for.
3. To remove a title, save the line empty.

The title also shows over the description on library cards and lineage groups. A work made by refining takes its parent's title. You cannot edit the title of someone else's work.

A new work drawn from a description can be titled automatically. In Settings, under `Drawing defaults`, tick `Title new works automatically` (it is off by default). The title is then written from the description before the work is drawn. This calls the drawing model once, and it is counted in the tokens sent. When no title can be written, the work is drawn without one. Refining, drawing from the instructions and drawing from an image never add a title automatically.

The title and thesis lines can be put away together by the button at the right end of the Work tab's condition strip, past the creation time (2026-12-08). It has the history strip's open / close icon; resting the pointer on it shows `Collapse the title and thesis` (`Show the title and thesis` while they are away). Putting them away gives the canvas their room. When a narrow screen moves the conditions to a row of their own, the button stays at the right end of the tabs' row. This browser remembers the choice: they stay away after a reload and when another work is opened.
The left panel keeps its input tabs fixed and scrolls description or picture input and conditions separately from the displayed work's record. Batch has no lower record. The drawing action and progress stay between them in every tab. The lower panel has one scroll, with the instruction heading and actions staying at its top and bottom. When there is a parent, a line below the button says the drawing will be its child and points to New to start a new work.

- The left panel of the Description tab is headed "Sketch from life, composition and instructions of the displayed work". Between `Sketch from life (reading)` and the instructions is the section `Composition and laws`. Folded, it still shows the thesis (up to two lines) and the names of the form and the main law. Pressing its heading opens it: the form, the main law, the other laws, the colors and the reason, and the list of things (number, role, what it is, where a law put it, the quoted words). A thing whose quoted words are not in the description carries the mark `From the reading`. `Change the composition form` inside it opens the same refinement. Whether it is open or folded is kept for your next login.
- While `Composition and laws` is open on a saved work, the things are joined to the drawing, the instructions and the caption. Hovering a thing's row frames that thing on the drawing, gives the lines of its chunk in the instructions a background, and lights the words in the caption that called it. Hovering the drawing or a line of the instructions points at the same thing. Pressing a thing's row sends the instructions to its chunk. A thing with no position (one made of plugin words alone, for example) lights only its lines and caption words. A work fitted into its paper shows no frame on the drawing.
- A child drawn without reading the description again (one whose touches, ground, catalog, color arrangement or placement changed, a redraw of the same instructions, a fit, and so on) keeps no composition record of its own. Such a child shows the composition and laws of the nearest ancestor that keeps one, marked `Parent's composition`. Opening the section says which kind of child it is and when the parent was made, as in "This work is a "Touches" child. Below are the composition and laws of its parent work (date)." The thesis line carries the same mark. In a child whose placement changed, a moved thing shows the place it is at now, not its parent's, as in "Center (moved by changing the placement)". A thing moved by hand (8.7) shows "Moved by hand" in place of a place.
- A work whose composition and laws could not be decided shows `No composition` and the reason; a work with no composition record (drawn from a picture, drawn without the composition, drawn before 2026-10-26, and so on) shows `No record`.
- Laws are shown by name everywhere (for example `Golden section`). The code (`B1`) stays only inside the `Details` of Generation Info, in parentheses after the name.

## 5. Consult the Saijiki

The `Saijiki` is inku's vocabulary dictionary. Open `New instructions` or `Instruction editor` to find the shared instruction editor, with a broad Saijiki list beneath it. Close the vocabulary to make more room for the text.

1. `New instructions` starts with an empty text; `Instruction editor` starts with the displayed work's text.
2. Review the categories and words. Hover over or click a word to read its effect and example in the separate preview.
3. Pick a word to insert it into the selected text or at the cursor.

The nine words under `Surface` each carry a small drawing of how the face is, and a note on what it does to the performance. Every drawing shares the same outline; only what is inside it changes.

The Saijiki is not autocompletion. Consult it when needed; it does not narrow a description to the existing vocabulary on its own. Picking a word does not start painting.

Plugin words appear in the same row and wear the same face as built-in ones. The separate preview panel carries the primary name, other names, kind, package note, example, and picture. A PNG included in the ZIP package supplies the picture; otherwise it is drawn from the example. The bundled leaves' pictures come from the shared core package.

## 6. Read and Edit the Instructions

To write instructions yourself, see the [DDL Syntax and Vocabulary Reference](./ddl-reference.md). It covers grammar principles, available words, numeric and relation syntax, and 50 complex examples.

After painting, the instructions section on the left shows how the model read the input and wrote it as instructions.

- description: the words a human wrote
- Sketch from life: prose supplementing the description with place and light; in `In words`, the reading of the description (older works retain their original sketch)
- instructions (normalized DDL): drawing instructions arranged into the core vocabulary
- writing-down: writing plugin words out into the core vocabulary. It uses no model and runs inside the compile
- JSON Score: the machine-readable score the Rust compile makes from the instructions
- Work: the SVG the renderer performs

The headings of the instructions section on the left and of the instructions editor name the language the instructions are read in: `Instructions (Japanese DDL)` or `Instructions (English DDL)`. The editor judges it again from the text being written. Numeric ranges and the like are written differently in Japanese and English, and the instructions are read with that language's grammar. A single hiragana, katakana, or kanji character makes them Japanese DDL, so one Japanese name in English instructions has them read as Japanese.

The old `Auto-repair` switch is retired. When instruction validation or completion needs your decision, follow the displayed reason and the editing or approval controls.

The instructions box on the Describe tab also lets you edit the whole text directly. The box and Instruction editor share highlighting, completions, range folding and editing, IME composition, and copying. Line numbers appear only in the Instruction editor. When the box is visible and editable, clicking a Saijiki drawer word inserts it at the box's caret and also shows its preview. Before you place the caret, words append at the end. While the box is read-only, in batch mode, or while the editor dialog is open, the drawer only previews. Editing the box alone never draws; press `Paint from instructions` to redraw once.

`Discard edits` in the box and `Instruction editor` asks for confirmation. Press `Discard` to return to the saved instructions the target work was drawn from. Opening the editor from the box still returns to that work's instructions, rather than the box's draft. The box returns its draft; the editor returns only its own text and leaves the box's draft unchanged. Returning never draws. The button is disabled when the text matches, while read-only or while drawing, and is absent from `New instructions`. Cancel leaves the text unchanged. After discarding, ⌘Z (Ctrl+Z) in that editor restores the text from before the discard.

If you changed the description, the instructions box or an image's source note and then open another work, press `New`, or choose a text from `Examples`, you are asked whether to discard your changes. Batch descriptions and a chosen picture that has not been drawn count too. You are also asked before starting a drawing that replaces the writing, such as one from `New instructions`, the demo, or a batch started or resumed, and before picking from `Batch description history`. `Keep writing` leaves the work and your text as they were. Closing the `Change the description` window asks in the same way. Closing the instruction editor also offers `Save a draft and close`. If you move the displayed work to the trash, unsaved writing stays in its box. Drawing it makes a new work, not a child of the old one. Signing out asks too. Signing out stops the drawings running under that login, and their works are not saved. A drawing already in its last step finishes and is saved. Drawings running under your logins in other browsers or on other devices go on, except those that use `Sign in with ChatGPT`. If signing out does not reach the server, the sign-in screen says so. This browser is then still signed in, so press `Sign out again`. If you reload the page or close the tab with unsaved writing, your browser asks you to confirm.

There are two entrances to the instruction dialog. Both use the same dialog and editor. The text shows line numbers, syntax color, line and character counts. The dialog does not offer the painting model or `Lift the stroke limit`. The painting model comes from the next work's conditions on the left (the current input tab), so choose it there before opening the dialog. Editing the instructions of a work draws with `Lift the stroke limit` as recorded on that work (off when nothing is recorded); `New instructions` uses the value in `Drawing defaults`. While painting, the text, Saijiki, condition changes and close control are unavailable. A failed or stopped painting keeps the text.

| Action | Contents |
|---|---|
| New instructions | Open it from the Describe side. Write instructions directly, without a description, and paint them as an independent work |
| Instruction editor | Open it beside the displayed work's instructions heading or from the work editing menu. Edit the text and repaint it as that work's child |

`Paint from instructions` compiles the displayed instructions unchanged and draws them again (passing completion when holes remain). The stage that writes the instructions (fill the plan, writing) does not run, so the interpretation does not change.

On Web and Android, when instruction completion stops, `Gaps that could not be completed` shows the author's original text and a plain reason for each gap. The approval screen also shows these when a proposal leaves some gaps uncompleted. Gaps that passed are not listed. A context that is too long gets an explanation; an unknown reason reads `Refused by the check (code).` While the model is asked again with the reasons its proposal was refused, the running line reads, for example, `Asking again with the reasons the proposal was refused (2/4)`. A communication retry continues to read `Retrying`.

On Web, macOS and Android, the approval of a completion proposal (below the original instructions and the proposal side by side, above the approve and reject buttons) can show `Words not kept as written` (from 2026-11-04). These are the words the original instructions could not read that the proposal does not keep in the same characters: the proposal dropped them or rewrote them (a correct paraphrase is also listed). Compare them with the proposal before approving. Approving and rejecting work as before, and this list never refuses an approval. When there are no such words, nothing is shown.

For a place gap, the completion keeps the author's words exactly inside quotes and writes a numeric point, range or pair of points in parentheses after them (for example `at "the bottom right" (horizontal 2/3 to 1, vertical 2/3 to 1)`). Words inside the quotes are not checked against the numbers. When the check refuses a proposal, the same gap is asked once more, with the reasons.

### See and edit a place's range

When a range's name and numbers match the range table, for example `at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)`, the display folds the numbers and gives `bottom right` a dotted underline. Hover over or press the name to show its rectangle on the work. Press it to open the muted numbers for editing. The rectangle follows valid numbers, and a match to another table entry changes the name too. Setting both axes to `0 to 1/3`, for example, changes the name to `top left`.

Numbers outside the table or a name that disagrees with its numbers stay unfolded. Editing to numbers outside the table replaces a table name with `the chosen place` and shows the numbers. Words you wrote yourself are kept. In both the box and the editor, the name follows when you leave the range; ranges whose numbers you did not edit keep their words. If you edit the words after editing the numbers, those words are kept. Editing the numbers again makes the name follow again. Numbers outside 0–1, an end that is not greater than its start, or unreadable numbers show an invalid state; the rectangle stays at its last valid place.

Changing the numbers edits the instructions. Typing does not draw; press `Paint from instructions` to redraw once. Saving, copying, and the text editor use the complete source with its numbers. Only the display folds them. An older drawing engine without a range table keeps the complete display.

If a saved work has a record for a range, changing only its words shows **Words edited** even without quotation marks. When you draw, the drawing model updates the bounds without asking for approval. If other passages need completion, you approve those first. This takes two requests in all. Ranges whose numbers you changed and ranges without a record, such as those imported as instructions alone, keep their numbers.

### Joint phrases

When the description says how things meet (resting on, inside, overlapping, crossing, connected), the composition joins that layer to its partner. The composition writes the joint in numbers, though: points or pairs of endpoints are written to fit the partner's position, and the instructions carry no phrase such as `resting on the previous shape`.

The numbers set where a joined layer goes; the layer is placed against its partner. A joint that cannot hold is not written. A layer whose place the description states, for example, is drawn at that place, not joined to another.

The only relation phrase you can write in the instructions yourself is mirroring (`mirrored with the previous shape`; Japanese `前の形と鏡写し`). Resting on, inside, overlapping, crossing, connected, touching, along, not touching, cutting and between are words of Saijiki v4 and earlier; new instructions cannot write them (they are diagnosed as unreadable phrases). To fix a positional relation yourself, write the place as a numeric range and the ends of a line as two points (3.8 and 3.9 of the [DDL grammar and Saijiki reference](ddl-reference.md)). How to see and move the points, ranges and pairs of endpoints you placed is written below in “Check placement phrases”. Relations a saved work already holds are drawn as before.

### A plugin name that does not exist shows up while you type

Call a word in braces, such as `{green leaves}`. While editing, the shared core checks the work's catalog and marks usable words and reasons such as disabled, misspelled, or ambiguous names. Hover shows the reason or the word's example. Type `{` or `｛` to complete from Japanese and English names; the selection inserts the primary name and closing brace in the instructions' language. The Saijiki and preview show names, kind, note, example, and picture.

### A work whose DDL was edited holds its description

A work whose instructions (DDL) were edited follows its DDL, not its description. Drawing it again from the description would lose the edits, so **its description is held**. A work whose things were moved in the picture (8.7) is held in the same way, because the moves would be lost.

- The Describe tab heading shows `Held (instructions edited)` and the description cannot be changed. In place of `Paint`, `Paint again from this description` appears: it uses the description as it stands and paints a child of the displayed work, without carrying over the instruction edits or the places of moved things. This work stays as it is, and the description can be changed in the new work. A work without a description says so and points to `New`.
- In the work's edit menu, `Change the description`, `Change the composition and laws`, `Redraw with or without sketch from life` and `Change the model` are shown but not offered, with the reason.
- A child made by layout or color (or by touch, before it was removed) carries the DDL and is held as well. A child made by reading the description again is not.
- A work painted from an image (§15) also follows its DDL, not a description, and is held in the same way.
- The history strip shows a lock mark, and a lineage card shows `Held`.
- In a work whose things were moved, and in a child made from it by changing the color and the like, the Describe tab heading reads `Held (things moved)` and the reason says that things were moved. When both were done, or when it cannot be told which reason applies, it reads only `Held` and the reason names both. A work painted from a picture, and one painted from instructions without a description, say that there is no description.

### Check placement phrases

A dotted underline marks position words. Click the words to expand their numbers. When you draw, the model places only phrases marked **Words edited** or **not placed yet**. Before you draw, “Uses an LLM” and the phrase count appear below the editor. In **New instructions**, quoted words also appear without vocabulary highlighting, numbers are folded, and the count appears when there are phrases to place.

Turn on **Show placements** to see crosses for points, frames for ranges and lines for two endpoints. Drag a mark to change the numbers. If a numeric rotation describes a single object with a definite center, a short line extends from that center. Drag the handle at its tip to change only the angle; the angle becomes the nearest whole number of degrees, while a fractional angle you typed is left as it is. For **moved from the words**, a dashed mark shows the recorded position and a solid mark shows the current one. Draw from the instructions to update the picture.

- Click **moved from the words** and choose **Bind again** to accept its current words and numbers. Drawing and saving keeps the pair in the child work.
- For an untagged phrase, click its words or mark and open Refine. This menu also offers actions for all phrases. Check the model and progress or stop a run here. **Reposition** asks the model to read the selected phrase or all phrases again and creates a child work. **reference moved** never triggers this automatically.
- **fitted by a law** marks a position set by a law. When **off the law** appears, **Refit to the law** restores the target without sending a request to the model. This action is hidden when the saved composition cannot identify the object.

## 7. Choose Model, Color Catalog, Drawing and Steps, and Canvas

`Conditions for the next work` on the Describe tab apply to the next painting. The input tabs are `Describe`, `Image`, and `Batch`. Batch shows the same kind of choices as its own `Drawing conditions for the next batch`. See §15 for the Image tab's conditions. Describe, Image, the description batch and the picture folder each keep their own conditions. Where they start, and what `New` returns to, is set under `Settings` → `Drawing defaults` (§18). What you choose here is the input tab's current choice and is not saved as a setting.

| Control | Contents |
|---|---|
| Model | The drawing model used for every stage that writes the instructions and for completion |
| Color catalog | The catalog that maps abstract color names such as `red`, `blue`, and `gray` onto actual colors |
| Drawing | `In words` or `With a plan`, described in §4 |
| Steps | Whether `Sketch from life` and `Composition, laws, colors` run, described in §4 |
| Canvas | The aspect ratio |

The drawing model is used for every stage that writes the instructions and for completion. Models measured separately for writing the instructions and for completion are ordered by the lower of the two ratings. The model for Vision, which reads images, is chosen separately. The Image tab (§15) paints with this Vision model.

In the color catalog window, pressing the selected catalog again or `Done` confirms it. `Cancel`, the × and a press outside cancel and restore the choice from before the window opened. In the model window, pressing the selected model again also confirms it.

The color catalog list includes `From the description`. Choose it and the server reads each description and picks a catalog for every painting. When it cannot read the description, the painting uses `inku Default`. On the Image tab the same choice reads `Choose from image automatically`, and the model reads the image to choose the catalog. A work painted with `inku Default` because the automatic choice failed shows its color catalog in `Conditions of the displayed work` as `inku Default (auto failed, default)`, and the color catalog row of its generation info reads `inku Default — automatic selection from the description failed, so the default was used` (`inku Default — automatic selection from the image failed, so the default was used` for a work drawn from a picture). A work whose automatic choice picked `inku Default` does not show it.

A work records the colors it was drawn in on its own row. **Redrawing an older work therefore draws it in those colors, not in today's definition of its catalog.** It still draws if the catalog has since been renamed, and it still draws if the catalog has been retired. The catalog name in the status area carries a note in those cases: `Retired` when the catalog is gone, and `No record of its colors` for an older work that has no recorded colors — that one is drawn from the current definition.

`Lift the stroke limit` left off is the predictable standard; lit, the strokes break, curl, and overlap freely. In the next work's conditions a read-only mark appears at the end of Flow when it is on (named `Wild` until 2026-10-27). Set its default per input tab under `Settings` → `Drawing defaults`; it starts off. Redrawing from the lineage starts from the value recorded on the original work (off for an older work without the record), and you can choose again in the dialog. Instruction edits and `Change the placement` use the value recorded on the work they start from (off when nothing is recorded); they do not offer a choice. The choice applies to the whole work, is recorded on it, and is used when replaying the saved work as it stands. The Image tab and the picture folder do not use it.

There are eleven canvases.

| ID | Ratio | Origin |
|---|---|---|
| Square | 1:1 | The default format, a symbol of complete order |
| Golden | 1.618:1 | The traditional Western proportion of beauty |
| A4 | 1:1.414 | The root rectangle familiar through print standards |
| B4 | 1:1.414 | A root rectangle with a physical print sensibility |
| Pillar | 1:5 | The Japanese pillar-picture format, with tall negative space |
| Oban | 2:3 | The standard ukiyo-e oban woodblock proportion |
| Wide | 2.35:1 | Cinemascope panorama for scenes and landscapes |
| Byobu | 2.2:1 | The Japanese folding screen, based on one half of a six-panel pair |
| Vertical | 9:16 | The contemporary full-screen mobile format |
| SD Monitor | 4:3 | Traditional 4:3 monitor format |
| HD Monitor | 16:9 | Widescreen 16:9 monitor format |

Coordinates stay normalized to 0.0–1.0 whatever the canvas. **A mark's size is measured against the canvas's short edge, so the same description draws the same shape on any ratio** (an ellipse written wide stays wide on the pillar canvas). **The shape an arrangement makes follows the same measure** -- a ring laid out radially is drawn as round on every ratio, and a region stated as a square is treated as a square. **So does the shape of one clump when marks are scattered in clusters, and the swing of a path (wave, diagonal, top to bottom).** Placement, a region's centre, and a cluster's centre still spread with the ratio, and **so does how far along the paper a path travels**. The canvas ratio is a system plugin, so if an administrator disables it only the square remains.

**The canvas you choose also reaches the stage that writes the instructions (fill the plan, writing)** (from v2.13.14). The composition is told which paper it is for, so the same description is laid out differently on a pillar than on a folding screen. **Only size and placement move with the paper** -- a number the description states is drawn as stated, and a size the description states is not changed to suit the paper.

**From DDL 26 an instruction set begins with the declaration of the paper's ratio it was drawn for** (`Aspect ratio 16:9.` and the like; Japanese `画面比16:9。`). Only a new instruction set gets one: one drawn from a description and one newly written in DDL. Editing an instruction set or redrawing a saved work adds none. The declaration records the ratio the composition was laid out in and does not bind the paper. See [DDL reference 3.27](ddl-reference.md#327-aspect-ratio-declare-the-ratio-the-ddl-was-laid-out-in) for how it is written.

**Drawn on a paper of another ratio than its declaration, the app asks before drawing**: from `Paint from instructions` in the instructions box, from the `Instruction editor`, and from `New instructions`. `Fit it in` places the composition, keeping its ratio, in a frame in the middle of the paper, and the ground and background fill the margins; marks reaching out of the frame are drawn to the paper's edges. `Draw to this paper` spreads it to the paper's ratio as before. Cancelling draws nothing. An older work without a declaration is taken to have the ratio of the paper it was drawn on, and a work with no such record is not asked about. A work fitted without an edit is drawn from its saved Score in the frame and kept in the lineage as a `Fit` child.

The conditions of the displayed work and the conditions for the next work are separate. `Conditions of the displayed work` (above the canvas, on the row of the Work and Lineage tabs) records how the work on screen was painted, in the top-to-bottom order of the next work's conditions on the left: canvas, model, color catalog, drawing, sketch, `Composition, laws and colors` (one item) and stroke limit, then size and creation time. For an `In words` work that recorded how its positions were written, `Placed in words` or `Placed in numbers` follows the composition. Each value reads by itself, such as `No sketch from life`, `With composition` or `Stroke limit` (`No stroke limit` means it was lifted). The lineage generation stands under the heading. A condition the work did not record (a work from before that record) reads `N/A`. A work whose automatic color catalog choice failed shows its catalog as `inku Default (auto failed, default)`. A work drawn from a picture shows no drawing, sketch or composition row. While a drawing runs, the strip keeps showing the previous work whose picture stays on the canvas, and switches to the new work when it is done. Right after, until the new work's lineage generation is read, the lineage reads `…`.

`Conditions for the next work` controls what comes next. Opening a work copies its recorded drawing, sketch, composition, color catalog, canvas and model into the conditions of the tab it opens in (Describe or Image). Where the work has no record, the sketch and composition become off, and the drawing, color catalog, canvas and model become that tab's default. `Lift the stroke limit`, the process words and the position notation are never taken from the work's record; they are always that tab's default (`Lift the stroke limit` and the process words are off when the default has no value). The stroke limit recorded on the work is shown on the condition strip. Opening a work while a description batch runs leaves the batch's conditions alone.

### 7.1 Listen to the Onpu

On the Web, choose “Onpu (looping WAV)” under “More” in a saved work's export menu to save one turn. The 48 kHz, 24-bit stereo file carries a loop marker. Changing works cancels the export.

`Listen` at the lower right of the work plays a sound (the Onpu) made from a saved work. The picture does not change.


- The Onpu is a sound that loops about every 3 minutes, made from the saved work's Score, drawn forms and DDL. It enters the next loop without a seam and keeps going until you stop it. It is not saved with the work; it is made each time you listen. With the same engine version, the same work gives the same sound. When the engine's version goes up, the sound of the same work may change.
- Press `Listen` to play it. Use the same button to pause and then resume from that position. Only a saved work can be listened to. An unsaved work says `Save the work first to listen to it.`, a work being painted says `Not while painting.`, and a work in the trash says `A work in the trash cannot be listened to.`
- The sound stops when you open another work, show an unsaved candidate, leave the work tab, sign out, or when the system interrupts the audio.
- Messages and what to do:
  - `The Server is busy making Onpu. Wait a moment, then press again.`: wait a moment and press `Listen` again.
  - `The Onpu version changed. Reload the page.`: reload the page.
  - `This work cannot make an Onpu.`: that work cannot be listened to (for example its DDL or Score is too large).
  - `Could not load the Onpu. Press again.`: press `Listen` again.
  - `The Onpu was interrupted. Press Listen again.`: press `Listen` again.
  - `This browser cannot play sound.`: open it in a browser that can play sound.
- In developer mode, use the “10 seconds before the seam” icon to jump near the end of the loop, or the “Advance 10 seconds” icon to move forward from the current position. The current and total loop time stay visible while paused.

### 7.2 View a work in the exhibition

For a saved work, the exhibition button (an easel) at the lower right shows the picture across the whole screen with music. It plays sound. `Exit` or Esc returns to the previous screen. The saved work does not change.

The Mac and iPad app opens it with the same button at the lower right. The app has no `Save as video` and no `Exhibition` page in Settings. It keeps the values you choose in `Viewing settings`.

The bar at the bottom of the screen has these controls.

| Control | What it does |
|---|---|
| `Pause` / `Resume` | Stops the music and the moving scene, and goes on from where they stopped |
| `Original` | Shows the saved picture over the upper right. Press again to hide it |
| `Title and description` | Shows the title and description over the picture. Press again to hide them. A work with neither has no such button |

`Show as` in `Viewing settings` chooses how the work appears.

| Show as | How it appears |
|---|---|
| `Automatic` | Selects the one that suits the work (the default) |
| `Solids` | The shapes become spheres, prisms and tubes that move |
| `Picture space` | Sky, sea and land spread out at the back and things stand in them. Rings and faint paint stay as painted. It suits landscapes |

- You can change it while the music plays. The music and the present scene go on while `Switching…` shows. If it says `Could not switch`, the work stays as it was.
- This browser remembers the choice for each work. Returning to `Automatic` clears it.
- When you choose a `Backdrop` in `Picture space`, only the bands of sky, sea and land in the picture stand in front of it.
- `Save video` exports the work as `Show as` has it at that moment. It cannot be pressed during a change.

`Viewing settings` also has these items. The same items are under `Exhibit` in `Settings`, and this browser remembers what you choose.

| Item | Choices | When it takes effect |
|---|---|---|
| `Backdrop` | `Automatic` (the default), `Rippling water`, `Passing mist`, `Starlit night`, `Crimson silk`, `Dappled green`, `Solid color` | At once |
| `Viewing style` | `Quiet` (the default), `Beat`, `Festival` | Changes while the music plays |
| `Music` | `Standard` (the default), `Chamber`, `Compose from the painting` | The next time you open the exhibition |
| `Show title and description at the start` | On (the default), off | The next time you open the exhibition |

## 8. Refine

A refinement changes exactly one element at a time, chosen from the work-editing menu (`Refine` on the Work tab, or `…` on each work in the Lineage tab). The menu runs lightest first in three groups: `Color and texture`, `Form and instructions`, and `Redraw from the description`. The items that always call the LLM carry an `LLM` mark (they take time and tokens). For a work whose instructions have placement phrases, `Refine` on the Work tab also shows a `Placement phrases (all)` group at the top (“Check placement phrases” in section 6).

| Element | What changes | Cost |
|---|---|---|
| Change the placement | In a work drawn in words whose instructions have a group of things, chooses one of the nine places of the thing. Other works choose the ranges written in numbers again | Fast (choosing ranges calls no LLM; existing completion only runs when the instructions still have gaps) |

In `Change the placement`, for a work that does not open the places for a thing, you may choose `Make one option` or `Make four options`. The options are painted with the painting model in the next work's conditions on the left (the current input tab), and with `Lift the stroke limit` as recorded on the work (off when nothing is recorded).

The windows of `Change the description`, `Redraw with or without sketch from life` and `Change the composition and laws`, which carry the `LLM` mark, show a `Model` row (from 2026-11-15). It starts at the painting model in the next work's conditions on the left (the model the draw button uses). A model chosen again with `Edit` is used only for that window's drawing; the model in the next work's conditions and the model settings do not change. Opening the window again returns it to the next work's model. In `Change the composition and laws`, `Have the AI propose other theses` also asks this model for the theses (before, the model that drew the parent was used). `Change the model` still chooses the models to compare.

The `Change the description` and `Redraw with or without sketch from life` windows also show a `Lift the stroke limit` switch. It starts at the value recorded on the shown work (off when nothing is recorded).

In `Change the composition and laws` (renamed from `Change the composition form` on 2026-11-13), first choose `What to change` with the `Form` and `Main law` buttons. `Form` offers seven forms. `Main law` offers 18 law tiles grouped by family (proportion, balance, rhythm, gradation, card); the chosen law's one-line summary appears below them. The form stays the current work's, and the current main law's tile is marked `Now`. Either way, `Stays` and `Decided again` appear below the list; only the list scrolls, and `Make one option` and `Make four options` stay in view. Draw one or four options. The options share the parent's reading if it has one; otherwise a new reading is made. Drawing switches to `In words` with composition enabled, and the chosen option is saved as a child. This is unavailable when the description is held. Save or discard unsaved options before making new ones.

The third choice of `What to change` is `Thesis` (2026-11-14). `Write the thesis yourself` takes one sentence (up to 400 characters) saying how the picture of this description is built on the canvas; draw it with `Make one option`. `Have the AI propose other theses` has the AI propose four theses, different from the current one and from each other; `Make four options` draws each. While they draw, each seat's label shows the head of its thesis. Either way, the form and the laws are decided again to fit the thesis, and the things the description names are drawn (the description wins even if the thesis says to leave a thing out). In the lineage, `Derived by` reads `Composition and laws (Thesis: … → …)` with the heads of both theses, and the generation info's thesis adds `(written by the author)` or `(proposed by the AI)`.

Below the target on the left, the current work's form, main law and thesis appear as `Now`. Each of the seven forms has a small figure. On the option cards of `Change the composition and laws` and `Change the model`, chips for the option's form and main law appear beside its number, with its thesis (up to two lines) below. A chip that differs from the target's changes color, and hovering it names the target's value. Hovering a card shows the full thesis, the reason and the instructions. An option that fell back without a composition shows a `No composition` chip.

In every refinement, pressing an option sets the target and the option side by side at the same size. Under the option are its catalog or model name and, in the refinements that read the description again, the chips, thesis and reason. While they are side by side, `Pick this option` selects it; a picked option reads `Picked` and a saved one `Saved`. The arrow buttons or the left and right arrow keys move to the next option. Press it again, or `Back to all options`, to return to the grid.

In Lineage, the `Derived by` row of a work's `Details` names both forms for a child whose form was changed, as in `Composition and laws (Form: Bands → Grid)`, and both laws for a child whose main law was changed, as in `Composition and laws (Main law: Golden section → Progression)`. In the generation info, a form or main law the author chose is followed by `(chosen by the author)`.

Check the options you want to keep, then press `Make one option` or `Make four options` to save the unsaved options checked at that moment before drawing the requested number of new options. Unchecked options are not saved. If saving fails, no new round starts; the options and unsaved selections remain. Options already saved are not saved again.

`Another performance` (changing the touch with words) and `Another reading` were removed on 2026-10-14: the touch's words were never read for their meaning and only made the drawing's seed. `Edit drawing parameters` in the work-editing menu, which drew them, and the `Touch` and `Reading` elements of autonomous refinement were removed with them. Works made by a touch or a reading before then keep their `Touch` or `Reading` edge in the lineage, and redraw from their saved instructions and seed.

`Juxtapose` and `Autonomous refinement process` were removed on 2026-11-13. Children made by AI refinement before then keep their `Laws`, `Chunk move` and similar edges in the lineage, and `Details` on their lineage card still shows the AI move that made them (which move of the run, the move, what it did, the reason and the difference from the parent). Children of a laws move or a chunk move were drawn from instructions, so their description stays held.

The color catalog is changed from the work-editing menu instead (8.3).

In the work-editing menu, `Change the composition and laws` lets you choose a form (one of seven) or a main law (one of 18) and draw one or four options. It uses the same reading, or makes a new one if the parent has none. Drawing switches to `In words` with composition enabled, and the chosen option is saved as a child work. It is unavailable when the description is locked.

On a work drawn in words whose instructions have chunks of things, `Change the placement` opens the places for a thing (from 2026-11-13). Choose a thing in `Thing to move` and press one of the nine places in `Place` (the four golden section crossings, the four lines of thirds, the center): one option is added, drawn with only that thing moved there. Each press adds one, and nothing is sent. The thing's shape and size stay; only the numbers of its sentences (its place) change. An option for a place where the thing stops at the canvas edge is named with `(stops at the canvas edge)`. A place it cannot take gives its reason when pointed at, and its current place is marked and cannot be pressed. The chosen option is saved as a child work drawn from its instructions, so its description is held. The `Derived by` row of its lineage `Details` reads like `磯の岩肌: Golden section, lower right crossing → Center`. The section `Composition and laws` on the left also has an `Change the placement` button.

“Change the placement” matches quoted phrases to the placement record and moves only layers placed by composition. It keeps explicit places, layers placed by laws, manual edits and both sides of each joint. If the record is missing or no layer can move, it explains why and stops before drawing. For older works, including works with only unnamed numeric ranges, the original instructions are drawn again with a different composition seed if no range can be changed.

For an older work without chunks of things, choose `By principle` or `By chance` under `Change the placement`. The default, `By principle`, solves another composition from what the instructions alone tell; `By chance` chooses among the ranges each layer's kind permits. Options use the saved instructions, so a work without a description can make them too. Numeric ranges are chosen again whoever wrote them. Corners, place words, characters outside the moving ranges, and the original work stay as they are. A sentence with a joint phrase (6) keeps its range and its phrase, and the layer is drawn joined to its partner.

For these older works, each option shows its layer number and move, such as `1: bottom right → top left`. When the ranges cannot be chosen again, it gives a reason, such as no composition ranges in this work or too many combinations to find another composition, and rebuilds the saved instructions as they are. In a work the laws stage drew, the layers the laws placed (and the base layer of a subordination and the partner layer of a balance) stay, and only the other layers are chosen again; the laws' sentences do not change. When the laws placed every layer, it reads `Every layer was placed by the laws or at a place the description states, so no layer can move.` A laws sentence you rewrite is no longer treated as the laws'. A work the laws stage drew before 2026-10-20 is not chosen again; it reads `These instructions include a sentence that cannot change composition.` A sentence whose colors alternate, repeat or shift in order, or whose marks fade, keeps those words and has only its range chosen again (from 2026-10-20). A work without numeric ranges, explicit tilts or corners may give the same picture. Saving an option records the composition seed and chosen mode on its Layout lineage edge.

### 8.1 Variation (retired)

Variation was retired on 2026-10-04. Once the focus reinterpretation was removed it had nothing left to move, and the word was confusing next to refinement. Works made by an earlier variation keep a "Variation (retired)" edge in their lineage, and their provenance shows the variation seed and amplitude of that time.

### 8.2 Save Options

Options are unsaved. Select the ones to adopt and choose `Save the chosen ones and close` to save them to history; the others are discarded. To keep none, choose `Discard all and close`. While unsaved options remain, the × is not shown, and the backdrop and Escape do not close the dialog; it asks for one of the two. Reloading or closing the tab brings up the browser's confirmation. While options are still being drawn, the window does not close; it says `The options are still being drawn. Stop them before closing.`

Pressing an option enlarges it inside the dialog; `Back to all options` or a second press returns to all of them. Saving and starring are separate actions. You may record why you chose a saved option.

### 8.3 Change the Color Catalog

Choose `Change the color catalog` in the work-editing menu (`Refine` on the work tab, or `…` on each work in the lineage tab) and a dialog of its own opens. It starts at once and lays out the same work in every color catalog except the current one, in the order of the catalog list. The DDL, JSON Score, composition, and performance stay as they are, and no LLM is called. Each option is labeled with its catalog's name.

Choosing, saving, and discarding options work as in 8.2. After a stop or a failure, `Paint in the other catalogs` draws them again. Only the saved JSON Score is redrawn, so a work without a description (one written directly in DDL) makes options too.

### 8.4 Change the Color Arrangement

Choose `Change the color arrangement` in the work-editing menu to see 8 options with colors reassigned within the current color catalog. Placement, touch, and instructions stay the same, and no LLM is called. `Next 8 options` switches the displayed page once the next distinct options are ready. Earlier options and selections are cleared. If a page fails or you stop it, pressing the button again draws the same page. Once the possibilities run out, only the remaining options appear and no next page can be drawn.

Choosing, saving, and discarding options work as in 8.2. A saved option retains its chosen colors when the work is drawn again.

### 8.5 Change the Ground

Choose `Change the ground` in the work-editing menu to see options with the work's ground (the saijiki's grounds: paper, washi, ink wash ground, charcoal ground, canvas, drawing paper, mezzotint) replaced by each ground the work is not on: 6 options for a work that names a ground, 7 for one that names none. Placement, color, and touch stay the same, and no LLM is called. A saved option's instructions name its new ground (the ground sentence is replaced, or placed first when the work had none).

Choosing, saving, and discarding options work as in 8.2.

### 8.6 Change the Touches

Choose `Change the touches` in the work-editing menu to open a dialog that replaces only the touches of the work's sentences (the saijiki's touches: eleven drawing tools such as silverpoint, pencil, pen, chalk, gouache, watercolor and oil paint) with other tools. Opening it draws nothing. Choose a way with the radio and press `Make four options` to see four options:

- `Same tool for every sentence` (the default): each option gives every sentence one tool, and is named after it.
- `A different tool for each sentence`: each sentence draws a tool other than its own, and the option lists which sentence took which tool.

Pressing `Make four options` again first saves the options checked at that moment, then draws four new ones. Unchecked options are not saved. If saving fails, no new round starts; the options and unsaved selections remain. Placement, color, and ground stay the same, and no LLM is called. A saved option's instructions name the new touches; a sentence that named none (drawn with the pen) has the new word written before the shape's name.

Choosing, saving, and discarding options work as in 8.2.

### 8.7 Move Things in the Picture

In your own saved work you can move the things in the picture with the mouse or a finger. The original does not change, and no LLM is used.

1. On the Work tab, press `Move a thing` (the button with a hand) at the lower left of the picture. You can also start with `Move a thing` in the work-editing menu (`Refine` on the Work tab, or `…` on each work in the Lineage tab). A band appears under the picture. While you move things, the caption and the buttons that cannot be used meanwhile, such as the star and export, are hidden to keep the picture clear. They return when you keep the result or cancel.
2. Drag a thing in the picture and let go where you want it. Resting the pointer on a thing you can take lights it up. A thing stops at the edge of the paper.
3. Go on to move other things as well.
4. Press `Keep this` to save everything you moved as one new work in the same series. Press `Cancel` to return to the saved picture.

When something overlaps the thing, such as its shadow, choose `With overlaps` or `Only this` in the band. It starts with `With overlaps`. The choice applies to the thing you moved last.

`Choose from a list` shows the things and nine places (the four golden section crossings, the four lines of thirds, the center) at the right of the picture, or under it on a narrow screen. Choose a thing and press a place to move it there. This needs no touch on the picture, so it works with the keyboard alone.

While the picture is zoomed in, dragging outside the things moves the picture as before. Hold Space to move the picture from on top of a thing. Esc undoes only the move in progress while you are dragging; otherwise it does the same as `Cancel`.

Nothing is saved until you keep it. If you press `Cancel` or go to another work with things moved, a dialog asks first. If the work you kept is already in the trash, the band says so; press `Keep this` again to keep a new one.

One work takes up to 32 moves. Moving the same thing again and again counts as one.

Things cannot be moved in these works:

- A work not saved yet, a work in the trash, and someone else's work. Nothing can be moved while a drawing is in progress either.
- A work fitted onto a different canvas, one drawn in an older form, and one without the conditions it was drawn with. The band says why when you start.

In other works too, backgrounds, things that spread over the whole paper, and things whose instructions give no position in numbers cannot be moved.

A work you keep can be refined further.

| Refinement | In a work you kept |
|---|---|
| `Move a thing`, `Change the color catalog`, `Change the color arrangement`, `Change the ground`, `Change the touches` | Available |
| `Change the placement`, `Instruction editor` | Available. The work is drawn again from its instructions after the moves, so the fine shape of a thing may change |
| `Change the description`, `Change the composition and laws`, `Redraw with or without sketch from life`, `Change the model` | Not available: drawing again from the description would lose the moves (6) |

The `Derived by` row in the lineage `Details` and in the provenance names the thing and its direction, as in `Placement (camellia: to the right)`. With more than one thing it reads `Placement (camellia and 2 more)`, and for a thing without a name `Placement (to the right)`. Works whose things were moved on an iPhone or Android read the same when they are imported together with the original work.

## 9. Change the Model

Choose `Change the model` from the work-editing menu (`Refine` on the Work tab, or `…` on each work in the Lineage tab) and a dialog of its own opens. Pick the models from those laid out across the top and press `Paint with the chosen models`: each chosen model redraws the work from its description, and the options are laid out side by side. A `Lift the stroke limit` switch also stands at the top; it starts at the value recorded on the target work (off when nothing is recorded). Each chosen model runs every stage that writes the instructions and completion; no stage is held to a fixed model. The color catalog and the canvas are the target work's. So is the way it is drawn (`In words` or `With a plan`, and whether the sketch from life and `Composition, laws and colors` are passed), not the input panel's current values. A saved option becomes the child as the run that drew it, so the child keeps its composition record. Generations are counted per option drawn, including options that are not saved.

At most four models can be chosen. A model used by the target work cannot be chosen; when an old work used different models for its two stages, neither can be chosen. Old works' records remain unchanged.

While the options are drawn, the mascots show each model's progress, as in “Change the color catalog”. A model that returns an error is marked `Failed` in the picker and the count is reported; the other models' options stay. Pressing again with other models chosen adds their options after the others. A model that has drawn once is not drawn again.

Choosing, saving, and discarding options work as in 8.2: choose the ones to keep with `+` at their top right, then save them to history with `Save the chosen ones and close`. The dialog does not close while options are unsaved.

## 10. Read the Provenance

Open the provenance drawer at the bottom of the work tab to see the record of the selected work. Its tabs are `Details`, `Prompts`, and `JSON`. The lineage tab has the same provenance button in the same place (bottom right, from 2026-11-15); it shows the record of the work chosen there. The drawer stays open when you switch tabs.

`Details` has the following sections; sections such as Sketch and Origin depend on the work's records. The follow-selection setting in `Display` is enabled by default: with the drawer open, selecting another work in the history strip or on a lineage card switches its information to that work. For a work painted from an image (§15), `Details` begins with an `Image · Source note` section showing the source note written when it was painted.

| Section | Main contents |
|---|---|
| Comment on the work | A comment on the work. You can write and save it here |
| Sketch | The sketch record and the paper grain (**the record of the work on screen**, not the setting for the next painting) |
| In words | The reading, the review, the rounds, the instructions before the review and the like (only for works drawn `In words`; §4) |
| Composition and laws | The composition and laws decided, the last measure, the colors and the like (only for works with that record; §4) |
| Writing the instructions | instructions model, instructions language, requested language, interpretation fallback and Score fallback records |
| Performance | completion model, completion language, focus, Variation (retired) and its seed (old works only), composition seed, render seed, seed text, Lift the stroke limit, the color words this work was drawn in, the color catalog, the canvas and its ratio, and **three rows for how heavy the drawing is** (`SVG size` / `SVG objects` / `SVG points`) |
| Identity | work ID (UUID), render hash, description hash, DDL version, DDL engine version, the work's Score version, Render engine version, Build |
| Origin | generation, derivation, batch run ID and line number |
| Run | creation date, elapsed time, tokens (in / out, and for each stage), `Output limit` (shown only for works with a cut stage: the number of sends whose answer was cut at the model's output limit, and the number sent again with less thinking), and UI language |

The `Offered plugins` row records the words offered to AI in this work's run, their reasons, and words omitted by the limit. A run drawn directly from instructions has no such row.

For a color catalog chosen from the description, Performance shows the selection method, the light and color reading, and the counts of axes and colors dropped as absent from the description. The history and drawing APIs return this optional record as `catalog_reading`.

Every row carries an explanation. The render seed is "the seed that fixes the sway of the performance; the same seed and the same score give the same picture"; the description hash is "the fingerprint of the description; it binds works that came from the same words".

The Score version in the information dialog is the newest version this app can read and write. The Score version in provenance is the one recorded in the displayed work, and may differ. An older work without a recorded version says so.

**The weight of a drawing is printed as three quantities.** `SVG size` is the amount of data, `SVG objects` is how many shapes the SVG holds (containers and notes — svg, defs, title, desc, metadata — are not shapes), and `SVG points` is how many points those shapes are drawn from. **None of the three stands in for the others**: at the same size, few objects with many points is a drawing of fine lines, and many objects with few points is a drawing of many forms.

`Prompts` shows the system prompts and input in the order a work calls them. A new work whose color catalog was chosen from its description shows the color reading and catalog choice first. A work drawn from a picture shows its catalog choice, writing and review. Inputs show the text sent, not the picture. The system prompts differ with the plugins, sketch and retries. Stages that called no model and works drawn before recording began say so. `JSON` shows the JSON Score. It shows up to 2,000 lines at once and folds the rest behind `Show all` (from 2026-11-28). Change the number in `Settings` → `Display` → `Provenance JSON lines shown`; it is saved in this browser. The copy button always copies the whole JSON.

Under each stage's system prompt appears its `Prompt digest`, a fingerprint of what was sent to that stage (its instructions, input, answer shape, saijiki and so on); equal values mean it was sent under the same conditions. After a redraw it can differ from the moment the work was saved, because it is the record of that draft's last run. The three prompt digests that works from before 2026-09-14 carried under Identity in `Details` are no longer recorded for new works, so they are no longer shown; the values remain on the saved works.

New automatic choices from a description show the color reading before the catalog choice, with the text sent to each. Earlier works show only the stages they recorded.

The stage that writes the instructions stops as a failure if its finite retries cannot succeed. Uncompleted holes in the instructions wait for the author's edits; neither case saves a stock replacement as a successful work. Limited fallbacks, such as using the original description after a sketch failure, are separate.

`Interpretation fallback` and `Score fallback` retained on old works describe their historical execution. `No record` does not mean no fallback occurred.

**Choosing a marked work to refine asks you once before it runs.** That work's link to the words is broken, so you are asked whether to continue from it. The same work is not asked about twice.

## 11. Follow the Lineage

The `Lineage` tab shows which explicit action a work was derived from. Performance, composition, reading, model, language, instruction edits, description edits, repaints, canvas changes, fits, and changes of sketch-from-life grain are recorded as parent-child relations. Works made by an earlier variation keep a "Variation (retired)" edge.

The tab's title reads `Lineage 5-3`: the deepest generation in the lineage you can see, then the generation of the displayed work (the origin is 1). Its tooltip explains the two numbers.

- Parentage is never inferred from visual similarity, an identical description, or timing alone.
- Intermediate refinement works also appear in ordinary history.
- On a lineage card you can star the work and mark it to refine. Write a comment in the card's `Details`. To move works to the trash, check their cards and press the trash button in the header.
- Double-click a lineage card to show that work large in the Work tab.
- You may also select a work from the lineage and repaint it from its description or instructions.
- A work painted from an image starts a lineage. A child drawn from its edited instructions, or from `Instructions before review` (§15), is an instruction-edit child and, like color and composition children, keeps the source note.
- `Vertical` / `Horizontal` in the header's `View` group lays the lineage out either way, and `Map` shows the whole tree at once (zoom 40–140% with − / ＋; `Close map` returns).
- A card with children carries `▸ N children`, which opens or closes the branch (not shown inside the map). `Details` on a card opens a dialog where you read the description, the models, seeds and versions, how it was derived and the AI move, and write the comment.
- Check cards (`Check for bulk actions`) to use `Export` and the bulk move-to-trash button under `Selected: N works`. `Export` under `Displayed work` and `Export` under `Origin to displayed: N works` are separate targets from the checked set (§14).
- `Start a new origin` does not rewrite the saved lineage. It releases the link to the displayed work and returns to the Work tab, so the next work you paint starts a new origin instead of becoming a child of the current one.

## 12. Read the Colophon

`Colophon` recites the branch leading to the displayed work as a first-person reader. It reads the generations in order from the origin to the displayed work, recording what changed in each generation and what stayed invariant across all of them.

- It is neither evaluation nor selection. It must not be connected to painting, refinement, or branch choice.
- You choose the reader model. A reading is appended, never edited. It can be deleted, and deletion cannot be undone.
- If the reading strays from the observational vocabulary, a warning is shown.

## 13. Manage History

The history strip at the bottom is for moving quickly back and forth in time. The button at its right end (`Collapse history` / `Show history`) puts the strip away; this browser remembers it, so it stays away after a reload (2026-12-08). Opening history leads to the separate `Library`, which keeps the making screen's input and unsaved refinement state. `Return to making` also keeps the library's query, filters, display, page, selection, scroll position and reading preview.

If the saved work selected in Work or Refine matches the Library search and filters, it starts the page at the upper left in thumbnails or the top in a list, followed by older works. `By lineage` starts with its lineage, followed by older lineages, and expands and focuses the selected work. If the search or filters exclude it, the previous page remains. Unsaved options are not saved automatically. An open preview follows the focused work; a closed preview stays closed. Switching to or from the trash, or moving the previewed work to the trash, closes the preview.

From that starting point, use `Newer` (the button with a left-pointing arrow icon) to browse newer works or lineages. The query, filters, bulk selection and preview remain. The button becomes unavailable when you reach the latest position. Page numbers count from the newest, so a Library opened at the selected work shows which page it is. Type a number into the page field and press Enter to go to that page.

The search field right of the filter buttons in the history strip filters its thumbnails. It matches the beginning, end or whole of a UUID, part of a work title or description, or the beginning, end or whole of a render or description hash. Hashes work with or without a prefix such as `rh3:`. A full work ID (UUID) selects only that work. Matching ignores letter case and treats `%` and `_` literally. Search after typing or press Enter, then choose a thumbnail to open the work. When nothing matches, an empty `No matches` tile appears. While the answer is awaited the tile reads `Searching…`, and the strip keeps its height. The × button clears the query and restores ordinary history. If a search or filter leaves out the work on the canvas, or the canvas is empty as it is right after `New`, no thumbnail has the `Current` badge and the number shows only the total, such as `– / 291`. The left and right buttons then open the first work of the listing. Filters in effect are filled dark. `Clear filters` removes the filters and the search together. While the strip is collapsed with conditions in effect, it shows `Filtered` and `Clear filters`. The Library keeps its own separate query.

With the keyboard focus on a thumbnail in the history strip, ← opens the next newer work and → the next older one. At either end of the strip the neighbouring page is read and the move continues, with the focus following the opened work. It goes no further than the newest and the oldest work. Enter or Space opens the focused thumbnail's work.

A work painted from an image has no description, so the history strip, the Library and the reading preview show its source note in the description's place (the history strip's tooltip labels it `Source note`).

In the library, choose `Display` (`Thumbnails` or `List`) separately from `Group by` (`Timeline`, `By lineage` or `By description`). A single click on an image opens its reading preview without changing the next-work conditions. Double-clicking opens and focuses that work in Work for `Timeline` or in Lineage for `By lineage`. The preview offers `Refine`, `Export`, `Open work` and `Open lineage`.

In the Web `Timeline`, use the arrow keys to move between works and change the preview in thumbnails or list view. At a page edge, navigation continues to the adjacent page. The arrow keys do nothing in the trash view, in the `By lineage` arrangement, with a modifier key held, or while loading.

Combine `Thumbnails` with `By lineage` to show lineages with at least two works matching the current search and filters, arranged horizontally from the origin in generation order. A lineage with only one matching work is omitted, except for the work selected when opening the Library if it matches the conditions. The lineage `List` view has no such two-work minimum. When there is no lineage to show, a message says so and offers `Show the timeline`; `By description` does the same. Scroll vertically between lineage groups and horizontally through a long row of related works. The thumbnail of the work shown on the canvas carries the same `Current` badge as the history strip (at the picture's lower right in `Timeline`, and in place of the generation number at the upper right in `By lineage`).

Each lineage initially shows 200 works. `Show more` adds 200 at a time.

`By description` puts the works of the same description in one group. A leading number (`#1 `, `1. `, `01 ` and the like) and a bracketed note (`[Kinkai Wakashū…]` and the like) make no difference; `(AI)` does. `Order` chooses how the works stand inside a group. With `Composition` (the default) they stand in columns by form, oldest first, and the works without a composition record stand in the last column, `No composition record`. A child that shows its parent's composition stands in its parent's column, marked like `Touches child`. With `Model` they stand in columns by drawing model (most works first), and with `Timeline` newest first, without columns. Each card shows its main law's name. Works drawn from a picture are left out. In `Thumbnails`, only descriptions drawn two or more times are listed, plus the selected work's. No shares or ranks are shown.

**What is printed under each thumbnail is chosen under `Display` in `Settings`** (`Facts under the history thumbnails`). Choose **up to three** of generation, model, engine version and file size; **choose none and the strip shows only the pictures**. A fourth choice is refused rather than allowed to evict an existing one, and the limit is shown. **File size is the size the server reports for the stored work.**

- Search work titles, descriptions, DDL, instructions and completion models, color catalogs, whole hashes, hash beginnings or last four characters, and the beginning, end or whole of work IDs (UUIDs). Find the UUID under `Identity` in Provenance. Searches are case-insensitive
- The `#` buttons copy the work's UUID (so do the `#` at the bottom right of the canvas and the one in the preview). The `ID` row of the preview shows the UUID's first eight characters. To name a work to an AI or to inku-cli, pass this UUID rather than a hash: a hash can coincide with another work of the same drawing, and it is rewritten when the hash scheme changes
- The `Starred`, `To refine`, and `Shared` filters. Used together, only works matching every one of them remain
- `Clear filters` removes the filters, the language and the search together. When nothing matches, it also appears under the notice. The history strip's conditions stay
- On a narrow screen, button words give way to icons. Point at one to see its name
- The `Model` filter (the `All models` menu, in both the Library and the history strip). It shows only the works that used the chosen model for their instructions or for their drawing. Each choice shows how many works you can see used it, without the trash, most first. The last, `No model record`, shows the works that recorded a model for neither. Combined with the other filters only works matching every one remain. Closing the Library keeps the choice; reloading the page returns to `All models`
- Switching between ordinary history and trash
- Thumbnail view and list view. Thumbnails in time order are moved to the trash by selecting them first. Cards grouped by lineage or description, and the list, also have a trash button for each work. For a thumbnail card, open share settings from the preview. The list compares image, description, created time, model, color catalog, SVG size, ID (the `#` button copies the UUID), and actions (To refine mark, share settings, move to trash). Elapsed seconds appear in the reading preview
- Move to trash, restore, and permanent delete, singly or by multiple selection. `Move to trash` and `Permanently delete` ask first; restoring does not. A permanently deleted work cannot be brought back
- `Select all` toggles selection of works on the current page; the adjacent `Clear selection` clears selections across all pages
- Expanding and selecting a whole lineage at once
- Syncing to the displayed work and jumping to the oldest or latest page
- **The words for moving agree everywhere.** On the canvas, the strip and Library alike, left is newer and right is older, and `prev`, `next` and `first` are not used (`Newer` / `Older` / `Latest` / `Oldest`; the `Newer` and `Older` buttons carry arrow icons that show the direction)

`By lineage` groups only on stored lineage nodes and edges. Deleted tombstones are not counted in ordinary history.

The To refine mark is a second mark, independent of the star. Use it for works you mean to return to. The flag button sets and clears it, and the flag is filled on a marked work. The filter button with the same flag shows only marked works.

In multi-user mode, the share mark is a third one. Raise it with `Share with group` at the bottom of the canvas on the Work tab. **Once it is up, the members of your own organisation group can read that work.** Use `Stop group sharing` to lower it. An administrator may aim it at another organisation group instead.

**Lowering the mark keeps the destination.** Marking the same work again returns it to the same recipients. **What this mark widens is reading only, never writing** — a work shared to you cannot be starred or moved to trash by you. Lineage nodes follow the mark, but **the colophon does not**.

Both the history strip and `Library` carry a `Shared` filter, so the marked works can be listed on their own.

The sharing dialog has two parts. `Group sharing` is the mark above and lets the destination group view only. `Individual sharing` lets you pick a `User` or a `Group` as the recipient (members of your own organisation group are chosen by name; if the list cannot be fetched, type `their ID`), choose `Can view` (read only) or `Can edit` (star, trash and delete as well), and press `Share`. Guests are listed and removed with `Remove`. In the Library list view, the `Share settings` button on the row of one of your own works (not one shared with you by another member) opens it too. The “reading only” above is about the group-sharing mark.

In single-user mode, group-sharing buttons, the sharing dialog, sharing filters such as `Shared`, and sharing-status marks are hidden. Group and permission administration remain available.

`Replay` compares the saved SVG with a performance of the stored Score and conditions on the current engine. An engine-version difference is reported. Old works without a recorded render seed can also be compared using provisional seed 0; this does not guarantee exact recovery of their original performance.

`Save this performance as a child` keeps the source and saves the replay in ordinary history as its child, without increasing the generation count. A readable saved source and matching parent are required. Saving is unavailable if the managed work's authority and policy cannot be retained or the comparison result cannot be verified. Read the displayed reason and retry after a failure; the source is never overwritten.

## 14. Export Images

Choose `Export work pack` from the shared `Export` menu to save the displayed work, the Library selection, or a lineage path as an `.inkupack`. The works keep their saved times. Numbers in the Library selection boxes show the order in which works were selected.

Choose **Import work pack** in the Web Library header. Select the file, review the counts of works, skipped works and refinement records and the first few titles, then choose **Import**. Wait for any drawing to finish before importing. The imported works can use the refinement records included in the pack. An imported work can also be redrawn, and the redraw is saved as its child.

Open `Export` at the bottom of the Work tab, and check that the target is `Displayed work`. Press `PNG` or `SVG` to open its sizes or formats in place, then choose one. The instructions, the onpu and the work pack are under `More`. After an export, the menu starts with `Same as last time: …`, which repeats that format in one press (this browser remembers it). When exporting from the Library or Lineage, check the selected count or path from the origin shown in the menu. The `?` by the menu's SVG heading opens the same explanation as the table below.

Only a saved work is exported. A picture that is not saved (one drawn by the demo with saving off, for instance) is saved first, then exported. In the simple UI the `Export` button exports the `Share card` alone, directly.

| Format | Use | Characteristics |
|---|---|---|
| Display | Web display and PNG generation | The stored SVG. Favors visual fidelity and uses filter and clip-path |
| Editable | Editors that work on SVG directly | Regenerated from the score. Carries layer structure and stable IDs; standard SVG filters keep the mottle of solid fills |
| Compatibility | Handing over to other software | Regenerated from the score as flat vector shapes without filters or clip-paths, so that most software can open it. Some effects may be simplified |
| Live | Video software such as VIA2 | Drawn again from the score. Editable's structure with Display's textures and touch. Meant for software that draws one instruction at a time; for ordinary viewing Display is lighter |
| PNG | Raster image at a chosen resolution | Choose the height; width follows the work's aspect ratio. Default templates use heights of 1080 / 2160 / 4320px, and more can be added in settings |

`Editable`, `Compat`, and `Live` are drawn again from the Score, and **a redraw uses the performance that was saved** (both the render seed and the composition seed the saved work carries). **The only difference from the stored SVG is how far the drawing engine has moved on** -- inku keeps no past version, so a redraw after the engine advances is never byte-identical.

`DDL (with plugin definitions)` under `More` in `Export` (shown when one work is the target) saves the work's DDL, with the definitions and notes selected by its saved locks, as `inku.ddl-export.v2` JSON (`inku-ddl.json`), for carrying it to another environment (the same form as the CLI's `ddl-export`).

Choose the download folder under `Settings` → `Export` → `Save location` → `Choose folder`. This requires a supporting browser and a page opened over HTTPS or on localhost. On HTTP at a LAN IP address, the button is hidden and the page says “This browser cannot choose a folder. Exports go to the browser default.” To set up HTTPS, see [Server Configuration §11](server-configuration.md#11-reverse-proxy-and-cookies). The browser's default folder is also used when you have not chosen a folder or writing is denied. Each user chooses a folder of their own, and each browser or device needs its own choice.

### 14.1 Contact Sheets

Works from Library or Lineage are laid out on a single PNG. `Review contact sheet` and `AI contact sheet` appear in the `Export` menu when its target is two or more works (checked works, or `Origin to displayed` in Lineage).

| Kind | Contents |
|---|---|
| Review contact sheet | 7×4 works per sheet. The remainder goes to further files |
| AI contact sheet | 3×4 works per sheet, 1568px on the long edge, captions numbered only. A companion md holding the numbers, descriptions, DDL, and provenance is saved alongside |

### 14.2 Shareable Card

A work is exported as a single card. The drawing keeps its own shape and fills a card 1080 wide, with a thin margin on every side, and the headnote and the seal are set in a band under it. The settings can add the title, the date and the model. The card is as tall as the drawing's shape and the lines of the headnote (and of the title, when included) need. A work with no headnote becomes a card without one.

There are two doors.

| Door | What it cards | What one press does |
|---|---|---|
| `Share card` inside `Export`, at the bottom of the Work tab | the displayed work | exports one sheet immediately |
| `Share card` inside `Export` in the Library or Lineage | the one work shown in the menu | available when the selection or preview targets one work |

Both follow the same settings under `Settings` → `Export` → `Share card`. A work that has not been saved yet has no card, so the button on the canvas cannot be pressed.

**In the simple UI — and in any custom UI without `refinement, comparison, export, and work actions` — the work's export control becomes a card-only button.** One press exports the card with no menu in between. SVG and PNG belong to that group and are not offered, but the card stays: it is how a work goes to someone else.

| Setting | Choices |
|---|---|
| Seal | On (default) or off |
| `Include title` | On or off (default). The title goes above the headnote |
| `Include date` | On or off (default). The date goes in the bottom line |
| `Include model` | On or off (default). The model goes in the bottom line |

The server composes the card and bakes it with a bundled font, so the characters are the same whatever fonts the viewing machine happens to have. The drawing is nested as SVG rather than pasted as pixels, so the sheet stays vector until the single rasterization at the end. A long headnote makes the card taller, and anything past six lines is cut with `…`. The drawing is set no taller than three times its width; a narrower one keeps room at its sides.

The same card comes out of the CLI with `inku-cli export-card`.

### 14.3 Animation

One saved work and several selected works export differently. For the displayed work or one checked work in the Library, choose `Line animation` from `Export`. For several checked works, choose `Transition animation` to move between works from oldest to newest. In Lineage, choose either the path from the origin to the displayed work or only the checked works.

| Setting | Choices |
|---|---|
| Format | PNG animation (APNG, lossless), GIF animation (256 colors) |
| Transition pattern | Cut, crossfade, fade through white, horizontal slide |
| Display hold | Seconds each work is shown |
| Resolution (y-axis) | 150 px, 300 px, 500 px, 1K (1080 px), 4K (2160 px), 8K (4320 px), custom |

For one work, the finished picture appears first, then the animation returns to the ground and adds DDL instructions one by one. DDL appears on the left and the picture on the right, with the current line highlighted. Turn off `Show DDL` to show only the picture. `Line interval` sets the seconds per frame. A notice appears when the current engine's drawing differs from the saved picture or some instructions could not be drawn.

| Replay | Motion |
|---|---|
| Restart | Return to the ground after completion and build up again |
| Play back and forth | Reverse from the finished work to the ground, then repeat forwards |
| Play once and hold | Build up once and stop at the finished work |

For several works, choose the transition pattern and display hold for each work. Format, resolution, and destination are common to both types. When you start an export, its chosen format, motion, and other settings are saved per user in this browser for the next export. You can also change them under animation in `Settings`. A destination chosen in the dialog applies only to that export. In a supporting browser over HTTPS or on localhost, use `Choose save location` to pick a folder. When folder selection is unavailable (including HTTP at a LAN IP address), the button is disabled and the file follows the browser's download settings.

From Library the order is oldest to newest; from the lineage it runs from the origin to the selected work.

All the frames of one export together may hold up to 150 million pixels (from 2026-11-28; 600 million before). For square works, a cut animation holds up to 128 frames at 1K, 32 at 4K and 8 at 8K. Transition frames count too. A combination over the limit is not exported, and the dialog says so.

### 14.4 Copy to the Clipboard

`Copy to clipboard` on the Work tab's canvas copies the displayed work as an image. Under `Settings` → `Export` → `Clipboard`, choose `Format` (`Picture only` / `Card`) and `Picture height (px)` (256 to 4096, default 1080); this is kept in this browser. `Card` uses the settings under `Share card` in `Export` (seal, title, date and model) and can copy saved works only. A notice appears when the browser does not allow image copying over a non-https connection.

## 15. Paint from an Image

On the `Image` tab you paint from an image file instead of a description (v2.15.241). A Vision model reads the image and writes instructions directly, and those instructions are painted. As with `In words`, it writes one tool word in each sentence that draws a shape (from 2026-11-04). The sketch, fill the plan, composition reading, laws stage and color stage are not used.

1. Open the `Image` tab (to the right of `Describe` among the input tabs).
2. If you like, write the image's source or a note in `Source note`. It is saved with the work and is not used for painting. Choosing an image fills the source note with the file name and the shooting facts from the photo's Exif (time taken, camera, exposure and focal length). The location (GPS) is never included. You can edit the note before painting, and a note you have typed yourself is kept. What goes in is chosen in the `Image` box under `Drawing defaults` in `Settings`, with the `Put the file name in the source note` and `Put the Exif in the source note` checkboxes (both on by default, kept in this browser).
3. Choose an image with `Choose picture`. Once it is read, a thumbnail appears with the file name and the original size in pixels (width × height). A GIF uses its first frame, and a photograph's orientation (EXIF) is applied.
4. Under `Conditions for the next work`, choose `Model`, `Color catalog`, and `Canvas`.
5. Press `Paint`.

The first time you paint from a picture after signing in, a warning says that painting from a picture uploads the picture data to the AI and asks you not to upload sensitive data. `Understood, paint` starts painting; `Cancel` does not paint. Once you go on, it does not appear again until the next sign-in (in this browser, per account). The picture side of the Batch tab (§16.1) does the same. Administrators can turn it off for everyone with `Picture upload warning` in `Other (server)`.

| Condition | Contents |
|---|---|
| Model | The Vision model that reads the image. `Edit` opens the list of Vision models. With no Vision model available, `Paint` cannot be pressed and `Choose a Vision model that can read images.` appears |
| Color catalog | `Choose from image automatically` lets the model read the image and choose the work's color catalog. Choose another catalog to paint with it |
| Canvas | `Use image aspect ratio` (the default) chooses, from the eleven papers (§7), the one closest to the image's ratio. Another paper can be chosen as well |

Sketch from life and Lift the stroke limit do not appear on the Image tab; both are off. Since 2026-11-04, image instructions follow the UI language. An explicit Japanese or English API or CLI request takes precedence; a missing or unsupported UI language falls back to Japanese. The source note does not determine the language. Earlier image works used Japanese.

While you wait, the indicator names the step at work.

| Indicator | What happens |
|---|---|
| `Choosing colors from the image…` | Only with `Choose from image automatically`. The candidate catalogs' colors are compared with the image |
| `Writing instructions from the image…` | The model reads the image and writes the instructions. Their first sentence declares the image's ratio (`画面比W:H。`) |
| `Revising the instructions…` | If some lines would not be drawn as written (an unread phrase, a shape off the paper and the like), the model is asked once to write them again, with each line's reason |
| `Comparing the image with the drawing…` | The drawing of the written instructions is shown beside the original image, and the model corrects the instructions once |

The performance of the corrected instructions appears in the work tab and is saved to history. A sentence without a shape (a surface word written as a shape, for example) is left out, and the rest is drawn. When only instructions that draw nothing could be written, `Instructions could not be written from the image. Choose another model and paint again.` appears and the run stops.

**Paper and fitting.** The instructions are laid out in the image's ratio and fitted into the center of the chosen paper, keeping that ratio. On the Image tab nothing is asked before painting, even when the paper's ratio differs from the declaration (§7). With `Use image aspect ratio` the margins stay small.

**The image is not saved.** The chosen image is kept in the server's memory only while it is painted, and is discarded afterwards. An image not painted within fifteen minutes is discarded as well. What stays with the work is the source note, the instructions (DDL), and the record of the writing and correcting rounds (including `Instructions before review`). Pressing `Paint` again with the same image sends the image the browser holds once more and paints a new work. When the server no longer holds the image, after a page reload for example, `The image is no longer available. …` appears; choose the file again. An unreadable format shows `The image could not be read. …`, and an image that is too large (a file over 32 MiB, for example) shows `The image is too large. …`.

**After painting.** The Image tab shows the same instruction box as the Describe tab. Read the instructions there or in the Instruction editor, and edit them to paint again (the result is an instruction-edit child). Opening a work painted from an image from history or the lineage switches the input tab to `Image` and shows its source note (the image itself is not shown, so choose the file again to paint a new work). A work painted from an image has no description, and its description is held like that of a work whose DDL was edited (§6).

**Instructions before review.** When a work that keeps the instructions written before the comparison is shown on the Image tab, `Instructions before review` appears folded below the instructions. Open it to find the text and `Paint a child from these instructions`. Pressing it keeps the original work and paints an instruction-edit child from those instructions. If the instructions have edits of your own, you are asked before they are replaced. The compared instructions come closer to the original image, while the instructions before the comparison sometimes make the stronger picture, so both can be painted and compared.

**From the CLI.** The CLI paints from an image the same way with `inku-cli paint --image PATH` (the source note with `--provenance`, the Vision model with `--vision-model`). See "Drawing from an image (paint only)" in the [inku-cli Reference](cli-reference.md) for the flags.

## 16. Batch

In Web **Batch** → **Descriptions**, the input shows work and character counts. The box allows 20,000 characters, including newlines and spaces. For longer batches, choose **Load text file** and select one `.txt` file in UTF-8 (with or without BOM) or Shift_JIS. Each line is one work. Blank lines and lines with only numbers or comments are skipped. The file limit is 10,000 works, 2,000,000 characters in total, and 20,000 characters per line. Above 100 works, confirm the count and model before drawing. You can resume a stopped file batch without selecting the original file again. **Remove file** returns to the draft in the box.

1. Open the `Batch` tab.
2. Enter one description per line.
3. Press `Paint batch`.

While it runs, the current line, progress, elapsed time, token counts, and the instructions in flight are shown. Tiles above progress show the line count, time since the batch started, and average time for successful works. The average appears after the first success and excludes failed and interrupted works. The tiles also show `Est. left` (minutes) and `Est. end` (local time), estimated from the average time per work. Under the stop button, `Can resume from here` appears. When the drawing model cannot be used, the reason is shown and the batch does not start. Each work's elapsed time is also shown; the batch clock starts again on resumption. Failed lines can be inspected in the report, and successful works are saved to history. Each work records the batch run ID and the line number.

Descriptions used before can be restored from `Batch description history`. The last fifty are kept (v2.13.21; twenty before that). The list reaches half the window height at most and scrolls when it does not fit. Clicking outside it or pressing `Esc` closes it.

If `Stop` does not reach the server, you see “The stop did not reach the server”. The drawing, and the model it uses, may still be running, so press `Stop again`. The same applies to drawings outside a batch.

A batch stopped with `Stop` can continue through `Resume the interrupted batch` and `Resume where it stopped`. It restores the original text and drawing conditions, checks saved works, and draws only unfinished lines with their original line numbers. After a reload, a registered interrupted or expired run can be offered for resumption even if no work was saved yet. A run that reached the end with failed lines also appears after a reload as a `Paint the failed lines again` card; `Paint failed lines` draws only those lines with their original line numbers and conditions (while the failure report of the same run is still on screen, `Retry failed works` in the report does this instead). On resume, a stroke-limit or composition choice with no record keeps the batch's current choice (it is reset neither to the default nor to off). Resume is not offered while a drawing is active or its state is uncertain. Older unregistered runs are offered only when history and text establish the unfinished lines. Pressing `New` while the resume panel is shown asks first; once it is removed, this browser no longer continues that batch (the works it drew stay). Without the panel, the draw button reads `Paint batch`.

When a stopped batch or one that reached the end still has failed lines, `Retry failed works` appears. It redraws only the failed lines, with their original text, line numbers and drawing conditions, leaving out lines that succeeded, were interrupted or never ran. Lines that succeed leave the error list, and the remaining errors can be tried again. When the previous batch's full text cannot be confirmed, the button is unavailable and says so.

Set `Retry rounds`, under `Batch: descriptions` in `Settings` → `Drawing defaults`, to 1–5 (this count is kept in this browser, not in the account) and the failed lines alone are painted again after the first pass. Zero means no retry. A run that was stopped is not retried.

### 16.1 A folder of pictures

Turn the switch at the right end of the Batch tab's heading line (`Batch` or `Picture folder`) from `Descriptions` to `Pictures` to paint the pictures of a folder one by one. This browser remembers the switch. The `Descriptions` side works as described above.

1. Press `Choose a folder` and pick a folder in the browser's dialog. The browser may ask whether to upload the files.
2. The folder name and the number of pictures appear. JPEG, PNG, GIF and TIFF are taken, including those in subfolders; files and folders whose names start with `.` are left out. They are painted in the order of their paths inside the folder, with numbers compared as numbers (`2.jpg` before `10.jpg`).
3. Press `Paint (N)`.

Each picture goes the same way as the Image tab in §15 and is saved. The conditions are the Image tab's too: its vision model, the color catalog, and the canvas (the picture's own aspect or a fixed ratio). The source note is the one the Image tab writes when that picture is chosen (its file name, and Exif when the setting asks for it). While it runs, the tab and the card show `n/total: path`.

A browser cannot read a folder from a typed path, and cannot open a picked folder again later, so there is no path field.

The picture folder shows the same summary and the same note under its stop button. **Stopping and continuing**: the run stops with `Stop`, or by itself when the Server cannot be reached. While the same folder is chosen, `Continue (N left)` paints the pictures not yet painted. After a reload, choose the same folder again. The browser records the submitted file order and reconciles it with saved works before continuing; losing browser localStorage loses that reconciliation. A painted picture is recognised by its path inside the folder, its size and its modification time. A replacement with a changed size or modification time is painted again. `Paint from the start` forgets that folder's progress and paints every picture. `New` lets go of the chosen folder but keeps its progress, so choosing the same folder again continues where it stopped.

**Pictures that failed**: one failure does not stop the run. Open `N pictures could not be painted` to see each path and its reason. `Continue` paints them again.

**Folder history**: the ten most recent folders are kept in this browser, separately for each user, with their name, progress (painted/total) and the time of the last run. Pressing one opens the folder dialog; choose the same folder to continue. The history is not sent to the Server, so another browser or computer does not show it.

## 17. Demo

Open `Settings` → `Making` → `Demo`. It writes short descriptions from a seed phrase, then paints them repeatedly. Choose saving to DB, saving files, the description model, display interval in seconds, and timeout in minutes.

Choose one drawing model for writing the instructions and for completion, separately from the description model. The description model list includes the ChatGPT models published through Sign in with ChatGPT. The interval runs from the start of one description generation to the next. Generation and drawing time are subtracted: a 30-second setting with 20 seconds of work leaves about 10 seconds to wait. Work taking longer than the interval leaves no wait; no new work starts after the stop deadline.

Starting Demo closes Settings so you can watch the canvas. While it runs, the making screen shows a stop control and `Demo settings and progress`, which reopens its settings. Description and Batch text are retained.

Even with automatic saving disabled, the current work can be saved to history explicitly. The demo stops on its own when the configured time is reached. History actions are locked while a demo runs.

## 18. Settings

Open it from `Settings` in the app rail. The pages are in four groups: `Viewing`, `Making`, `Connections and administration`, and `Extensions and details`. In the list on the left, each group name is a small heading with its pages indented below it. The pages and controls visible depend on your role and on `Display mode`; a group with no visible page has no heading.

| Group | Pages and contents |
|---|---|
| Viewing | `Display` (text size, caption position, UI mode, facts under history thumbnails, mascot, and related controls) and `Exhibit` (the backdrop, viewing style and music of the exhibition, and whether the title and description show at the start) |
| Making | `Drawing defaults` (also what goes into an image's source note, under `Image`, and the retry count, under `Batch: descriptions`), `Examples`, `Demo`, and `Export` (six tabs: `Save location`, `PNG`, `Animation`, `Share card`, `Watermark`, and `Clipboard`) |
| Connections and administration | Administrators manage shared `Models`, `Users`, `DB settings`, and `Log retention`. Leaders can also manage users within their scope. Where Sign in with ChatGPT is enabled, members can open `ChatGPT` and their own `Models` settings. Administrators' `Detailed` mode also shows `Other (server)` and `Limits` |
| Extensions and details | `Detailed` shows `Plugins` and `Unread words` |

`Examples` changes the texts listed under `Examples` on the Describe tab. Switch between Japanese and English with the tabs. In each language you can rewrite a text, add one with `Add example`, remove one with `Delete`, and reorder them with the up and down arrows: up to 10 texts, each up to 4,096 characters. Press `Save` to keep them for your account. `Restore the original English examples` (or Japanese) brings back the first texts of the language you have open, and also waits for `Save`. This is separate from `Demo`, which keeps painting by itself.

`Drawing defaults` sets, per input tab (Describe, Image, the description batch and the picture folder), the drawing, sketch, composition and laws, stroke limit, color catalog, canvas and model that appear at first. On the Web, each change is saved immediately (your own setting, except for the two below, which stay in this browser; Image and the picture folder have no drawing, sketch, composition or stroke-limit fields). When saving fails, `Could not save defaults.` appears under the fields of that tab, with `Save again` under it. In Describe and the description batch, New restores the defaults. Choosing another picture or folder keeps the current conditions. Opening a work also uses these for the drawing, color catalog, canvas and model the work did not record. Until you save them once, they are the shipped defaults with the drawing model, image-reading model and color catalog you chose yourself in an earlier version laid over them.

The `Image` box also chooses what goes into the source note when you choose an image (its file name and the Exif shooting details). The `Batch: descriptions` box also sets `Retry rounds` for lines that fail (§16). As the note beside them says, these two are kept in this browser, not in the account.

The `ChatGPT` page (titled `Sign in with ChatGPT`) shows one connection with one action for its state. Ending it is `Sign out`, confirmed with `Sign out` again (`Keep` cancels). Publish models in your personal `Models` settings.

Choices and checkboxes are saved when you choose them. A field you type in is saved only when you press `Save` beside it.

Choose `Position notation` only here. For `In words`, select `Words and coordinates` (default) or `Coordinates only` separately for Describe and description batches. Children drawn from the input panel use the current tab’s setting. `With a plan` is unaffected, and it is not used when you paint from an image (§15). Work information and lineage conditions show the choice only when recorded.

`Process words` (Describe and the description batch; off by default), when ticked, gives the AI that writes the instructions in `In words` the three process words for how a thing is made (scraped, reserved, restated) and when to use them. `With a plan` does not use them. The switch is not among the input fields. A work drawn from a description shows its record as `Process words` under `Writing the instructions` in the generation info (`On` when they took effect, `Off` for a work drawn `With a plan`, `N/A` for a work from before the record). Opening a work keeps the next work's process words at the default. Redrawing from a work carries that work's record (`Off` for a work without one). The macOS, iPhone and Android apps have the same `Process words` under Describe and the description batch in their drawing defaults (a switch on iPhone and Android; the iPhone has it under Describe only). The record shows under Interpretation in the macOS and iPad generation information; Android's generation information does not show it, but the work and its work pack keep it.

On the Web, a successful save shows no notice; a failed one is shown just below the fields for the tab you changed, as described above.

To choose one drawing model for both stages, open `Model selection` from the making screen's conditions and select it. The model chosen there is the input tab's current choice and is not saved as a setting. Choose the image-reading model separately from the Image tab when needed. Both lists show the same published models in the same order. If the saved image model is missing or unavailable, Web tries the shipping default, the drawing model and the first available model in order. If you saved a `Sign in with ChatGPT` model for images or the colophon, Web keeps that choice even if you disconnect or unpublish the model. If the provider refuses a request with an image, choose another model. A model chosen with `Edit` under `Drawing defaults` in `Settings` is saved as that input tab's default. Ordinary model selection omits providers with no candidates. If a normal provider's selected drawing model disappears, selection moves to the first available candidate, or keeps the original ID if none exists. For drawing, Sign in with ChatGPT does not switch to another model automatically and explains why it is unavailable. The generic pickers in Demo and the colophon instead show empty-list guidance and mark an absent selected ID `Not in the list`.

Each drawing-model button shows the model ID and its `Fast & cheap` and `Drawing quality` stars (both in three tiers). A model without measurements shows `N/A`, and an `End of life` model cannot be chosen. Ordinary drawing-model selection uses the lower available rating for instruction writing and completion, or the LLM rating for an end-to-end measurement. The image picker shows only the same `Fast & cheap` stars. A group heading says `API key not set` when its connection requires a key and none is set.

Administrators' `Models` settings manage shared connections and publication. Where Sign in with ChatGPT is enabled, connect through the separate `Sign in with ChatGPT` page and publish models in your personal `Models` settings, independently of API key connections. Published Sign in with ChatGPT models appear in the drawing, colophon and Image tab lists. See the [Sign in with ChatGPT guide](../../docs/guide/chatgpt-plan.md).

The settings dialog has `Standard` and `Detailed` modes, switched through `Display mode` at upper right. `Standard` shows everyday settings; **`Plugins`, `Limits`, `Unread words`, and `Other (server)` appear only in `Detailed`.** The choice remains in this browser.

`Text size` in `Display` has five values: 90%, 100%, 110%, 120%, and 130%. Moving it changes the screen immediately; confirming the control saves it on the account. `Return to standard` restores 100%. If saving fails, the current size remains visible and `Retry` saves it again. The left panel width and history-strip height also follow the text size. It does not change the work SVG, PNG output, or export dimensions.

`Users` provides search, permission and no-group filters, then selection and editing of users. `Add user` opens the add form explicitly. Edit only the selected member, set permissions and groups, then use `Save changes`. While edits are unsaved, it does not refresh the list or select another user; a failed save keeps both input and error. Administrators and leaders use it within their respective permission scopes in the Web UI.

When a leader changes a user's password, enter that user's current password. An administrator resetting another user's password does not need it.

`Limits` applies to the current pipeline's resource policy and drawing budget. All nine values are not injected into both stages' prompts: the normal pipeline uses four ceilings, for marks per work, marks per instruction, resolved count, and instruction count. The `SVG limit` in the `SVG output` group is a safety ceiling for saving newly generated SVG: a work above it is not saved (it is not recorded on works and does not affect viewing saved works). See `Server Configuration` for saved conditions and the current mapping.

**When a work is redrawn, the limits it was drawn under are the ones that apply** (v2.13.31). Today's settings are used only for an older work whose row recorded no limits. **When a limit actually takes effect and drops marks, it says so under the picture, named** (the same place as the plugin warnings). The same rule holds here as in the settings: a limit can be lowered for one drawing, never raised.

The nine values were introduced in v2.13.28 as three families: what the machine can draw, where counting by eye stops, and guards against typing mistakes. They remain for saved-format compatibility; the older thresholds and representative counts do not redefine the current meaning of a count. As a guide to the first family, on the development machine one grid mark costs about 0.16 KB of SVG with a technical pen (engine 112) and about 8.7 KB with a painting knife (engine 95), so at the default of 400 one work is about 0.1 to 3.5 MB. The cost per mark varies greatly with the touch, so a count is only an estimate of weight. The second family is set by the eye rather than the machine, so it is not raised for a faster one. For the third, the largest work in production carries 27 instructions (median 4), so the defaults have never bound a real one.

The `Unread words` collects words whose direct counterpart could not be confirmed when the description was interpreted into DDL. Nothing is promoted from this ledger into the dictionary automatically. Administrators can also see the ledger for everyone. It has three uses. It gathers words the Saijiki does not cover, such as proper nouns, technical terms, coined words, and new sensory expressions. When a word keeps appearing, compare the description with the work to see whether the instructions dropped, paraphrased, or misunderstood it. The frequency and the contexts help a person decide whether the word should join inku's vocabulary.

## 19. Paint from the CLI

The CLI uses the same public HTTP API as the Web UI.

```sh
cd cli
uv run inku-cli --base-url http://127.0.0.1:8100 login -u admin
uv run inku-cli --base-url http://127.0.0.1:8100 paint "a blue line undulates loosely from lower left to upper right" -o out --png --save-history
```

The settings offered in the Web UI can be passed as flags.

```sh
uv run inku-cli paint "night fog spreads" --sketch --wild \
  --catalog-mode auto --canvas-aspect byobu -o out --png --save-history
```

```sh
uv run inku-cli batch -f prompts.txt -o out --png --continue-on-error
uv run inku-cli history --limit 20
```

Flags you omit fall back to the server defaults. In the Web UI the Description tab starts with the sketch on as shipped (changeable under `Drawing defaults` in `Settings`); CLI and server requests default to off. See the `inku-cli Reference` for all flags and compatibility with older sketch values.

## 20. When a Work Does Not Come Out

| Symptom | What to do |
|---|---|
| Not what you meant | Read the instructions and make place, count, shape, and material concrete |
| The description is read too coarsely | Turn the sketch on to supplement place and light; review its text, and if it is not enough, add place and light to the description and draw again |
| The picture is monotonous | Add one of touch, sway, composition, or color. Or try `Change the placement` |
| The lines are too tidy | Light `Lift the stroke limit` |
| Too many elements | State the count explicitly, as in `three lines` or `twelve` |
| A stated count is reduced | Check `Marks per work`, `Marks per instruction`, `Instructions per work`, and `Ceiling on resolved counts` under `Limits` in the settings |
| Painting is slow | If the running indicator says `Retrying (try 2/4)`, an earlier attempt timed out or its answer could not be used. Wait on the provider's queue, or choose a lighter model |
| An error is returned | Shorten the description and split it into one instruction per sentence. If the reason's parenthesis says the model did not answer within the time limit, the model is not answering in time |
| The reason's parenthesis says the model's output reached its length limit before the answer was finished | The answer was cut at the output limit. The cut stage is sent again automatically with less thinking. Shorten the description and draw again |
| "Cannot reach the server" | The API is stopped or restarting. The page reopens by itself once it answers; if this lasts, check the server |
| Painting is refused | The concurrency ceiling has been reached. Wait a moment |
| A comparison result is lost | Choose the options to keep with `Pick this option` or `+`, then press `Save the chosen ones and close` |
| The refinement dialog does not close | Options are unsaved. Choose `Save the chosen ones and close` or `Discard all and close` |
| `Paint` cannot be pressed on the Image tab | The image is still being read, or no Vision model is chosen. Choose one through `Edit` beside `Model` |
| `The image is no longer available. …` appears | The server no longer holds the image (fifteen minutes passed, the page was reloaded, and the like). Choose the file again and paint |
| `Instructions could not be written from the image. …` appears | Choose another model and paint again |

Write observable physical words, not only words of emotional judgment.

```text
Place one thick black gouache line at the center.
Arrange seven gray circles around it, slightly scattered.
```

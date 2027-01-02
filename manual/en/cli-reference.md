# inku-cli Reference

inku-cli controls the same public HTTP API as the Web UI. It uses the stored session, while the server enforces the permissions that follow from the `users`, `leaders`, and `admins` groups.

It covers inku v2.15.758 (Web Build 1851).

## Writing positions in words

`inku-cli paint "TEXT" --route read_and_draw --placement words` requests quoted words with coordinates or an angle during writing and review. `--placement words` needs `--route read_and_draw`: the server refuses it on the `stages` route (the default), so the CLI refuses it before sending. With DDL input (`--input-mode ddl`) `--placement` has no effect and the CLI warns and sends. With `--route read_and_draw` and `--defaults none` (the default), omitting `--placement` selects `words` independently of your settings (with `--defaults web`, your Web setting is used). Use `--placement numbers` for coordinates alone (it is accepted on `stages` too). Drawing after editing the quoted words asks for that position or orientation again.

`inku-cli reposition WORK_ID --index 0 --index 2` hides the coordinates of the first and third phrases and saves the new placement as a child. Indices start at zero. Omit `--index` to select all eligible phrases. Use `--model` to choose the placer. A failed request or a wholly rejected answer creates no child.

## Exporting Onpu

`inku-cli onpu --work <work-id> --out onpu.json` saves the Server's Onpu JSON bytes for a saved work. HTTP 404 means the work is unavailable, 422 means it cannot make an Onpu, and 429 means the Server is busy. On 429 the command reports `Retry-After` and exits.

## Basics

    cd cli
    uv run inku-cli --help
    uv run inku-cli login --base-url http://127.0.0.1:8100 -u USERNAME
    uv run inku-cli me
    uv run inku-cli version

Run inku-cli COMMAND --help for the complete option list. This document states what each command is for, and the flags whose relation to the Web UI is not obvious.

| Command | Purpose |
|---|---|
| login / logout / me | Start, discard, and inspect a session |
| activity | Inspect live drawings and registered batches; administrators may use `--all` for all users and render slots |
| models | Configure the default drawing model (shared by writing the instructions and completion), Vision model and color catalog; `--list` shows the models the Server offers you now |
| paint / batch | Paint one or many works from descriptions or instructions |
| reposition | Re-read positions/orientations of selected phrases in a saved work and save as a child |
| refine | Refine an existing work's composition, color, color arrangement, ground, tools or paper fit |
| execution | Continue a run that stopped for a patch approval or the author's DDL (the 409 of `paint` / `batch`): show, approve, decline, edit, perform, cancel |
| lineage | Show a work's lineage tree (parents, children and siblings) |
| colophon | Recite one origin-to-target lineage branch as an append-only reading |
| inspect | Inspect and compare multiple inference models, one after another |
| review | Submit unread-word feedback (`review unread`) |
| render-score | Render Score JSON without any model |
| replay | Draw a saved work again with the current engine, compare it with the saved SVG, and optionally save it as a child (the web's `Replay`) |
| render-local | Render and compare Score offline with a chosen checkout's core; no server connection or DB save |
| demo-instruction | Write a demo description |
| history / history-export | List or export history by hash. `history show` / `history png` read one work by its UUID or its first characters. `history mark` (star, note, title, revision and share marks) and `history trash` / `history restore` (the trash) mark works |
| workpack | Export (`export`), preview (`plan`) and import (`import`) a work pack |
| unread-words | Show the user's ledger; administrators may use --all |
| contact-sheet / analyze / ddl-compare | Compare and analyze local artifacts (`analyze --replay` and `analyze --census --history` call the server's API) |
| rasterize | Burn a folder of SVGs (`--in DIR`) to PNGs in another folder (`--out DIR`). `--width PX` sets the width (omitted, each SVG's declared width); one child process per file; `--workers` sets how many run at once |
| measure-raster | Count the raster measurements of a folder of PNGs (pixel count, ground color, the share of faint and strong marks, mean distance from the ground, saturated marks). **It counts the image it was handed, at the width it was handed, and declares no width or scale flag.** To read a record at another width, burn at that width with `rasterize --width` and count the result. `--in DIR` is required, and omitting `--out PATH` writes to `INPUT_DIR/raster-metrics.json`. It never contacts a server |
| plugin | List and validate declarative DDL plugins, and draw a plugin file's words without installing it (preview) |
| reference | Dump the implementation vocabulary and constant tables, read-only |
| user / group | Manage user accounts and groups |
| single-user | Show or change the account a single-user server opens as |
| config | Show and update the server's system settings |
| api | Call any public API with an explicit HTTP method |
| ddl-export / export-card | Export a saved work's DDL, or write a shareable card (PNG) |
| export-animation | Export a line-by-line animation or a sequence of works |
| watermark-inspect | Read and verify a digital watermark in an SVG or PNG file (up to 64 MiB) using the local core; needs the core wheel (`inku_render`) |
| onpu | Export a saved work's Onpu JSON from the Server |
| version | Show CLI and server version and build information |

Commands that call the server accept `--base-url` (default: the saved URL, or http://127.0.0.1:8100) and `--timeout-seconds` (HTTP timeout in seconds; default: the saved value, or 600).

Settings live in `~/.config/inku-cli/config.json` (`INKU_CLI_CONFIG` names another path; `XDG_CONFIG_HOME` moves the directory) and hold the base URL, the login token, the default models and color catalog, the timeout, and the CA file (`ca_file`) for TLS verification. When the file does not exist, `INKU_BASE_URL`, `INKU_CLI_TIMEOUT_SECONDS` and `INKU_COLOR_CATALOG` are read (`INKU_BASE_URL` and `INKU_CA_FILE` also apply when their respective settings are unset). To keep separate Servers apart, point `INKU_CLI_CONFIG` at a different file for each (the token in the file is sent whatever `--base-url` names). `login` also saves the base URL, the timeout and the color catalog in force at that moment, and the CA file when one is set, so changing those environment variables afterwards has no effect until the config file is removed (`INKU_CA_FILE` still applies when no CA file was saved). Note that `logout` deletes the config file itself when clearing the session, removing saved connection URLs and CLI defaults as well. It also stops, on the Server, drawings such as `paint` that are running with the token in the same file. Exit codes are `0` on success, `2` on argument or API/runtime errors, and `1` on partial item failures in `batch`, `rasterize`, `measure-raster` and `plugin preview`.

`inku-cli activity` returns JSON. Batches include planned and completed counts, state and the last heartbeat. An expired lease does not prove the client stopped. Drawings are limited to the responding Server process; unregistered older batches and drawings in other processes are outside that observation.

### login and models flags

| Flag | Contents |
|---|---|
| `login --username` / `-u` | The user name to log in with. Required |
| `login --password` / `-p` | The password. If omitted, you are asked for it interactively |
| `models --stage1-model` | Save the default drawing model. **It takes effect in paint and batch** (`inspect` names its models with `--models`; other commands follow a flag or the Server's default). Before saving, the Server is asked about it. Only a reference `POST /api/model-references` cannot read (malformed), or one whose provider the Server does not know (such as `nosuchprovider:xyz`; developer-only and added providers are known), is refused and not saved. A model name that merely contains `:` and is in the lists (such as `llama3.2:3b`) is not refused. A model that is not in the Server's list (`GET /api/models`), or is listed as unusable now, is **saved with a warning on standard error**: the list is narrowed by developer mode and the like while the gate that draws is not, so a model that can draw is not refused (the Server may still refuse it when drawing). A Server without those routes saves it as before |
| `models --vision-model` | Save the default Vision model for reading an image (it takes effect in `paint --image` and `colophon`; checked with the Server before saving like `--stage1-model`: only an unreadable reference or an unknown provider is refused, a model missing from the list is saved with a warning) |
| `models --list [--purpose {drawing,vision}]` | Show the models the Server offers you now as `provider:model`, with whether each can be used now (`available`, and `reason` when it cannot), in the summary's `offered_models`. `--purpose` narrows it to drawing or Vision. Write one of these `provider:model` values in `--stage1-model` |
| `models --color-catalog` | Save the default server color catalog (used by `paint`, `batch`, `render-score` without `--from-work`, `analyze --replay`, and `inspect` when paint flags are given) |

## Flags for paint and batch

paint and batch share most flags. Only paint draws from an image, draws a child (`--parent`, `--derivation-kind`), names a composition (`--composition-form`, `--main-law`, `--thesis`) and takes `--full-json`; batch has no text argument and needs `--file`. batch alone takes `--continue-on-error`, `--summary-json PATH` (default `OUT_DIR/analysis-summary.json` only when `--out-dir` is given; otherwise no file is written, and the JSON still goes to standard output) and `--composition-count N`. **A flag you omit falls back to the server default, and the server default is not always the Web UI default.** To draw the way the Web UI does, use `--defaults web` (below).

### Using the Web defaults and a work's recorded choices

| Flag | Meaning |
|---|---|
| `--defaults {none,web}` | `none` (default) sends only the flags you write. `web` reads your Settings "drawing defaults" (per input tab: `describe` for paint, `batch_text` for batch, `image` for `--image`) from `GET /api/auth/me` and fills **only the flags you did not write**: `route`, `composition`, `sketch`, `kotei`, `placement`, `wild`, the color catalog (id and mode), `canvas_aspect`, and the model (taking precedence over the model saved for the CLI). A flag you write always wins. With `--route stages` it fills no `--placement`, `--composition` or `--kotei`, and with a parent (`--parent`) it fills no `--kotei`. An older Server that does not return `draw_defaults` is refused rather than silently treated as `none`. It cannot be combined with `--input-mode ddl` |
| `--like WORK_ID` | Fills the same way from the choices recorded on a saved work, as the Web does when it opens one. The values come from `POST /api/auth/me/draw-options/for-tab`: `wild` and `kotei` are the tab's defaults, not the work's record. It cannot be combined with `--defaults web`. `history show WORK_ID --part draw-options` prints the record |

### Input and output

JSON artifacts record the version of the DDL layer that drew the work in `ddl_version` and `ddl_engine_version`.
For limits they record the values used in `render_limits` and their origin in `render_limits_source` (`work` for the work's own row, `settings` for today's settings, `request` for this request, and `work_unrecorded` for a row that recorded no limits). `render_limit_notes` is kept for compatibility; the Server writes nothing in it.

| Flag | Contents |
|---|---|
| `--file FILE` / `-f` | Read the description or DDL from a UTF-8 file; `-` means stdin for both paint and batch. For batch, each non-empty line is one work; with `--input-mode ddl`, a title line (a line holding only one name in 「」, `"…"` or `“…”`, such as `"lighthouse"`) is not a work |
| `--out-dir DIR` / `-o` | Destination for JSON, SVG, and PNG output |
| `--prefix P` | Output filename prefix |
| `--png` | Also write PNG when `--out-dir` is set |
| `--svg-profile {display,editable,compat,live}` | SVG profile for saved files |
| `--input-mode {paint,ddl}` | `paint` sends the description to the stages that write the instructions; `ddl` starts from visible DDL and proceeds to compilation, any required completion, and performance. See SPEC §12 for each stage's meaning. A work saved with `ddl` and `--save-history`, and a child saved by `refine`, is saved without a link to a variation (the web "draw from DDL" links its work to one; SPEC §23) |
| `--ddl-text DDL` | **`render-score` only.** Sends the instructions as provenance / hash metadata; it does not automatically repair counts or relations from DDL |
| `--ddl-file PATH` | **`render-score` only.** Reads the instructions from a file; `-` means stdin. Cannot be combined with `--ddl-text` |
| `--save-history` | Add the drawing to the server's history database as a work. Without it no work is saved, though the drawing still counts toward the generation count. This holds for `--image` too |
| `--history-input TEXT` | The description shown as the work's input in history. It is not sent to the models; without it, the description itself is recorded |
| `--save-artifacts` / `--no-save-artifacts` | Whether the server stores the output files (SVG, JSON, PNG) with the saved work. Without `--save-history` nothing is saved; omitted, the server default applies |
| `--full-json` | Print the full response |
| `--no-progress` | Disable the elapsed-time animation |

### Drawing from an image (paint only)

| Flag | Contents |
|---|---|
| `--image PATH` | Draw from this image instead of a description, as the web image tab does. The Vision model writes DDL in `--instruction-lang` (default `auto` uses the UI language, or Japanese if absent), and the paper follows the image unless `--canvas-aspect` names one. The server keeps the image in memory for the run and never saves it |
| `--provenance TEXT` | The image's source note. It is kept with the work apart from the description and never sent to the models |
| `--provenance-file PATH` | Read the source note from a UTF-8 file; `-` means stdin |
| `--vision-model MODEL` | The Vision model that writes the DDL. Defaults to the one saved with `models --vision-model`; with neither, no model is sent and **the Server uses your Vision model from the Web settings (`vision_model`)** |

**When there is no Vision model:** the CLI does not refuse; it sends the run without a model. The Server uses your Vision model, and only if you have none does it refuse with `image_model_not_vision` (shown as the Server says it). The standard error line and the JSON `vision_model` read `server default` / `null`.

With `--image`, the description, `--input-mode`, the sketch flags, `--route`, `--composition`, `--placement`, `--kotei`, `--wild`, `--stage1-model`, `--parent`, `--derivation-kind`, `--auto-title`, `--no-count-generation`, `--display-label`, `--composition-form`, `--main-law` and `--thesis` are refused. The color catalog, seeds, `--limits`, `--out-dir`, `--png`, `--save-history` and `--note` work as for a description (`--note` needs `--save-history`). `--defaults web` fills the `image` tab's color catalog, paper and Vision model, and `--like` fills the same from a work's record.

```sh
uv run inku-cli paint --image photo.jpg --provenance "Taken by the Kamo River, Kyoto, October 2026" --vision-model chatgpt:gpt-6.2-sol --save-history -o ./out --png
```

### Marks on the saved work, and drawing a child

| Flag | Meaning |
|---|---|
| `--auto-title` | Give a new saved work with no parent a title written from its description (your setting `auto_title`). It has no effect without `--save-history`, or with `--parent` (a child takes its parent's title); the CLI warns and sends it anyway. Not sent unless written |
| `--no-count-generation` | Do not add this drawing to the generation count. Not sent unless written; the Server counts |
| `--display-label TEXT` | A label shown for the saved work in the history, such as a batch number or demo. Not sent unless written |
| `--note TEXT` | After the save, write this note on the work (needs `--save-history`); the star is left as it is. For works an AI drives from start to finish; the `test data` mark is written with it |
| `--parent WORK_ID` (paint only) | Draw as a child of a saved work (needs `--save-history`). The parent's lineage node is sent as `lineage_parent_node_id`; with a parent, `--defaults web` / `--like` fill no `--kotei` (it is sent if you write it). A parent whose DDL holds the work is refused with 409 `description_locked`, shown as the Server words it |
| `--derivation-kind {description_edit,model_comparison,language_comparison,canvas_aspect_change}` (paint only) | With `--parent`: how the child derives from it. Omitted, the Server records `description_edit` |

`--image` takes only `--note` of these. With DDL input (`--input-mode ddl`), `--defaults`, `--like`, `--parent` and `--derivation-kind` are refused, and `--auto-title`, `--no-count-generation` and `--display-label` warn and are not sent.

### Naming a composition (paint only)

The same choices as the Web's "change the composition and laws". `/api/paint` has no key for them, so when you write one the description is sent as a pipeline run (`POST /api/pipeline/variations`), carried through to the performance, and the result is printed in the shape `/api/paint` answers with. A `paint` that writes none of the flags is still the `/api/paint` it was.

| Flag | Meaning |
|---|---|
| `--composition-form {one_corner,all_over,bands,dividing_line,grid,flock_and_stray,unequal_triangle}` | The composition form |
| `--main-law {B1…B10,B12,B15,C1…C6}` | The main law; may be combined with `--composition-form` |
| `--thesis TEXT` | A thesis you write (1 to 400 characters). Cannot be combined with `--composition-form` or `--main-law` |

All three need `--route read_and_draw` and `--composition on` (`--defaults web` may supply them); without them the CLI refuses before sending (the Server also refuses, with `invalid_authoring_options`). They cannot be used with `--input-mode ddl`, `--image` or `--parent` (the composition flags are for a work without a parent; to draw a child, use `paint --parent` without them: the pipeline route has no `description_locked` guard for a parent whose DDL holds the work). A run that stops for a patch approval or for your DDL is taken up from the `inku-cli execution show VARIATION_ID` named in the message. Proposing theses (`proposed_theses`) is work of the Web screen and is not in the CLI.

### Sketch from life

| Flag | Contents |
|---|---|
| `--sketch` | Enable a sketch that adds place and light alongside the original description for interpretation. The server default is off; the Web UI uses the user's saved settings, which are on for a new user, so pass `--defaults web` (or the flag) to draw the same way. A switch with no value |
| `--sketch-text TEXT` | Use this sketch text instead of asking for a sketch from life, replaying a saved or hand-edited sketch |
| `--route {stages,read_and_draw}` | How the description is drawn: `stages` (the current stages, the server default) or `read_and_draw` (the Web UI default for a new user, which `--defaults web` fills; read from the speaker's eye, written as DDL and corrected once beside its drawing). With read and draw, `--sketch` passes through the reading and `--sketch-text` is an edited reading |
| `--composition {off,on}` | With `--route read_and_draw` only: `on` first decides a composition and laws from the description (and its reading), then writes, measures, and corrects the DDL toward them, and chooses its colors before the commit; `off` (the server default; the Web UI default for a new user is `on`, which `--defaults web` fills) draws read and draw as before. Writing `on` without `--route read_and_draw` is ignored by the server, so the CLI warns and sends |
| `--placement {numbers,words}` | With `--route read_and_draw`: write positions as words with coordinates (`words`; the default when omitted) or as numbers alone (`numbers`). `words` is refused by the Server on `--route stages`, so the CLI refuses it before sending. With DDL input it has no effect (the CLI warns and sends) |
| `--kotei {off,on}` | With `--route read_and_draw` only: `on` gives the writer three words for how a thing is made (削り跡 scraped, 塗り残し reserved, 重ね描き restated) and says when to use them; `off` (the Server default; the Web UI default for a new user is also `off`) does not. Writing `on` without `--route read_and_draw` is ignored by the Server, so the CLI warns and sends |

Variation is retired. Its old amplitude and seed flags are rejected (`--render-seed` and `--composition-seed` are unrelated and still work). Saved variation metadata stays in the database and is never sent in a new drawing request.

### Performance and color

| Flag | Contents |
|---|---|
| `--wild` | Remove the stroke-amplitude ceiling; also effective with DDL input to `paint` / `batch`. `render-score` has it too and sends it only when written (the Server's default is off); with `--from-work` too: without it, a work drawn wild is drawn with the ceiling |
| `--color-catalog ID` | Server color catalog id |
| `--catalog-id ID` | Legacy alias for `--color-catalog` |
| `--catalog-mode {fixed,auto,random}` | `fixed` uses `--color-catalog`, `auto` lets the server read the description and pick, `random` draws one other than `--color-catalog` (meant for refinement, not for an ordinary paint) |
| `--from-work WORK_ID` | `render-score` only. **Draws in the colors and under the limits that work was drawn in** — the values recorded on the work's own row, not today's definition of its catalog and not today's settings. **A work whose catalog was renamed or retired still draws.** Writing `--limits` drops all of the work's own limits: the ones you leave out take their defaults, capped at today's settings. Cannot be combined with `--color-catalog` / `--catalog-id` |
| `--canvas-aspect ID` | Canvas aspect ratio. On `paint` and `batch` the flag does not fix a list: write an id that `GET /api/pipeline/canvas-formats` returns (today `square`, `golden`, `a4`, `b4`, `pillar`, `oban`, `wide`, `byobu`, `vertical`, `sd_monitor`, `hd_monitor`); the Server refuses an unknown id with `unknown_canvas_format`. Omitted on `render-score`, the Score's own paper is kept (for `--from-work`, the paper the work was drawn on). |

In the output of `paint` and `batch` (the JSON on standard output), `requested_color_catalog` is the color catalog that was sent. `resolved_color_catalog`, `color_catalog_name`, `color_map`, and the `resolved_color_catalog` and `resolved_palette` of `color_trace` belong to the color catalog the server says it drew in (`render_color_catalog_id`). `--catalog-mode auto` picks from the description and draws in `default` when it cannot pick, so this may differ from `--color-catalog` (`random` draws another catalog too). With an older server that does not say which catalog it drew in, these fields name the catalog that was sent, and `render_color_catalog_id` is `null`. The totals of a batch keep the catalog that was sent (each work's fields name the catalog it was drawn in). On standard error, `Requested color catalog:` is printed before sending, and, for `paint`, `Drawn in color catalog:` after drawing when the work was drawn in another catalog. Giving `--catalog-mode auto` with `--color-catalog` prints on standard error that `--color-catalog` is not used (the request is still sent).

### Seeds and replay

| Flag | Contents |
|---|---|
| `--render-seed SEED` | Performance seed. The same seed and the same score give the same picture |
| `--composition-seed SEED` | Seed for where the marks are placed. Without it the placement follows `--render-seed` (render engine 23 onwards) |
| `--limits KEY=VALUE ...` | Set request limits for `paint` / `batch` (including `--input-mode ddl`) and `render-score`. Each element is capped at the server's current setting, so an administrator's ceiling cannot be exceeded. Omitted flags are not sent. See [Server Configuration §5.1](server-configuration.md#51-limits) for the four values used by the normal pipeline and the old compatibility values |

### Models and language

| Flag | Contents |
|---|---|
| `--stage1-model` | The drawing model, written as `provider:model` (for example `chatgpt:gpt-6.2-sol`), used for both stages. The summary's `stage1_provider` is split out of `provider:model`. A `stage1_provider` or `vision_provider` left in an old config file is read past and not written back |
| `--instruction-lang {auto,ja,en}` | The language of the instructions (DDL) written from the description; `auto` follows the description's language |
| `--ui-lang LANG` | The UI language recorded with the work. With `--instruction-lang auto`, it is also the language used when the description does not show one (`ja` without it) |

batch additionally takes `--continue-on-error`, `--summary-json PATH`, and `--composition-count N`.

For example, set the performance mode and request ceiling for DDL input:

```sh
uv run inku-cli paint --input-mode ddl --file work.ddl --stage1-model chatgpt:gpt-6.2-sol --wild --limits max_expanded_primitives=200
```

### batch flags

| Flag | Contents |
|---|---|
| `--continue-on-error` | Keep going when a line fails, and list the failures in the summary. Without it the batch stops at the first failure. The exit code is 1 when any line failed |
| `--composition-count N` | Draw each description N times with different placements. With N of 2 or more, the placement seeds are 0 to N-1, `--composition-seed` is not used, and `-vSEED` is added to the output file names. With N of 1 (the default), `--composition-seed` applies as usual |
| `--summary-json PATH` | Write the batch summary (counts, each work's result, and failures) to this path as JSON; the same JSON is also printed to stdout. Without it, and with `--out-dir`, the file is OUT_DIR/analysis-summary.json |

## Rendering without a server (render-local)

Render SVG and optional PNG with a chosen product checkout's core, or a git-archive containing the required source, without connecting to a server. Install the pinned Rust toolchain from `core/rust-toolchain.toml` and Cargo dependencies beforehand. Every invocation checks source freshness through an offline incremental build; missing dependencies stop the command rather than being fetched automatically. Build output goes under the chosen checkout's `core/target`; its sources are not changed.

```sh
# (a) Inherit saved conditions from one history-export item JSON
uv run inku-cli render-local --core-root /path/to/inku-lang \
  --from-work-file exported-work.json -o replay.svg --png replay.png
# (b) A standalone Score; supply saved colors, seeds, etc. when needed
uv run inku-cli render-local --core-root /path/to/inku-lang \
  --file score.json -o rendered.svg --color-map colors.json --render-seed 123
```

| Flag | Contents |
|---|---|
| `--render-seed SEED` | Performance seed. With `--from-work-file`, the work's own when omitted |
| `--canvas-aspect ID` | Canvas shape id. When omitted: with `--from-work-file`, the work's; otherwise `square` |
| `--color-map FILE` / `--catalog-id ID` | A JSON object of color names and hex values (default: the work's map, or the core's default colors) / a catalog id only recorded in the render options; no catalog is fetched |
| `--composition-seed SEED` | Placement seed. When omitted: with `--from-work-file`, the work's own; otherwise it follows `--render-seed` |
| `--canvas-height PX` | Canvas height in pixels; the width follows from the chosen aspect. When omitted: with `--from-work-file` and no `--canvas-aspect`, the saved SVG's size; otherwise the selected checkout's base height (1000 in the current source). Giving `--canvas-aspect` also stops the saved SVG's size from being inherited |
| `--svg-profile {display,editable,compat,live}` | Output profile; inherits the work's profile, otherwise `display` |
| `--wild` / `--no-wild` | Remove / keep the stroke-amplitude ceiling. When omitted: with `--from-work-file`, the work's record; with `--file`, off |

Both inputs require a current compiled Score with `resource_policy.hard_policy` and `resource_policy.operational_budget`; this is not a general migration command for old Scores. (a) inherits the work's color map, seeds, canvas, profile, wild setting, and limits, and compares bytes with its saved SVG when present. (b) uses core defaults for unspecified conditions. `--limits` accepts only the four replay ceilings and rejects values above the Score's saved hard policy. `--compare-svg FILE` adds another SVG byte comparison. JSON on stdout records hashes, timings, selected conditions, and checkout HEAD / dirty state, among other provenance. No DB save occurs. Equality across different source or conditions is not guaranteed.

## Replaying a saved work (replay)

Like the web's `Replay`, this draws a saved work's saved Score under its recorded conditions (render seed, placement seed, colors, canvas, wild, limits) with the server's current engine. The CLI sends no seed, colors or canvas of its own. An old work that recorded no render seed is drawn with the provisional seed 0, and the output's `provisional_render_seed` is `true`.

```sh
# Compare only (nothing is saved); write the saved SVG and the replay
uv run inku-cli replay WORK_ID --out-dir replay-out --png
# Save the replay as the work's child (the web's "save the redraw as a child"; no generation is counted)
uv run inku-cli replay WORK_ID --save-child
```

The JSON on standard output records the engine versions at saving and now (`recorded_render_engine_version`, `render_engine_version`, `version_changed`), the `render_hash`, the SHA-256 of the replay and of the saved SVG, and whether the two are byte-identical (`svg_equal`). With `--save-child` the server draws the work once more and saves the child only when that matches the replay shown, returning its `child_id`; otherwise it answers 409 and saves nothing. The SVG and the Score are in the output only with `--full-json`.

## Analyzing and comparing artifacts (analyze, contact-sheet)

| Flag | Contents |
|---|---|
| `analyze --diversity` | Compute diversity metrics and write INPUT_DIR/diversity-summary.json; `-o` changes the destination. With `--census` too, only the census runs |
| `analyze --census` | Report frequent mechanical motif signatures with thumbnail examples; written to INPUT_DIR/motif-census.json (`-o` changes it) |
| `analyze --census --history` | Use the logged-in user's history instead of INPUT_DIR; cannot be combined with INPUT_DIR. `--history` is used together with `--census`. The JSON is written only when `-o` is given |
| `analyze --replay N` | Used with `--diversity`. When N is 2 or more, each sampled score is drawn 2N times: composition seeds 1 to N with the render seed fixed at 1, and render seeds 1 to N with the composition seed fixed at 1. Calls the server's API, and needs Pillow and the core wheel (`inku_render`). N of 1 or less draws nothing |
| `analyze --replay-limit M` | The maximum number of scores to replay (default 5, minimum 1), taken from the head of the loaded works |
| `analyze --canvas-aspect ID` | The canvas shape of the `--replay` renders (default `square`) |
| `contact-sheet -o PATH` | The output PNG (default `INPUT_DIR/contact-sheet.png`) |
| `contact-sheet --columns N` | Thumbnails per row, at least 1 (default 5) |
| `contact-sheet --thumb-size PX` | Width and height of each thumbnail box, at least 64 (default 220) |
| `contact-sheet --order {name,similarity}` | The order. `name` (default) sorts by file name. `similarity` starts with the first by name and then takes, each time, the remaining image whose composition is closest to the one before it, reading the Score JSON in the folder |

## History and feedback

| Command | Main flags |
|---|---|
| `history` | `--limit` (default 20, 1 to 100) / `--offset` (default 0) / `--query` (`-q`) / `--starred` / `--for-revision` / `--for-share` / `--no-svg` (leaves each work's drawing out of the listing; `svg` comes back empty) / `--batch-run-id ID` (only your works of that batch; the `batch_run_id` of the `batch` summary JSON) / `--trashed` (list the works in the trash) / `--model MODEL` (only works whose instruction or drawing step used that model, written as the work recorded it, `provider:model`; repeat it to list works that used any of them) |
| `history-export` | `hashes` (positional; the last characters of render hashes, narrowed first by `--query`) / `--from` / `--to` (a range of hash suffixes; written together) / `--query` (`-q`) / `--out-dir` (receives `contact-sheet.png`, `summary.json` and, in `items/`, each work's JSON, SVG and PNG; **the JSON, SVG and PNG files already in `items/` are deleted first**) / `--columns` / `--thumb-size` / `--starred` / `--for-revision` / `--for-share`. Write hashes or `--from` / `--to`. Without the core wheel (`inku_render`) the command stops before writing |
| `unread-words` | `--all` (administrator-only aggregate) / `--limit` (default 100, 1 to 500; up to 2000 with `--all`) / `--all-pages` (fetch all pages for the current user; requires a compatible server; not with `--all`) |
| `history share` | `--to-user` / `--to-group` (one or the other) / `--permission {read,write}` |
| `history unshare` | `--to-user` / `--to-group` (one or the other) |
| `history acl` | (the work ID only) shows who else may see or change that work |
| `history peers` | (no flags) lists the members of your own organisation group with their IDs |
| `history state` | `--bytes` (adds the byte count the response actually arrived in). Returns only the number of works and the newest work's timestamp and ID. **It reads no picture bytes at all**, so you can ask whether anything changed before re-fetching the listing |
| `history show WORK_ID` | `--part {all,description,ddl,score,draw-options,caption}`. Prints the work's description (the author's own words), DDL, JSON Score and recorded drawing choices. The default `all` prints `id`, `at`, `description`, `ddl`, `score` and `draw_options` as one JSON object; `description` and `ddl` print that text alone, `score` prints the JSON Score alone, and `draw-options` prints only the choices recorded on the work (route, placement, sketch, composition, kotei, wild, catalog, canvas_aspect, models; null for one it did not record) |
| `history mark WORK_ID` | `--star` / `--no-star`, `--note TEXT` (up to 240 characters, the rest is cut off; an empty string clears it), `--for-revision` / `--no-for-revision`, `--title TEXT` (an empty string removes it), `--for-share` / `--no-for-share` (`--share-group-id ID`). **When only `--note` is written, the present star is read again and sent with it**, because the Server's `/star` takes `starred` with a default of false and a note alone would take the star off. With nothing to set it refuses |
| `history trash WORK_ID...` / `history restore WORK_ID...` | Move works to the trash or back. Give the **full UUIDs**: a trashed work is not in the listing, so a prefix cannot be resolved. IDs the Server does not find for you are skipped and not counted. Deleting for good stays with `api` |
| `history png WORK_ID` | `--out` / `-o` (required; a path ending in `/`, or an existing directory, gets `<UUID>.png` inside it) / `--size` (pixels on the longer side, at least 64, default 1024). Rasterizes the saved display SVG into a PNG of the drawing alone, for showing a work to an AI. Needs the core wheel (`inku_render`) |

`WORK_ID` is the work's UUID, or its first characters. The `#` copy buttons on the web canvas and in the library copy it, and the history preview shows its first eight characters. Its first few characters are enough; when they fit more than one work, the command stops and lists the candidates. Unlike the hash, no two works share a UUID and it never changes after the work is saved.

`--for-revision` narrows to works carrying the To refine mark. That mark is independent of the star.
`--for-share` narrows to the works their owner has opened to an organisation group. That mark is independent too, and the three can be combined.

    uv run inku-cli history share WORK_ID --to-user USER_ID --permission read
    uv run inku-cli history share WORK_ID --to-group GROUP_ID --permission write
    uv run inku-cli history unshare WORK_ID --to-user USER_ID
    uv run inku-cli history acl WORK_ID
    uv run inku-cli history peers

**Only the owner of a work and `admins` may share it. Being able to read a work is not
permission to hand it on.** A recipient is named by ID, and `history peers` is where to find one.
`--permission` defaults to `read`; `write` also lets the recipient star, note, title, mark for refinement, trash and delete that work.
A work shared with you appears in your own history list, carrying a mark that says it is
somebody else's.

### Exporting a work (ddl-export, export-card, workpack)

| Flag | Contents |
|---|---|
| `ddl-export WORK_ID --output` / `-o` | Output file; without `-o` the JSON goes to standard output, and with it only the path (`path`) and the number of definitions (`plugins`) are printed. The `inku.ddl-export.v2` JSON contains the work's DDL and definitions and notes selected by saved locks |
| `export-card HASH_OR_UUID --out` / `-o` | The destination PNG path. A path ending in `/`, or an existing directory, receives the file as `inku-card-<the work's short hash>.png`. Any other path is written as the PNG file itself. Required. The sheet is 1080 wide and as tall as the drawing's shape and the headnote need |
| `export-card --no-seal` | Leave off the small `inku` mark printed on the sheet. By default it is printed |
| `export-card --include-title` / `--include-date` / `--include-model` | Add the work's title (above the headnote), its date, or the model name (in the footer). Each is left out by default |
| Watermark flags of `export-card` and `history png` | `--no-watermark` (omit the digital watermark metadata), `--watermark-visible` (also draw a subtle signature in a corner of the picture), `--watermark-author NAME` (an author name for the watermark), `--watermark-include-work-id`, `--watermark-include-created-at`, `--watermark-include-export-kind` (put the work ID, the saved time, or the export kind in the watermark; each is left out by default). The drawing's hash is in the watermark by default |
| `workpack export WORK_ID [WORK_ID ...] -o PATH` | Export works selected by ID or unique ID prefix to a file or directory |
| `workpack plan FILE` | Preview import counts and titles without saving works |
| `workpack import FILE` | Import works from a pack without an interactive confirmation |

`HASH_OR_UUID` is the last four or more characters of the work's history hash, or the work's full UUID. The first characters of a UUID are not accepted.

    uv run inku-cli ddl-export WORK_ID -o work.ddl.json
    uv run inku-cli paint --input-mode ddl --file work.ddl.json
    uv run inku-cli export-card HASH_OR_UUID -o ./cards/
    uv run inku-cli workpack export WORK_ID -o ./packs/
    uv run inku-cli workpack plan work.inkupack
    uv run inku-cli workpack import work.inkupack

Use `workpack plan` to inspect a pack before importing it. Packs are limited to 256 MiB. When exporting to a directory, one work is named `inku-<first 12 ID characters>-<saved time>.inkupack`; multiple works use `inku-works-<current time>.inkupack`.

### Preparing README samples

Give `export-animation WORK_ID [WORK_ID ...] -o PATH` distinct work UUIDs or unique prefixes in playback order. Without `--format {gif,apng}`, the extension selects GIF for `.gif` and APNG for `.png` or `.apng`. Specify the format for other extensions. Use `--height PX` for frame height and `--hold SECONDS` for the time per frame.

- One work is drawn line by line. Use `--no-ddl` to hide the DDL and `--replay {restart,reverse,once}` to choose playback.
- For several works, choose a transition with `--pattern {cut,crossfade,fade_white,slide}`.

The JSON output lists full work IDs in order, the path, byte count and format. For one work it also reports whether the SVG matches the saved SVG and how compilation went. `history show --part caption` returns the work ID, title, description, models, color catalog, seed (a string), versions, build number and canvas aspect. Missing values are `null`.

This example pairs a work with a child drawn with a different tool. `refine perform` saves the child to history. Replace `CHILD_ID` with the `history_id` printed after `Saved:`. The lineage tree shows `work=` and the first eight characters of the work ID beside the node ID for visible works only.

    uv run inku-cli history png WORK_ID --size 1000 -o sample.png
    uv run inku-cli history show WORK_ID --part caption
    uv run inku-cli export-animation WORK_ID --height 480 --no-ddl -o lines.gif
    uv run inku-cli refine perform WORK_ID --kind tool --all-tools etching -o ./samples
    uv run inku-cli lineage show WORK_ID
    uv run inku-cli export-animation WORK_ID CHILD_ID --hold 1 --pattern crossfade -o pair.apng

`--all-tools WORD` accepts a tool key or its Japanese or English name. It cannot be combined with `--tool`, `--index`, `--mode per_sentence` or `--list`.

### Waiting for a render slot

When the Server's render slots are full (503 `render capacity is full`), `export-animation`, `refine perform` with `--kind tool`, `ground`, `arrangement` or `fit`, and `replay` wait as `Retry-After` says and send the request again. They wait up to 60 seconds from the first 503 and print one line on standard error. If no slot frees in that time, they report the 503 and exit. `paint`, `batch` and saving a work are never sent again.

## Plugins and reference

| Command | Contents |
|---|---|
| `plugin list` | Report loaded and rejected v2 packages, namespaces, versions, and rejection reasons as JSON |
| `plugin validate FILE` | Send a local v2 JSON or zip to the administration API for all three checks. A JSON file may be up to 1,000,000 characters and a zip up to 16 MiB |
| `plugin preview FILE` | Draw a local plugin file without installing it, writing SVGs and an `index.html` to view them side by side (below) |
| `reference [--md \| --json] [-o FILE]` | A machine-generated dump of the implementation vocabulary and constant tables. Markdown by default |

`plugin validate` requires an administrator session; `plugin list`, `plugin preview` and `reference` run under any signed-in session.

`plugin preview` is a test drawing for authors to see how their words look ([PLUGIN §3.10](../../PLUGIN.md)). FILE may be a v2 package (`package.json` or a zip), a single v2 definition, or a v2 DDL export; its definitions are passed to that drawing only, as loading an export file does, and drawn through `/api/compose`. Nothing is installed on the Server.

| Flag | Contents |
|---|---|
| `--ddl TEXT` / `--ddl-file FILE` | DDL to draw. Without it each word's example (in `--lang`) is drawn; a word without one is drawn by its primary name alone (`{name}.` in en, `｛名｝。` in ja), an object is placed (`Place {name}.` in en, `｛名｝を置く。` in ja), and a word with no name in `--lang` stops the command; an export file draws its own DDL |
| `--before TEXT` | DDL put before each drawing's DDL, such as a ground (`Washi.`) |
| `--lang {ja,en}` | Language of the examples and notes; `ja` by default |
| `--seed SEED` | Composition seed; repeat for more. 1 2 3 4 by default |
| `--out-dir DIR` | Where the SVGs and `index.html` go; `plugin-preview` by default |
| `--png` | Also write PNGs; needs the shared core wheel |
| `--canvas-aspect ID` / `--color-catalog ID` | Canvas aspect and color catalog |
| `--strict` | Exit 1 when any drawing reports diagnostics |

Each drawing prints one line: the word, seed, outcome (`ok`, `diagnostics`, `failed`), the number of figure instructions (and those inside objects), and the diagnostic reasons. The exit code is 1 when any drawing could not be made.

    uv run inku-cli plugin preview docs/plugins/akikusa-nihonga.zip --lang en --before Washi.
    uv run inku-cli plugin preview my-word.json --ddl 'Place a side length 0.3 {stone} at "right edge" (horizontal 2/3 to 1, vertical 1/3 to 2/3).' --seed 1 --seed 2 --png

## Colophon

    uv run inku-cli colophon ITEM_ID --language en --dry-run

A vision-capable model reads one branch, from the origin to the target work, in the first person and in generation order. By default the signed colophon is appended and stored; `--dry-run` prints to stdout without saving. `--vision-model` chooses the reader (`--model` is the legacy alias). `--language` defaults to `ja`. `--json` prints the whole response, and `--output FILE` also writes the recitation body to a UTF-8 file.

The colophon is neither an evaluation nor a selection command. It must not be connected to painting, refinement, or branch choice.

## Administration

| Command | Contents |
|---|---|
| `user list / create / update / delete` | Manage user accounts |
| `group list / create / update / delete` | Manage user groups |
| `config show` | Show the server's system settings |
| `config update` | Update the server's system settings |
| `single-user show` | Show which account a single-user server opens as, and who else could |
| `single-user set USER_ID` | Move it to another account, which must hold `admins` |

`user` requires a session in `admins` or `leaders`. A member of `leaders` who is not in `admins` sees, creates, changes and deletes only accounts of their own user group, and can give them only the `users` permission group. `group list` is open to both; `group create`, `group update` and `group delete` need `admins`. `group delete` is refused with 409 while accounts still belong to the group, and it also removes the group's sharing grants. `config` requires one in `admins`. `single-user` needs an `admins` session; `single-user set` is refused with 400 when single-user mode is off, or when the account does not exist or does not hold `admins`. `user create` takes the permission groups as `--permission-group {users,leaders,admins}`, which may be repeated. Existing limits, log retention policy, and DB backup settings are `config` subjects. Painting concurrency has no dedicated flags; set it with `api PUT /api/settings/render-concurrency` and read the `render_concurrency` field of `api GET /api/settings/status` (see [Server Configuration §2.3](server-configuration.md#23-artifacts-and-concurrency)).

### user flags

| Flag | Contents |
|---|---|
| `user create --group-id ID` | Put the new account into a user group |
| `user update --username` | Change the user name |
| `user update --email` | Change the email address |
| `user update --password` | Change the password. This works only when an `admins` member resets another account; every other change needs the current password, which this command cannot send, so use `api PATCH /api/users/ID --data '{"password":…,"current_password":…}'` |
| `user update --permission-group {users,leaders,admins}` | Replace the permission groups; repeat to grant several |
| `user update --group-id ID` | Change the user group the account belongs to. To take the account out of its group, send `{"group_id": null}` with `api PATCH /api/users/ID` |
| `user delete --cascade` | Also delete the account's generation history. Without it, an account that has history is not deleted, and the server answers 409. The account's lineage nodes are deleted either way. It is also refused with 409 when another account's lineage or colophon depends on this account's works, or when no administrator would be left |

### config update flags

Of the nine render limits, the four current ones (`max_expanded_primitives`, `max_expanded_per_instruction`, `max_instructions`, `schema_count_max`) are enforced as ceilings on the work. The other five (`literal_count_threshold`, `represented_count_min`, `represented_count_max`, `ddl_count_max`, `ddl_count_max_grid`) are legacy values kept for saved works, and they do not rewrite counts.

| Flag | Contents |
|---|---|
| `--local-auth true\|false` | Local sign-in cannot be turned off, so only `true` is accepted. `false` is refused with 409. Omitted, it is left unchanged |
| `--backup-interval N` | The interval between automatic DB backups, in days (1 to 365). Omitted, it is left unchanged. [Server Configuration §8](server-configuration.md#8-backup-and-recovery) |
| `--backup-generations N` | The number of automatic DB backup generations to keep (1 to 100). Each time a new automatic backup is made, older ones beyond this count are deleted |
| `--log-retention-days N` | The number of days logs are kept (1 to 3650). [Server Configuration §9](server-configuration.md#9-logs) |
| `--log-retention-enabled true\|false` | Enable or disable log retention |
| `--log-compress true\|false` | Compress log files |
| `--limit-max-expanded-primitives N` | The maximum number of primitive marks per work. When a sentence would pass it, a plain repeated figure is drawn up to the number that still fits, and anything else is left out; the work's diagnostics name the sentence. The DDL text is not changed |
| `--limit-max-expanded-per-instruction N` | The maximum number of primitive marks per template. It applies inside the per-work ceiling |
| `--limit-max-instructions N` | The maximum number of object templates per work. A compiler resource ceiling |
| `--limit-literal-count-threshold N` | A legacy value. The current pipeline does not replace counts with bands |
| `--limit-represented-count-min N` | A legacy value, kept for saved works |
| `--limit-represented-count-max N` | A legacy value. It is normalized against the literal count threshold |
| `--limit-ddl-count-max N` | A legacy value. The current pipeline does not rewrite counts with it |
| `--limit-ddl-count-max-grid N` | A legacy value, kept for saved works |
| `--limit-max-generated-svg-mib N` | The safety ceiling, in MiB, for saving newly generated SVG. 1 to 32; outside that the CLI refuses before sending (the Server's default is 12). It is not a mark budget and is not recorded on works, so `paint --limits` does not take it |
| `--limit-schema-count-max N` | The largest count one arrangement may draw. A higher count is handled as above; the number in the DDL text is not changed |
| `--limits-reset` | Put every render limit back to its default. Other `--limit-*` flags are ignored |

## Calling any public API

APIs without a dedicated command are reached through api. It accepts only relative paths under /api/... or /health and refuses forwarding to another host.

    uv run inku-cli api GET /api/color-catalogs
    uv run inku-cli api GET /api/history --query limit=20 --query starred=true
    # Read only your works from the specified batch (there is a flag for it)
    uv run inku-cli history --batch-run-id RUN_ID
    uv run inku-cli api PATCH /api/auth/me/settings --data '{"ui_theme":"dark"}'
    uv run inku-cli api POST /api/history/trash --file ids.json
    uv run inku-cli api DELETE /api/history --header X-Inku-Confirm=permanent-delete-trash
    uv run inku-cli api GET /api/history/WORK_ID/svg --query profile=editable --output work.svg

--data and --file are mutually exclusive. Non-JSON responses can be written with --output. Endpoints that need no authentication accept --no-auth.

Permissions match the GUI. A member holding only `users` reaches their own works and settings **plus the works shared with them**; `leaders` manages the members of the same group and reaches **their own organisation's works**; `admins` reaches server settings, all users, the aggregate unread-word ledger, and **every work**. Calls outside the permission groups return 403, and calls without a session return 401. **A write naming a work you cannot see answers 404, or a count of zero, rather than 403** — a 403 would confirm that the work exists.

When retrying a write API, passing the same Idempotency-Key prevents a work and its lineage from being saved twice.

    uv run inku-cli api POST /api/history --file work.json --header Idempotency-Key=import-20260715-001

### Continuing after a render capacity 503

If `paint` ends with a 503 `render capacity is full` whose message names an `execution_id`, run `inku-cli execution perform EXECUTION_ID` with that ID. Do not resubmit the original request. That starts a new run and calls the AI again. The CLI does not resubmit such a request automatically. `execution perform` prints JSON. If the original request omitted `--save-history`, read the drawing from `result.svg` in that JSON. A failed `batch` line names no `execution_id`; draw that line again.

### Continuing after a 409 approval / author-edit response

When `paint` / `batch` returns 409 with `pipeline_patch_approval_required` or `pipeline_author_action_required`, do not submit the generation again; continue the stopped run with `execution`. The end of the 409 message names the target `variation_id`, `execution_id` and `revision` and points at `inku-cli execution show VARIATION_ID` (copied from `detail.current_view` and `pipeline_variation_id` / `pipeline_execution_id`). Replace `VARIATION_ID`, `EXECUTION_ID`, and `REVISION` below with those values, or with `variation_id`, `execution_id`, and `authority.revision` from the latest view. Keep the revision as a decimal string. Each `execution` command sends the one pipeline call the Web's matching button sends; the CLI adds nothing to it.

```sh
uv run inku-cli execution show VARIATION_ID
```

Act only after `busy` becomes false (`--wait`, which every `execution` command takes, polls until it does and then prints). For `phase.tag=awaiting_patch_approval`, read the current `document.source` and `phase.candidate.source` / `phase.patch`. Only if you accept it, copy `phase.proposal_digest` into `DIGEST` and submit:

```sh
uv run inku-cli execution approve EXECUTION_ID --revision REVISION --digest DIGEST
```

To decline and edit yourself, send `execution decline EXECUTION_ID --digest DIGEST`, then read the latest view. To edit in `needs_user_edit` or a similar author-edit state, revise the full DDL from `document.source` when a document exists, or author the full DDL when it does not. Save it as a UTF-8 file (`-` reads standard input) and send:

```sh
uv run inku-cli execution edit EXECUTION_ID --revision REVISION --file author.ddl
uv run inku-cli execution show VARIATION_ID
```

If the edit response returns a new variation / execution, use those IDs from then on. Repeat `show` at intervals (or use `--wait`) until `busy=false`, `phase.tag=score_ready`, and `delivery` is present before performing. Check the same conditions after approval too.

```sh
uv run inku-cli execution perform EXECUTION_ID --wait
```

Wait until `busy=false` and `result` is present, then inspect the completed result. Return to the relevant steps if approval or editing is required again; stop for `failed` / `cancelled` (to stop a run yourself, `execution cancel EXECUTION_ID`). For a 409 `authority_conflict` / `stale_result`, reread the latest view with `execution show` instead of resending an old revision or digest. Approval, editing, and performance operate on an execution belonging to the same signed-in user.


## Commands for autonomous operation and quality improvement

These commands serve automated painting, evaluation, and the autonomous refinement loop that walks the lineage tree. The procedure itself lives in `inku-cli AI Autonomous Operation & Testing Reference`.

### 1. Lineage

Show a work's derivation tree.

* **Show the lineage tree**:
  ```sh
  uv run inku-cli lineage show WORK_ID --depth 3
  ```
  Prints the parent and child relations around the given work id as a text tree. `--json` prints the raw JSON instead. `--depth` is how many generations of descendants to follow (default 2), and `--limit` the largest number of nodes to read, 1 to 200 (default 200). Name the work by its UUID, in full or by a unique prefix, or by a full lineage node ID.

### 2. Refinement and derived works

Attach an existing work as the parent node and produce a local option, saved into the lineage.

* **Generate a refinement option**:
  ```sh
  uv run inku-cli refine perform WORK_ID --kind layout -o ./refinements --png
  ```
  `--kind` takes `layout` (composition), `color` (color catalog), `arrangement` (color arrangement), `ground`, `tool` or `fit` (fit onto another paper); the option is painted and stored on the server. With `-o` it is also written locally, with a PNG when `--png` is written (`--png` does nothing without `-o`). As in the web refinements, both draw from the work's saved instructions (DDL) and do not read the description again: `layout` chooses the instructions' ranges again under a new composition seed, and `color` draws the saved Score in another color catalog, which the CLI picks at random. A work whose DDL was edited is refined the same way. The work's `Sketch from life` prose is carried over as it is, without running the layer again. `--no-save` leaves the option unsaved. The other four kinds are drawn by the Server from the saved work (plan, then render); the save is `POST /api/history` carrying the `derivation_metadata` (laws record included) the Server returned, as it came: the CLI writes none of its keys. `derivation_kind` is, in order, `color_arrangement_change`, `ground_change`, `tool_change` and `canvas_fit`. `wild` is sent only when `--wild` is written; the Server's default is off, also for a work drawn wild. The save is the same: the child of `arrangement`, `ground` and `tool` is drawn again by the Server when it is saved, so the `render_wild` of the saved body is true only when `--wild` is written (a parent drawn wild does not make the child wild). `fit` takes the parent's value at the Server.

  | `--kind` | Flags |
  |---|---|
  | `arrangement` | `--index N` (default: the plan's first), `--list` (print the plan and draw nothing) |
  | `ground` | `--material NAME` (required), `--list` |
  | `tool` | `--mode {uniform,per_sentence}` (default `uniform`), `--all-tools WORD` (one tool for every sentence), `--tool IDX=WORD` (repeatable), `--list`. If you specify neither tool option, the plan supplies the change at `--index` (default first). **The `--index` of `tool` changes at every call**: the Server makes the tool plan with a new seed each time, so the same number is another candidate. Pass the tools you saw with `--list` through `--tool IDX=WORD`. The `--index` of `arrangement` is stable |
  | `fit` | `--canvas-aspect ID` (required) |

  A flag of another kind is refused before anything is sent.
* **Save a manual option into the lineage**:
  ```sh
  uv run inku-cli refine save PARENT_NODE_ID --kind layout --file score.json --input-text "the description"
  ```
  `--kind` is `layout` or `color` only (the CLI rejects other values as an argument error; `arrangement`, `ground`, `tool` and `fit` need the derivation record `derivation_metadata` that the Server returns when drawing them, and the API also refuses them with 422, so save those with `refine perform --kind`). Imports a locally adjusted Score JSON straight into the server's history as a child attached to the given parent node. `--svg-file` attaches an SVG (omitted, the SVG is saved empty).

### 3. Model comparison (inspect)

Runs several models on the same description one after another and compares how each interprets it as DDL and performs it.

Future real-provider tests and comparisons use Sign in with ChatGPT / GPT-6.2-Sol as Primary and Gemini API (Cloud) / Gemma 4 31B IT as Secondary. Exclude NVIDIA NIM from targets, controls, fallbacks, and Vision evaluation. Follow the [AI testing procedure](cli-reference-for-ai.md) and stop on connection failure.

`inspect` takes these flags of `paint`: `--route`, `--composition`, `--placement`, `--sketch`, `--catalog-mode`, `--color-catalog`, `--catalog-id`, `--canvas-aspect`, `--instruction-lang`, `--ui-lang`, `--defaults`, `--render-seed` and `--composition-seed` (with none of them only the description and the model are sent). Only the model changes, through `--models`; nothing is saved or counted. Use `--defaults web` to compare under the Web's own conditions. The saved default model (`models --stage1-model`) does not apply to `inspect`; `--models` is required. `-o` is required: it receives `inspect-<model>.json` and `.svg` for each model and `inspection-summary.json`. A model that fails is recorded there with `"success": false`, and the exit code stays 0.

```sh
uv run inku-cli inspect "draw a blue line" --models "chatgpt:gpt-6.2-sol,gemini:gemma-4-31b-it" -o ./inspection --png
```

### 4. Feedback (review)

Reporting of words the interpreter could not read confidently.

* **Report an unread word**:
  ```sh
  uv run inku-cli review unread "usuzumi" --context "draw a circle on a pale ink ground"
  ```
  Reports the word and its context into the server's unread-word ledger.

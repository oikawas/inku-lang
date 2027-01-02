# inku-cli

Command line client for controlling an inku API server.

[日本語](README.ja.md)

## Connection settings

The default config is `~/.config/inku-cli/config.json` (the base directory follows `XDG_CONFIG_HOME` when set). Use a separate file
per server by setting `INKU_CLI_CONFIG`.

| Setting | Environment fallback | Purpose |
|---|---|---|
| `base_url` | `INKU_BASE_URL` | Server URL, including the scheme and port, with no trailing `/api` |
| `ca_file` | `INKU_CA_FILE` | PEM CA file used to verify the server certificate. A leading `~` is expanded |
| `timeout_seconds` | `INKU_CLI_TIMEOUT_SECONDS` | HTTP timeout in seconds when the config file does not exist (default `600`) |
| `color_catalog` | `INKU_COLOR_CATALOG` | Default server color catalog when the config file does not exist |

The config file takes precedence. Without a CA setting, Python uses its
normal certificate verification, including `SSL_CERT_FILE` if set. Note that
`inku-cli logout` deletes the entire config file (both the stored session token
and saved CLI settings). `inku-cli login` also saves the URL, the timeout and the
color catalog in force at that moment, and the CA file when one is set, so
changing those environment variables afterwards has no effect until the config
file is removed (`INKU_CA_FILE` still applies when no CA file was saved).

## Observe current drawing activity

`inku-cli activity` reports this account's live pipeline executions and batches as JSON.
An administrator can use `inku-cli activity --all` for all users and the
current server process's active render-slot count. Identified batch items show
their batch ID and line; new CLI batches supply those identifiers for both
description and DDL draws. Older clients and previously started image-folder
batches may not.
Registered batches also report their planned and completed counts, state, and
the time of their last heartbeat. An expired lease is not proof that the client
stopped. Observed drawings cover only the process answering the request;
unregistered older clients and work in other processes are not accounted for.

## Signing in, and when it is not needed

Most commands need a session: run `inku-cli login` once and it is stored.

A server in single-user mode (`INKU_SINGLE_USER=1`) belongs to one person and
answers an unauthenticated request as them, so every command works there
without logging in at all. Against any other server the commands still ask you
to log in first, and say so.

## Save generated drawings to normal history

Use `--save-history` with `paint` or `batch` when benchmark outputs should be
available later through the regular server history UI/API:

For future real-provider tests and comparisons, explicitly select Primary,
Sign in with ChatGPT / GPT-6.2-Sol (`chatgpt:gpt-6.2-sol`), or Secondary, Gemini API
(Cloud) / Gemma 4 31B IT (`gemini:gemma-4-31b-it`). Exclude NVIDIA NIM from
targets, controls, fallbacks, and Vision evaluation. Stop if the chosen
connection fails. The [AI testing reference](../manual/en/cli-reference-for-ai.md)
describes the procedure.

```sh
inku-cli paint "緑の弧を右上に置く" --stage1-model chatgpt:gpt-6.2-sol --save-history
```

To render from already-normalized DDL, bypass Stage 1 and draw the text as
written. A DDL without holes is sent to no model. A DDL with holes asks the
configured model (`--stage1-model` or the saved one) to complete them. A
suggested completion stops the run for the author's approval; if completion
fails, the DDL is drawn as written. In either case, the CLI records, writes and
prints no model for a DDL input: the saved work, the `--out-dir` JSON and the
summary all leave the model and provider empty.

```sh
inku-cli paint "白い背景に黒い線を一本引く。" --input-mode ddl --save-history
```

## Draw from an image

`paint --image PATH` draws from an image the way the web image tab does. The
Vision model (`--vision-model`, or the one saved with `models --vision-model`)
writes the DDL in the language of `--instruction-lang` (default `auto`, which
uses `--ui-lang`, or Japanese when that is not given), and the paper follows
the image unless `--canvas-aspect` names one. The server keeps the image in memory for the run
and never saves it. `--provenance TEXT` (or `--provenance-file PATH`) gives the
image's source note: it is kept with the work apart from the description and
is never sent to the models. Add `--save-history` to add the work to the
server's history database; without it nothing is saved.

```sh
inku-cli paint --image photo.jpg --provenance "2026年10月 京都・鴨川で撮影" --vision-model chatgpt:gpt-6.2-sol --save-history -o ./out --png
```

An image run takes no description, `--input-mode`, sketch (`--sketch`,
`--sketch-text`), `--route`, `--composition`, `--placement`, `--kotei`,
`--wild`, `--stage1-model`, `--parent`, `--derivation-kind`, `--auto-title`,
`--no-count-generation`, `--display-label`, `--composition-form`, `--main-law`
or `--thesis`, and refuses them.

## List history, with or without the drawings

`history` returns each work's whole SVG by default, which is what makes it
usable for anything that needs the picture. A listing of 21 works is about
23.5 MB that way, and 163 KB without them, so pass `--no-svg` when the
listing is being read for its metadata:

```sh
inku-cli history --limit 21                 # every work carries its drawing
inku-cli history --limit 21 --no-svg        # svg comes back as an empty string
```

The `svg` key is present either way. `--no-svg` empties it rather than removing
it, so a reader that expects the field still finds it.

When the question is only whether the listing changed at all, `history state`
answers it in a few hundred bytes: how many works there are, and the `newest_at` and
`newest_id` of the newest one. It reads no drawing, so it costs the same whether the
gallery holds twenty works or two thousand:

```sh
inku-cli history state
inku-cli history state --bytes             # the answer, wrapped in its own wire size
```

Both `newest_at` and `newest_id` are reported because two works saved inside the same
millisecond share a `newest_at`; without the id the second one would go unnoticed.

## Share one work with someone else

By default a work is visible to whoever made it. What an admin or a group leader
can reach beyond that is decided by their permission group; anything else has to
be given away one work at a time:

```sh
inku-cli history share <item_id> --to-user <user_id> --permission read
inku-cli history share <item_id> --to-group <group_id> --permission write
inku-cli history unshare <item_id> --to-user <user_id>
inku-cli history acl <item_id>
inku-cli history peers                     # the members of your own organisation, with their IDs
```

`read` lets them open the work; `write` also lets them star, trash and delete it.
Only the owner and an admin may share — being able to read a work is not
permission to hand it on. Sharing takes an ID; `history peers` is where to find
one, and it answers with your own organisation only. The full member directory
stays where it was, readable by a member manager.

A work you can read can be refined, and the child work keeps the connection
rather than copying anything: `inku-cli refine perform <their_item_id> …` records their
work as your work's parent. In `inku-cli lineage show`, a parent you cannot read
prints as `[Private]` rather than `[Deleted]` — it still exists, and its owner
can still give it to you.

## Hand a single-user server to a different account

On a server in single-user mode, one account is the one it opens as. It can be
moved, and the move takes effect at the next automatic login rather than
throwing out the session doing the moving:

```sh
inku-cli single-user show          # who it opens as, and who else could
inku-cli single-user set <user_id> # move it; the account must hold `admins`
```

## Export saved history by render hash

`history-export` selects drawings stored in the server history DB by render hash suffix and writes a review bundle:

```sh
inku-cli history-export F3DE HH45 --out-dir cli/out/review-set
inku-cli history-export --from F3DE --to HH45 --out-dir cli/out/review-set
```

The output directory contains:

- `contact-sheet.png`: a PNG contact sheet for visual review.
- `summary.json`: aggregate metrics and `ai_evaluation.items` for AI-assisted evaluation.
- `items/*.json`: one full history JSON per selected drawing.
- `items/*.svg` and `items/*.png`: per-drawing source SVG and rendered PNG.

The JSON, SVG and PNG files already in `items/` are deleted before the new ones are written. The command needs the core wheel (`inku_render`) and stops before writing anything without it.

Hash suffixes are matched against `render_hash_short` or the trailing characters of `render_hash`. If a suffix is ambiguous, use more characters.

## Test a Score with a local core

`render-local` is a testing tool for comparing core changes on the same Score.
It needs the checkout's pinned Rust toolchain and cached dependencies, and builds
incrementally offline on every invocation. It requires no server or login.

```sh
inku-cli render-local --from-work-file cli/out/review-set/items/001-F3DE.json --core-root /path/to/product-copy --output test.svg
inku-cli render-local --file score.json --color-map colors.json --catalog-id sea_stone --render-seed 6902696091315693 --canvas-aspect square --canvas-height 1000 --svg-profile display --no-wild --output test.svg --png test.png
```

`--core-root` defaults to the checkout containing this CLI. A directory extracted
with `git archive` works too; the selected checkout's sources are never edited, and build output goes under its `core/target`.
The exported-work input inherits the recorded render conditions and compares the
saved SVG automatically. Score input uses core default colors when `--color-map`
is absent. `--compare-svg` adds a file comparison. Resource-aware Scores keep
their recorded hard policy. Each of the four `--limits` replay caps (given or inherited from the work) replaces the operational budget for its dimension, up to the recorded hard policy, so it can raise the budget as well as lower it.
The command writes JSON to stdout with paths, SVG byte count and SHA256, separate
build/render/raster times, core provenance, conditions and comparison results.
Build progress goes to stderr. PNG uses the selected core's rasterizer.

## Write one work as a shareable card

`export-card` asks the server to typeset one work as a single sheet — the picture,
the headnote, the last four digits of its seed, and a small `inku` mark — and saves
the PNG:

```sh
inku-cli export-card F3DE --out cli/out/cards/
inku-cli export-card F3DE --out one-sheet.png --no-seal --include-title --include-date
inku-cli export-card 0190a1b2-3c4d-4e5f-8a6b-7c8d9e0f1a2b --out cli/out/cards/
```

The sheet is 1080 wide and as tall as the picture's own shape and the headnote
make it. `--no-seal` leaves the `inku` mark off — the sheet is otherwise
unchanged, so the picture and the headnote sit where they always do.
`--include-title`, `--include-date` and `--include-model` add the work's title
(above the headnote), its date and the model name (in the footer); each is left
out by default. The watermark flags (`--no-watermark`, `--watermark-visible`,
`--watermark-author`, `--watermark-include-work-id`,
`--watermark-include-created-at`, `--watermark-include-export-kind`) work as they
do for `history png`.

The typesetting happens on the server, with a font that ships beside it, so the
same work becomes the same sheet from the CLI, the web export, and any other
machine. A work whose headnote is empty still produces a card; the picture simply
takes the room the text would have used.

Name the work by a hash suffix, which resolves the same way as in
`history-export`, or by its full UUID. The first characters of a UUID are not
accepted here, because they look like a hash suffix.

## Adjust the render limits

Nine render-limit numbers plus the generated-SVG ceiling can be saved, and four of the render limits decide how many marks a work may carry. They are not performance
tuning — they decide how many lines get drawn, so they change the picture. They
are stored on the server, so `config` reads and writes them:

```sh
inku-cli config show
inku-cli config update --limit-schema-count-max 1500
inku-cli config update --limit-max-expanded-primitives 900 --limit-max-expanded-per-instruction 480
inku-cli config update --limits-reset
```

Only the flags given are sent; the server merges them over what is stored. A set
that contradicts itself is **rounded down, not rejected** — asking for a
represented band above the literal threshold lowers the band — and the response
is the set that actually took effect, so read it rather than assuming the
request was honoured.

The table lists each limit flag and what it changes:

| flag | what changes |
|---|---|
| `--limit-max-expanded-primitives` | marks per work; a sentence that would pass it is drawn up to the number that still fits when it is a plain repeated figure, and left out otherwise |
| `--limit-max-expanded-per-instruction` | marks one instruction may expand to |
| `--limit-max-instructions` | maximum object templates per work; a compiler resource ceiling |
| `--limit-literal-count-threshold` | legacy; kept for saved works, does not replace counts with bands in the current pipeline |
| `--limit-represented-count-min` / `-max` | legacy; the two ends of the represented band, kept for saved works; `-max` is normalized against the literal threshold |
| `--limit-ddl-count-max` | legacy; not a count-rewriting rule in the current pipeline |
| `--limit-ddl-count-max-grid` | legacy; kept for saved works, does not rewrite counts |
| `--limit-schema-count-max` | largest count one arrangement may draw (default 2000); the number in the DDL text is not changed |
| `--limit-max-generated-svg-mib` | largest SVG a fresh render may produce, in MiB (1 to 32, default 12); safety ceiling for saving new works, not recorded on works and not accepted by `paint --limits` |

In the normal pipeline only the four current ceilings (`--limit-max-expanded-primitives`,
`--limit-max-expanded-per-instruction`, `--limit-max-instructions` and
`--limit-schema-count-max`) are applied, to the compiler's resource policy; the other five
do not rewrite counts (see
[Server Configuration §5.1](../manual/en/server-configuration.md#51-limits)).
The values are recorded on every work in `history.render_limits`,
so a drawing made under one configuration can still be told apart from the same
description drawn under another. A work saved before this column existed carries
no value at all, which is not the same as carrying the defaults.

## Resume a drawing with execution perform

If `paint` ends with a 503 `render capacity is full` whose message names an `execution_id`, run `inku-cli execution perform EXECUTION_ID` with that ID. Do not resubmit the original request. That starts a new run and calls the AI again. The CLI never resubmits it automatically. `execution perform` prints JSON. If the original request omitted `--save-history`, read the drawing from `result.svg` in that JSON. A failed `batch` line names no `execution_id`; draw that line again.

## Command Line Help Reference

<!-- HELP_START -->

### `inku-cli`

```
usage: inku-cli [-h]
                {login,logout,me,activity,models,paint,batch,contact-sheet,rasterize,measure-raster,analyze,ddl-compare,reposition,ddl-export,render-score,replay,render-local,demo-instruction,history,unread-words,history-export,export-card,export-animation,watermark-inspect,api,plugin,reference,version,onpu,workpack,lineage,colophon,execution,refine,inspect,review,user,single-user,group,config}
                ...

Control an inku API server from the command line

positional arguments:
  {login,logout,me,activity,models,paint,batch,contact-sheet,rasterize,measure-raster,analyze,ddl-compare,reposition,ddl-export,render-score,replay,render-local,demo-instruction,history,unread-words,history-export,export-card,export-animation,watermark-inspect,api,plugin,reference,version,onpu,workpack,lineage,colophon,execution,refine,inspect,review,user,single-user,group,config}
    login               log in and store an API session
    logout              log out and remove the stored config file (session and
                        saved CLI settings)
    me                  show the current logged-in user
    activity            show pipeline executions, batches and render slots
    models              show or set CLI default LLM and Vision models (the
                        saved model is used by paint and batch, and its Vision
                        model by paint --image and colophon; other commands
                        take a flag or the Server's default)
    paint               generate one drawing
    batch               generate drawings from a prompt list
    contact-sheet       create a contact sheet from PNG files in a directory
    rasterize           rasterize a directory of SVG files to PNG
    measure-raster      count the ink of PNG files at the width they already
                        have
    analyze             analyze generated PNG/JSON outputs
    ddl-compare         compare normalized DDL artifacts side by side
    reposition          place quoted phrases again in a child work
    ddl-export          export a saved work's DDL with the plugin definitions
                        it names (read back with paint --input-mode ddl
                        --file)
    render-score        render a Score JSON object without Stage 1 or Stage 2
    replay              draw a saved work again with today's engine and
                        compare it with the saved picture, as the web's Replay
                        does
    render-local        test a checkout's core by rendering Score locally,
                        without a server
    demo-instruction    generate one demo prompt from a seed phrase
    history             list history items
    unread-words        report words the interpreter could not confidently
                        read
    history-export      export history items by hash for benchmark review
    export-card         write one work as a shareable card: the picture in its
                        own shape, with the headnote and seal under it
    export-animation    animate one work line by line or several works in
                        order
    watermark-inspect   read and verify the inku electronic watermark embedded
                        in an SVG or PNG file (up to 64 MiB; needs the
                        inku_render core wheel)
    api                 call any public inku HTTP API endpoint with the stored
                        session
    plugin              inspect and validate DDL plugin packages
    reference           dump implementation vocabulary and constant tables
                        (read-only mirror)
    version             show CLI and server version/build information
    onpu                export a saved work's Onpu JSON
    workpack            export, preview or import a work pack
    lineage             show or control the lineage of a work
    colophon            recite one root-to-target lineage branch as an append-
                        only reading
    execution           continue a run after a 409 from paint or batch, or a
                        render capacity 503 with an execution ID
    refine              refine an existing work
    inspect             run several models one after another on the same
                        description and compare their DDL and drawings
    review              submit unread-word feedback
    user                manage user accounts
    single-user         show or move the account this server opens as
    group               manage user groups
    config              manage system settings

options:
  -h, --help            show this help message and exit

```

### `inku-cli login`

```
usage: inku-cli login [-h] [--base-url BASE_URL]
                      [--timeout-seconds TIMEOUT_SECONDS] --username USERNAME
                      [--password PASSWORD]

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --username USERNAME, -u USERNAME
                        account name to log in as
  --password PASSWORD, -p PASSWORD
                        account password; if omitted, it is asked for without
                        echoing

```

### `inku-cli logout`

```
usage: inku-cli logout [-h] [--base-url BASE_URL]
                       [--timeout-seconds TIMEOUT_SECONDS]

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)

```

### `inku-cli me`

```
usage: inku-cli me [-h] [--base-url BASE_URL]
                   [--timeout-seconds TIMEOUT_SECONDS]

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)

```

### `inku-cli activity`

```
usage: inku-cli activity [-h] [--base-url BASE_URL]
                         [--timeout-seconds TIMEOUT_SECONDS] [--all]

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --all                 show all users and render-slot count (administrator
                        only)

```

### `inku-cli models`

```
usage: inku-cli models [-h] [--base-url BASE_URL]
                       [--timeout-seconds TIMEOUT_SECONDS]
                       [--stage1-model STAGE1_MODEL]
                       [--vision-model VISION_MODEL]
                       [--color-catalog COLOR_CATALOG] [--list]
                       [--purpose {drawing,vision}]

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --stage1-model STAGE1_MODEL
                        save the default model, used for Stage 1 and Stage 2
                        by paint and batch (inspect names its models with
                        --models; other commands take a flag or the Server's
                        default). Checked with the Server first: an unreadable
                        reference or an unknown provider is not saved, and a
                        model missing from the list is saved with a warning
  --vision-model VISION_MODEL
                        save the default Vision model, used by paint --image
                        and colophon when --vision-model is not written
                        (without one, the Server uses your Vision model from
                        the Web settings). Checked with the Server as
                        --stage1-model is
  --color-catalog COLOR_CATALOG
                        save the default server color catalog (used by paint,
                        batch, render-score without --from-work, analyze
                        --replay, and inspect with paint flags)
  --list                also print the models this Server offers you
                        (provider:model, and whether it can be used now), from
                        GET /api/models
  --purpose {drawing,vision}
                        with --list: show one of the two selections, which
                        share the same published models

```

### `inku-cli paint`

```
usage: inku-cli paint [-h] [--base-url BASE_URL]
                      [--timeout-seconds TIMEOUT_SECONDS] [--file FILE]
                      [--image PATH] [--provenance TEXT]
                      [--provenance-file PATH] [--vision-model VISION_MODEL]
                      [--out-dir OUT_DIR] [--prefix PREFIX] [--png]
                      [--svg-profile {display,editable,compat,live}]
                      [--input-mode {paint,ddl}] [--stage1-model STAGE1_MODEL]
                      [--history-input HISTORY_INPUT]
                      [--catalog-id CATALOG_ID]
                      [--color-catalog COLOR_CATALOG] [--canvas-aspect ID]
                      [--render-seed RENDER_SEED]
                      [--composition-seed COMPOSITION_SEED] [--sketch]
                      [--sketch-text SKETCH_TEXT]
                      [--route {stages,read_and_draw}]
                      [--composition {off,on}] [--placement {numbers,words}]
                      [--kotei {off,on}] [--wild]
                      [--limits KEY=VALUE [KEY=VALUE ...]]
                      [--catalog-mode {fixed,auto,random}]
                      [--instruction-lang {auto,ja,en}] [--ui-lang UI_LANG]
                      [--save-history]
                      [--save-artifacts | --no-save-artifacts]
                      [--defaults {none,web}] [--like WORK_ID] [--auto-title]
                      [--no-count-generation] [--display-label TEXT]
                      [--note TEXT]
                      [--composition-form {one_corner,all_over,bands,dividing_line,grid,flock_and_stray,unequal_triangle}]
                      [--main-law {B1,B2,B3,B4,B5,B6,B7,B8,B9,B10,B12,B15,C1,C2,C3,C4,C5,C6}]
                      [--thesis TEXT] [--parent WORK_ID]
                      [--derivation-kind {description_edit,model_comparison,language_comparison,canvas_aspect_change}]
                      [--no-progress] [--full-json]
                      [text]

positional arguments:
  text                  the description to draw

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --file FILE, -f FILE  read the description from a UTF-8 file, or '-'
  --image PATH          draw from this image instead of a description, as the
                        web image tab does: the DDL language follows
                        --instruction-lang (auto uses --ui-lang or Japanese),
                        and the paper follows the image unless --canvas-aspect
                        names one; the server holds the image in memory only
                        and never saves it
  --provenance TEXT     with --image: the source note of the image (where it
                        came from), kept with the work apart from the
                        description and never sent to the models
  --provenance-file PATH
                        with --image: read the source note from a UTF-8 file,
                        or '-'
  --vision-model VISION_MODEL
                        with --image: the Vision model that writes the DDL
                        (default: the CLI Vision setting; without one, the
                        Server uses your Vision model from the Web settings)
  --out-dir OUT_DIR, -o OUT_DIR
                        directory for JSON/SVG/PNG outputs
  --prefix PREFIX       output filename prefix
  --png                 also render PNG output when --out-dir is set
  --svg-profile {display,editable,compat,live}
                        SVG output profile for saved files; editable targets
                        SVG-native editors, compat is a filter-free flat
                        vector fallback, live keeps editable's groups with the
                        display appearance for performing the work in time
  --input-mode {paint,ddl}
                        paint: a natural-language description through Stage 1;
                        ddl: normalized DDL directly through Stage 2/render
                        (batch: each line is one DDL, and a title line is
                        skipped)
  --stage1-model STAGE1_MODEL
                        model for both stages; default: the model saved by
                        models
  --history-input HISTORY_INPUT
                        input text recorded for this work in history when it
                        is saved, in place of the description; the description
                        still draws the work. In batch, the same text is used
                        for every line
  --catalog-id CATALOG_ID
                        color catalog id (legacy alias)
  --color-catalog COLOR_CATALOG
                        server color catalog id for renderer and benchmark
                        tracing
  --canvas-aspect ID    canvas shape id, one of the ids GET
                        /api/pipeline/canvas-formats lists (for example
                        square, golden, a4, wide); the Server refuses an id it
                        does not know (unknown_canvas_format). With --image:
                        the paper, instead of the one nearest the image
  --render-seed RENDER_SEED
                        renderer performance seed for reproducible replay
  --composition-seed COMPOSITION_SEED
                        seed for where the marks are placed; without it the
                        placement follows --render-seed
  --sketch              run the sketch before Stage 1: it supplements the
                        extent of place and the seasonal or time-of-day light
                        beside the description; the Server default is off. The
                        Web UI uses the user's saved settings, which are on
                        for a new user, so pass --defaults web (or --sketch)
                        to draw the same way
  --sketch-text SKETCH_TEXT
                        use this sketch text as it stands instead of asking
                        for one (replay of a saved or hand-edited sketch)
  --route {stages,read_and_draw}
                        how a description is drawn: stages (the Server's
                        default) or read_and_draw (read from the speaker's
                        eye, written as DDL and corrected once beside its
                        drawing; the Web UI's default for a new user, which
                        --defaults web takes); with read_and_draw, --sketch
                        reads the description first and --sketch-text is an
                        edited reading
  --composition {off,on}
                        with --route read_and_draw only: on first decides a
                        composition and laws from the description (and its
                        reading), then writes, measures and corrects the DDL
                        toward them, and chooses its colors before the commit;
                        off (the Server's default) draws read and draw as
                        before. The Web UI's default for a new user is on,
                        which --defaults web takes
  --placement {numbers,words}
                        with --route read_and_draw: write positions as words
                        with coordinates (default) or numbers alone; words is
                        refused with --route stages (and has no effect with
                        --input-mode ddl), numbers is accepted on both
  --kotei {off,on}      with --route read_and_draw only: on gives the writer
                        three words for how a thing is made (scraped,
                        reserved, restated) and says when to use them; off
                        (the Server's default; the Web UI's default for a new
                        user is also off) draws as before
  --wild                remove the amplitude ceiling on the stroke performance
                        for prose or DDL input, letting the renderer swing
                        further
  --limits KEY=VALUE [KEY=VALUE ...]
                        draw prose or DDL under these limits instead of the
                        server's settings, e.g. --limits
                        max_expanded_primitives=200 max_instructions=32. Each
                        value is capped at today's setting, so this can only
                        draw less
  --catalog-mode {fixed,auto,random}
                        how the color catalog is chosen: fixed (use --color-
                        catalog), auto (the server reads the description and
                        picks), random (draw one other than --color-catalog;
                        it belongs to refinement, not to an ordinary paint)
  --instruction-lang {auto,ja,en}
                        language of the instructions (normalized DDL); auto
                        follows the language of the description
  --ui-lang UI_LANG     your interface language, such as ja or en; used when
                        --instruction-lang is auto and the description does
                        not decide it, and saved with the work
  --save-history        add the drawing to the server's history database as a
                        work; without it no work is saved (a paint still
                        counts toward the generation counter)
  --save-artifacts, --no-save-artifacts
                        write the output files (SVG, JSON, PNG) to server
                        storage when the work is saved; --no-save-artifacts
                        writes none. Omitted, the server's default (to write
                        them) applies
  --defaults {none,web}
                        none (default): send only the flags you write; web:
                        fill every flag you did not write from your Web
                        drawing defaults (Settings, per input tab; read from
                        GET /api/auth/me), so the work is drawn as the Web
                        would draw it. A flag you write always wins; --route
                        stages gets no --placement, --composition or --kotei,
                        and a child (--parent) gets no --kotei. An older
                        Server that does not return the defaults is refused
  --like WORK_ID        fill the flags you did not write from the drawing
                        choices recorded on this saved work, as the Web does
                        when a work is opened (cannot be combined with
                        --defaults web). `inku-cli history show WORK_ID --part
                        draw-options` prints them
  --auto-title          give a new saved work a title written from its
                        description (your Web setting auto_title); with
                        --save-history and no --parent. Not sent unless
                        written
  --no-count-generation
                        do not add this drawing to your generation counter.
                        Not sent unless written (the Server counts)
  --display-label TEXT  a label shown for the saved work in the history, such
                        as a batch number or demo. Not sent unless written
  --note TEXT           write this note on the saved work after it is saved
                        (needs --save-history); the star is left as it is. For
                        runs an AI drives from start to finish, such as the
                        `test data` note
  --composition-form {one_corner,all_over,bands,dividing_line,grid,flock_and_stray,unequal_triangle}
                        draw in this composition form (with --route
                        read_and_draw and --composition on, which --defaults
                        web can supply). Runs the drawing as a pipeline run,
                        as the Web's "change the composition and laws" does;
                        not sent unless written
  --main-law {B1,B2,B3,B4,B5,B6,B7,B8,B9,B10,B12,B15,C1,C2,C3,C4,C5,C6}
                        draw under this main law, B1 to B10, B12, B15 or C1 to
                        C6 (same conditions as --composition-form; may be
                        combined with it)
  --thesis TEXT         fix the composition by this one sentence of 1 to 400
                        characters, written by you (same conditions as
                        --composition-form; cannot be combined with
                        --composition-form or --main-law)
  --parent WORK_ID      draw the work as a child of this saved work (needs
                        --save-history); a parent whose DDL holds the work is
                        refused with 409 description_locked, which is shown as
                        the Server says it
  --derivation-kind {description_edit,model_comparison,language_comparison,canvas_aspect_change}
                        with --parent: how the child derives from the parent.
                        Omitted, the Server records description_edit
  --no-progress         disable elapsed-time progress animation
  --full-json           print the full paint response

```

### `inku-cli batch`

```
usage: inku-cli batch [-h] [--base-url BASE_URL]
                      [--timeout-seconds TIMEOUT_SECONDS] --file FILE
                      [--out-dir OUT_DIR] [--prefix PREFIX] [--png]
                      [--svg-profile {display,editable,compat,live}]
                      [--input-mode {paint,ddl}] [--stage1-model STAGE1_MODEL]
                      [--history-input HISTORY_INPUT]
                      [--catalog-id CATALOG_ID]
                      [--color-catalog COLOR_CATALOG] [--canvas-aspect ID]
                      [--render-seed RENDER_SEED]
                      [--composition-seed COMPOSITION_SEED] [--sketch]
                      [--sketch-text SKETCH_TEXT]
                      [--route {stages,read_and_draw}]
                      [--composition {off,on}] [--placement {numbers,words}]
                      [--kotei {off,on}] [--wild]
                      [--limits KEY=VALUE [KEY=VALUE ...]]
                      [--catalog-mode {fixed,auto,random}]
                      [--instruction-lang {auto,ja,en}] [--ui-lang UI_LANG]
                      [--save-history]
                      [--save-artifacts | --no-save-artifacts]
                      [--defaults {none,web}] [--like WORK_ID] [--auto-title]
                      [--no-count-generation] [--display-label TEXT]
                      [--note TEXT] [--no-progress] [--continue-on-error]
                      [--summary-json SUMMARY_JSON]
                      [--composition-count COMPOSITION_COUNT]

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --file FILE, -f FILE  UTF-8 text file; one description per non-empty line,
                        or '-'
  --out-dir OUT_DIR, -o OUT_DIR
                        directory for JSON/SVG/PNG outputs
  --prefix PREFIX       output filename prefix
  --png                 also render PNG output when --out-dir is set
  --svg-profile {display,editable,compat,live}
                        SVG output profile for saved files; editable targets
                        SVG-native editors, compat is a filter-free flat
                        vector fallback, live keeps editable's groups with the
                        display appearance for performing the work in time
  --input-mode {paint,ddl}
                        paint: a natural-language description through Stage 1;
                        ddl: normalized DDL directly through Stage 2/render
                        (batch: each line is one DDL, and a title line is
                        skipped)
  --stage1-model STAGE1_MODEL
                        model for both stages; default: the model saved by
                        models
  --history-input HISTORY_INPUT
                        input text recorded for this work in history when it
                        is saved, in place of the description; the description
                        still draws the work. In batch, the same text is used
                        for every line
  --catalog-id CATALOG_ID
                        color catalog id (legacy alias)
  --color-catalog COLOR_CATALOG
                        server color catalog id for renderer and benchmark
                        tracing
  --canvas-aspect ID    canvas shape id, one of the ids GET
                        /api/pipeline/canvas-formats lists (for example
                        square, golden, a4, wide); the Server refuses an id it
                        does not know (unknown_canvas_format). With --image:
                        the paper, instead of the one nearest the image
  --render-seed RENDER_SEED
                        renderer performance seed for reproducible replay
  --composition-seed COMPOSITION_SEED
                        seed for where the marks are placed; without it the
                        placement follows --render-seed
  --sketch              run the sketch before Stage 1: it supplements the
                        extent of place and the seasonal or time-of-day light
                        beside the description; the Server default is off. The
                        Web UI uses the user's saved settings, which are on
                        for a new user, so pass --defaults web (or --sketch)
                        to draw the same way
  --sketch-text SKETCH_TEXT
                        use this sketch text as it stands instead of asking
                        for one (replay of a saved or hand-edited sketch)
  --route {stages,read_and_draw}
                        how a description is drawn: stages (the Server's
                        default) or read_and_draw (read from the speaker's
                        eye, written as DDL and corrected once beside its
                        drawing; the Web UI's default for a new user, which
                        --defaults web takes); with read_and_draw, --sketch
                        reads the description first and --sketch-text is an
                        edited reading
  --composition {off,on}
                        with --route read_and_draw only: on first decides a
                        composition and laws from the description (and its
                        reading), then writes, measures and corrects the DDL
                        toward them, and chooses its colors before the commit;
                        off (the Server's default) draws read and draw as
                        before. The Web UI's default for a new user is on,
                        which --defaults web takes
  --placement {numbers,words}
                        with --route read_and_draw: write positions as words
                        with coordinates (default) or numbers alone; words is
                        refused with --route stages (and has no effect with
                        --input-mode ddl), numbers is accepted on both
  --kotei {off,on}      with --route read_and_draw only: on gives the writer
                        three words for how a thing is made (scraped,
                        reserved, restated) and says when to use them; off
                        (the Server's default; the Web UI's default for a new
                        user is also off) draws as before
  --wild                remove the amplitude ceiling on the stroke performance
                        for prose or DDL input, letting the renderer swing
                        further
  --limits KEY=VALUE [KEY=VALUE ...]
                        draw prose or DDL under these limits instead of the
                        server's settings, e.g. --limits
                        max_expanded_primitives=200 max_instructions=32. Each
                        value is capped at today's setting, so this can only
                        draw less
  --catalog-mode {fixed,auto,random}
                        how the color catalog is chosen: fixed (use --color-
                        catalog), auto (the server reads the description and
                        picks), random (draw one other than --color-catalog;
                        it belongs to refinement, not to an ordinary paint)
  --instruction-lang {auto,ja,en}
                        language of the instructions (normalized DDL); auto
                        follows the language of the description
  --ui-lang UI_LANG     your interface language, such as ja or en; used when
                        --instruction-lang is auto and the description does
                        not decide it, and saved with the work
  --save-history        add the drawing to the server's history database as a
                        work; without it no work is saved (a paint still
                        counts toward the generation counter)
  --save-artifacts, --no-save-artifacts
                        write the output files (SVG, JSON, PNG) to server
                        storage when the work is saved; --no-save-artifacts
                        writes none. Omitted, the server's default (to write
                        them) applies
  --defaults {none,web}
                        none (default): send only the flags you write; web:
                        fill every flag you did not write from your Web
                        drawing defaults (Settings, per input tab; read from
                        GET /api/auth/me), so the work is drawn as the Web
                        would draw it. A flag you write always wins; --route
                        stages gets no --placement, --composition or --kotei,
                        and a child (--parent) gets no --kotei. An older
                        Server that does not return the defaults is refused
  --like WORK_ID        fill the flags you did not write from the drawing
                        choices recorded on this saved work, as the Web does
                        when a work is opened (cannot be combined with
                        --defaults web). `inku-cli history show WORK_ID --part
                        draw-options` prints them
  --auto-title          give a new saved work a title written from its
                        description (your Web setting auto_title); with
                        --save-history and no --parent. Not sent unless
                        written
  --no-count-generation
                        do not add this drawing to your generation counter.
                        Not sent unless written (the Server counts)
  --display-label TEXT  a label shown for the saved work in the history, such
                        as a batch number or demo. Not sent unless written
  --note TEXT           write this note on the saved work after it is saved
                        (needs --save-history); the star is left as it is. For
                        runs an AI drives from start to finish, such as the
                        `test data` note
  --no-progress         disable elapsed-time progress animation
  --continue-on-error   keep going when a line fails and list the failures in
                        the summary; without it, the batch stops at the first
                        failure. The exit code is 1 when any line failed
  --summary-json SUMMARY_JSON
                        write batch summary JSON to this path (default:
                        OUT_DIR/analysis-summary.json when --out-dir is given)
  --composition-count COMPOSITION_COUNT
                        draw N works per description with placement seeds 0 to
                        N-1; overrides --composition-seed when N > 1

```

### `inku-cli contact-sheet`

```
usage: inku-cli contact-sheet [-h] [--output OUTPUT] [--columns COLUMNS]
                              [--thumb-size THUMB_SIZE]
                              [--order {name,similarity}]
                              input_dir

positional arguments:
  input_dir             directory containing PNG outputs

options:
  -h, --help            show this help message and exit
  --output OUTPUT, -o OUTPUT
                        output PNG path (default: INPUT_DIR/contact-sheet.png)
  --columns COLUMNS     thumbnails per row, at least 1 (default: 5)
  --thumb-size THUMB_SIZE
                        width and height of each thumbnail box in pixels, at
                        least 64 (default: 220)
  --order {name,similarity}
                        name sorts by file name; similarity starts with the
                        first by name and puts next the picture whose
                        composition is nearest to the last one, read from the
                        Score JSON in INPUT_DIR (default: name)

```

### `inku-cli rasterize`

```
usage: inku-cli rasterize [-h] --in INPUT_DIR --out OUTPUT_DIR [--width WIDTH]
                          [--workers WORKERS]

options:
  -h, --help         show this help message and exit
  --in INPUT_DIR     directory to read .svg files from
  --out OUTPUT_DIR   directory to write .png files to, created if absent
  --width WIDTH      render at this pixel width instead of the width each SVG
                     declares
  --workers WORKERS  rasterize this many files at once; each file still gets
                     its own process

```

### `inku-cli measure-raster`

```
usage: inku-cli measure-raster [-h] --in INPUT_DIR [--out OUTPUT]

Count every PNG in a directory at the width it already has; it is never shrunk
before counting. Shrinking blends thin marks into the paper, so a change that
thins the marks would read as no change and a change that thickens them as
larger than it is. There is no width or scale flag: to read a record made at
another width, burn at that width with `rasterize --width` and count the
result.

options:
  -h, --help      show this help message and exit
  --in INPUT_DIR  directory to read .png files from
  --out OUTPUT    JSON report path (default: INPUT_DIR/raster-metrics.json)

```

### `inku-cli analyze`

```
usage: inku-cli analyze [-h] [--base-url BASE_URL]
                        [--timeout-seconds TIMEOUT_SECONDS] [--diversity]
                        [--census] [--history] [--output OUTPUT]
                        [--replay REPLAY] [--replay-limit REPLAY_LIMIT]
                        [--canvas-aspect {square,golden,a4,b4,pillar,oban,wide,byobu,vertical,sd_monitor,hd_monitor}]
                        [--catalog-id CATALOG_ID]
                        [--color-catalog COLOR_CATALOG]
                        [input_dir]

positional arguments:
  input_dir             directory containing PNG and JSON outputs

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --diversity           compute diversity metrics and write diversity-
                        summary.json
  --census              report frequent mechanical motif signatures with
                        thumbnail examples; with --diversity too, only the
                        census runs
  --history             run --census over the current user history instead of
                        a directory
  --output OUTPUT, -o OUTPUT
                        summary JSON path (default: INPUT_DIR/diversity-
                        summary.json with --diversity, INPUT_DIR/motif-
                        census.json with --census; with --census --history it
                        is written only when given)
  --replay REPLAY       render each sampled score 2N times (N must be at least
                        2; smaller values skip replay; needs a signed-in
                        session): N varying composition_seed
                        (composition_distance) and N varying render_seed
                        (performance_distance), each pinning the other seed at
                        1. Needs Pillow and the inku_render core wheel
  --replay-limit REPLAY_LIMIT
                        maximum score artifacts to replay
  --canvas-aspect {square,golden,a4,b4,pillar,oban,wide,byobu,vertical,sd_monitor,hd_monitor}
                        canvas shape for the --replay renders (default:
                        square)
  --catalog-id CATALOG_ID
                        color catalog id (legacy alias)
  --color-catalog COLOR_CATALOG
                        server color catalog id for replay rendering

```

### `inku-cli ddl-compare`

```
usage: inku-cli ddl-compare [-h] [--output OUTPUT] input_dirs [input_dirs ...]

positional arguments:
  input_dirs            two or more artifact directories

options:
  -h, --help            show this help message and exit
  --output OUTPUT, -o OUTPUT
                        report JSON path (default: ddl-comparison.json in the
                        current directory)

```

### `inku-cli reposition`

```
usage: inku-cli reposition [-h] [--base-url BASE_URL]
                           [--timeout-seconds TIMEOUT_SECONDS] [--index INDEX]
                           [--model MODEL]
                           work_id

positional arguments:
  work_id               the saved work (history id)

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --index INDEX         zero-based phrase index, repeatable (default: all)
  --model MODEL         drawing model to use for placement

```

### `inku-cli ddl-export`

```
usage: inku-cli ddl-export [-h] [--base-url BASE_URL]
                           [--timeout-seconds TIMEOUT_SECONDS]
                           [--output OUTPUT]
                           work_id

positional arguments:
  work_id               the saved work (history id)

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --output OUTPUT, -o OUTPUT
                        write the export to this file instead of standard
                        output, and print its path and the number of
                        definitions

```

### `inku-cli render-score`

```
usage: inku-cli render-score [-h] [--base-url BASE_URL]
                             [--timeout-seconds TIMEOUT_SECONDS] [--file FILE]
                             [--ddl-text DDL_TEXT] [--ddl-file PATH]
                             [--out-dir OUT_DIR] [--prefix PREFIX] [--png]
                             [--svg-profile {display,editable,compat,live}]
                             [--canvas-aspect CANVAS_ASPECT] [--wild]
                             [--render-seed RENDER_SEED]
                             [--composition-seed COMPOSITION_SEED]
                             [--catalog-id CATALOG_ID]
                             [--color-catalog COLOR_CATALOG]
                             [--from-work WORK_ID]
                             [--limits KEY=VALUE [KEY=VALUE ...]]
                             [--full-json]
                             [score]

positional arguments:
  score                 Score JSON text

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --file FILE, -f FILE  read Score JSON from a file, or '-'
  --ddl-text DDL_TEXT   attach DDL provenance to the request; the saved Score
                        is rendered as-is, without DDL-driven repair
  --ddl-file PATH       read DDL provenance from a file, or '-' for standard
                        input; does not repair the Score
  --out-dir OUT_DIR, -o OUT_DIR
                        directory for JSON/SVG/PNG outputs
  --prefix PREFIX       output filename prefix
  --png                 also render PNG output when --out-dir is set
  --svg-profile {display,editable,compat,live}
                        SVG output profile for saved files; editable targets
                        SVG-native editors, compat is a filter-free flat
                        vector fallback, live keeps editable's groups with the
                        display appearance for performing the work in time
  --canvas-aspect CANVAS_ASPECT
                        canvas shape id, such as square, a4 or wide (default:
                        the Score's own paper; with --from-work, the paper the
                        work was drawn on)
  --wild                unleash the stroke performance (removes the amplitude
                        ceiling). Not sent unless written (the Server's
                        default is off); without it, a work drawn wild is
                        drawn with the ceiling, with --from-work too
  --render-seed RENDER_SEED
                        renderer performance seed for reproducible replay
  --composition-seed COMPOSITION_SEED
                        seed for where the marks are placed; without it the
                        placement follows --render-seed
  --catalog-id CATALOG_ID
                        color catalog id (legacy alias)
  --color-catalog COLOR_CATALOG
                        server color catalog id
  --from-work WORK_ID   draw in the colors that work was drawn in, not in
                        today's definition of its catalog; a renamed or
                        retired catalog still draws. Not with --color-catalog
                        or --catalog-id
  --limits KEY=VALUE [KEY=VALUE ...]
                        draw under these limits instead of the server's
                        settings, e.g. --limits represented_count_max=60
                        max_expanded_primitives=200. Each value is capped at
                        today's setting, so this can only draw less; with
                        --from-work it drops all of the work's own recorded
                        limits, and the ones you leave out take their defaults
  --full-json           print SVG and Score as well

```

### `inku-cli replay`

```
usage: inku-cli replay [-h] [--base-url BASE_URL]
                       [--timeout-seconds TIMEOUT_SECONDS] [--out-dir OUT_DIR]
                       [--prefix PREFIX] [--png] [--save-child] [--full-json]
                       work_id

positional arguments:
  work_id               the saved work (history id)

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --out-dir OUT_DIR, -o OUT_DIR
                        directory for <prefix>-saved.svg and the
                        <prefix>-replay JSON/SVG/PNG
  --prefix PREFIX       output filename prefix (default: replay)
  --png                 also render the replay as PNG when --out-dir is set
  --save-child          save the replay as the work's child, as the web's
                        "save the redraw as a child" does; it does not count
                        as a generation
  --full-json           print SVG and Score as well

```

### `inku-cli render-local`

```
usage: inku-cli render-local [-h] (--from-work-file PATH | --file PATH)
                             [--core-root PATH] --output SVG_PATH
                             [--color-map PATH] [--catalog-id CATALOG_ID]
                             [--render-seed RENDER_SEED]
                             [--composition-seed COMPOSITION_SEED]
                             [--canvas-aspect CANVAS_ASPECT]
                             [--canvas-height CANVAS_HEIGHT]
                             [--svg-profile {display,editable,compat,live}]
                             [--wild | --no-wild]
                             [--limits KEY=VALUE [KEY=VALUE ...]]
                             [--png PNG_PATH] [--compare-svg PATH]

Testing tool: build the chosen checkout's core offline and render SVG without
contacting a server. Build output goes under that checkout's core/target. The
pinned Rust toolchain and dependencies must already be installed. Print output
paths, hashes, timings and core provenance as JSON.

options:
  -h, --help            show this help message and exit
  --from-work-file PATH
                        history-export item JSON; inherit recorded conditions
                        and compare its saved SVG
  --file PATH, -f PATH  read Score JSON from this file
  --core-root PATH      product checkout or git-archive directory (default:
                        the checkout containing this CLI)
  --output SVG_PATH, -o SVG_PATH
                        write the rendered SVG here
  --color-map PATH      JSON object mapping color names to hex values;
                        defaults to the work's map or core's defaults
  --catalog-id CATALOG_ID
                        catalog identity recorded in the render options; does
                        not fetch a catalog
  --render-seed RENDER_SEED
                        renderer performance seed; inherits the work's seed
  --composition-seed COMPOSITION_SEED
                        placement seed; defaults to following the performance
                        seed
  --canvas-aspect CANVAS_ASPECT
                        core canvas registry id; inherits the work's performed
                        aspect, otherwise square
  --canvas-height CANVAS_HEIGHT
                        canvas height in pixels; default: the selected
                        checkout's base canvas height (1000 today); with
                        --from-work-file and no --canvas-aspect, the saved SVG
                        size is inherited unless this is given
  --svg-profile {display,editable,compat,live}
                        SVG output profile; inherits the work's profile,
                        otherwise display
  --wild, --no-wild     wild performance; inherits the work, otherwise
                        disabled
  --limits KEY=VALUE [KEY=VALUE ...]
                        replay caps: max_expanded_primitives,
                        max_expanded_per_instruction, max_instructions,
                        schema_count_max; bounded by the Score's resource
                        policy
  --png PNG_PATH        also rasterize with the same core and write PNG here
  --compare-svg PATH    also compare bytes with this SVG file

```

### `inku-cli demo-instruction`

```
usage: inku-cli demo-instruction [-h] [--base-url BASE_URL]
                                 [--timeout-seconds TIMEOUT_SECONDS]
                                 [--model MODEL]
                                 [--instruction-lang {auto,ja,en}]
                                 [--ui-lang UI_LANG]
                                 seed_phrase

positional arguments:
  seed_phrase           phrase the demo prompt is generated from

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --model MODEL         model that writes the demo prompt (default: the
                        server's Stage 1 model)
  --instruction-lang {auto,ja,en}
                        language of the instruction: auto (from the seed
                        phrase, else --ui-lang), ja or en (default: auto)
  --ui-lang UI_LANG     your interface language, such as ja or en; the
                        fallback for auto when the seed phrase does not decide
                        it

```

### `inku-cli history`

```
usage: inku-cli history [-h] [--base-url BASE_URL]
                        [--timeout-seconds TIMEOUT_SECONDS] [--offset OFFSET]
                        [--limit LIMIT] [--query QUERY] [--starred]
                        [--for-revision] [--for-share] [--no-svg]
                        [--batch-run-id ID] [--trashed] [--model MODEL]
                        {share,unshare,acl,peers,state,show,mark,trash,restore,png}
                        ...

positional arguments:
  {share,unshare,acl,peers,state,show,mark,trash,restore,png}
    share               let another member see or change one work
    unshare             take one member's access to a work away again
    acl                 show who else may see or change one work
    peers               list the members of your own organisation, to share a
                        work with
    state               how many works there are and which is newest, without
                        sending any of them
    show                print one work's description, DDL and JSON Score,
                        named by its UUID
    mark                star, note, mark for revision, title or share one
                        work, named by its UUID
    trash               move works to the trash, named by their full UUIDs
    restore             move trashed works back to the history, named by their
                        full UUIDs
    png                 write one work's drawing alone as a PNG to look at,
                        named by its UUID

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --offset OFFSET       works to skip before the first one listed (default: 0)
  --limit LIMIT         works to list, from 1 to 100 (default: 20)
  --query QUERY, -q QUERY
                        text to search the works for, up to 200 characters
  --starred             list only starred works
  --for-revision        list only works marked for revision
  --for-share           list only the works whose owner opened them to an
                        organisation group
  --no-svg              leave each work's drawing out of the listing; the
                        items come back with svg empty
  --batch-run-id ID     list only your own works of this batch run (the batch
                        summary prints its batch_run_id)
  --trashed             list the works in the trash instead of the live works
  --model MODEL         list only the works whose instruction or drawing step
                        used this model, written as the work recorded it (e.g.
                        chatgpt:gpt-6.2-sol); repeat the flag for several, a
                        work that used any of them is listed

```

### `inku-cli history share`

```
usage: inku-cli history share [-h] (--to-user TO_USER | --to-group TO_GROUP)
                              [--permission {read,write}]
                              item_id

positional arguments:
  item_id               the work to share

options:
  -h, --help            show this help message and exit
  --to-user TO_USER     user ID to share it with
  --to-group TO_GROUP   organisation group ID to share it with
  --permission {read,write}
                        read lets them open it; write also lets them star,
                        note, title, mark for refinement, trash and delete it

```

### `inku-cli history unshare`

```
usage: inku-cli history unshare [-h] (--to-user TO_USER | --to-group TO_GROUP)
                                item_id

positional arguments:
  item_id              the work to stop sharing

options:
  -h, --help           show this help message and exit
  --to-user TO_USER    user ID to remove
  --to-group TO_GROUP  organisation group ID to remove

```

### `inku-cli history acl`

```
usage: inku-cli history acl [-h] item_id

positional arguments:
  item_id     the work to inspect

options:
  -h, --help  show this help message and exit

```

### `inku-cli history peers`

```
usage: inku-cli history peers [-h]

options:
  -h, --help  show this help message and exit

```

### `inku-cli history state`

```
usage: inku-cli history state [-h] [--bytes]

options:
  -h, --help  show this help message and exit
  --bytes     wrap the answer in the size of the response it arrived in, to
              check it stays small

```

### `inku-cli history show`

```
usage: inku-cli history show [-h]
                             [--part {all,description,ddl,score,draw-options,caption}]
                             item_id

positional arguments:
  item_id               the work's UUID, or its first characters (the first 8
                        are shown in the web history); an ambiguous prefix is
                        refused

options:
  -h, --help            show this help message and exit
  --part {all,description,ddl,score,draw-options,caption}
                        all prints one JSON object with id, at, description,
                        ddl, score and draw_options (default); description and
                        ddl print that text alone; score prints the JSON Score
                        alone; draw-options prints the drawing choices
                        recorded on the work (null for a choice it did not
                        record). caption prints the title, description and
                        drawing details for a caption as JSON

```

### `inku-cli history mark`

```
usage: inku-cli history mark [-h] [--star | --no-star] [--note NOTE]
                             [--for-revision | --no-for-revision]
                             [--title TITLE] [--for-share | --no-for-share]
                             [--share-group-id SHARE_GROUP_ID]
                             item_id

positional arguments:
  item_id               the work's UUID, or its first characters; an ambiguous
                        prefix is refused

options:
  -h, --help            show this help message and exit
  --star, --no-star     star the work (--no-star removes the star). Omitted,
                        the star is left as it is, also when --note is given
  --note NOTE           the work's note, up to 240 characters (the rest is cut
                        off); an empty string clears it. For works an AI drew
                        from start to finish, such as the `test data` note
  --for-revision, --no-for-revision
                        mark the work for revision (--no-for-revision clears
                        it)
  --title TITLE         the work's title, one line of up to 100 characters; an
                        empty string removes it
  --for-share, --no-for-share
                        open the work to a user group (--no-for-share closes
                        it)
  --share-group-id SHARE_GROUP_ID
                        with --for-share: the user group to open it to
                        (default: the one the work has, or your own)

```

### `inku-cli history trash`

```
usage: inku-cli history trash [-h] WORK_ID [WORK_ID ...]

positional arguments:
  WORK_ID     full UUIDs; ids the Server does not find for you are skipped and
              not counted. Deleting for good stays with `api`

options:
  -h, --help  show this help message and exit

```

### `inku-cli history restore`

```
usage: inku-cli history restore [-h] WORK_ID [WORK_ID ...]

positional arguments:
  WORK_ID     full UUIDs; ids the Server does not find for you are skipped and
              not counted. Deleting for good stays with `api`

options:
  -h, --help  show this help message and exit

```

### `inku-cli history png`

```
usage: inku-cli history png [-h] --out OUT [--size SIZE] [--no-watermark]
                            [--watermark-visible]
                            [--watermark-author WATERMARK_AUTHOR]
                            [--watermark-include-work-id]
                            [--watermark-include-created-at]
                            [--watermark-include-export-kind]
                            item_id

positional arguments:
  item_id               the work's UUID, or its first characters (the first 8
                        are shown in the web history); an ambiguous prefix is
                        refused

options:
  -h, --help            show this help message and exit
  --out OUT, -o OUT     destination PNG path, or a directory to write
                        <UUID>.png inside
  --size SIZE           pixels on the longer side, at least 64 (default: 1024)
  --no-watermark        omit the core electronic watermark metadata on export
  --watermark-visible   also draw a subtle corner signature on the exported
                        picture
  --watermark-author WATERMARK_AUTHOR
                        optional author name to include in the watermark
  --watermark-include-work-id
                        include the instance work UUID in the watermark
                        payload (off by default)
  --watermark-include-created-at
                        include the saved UTC timestamp in the watermark
                        payload (off by default)
  --watermark-include-export-kind
                        include the export kind label in the watermark payload
                        (off by default)

```

### `inku-cli unread-words`

```
usage: inku-cli unread-words [-h] [--base-url BASE_URL]
                             [--timeout-seconds TIMEOUT_SECONDS] [--all]
                             [--all-pages] [--limit LIMIT]

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --all                 admin-only aggregate across users
  --all-pages           fetch all pages of the current user's unread words;
                        requires server pagination support; not with --all
  --limit LIMIT         entries to list, from 1 to 500 (default: 100); with
                        --all, up to 2000

```

### `inku-cli history-export`

```
usage: inku-cli history-export [-h] [--base-url BASE_URL]
                               [--timeout-seconds TIMEOUT_SECONDS]
                               [--from FROM_HASH] [--to TO_HASH] --out-dir
                               OUT_DIR [--columns COLUMNS]
                               [--thumb-size THUMB_SIZE] [--query QUERY]
                               [--starred] [--for-revision] [--for-share]
                               [hashes ...]

positional arguments:
  hashes                individual history hash suffixes (4 or more characters
                        recommended; a shorter one is refused when it is
                        ambiguous)

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --from FROM_HASH      start hash suffix for an inclusive history-order
                        range; written together with --to
  --to TO_HASH          end hash suffix for an inclusive history-order range;
                        written together with --from
  --out-dir OUT_DIR, -o OUT_DIR
                        output directory: contact-sheet.png, summary.json and,
                        in items/, each work's JSON, SVG and PNG. The .json,
                        .svg and .png files already in items/ are deleted
                        first
  --columns COLUMNS     thumbnails per row, at least 1 (default: 5)
  --thumb-size THUMB_SIZE
                        width and height of each thumbnail box in pixels, at
                        least 64 (default: 220)
  --query QUERY, -q QUERY
                        filter history before resolving hashes
  --starred             filter history to starred items before resolving
                        hashes
  --for-revision        filter history to items marked for revision before
                        resolving hashes
  --for-share           filter history to items opened to an organisation
                        group before resolving hashes

```

### `inku-cli export-card`

```
usage: inku-cli export-card [-h] [--base-url BASE_URL]
                            [--timeout-seconds TIMEOUT_SECONDS] --out OUT
                            [--no-seal] [--include-title] [--include-date]
                            [--include-model] [--no-watermark]
                            [--watermark-visible]
                            [--watermark-author WATERMARK_AUTHOR]
                            [--watermark-include-work-id]
                            [--watermark-include-created-at]
                            [--watermark-include-export-kind]
                            HASH_OR_UUID

positional arguments:
  HASH_OR_UUID          history hash suffix of the work (4 or more characters
                        recommended; a shorter one is refused when it is
                        ambiguous), or its full UUID

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --out OUT, -o OUT     destination PNG path, or a directory to name the file
                        inside
  --no-seal             leave the small `inku` mark off the sheet; it is
                        printed by default
  --include-title       include the work's title above the headnote when
                        present (off by default)
  --include-date        include the work's date in the card footer metadata
                        (off by default)
  --include-model       include the model name in the card footer metadata
                        (off by default)
  --no-watermark        omit the core electronic watermark metadata on export
  --watermark-visible   also draw a subtle corner signature on the exported
                        picture
  --watermark-author WATERMARK_AUTHOR
                        optional author name to include in the watermark
  --watermark-include-work-id
                        include the instance work UUID in the watermark
                        payload (off by default)
  --watermark-include-created-at
                        include the saved UTC timestamp in the watermark
                        payload (off by default)
  --watermark-include-export-kind
                        include the export kind label in the watermark payload
                        (off by default)

```

### `inku-cli export-animation`

```
usage: inku-cli export-animation [-h] [--base-url BASE_URL]
                                 [--timeout-seconds TIMEOUT_SECONDS] -o PATH
                                 [--format {gif,apng}] [--height PX]
                                 [--hold SECONDS]
                                 [--pattern {cut,crossfade,fade_white,slide}]
                                 [--no-ddl] [--replay {restart,reverse,once}]
                                 WORK_ID [WORK_ID ...]

positional arguments:
  WORK_ID               distinct work UUIDs or unique prefixes, in playback
                        order

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  -o PATH, --out PATH   output file
  --format {gif,apng}   default from .gif, .png or .apng
  --height PX           frame height in pixels (64 to 12000)
  --hold SECONDS        time per frame (0.1 to 30 seconds)
  --pattern {cut,crossfade,fade_white,slide}
                        transition between works (several works only)
  --no-ddl              hide the DDL (one work only)
  --replay {restart,reverse,once}
                        playback mode (one work only)

```

### `inku-cli watermark-inspect`

```
usage: inku-cli watermark-inspect [-h] path

positional arguments:
  path        path to an SVG or PNG file

options:
  -h, --help  show this help message and exit

```

### `inku-cli api`

```
usage: inku-cli api [-h] [--base-url BASE_URL]
                    [--timeout-seconds TIMEOUT_SECONDS] [--data DATA]
                    [--file FILE] [--query KEY=VALUE] [--header KEY=VALUE]
                    [--no-auth] [--output OUTPUT]
                    {GET,POST,PUT,PATCH,DELETE} path

positional arguments:
  {GET,POST,PUT,PATCH,DELETE}
                        HTTP method: GET, POST, PUT, PATCH or DELETE (case
                        does not matter)
  path                  relative endpoint path, for example
                        /api/lineage/NODE_ID

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --data DATA           JSON request body
  --file FILE, -f FILE  read JSON request body from a UTF-8 file, or '-'
  --query KEY=VALUE     query-string parameter as KEY=VALUE; repeat for more
  --header KEY=VALUE    request header as KEY=VALUE; repeat for more
  --no-auth             omit the stored session for public endpoints
  --output OUTPUT, -o OUTPUT
                        write the raw response body to a file

```

### `inku-cli plugin`

```
usage: inku-cli plugin [-h] [--base-url BASE_URL]
                       [--timeout-seconds TIMEOUT_SECONDS]
                       {list,validate,preview} ...

positional arguments:
  {list,validate,preview}
    list                list loaded and rejected plugin packages
    validate            validate a local v2 plugin package on the server
    preview             draw a local plugin file's words without installing
                        them

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)

```

### `inku-cli plugin list`

```
usage: inku-cli plugin list [-h]

options:
  -h, --help  show this help message and exit

```

### `inku-cli plugin validate`

```
usage: inku-cli plugin validate [-h] file

positional arguments:
  file        UTF-8 package.json or package zip

options:
  -h, --help  show this help message and exit

```

### `inku-cli plugin preview`

```
usage: inku-cli plugin preview [-h] [--ddl DDL] [--ddl-file DDL_FILE]
                               [--before BEFORE] [--lang {ja,en}]
                               [--seed SEED] [--out-dir OUT_DIR] [--png]
                               [--canvas-aspect CANVAS_ASPECT]
                               [--color-catalog COLOR_CATALOG] [--strict]
                               file

Draw a v2 plugin package (JSON or zip), a single v2 definition or a v2 DDL
export through /api/compose with its definitions imported for the drawing
only, as loading an export file does. Without --ddl each word's example in
--lang is drawn (an export file's own DDL for an export). Each drawing is
written as SVG, with index.html beside them.

positional arguments:
  file                  package.json, package zip, a definition JSON or a DDL
                        export JSON

options:
  -h, --help            show this help message and exit
  --ddl DDL             DDL to draw instead of the examples
  --ddl-file DDL_FILE   read the DDL to draw from a UTF-8 file, or '-'
  --before BEFORE       DDL put before each drawing's DDL, such as a ground
                        (和紙。)
  --lang {ja,en}        language of the examples and notes (default: ja)
  --seed SEED           composition seed; repeat for more (default: 1 2 3 4)
  --out-dir OUT_DIR     directory for the SVGs and index.html (default:
                        plugin-preview)
  --png                 also write each drawing as PNG
  --canvas-aspect CANVAS_ASPECT
                        canvas aspect id for the drawings
  --color-catalog COLOR_CATALOG
                        color catalog id for the drawings
  --strict              also exit 1 when any drawing reports diagnostics (a
                        drawing that cannot be made always does)

```

### `inku-cli reference`

```
usage: inku-cli reference [-h] [--base-url BASE_URL]
                          [--timeout-seconds TIMEOUT_SECONDS] [--md | --json]
                          [--output OUTPUT]

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --md                  Markdown output (default)
  --json                JSON output
  --output OUTPUT, -o OUTPUT
                        write to FILE instead of stdout

```

### `inku-cli version`

```
usage: inku-cli version [-h] [--base-url BASE_URL]
                        [--timeout-seconds TIMEOUT_SECONDS]

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)

```

### `inku-cli onpu`

```
usage: inku-cli onpu [-h] [--base-url BASE_URL]
                     [--timeout-seconds TIMEOUT_SECONDS] --work WORK --out OUT

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --work WORK           saved work ID, in full
  --out OUT             destination JSON file

```

### `inku-cli workpack`

```
usage: inku-cli workpack [-h] [--base-url BASE_URL]
                         [--timeout-seconds TIMEOUT_SECONDS]
                         {export,plan,import} ...

positional arguments:
  {export,plan,import}
    export              export works to a work pack
    plan                preview an import
    import              import a work pack

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)

```

### `inku-cli workpack export`

```
usage: inku-cli workpack export [-h] --out OUT WORK_ID [WORK_ID ...]

positional arguments:
  WORK_ID            work IDs or unique prefixes

options:
  -h, --help         show this help message and exit
  --out OUT, -o OUT  destination file or directory

```

### `inku-cli workpack plan`

```
usage: inku-cli workpack plan [-h] FILE

positional arguments:
  FILE        work pack to upload

options:
  -h, --help  show this help message and exit

```

### `inku-cli workpack import`

```
usage: inku-cli workpack import [-h] FILE

positional arguments:
  FILE        work pack to upload

options:
  -h, --help  show this help message and exit

```

### `inku-cli lineage`

```
usage: inku-cli lineage [-h] [--base-url BASE_URL]
                        [--timeout-seconds TIMEOUT_SECONDS]
                        {show} ...

positional arguments:
  {show}
    show                show lineage nodes and the first eight characters of
                        visible work IDs

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)

```

### `inku-cli lineage show`

```
usage: inku-cli lineage show [-h] [--depth DEPTH] [--limit LIMIT] [--json]
                             item_id

positional arguments:
  item_id        work ID (or its first characters) or lineage node ID

options:
  -h, --help     show this help message and exit
  --depth DEPTH  descendant search depth
  --limit LIMIT  largest number of lineage nodes to read, 1 to 200, counted
                 outward from the work's node and including it (default 200)
  --json         output raw JSON

```

### `inku-cli colophon`

```
usage: inku-cli colophon [-h] [--base-url BASE_URL]
                         [--timeout-seconds TIMEOUT_SECONDS]
                         [--vision-model VISION_MODEL] [--model MODEL]
                         [--language {ja,en}] [--dry-run] [--json]
                         [--output OUTPUT]
                         target

positional arguments:
  target                history item ID or lineage node ID

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --vision-model VISION_MODEL
                        Vision reader model (defaults to CLI/server Vision
                        setting)
  --model MODEL         compatibility alias for --vision-model
  --language {ja,en}    language of the colophon text: ja (default) or en
  --dry-run             generate and print without saving
  --json                print the complete response as JSON
  --output OUTPUT, -o OUTPUT
                        also write the recitation body to a UTF-8 file

```

### `inku-cli execution`

```
usage: inku-cli execution [-h] [--base-url BASE_URL]
                          [--timeout-seconds TIMEOUT_SECONDS]
                          {show,approve,decline,edit,perform,cancel} ...

positional arguments:
  {show,approve,decline,edit,perform,cancel}
    show                print the run's view: phase, authority.revision, the
                        proposal and its proposal_digest, the result
    approve             adopt the proposed patch
    decline             decline the proposed patch and keep the DDL as it is
    edit                commit a DDL you edited; a changed run may start a new
                        variation, which the printed view names
    perform             draw the saved score (when the view is score_ready
                        with a delivery)
    cancel              cancel the run

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)

```

### `inku-cli execution show`

```
usage: inku-cli execution show [-h] [--wait] variation_id

positional arguments:
  variation_id  the run's variation_id (printed with a 409 or a resumable 503)

options:
  -h, --help    show this help message and exit
  --wait        after the command, poll until the run is no longer busy and
                print that view

```

### `inku-cli execution approve`

```
usage: inku-cli execution approve [-h] [--wait] --revision REVISION --digest
                                  DIGEST
                                  execution_id

positional arguments:
  execution_id         the run's execution_id (printed with a 409 or a
                       resumable 503)

options:
  -h, --help           show this help message and exit
  --wait               after the command, poll until the run is no longer busy
                       and print that view
  --revision REVISION  authority.revision you read, kept as the decimal string
  --digest DIGEST      the proposal's proposal_digest you read

```

### `inku-cli execution decline`

```
usage: inku-cli execution decline [-h] [--wait] --digest DIGEST execution_id

positional arguments:
  execution_id     the run's execution_id (printed with a 409 or a resumable
                   503)

options:
  -h, --help       show this help message and exit
  --wait           after the command, poll until the run is no longer busy and
                   print that view
  --digest DIGEST  the proposal's proposal_digest you read

```

### `inku-cli execution edit`

```
usage: inku-cli execution edit [-h] [--wait] --revision REVISION --file FILE
                               execution_id

positional arguments:
  execution_id         the run's execution_id (printed with a 409 or a
                       resumable 503)

options:
  -h, --help           show this help message and exit
  --wait               after the command, poll until the run is no longer busy
                       and print that view
  --revision REVISION  authority.revision you read, kept as the decimal string
  --file FILE          the whole DDL as UTF-8 text, or '-'

```

### `inku-cli execution perform`

```
usage: inku-cli execution perform [-h] [--wait] execution_id

positional arguments:
  execution_id  the run's execution_id (printed with a 409 or a resumable 503)

options:
  -h, --help    show this help message and exit
  --wait        after the command, poll until the run is no longer busy and
                print that view

```

### `inku-cli execution cancel`

```
usage: inku-cli execution cancel [-h] [--wait] execution_id

positional arguments:
  execution_id  the run's execution_id (printed with a 409 or a resumable 503)

options:
  -h, --help    show this help message and exit
  --wait        after the command, poll until the run is no longer busy and
                print that view

```

### `inku-cli refine`

```
usage: inku-cli refine [-h] [--base-url BASE_URL]
                       [--timeout-seconds TIMEOUT_SECONDS]
                       {perform,save} ...

positional arguments:
  {perform,save}
    perform             perform a refinement from an existing work
    save                save a candidate score into history connected to a
                        parent

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)

```

### `inku-cli refine perform`

```
usage: inku-cli refine perform [-h] --kind
                               {layout,color,arrangement,ground,tool,fit}
                               [--index INDEX] [--list] [--material MATERIAL]
                               [--mode {uniform,per_sentence}]
                               [--all-tools WORD] [--tool IDX=WORD]
                               [--canvas-aspect ID] [--wild] [--save-history]
                               [--no-save] [-o OUT_DIR] [--png]
                               item_id

positional arguments:
  item_id               target history item ID to refine

options:
  -h, --help            show this help message and exit
  --kind {layout,color,arrangement,ground,tool,fit}
                        what to change: layout (placement seed), color
                        (another catalog), arrangement (another arrangement of
                        the work's colors; --index, --list), ground (another
                        ground; --material, --list), tool (the tools of the
                        sentences; --mode, --tool, --all-tools, --index,
                        --list), fit (fit the work onto another paper;
                        --canvas-aspect). The last four are drawn by the
                        Server from the saved work and saved with the
                        derivation record it returns
  --index INDEX         with --kind arrangement: the arrangement's index in
                        the plan (default: the first; stable between calls).
                        With --kind tool: which of the plan's tool changes
                        (default: the first) -- but the Server plans tool
                        changes with a new seed at every call, so the same
                        --index is another change each time; look with --list
                        and pass the tools you saw with --tool IDX=WORD
  --list                with --kind arrangement, ground or tool: print the
                        Server's plan and draw nothing
  --material MATERIAL   with --kind ground: the ground to draw on, as --list
                        names it
  --mode {uniform,per_sentence}
                        with --kind tool: uniform (one tool for every
                        sentence, default) or per_sentence
  --all-tools WORD      with --kind tool: use one tool for every sentence by
                        key, Japanese or English name. Incompatible with
                        --tool, --index, --mode per_sentence and --list
  --tool IDX=WORD       with --kind tool: the tool word for the sentence at
                        instruction index IDX, repeatable; without --tool or
                        --all-tools the plan's change is used
  --canvas-aspect ID    with --kind fit, which needs it: the paper to fit the
                        work into
  --wild                with --kind arrangement, ground or tool: remove the
                        amplitude ceiling of the stroke performance. Not sent
                        unless written (the Server's default is off, also for
                        a work drawn wild); the saved child is drawn again
                        with the same choice
  --save-history        automatically save the result to history
  --no-save             do not save the result to history
  -o OUT_DIR, --out-dir OUT_DIR
                        save outputs (svg/json) to this directory
  --png                 also write a PNG to --out-dir; without --out-dir it
                        does nothing

```

### `inku-cli refine save`

```
usage: inku-cli refine save [-h] --kind {layout,color} --file FILE
                            [--svg-file SVG_FILE] --input-text INPUT_TEXT
                            [--ddl-text DDL_TEXT]
                            parent_node_id

positional arguments:
  parent_node_id        parent lineage node ID

options:
  -h, --help            show this help message and exit
  --kind {layout,color}
                        derivation kind: layout or color. arrangement, ground,
                        tool and fit need the derivation record the Server
                        returns when it draws them, so `refine perform --kind`
                        saves those
  --file FILE           path to Score JSON file
  --svg-file SVG_FILE   path to SVG file
  --input-text INPUT_TEXT
                        original user text
  --ddl-text DDL_TEXT   normalized DDL text

```

### `inku-cli inspect`

```
usage: inku-cli inspect [-h] [--base-url BASE_URL]
                        [--timeout-seconds TIMEOUT_SECONDS] --models MODELS -o
                        OUT_DIR [--png] [--catalog-id CATALOG_ID]
                        [--color-catalog COLOR_CATALOG] [--canvas-aspect ID]
                        [--render-seed RENDER_SEED]
                        [--composition-seed COMPOSITION_SEED] [--sketch]
                        [--route {stages,read_and_draw}]
                        [--composition {off,on}] [--placement {numbers,words}]
                        [--catalog-mode {fixed,auto,random}]
                        [--instruction-lang {auto,ja,en}] [--ui-lang UI_LANG]
                        [--defaults {none,web}]
                        text

positional arguments:
  text                  input text to translate and draw

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)
  --models MODELS       comma-separated list of models to inspect
  -o OUT_DIR, --out-dir OUT_DIR
                        directory to save comparison files
  --png                 generate PNG renderings
  --catalog-id CATALOG_ID
                        color catalog id (legacy alias)
  --color-catalog COLOR_CATALOG
                        server color catalog id for renderer and benchmark
                        tracing
  --canvas-aspect ID    canvas shape id, one of the ids GET
                        /api/pipeline/canvas-formats lists (for example
                        square, golden, a4, wide); the Server refuses an id it
                        does not know (unknown_canvas_format). With --image:
                        the paper, instead of the one nearest the image
  --render-seed RENDER_SEED
                        renderer performance seed for reproducible replay
  --composition-seed COMPOSITION_SEED
                        seed for where the marks are placed; without it the
                        placement follows --render-seed
  --sketch              run the sketch before Stage 1: it supplements the
                        extent of place and the seasonal or time-of-day light
                        beside the description; the Server default is off. The
                        Web UI uses the user's saved settings, which are on
                        for a new user, so pass --defaults web (or --sketch)
                        to draw the same way
  --route {stages,read_and_draw}
                        how a description is drawn: stages (the Server's
                        default) or read_and_draw (read from the speaker's
                        eye, written as DDL and corrected once beside its
                        drawing; the Web UI's default for a new user, which
                        --defaults web takes); with read_and_draw, --sketch
                        reads the description first and --sketch-text is an
                        edited reading
  --composition {off,on}
                        with --route read_and_draw only: on first decides a
                        composition and laws from the description (and its
                        reading), then writes, measures and corrects the DDL
                        toward them, and chooses its colors before the commit;
                        off (the Server's default) draws read and draw as
                        before. The Web UI's default for a new user is on,
                        which --defaults web takes
  --placement {numbers,words}
                        with --route read_and_draw: write positions as words
                        with coordinates (default) or numbers alone; words is
                        refused with --route stages (and has no effect with
                        --input-mode ddl), numbers is accepted on both
  --catalog-mode {fixed,auto,random}
                        how the color catalog is chosen: fixed (use --color-
                        catalog), auto (the server reads the description and
                        picks), random (draw one other than --color-catalog;
                        it belongs to refinement, not to an ordinary paint)
  --instruction-lang {auto,ja,en}
                        language of the instructions (normalized DDL); auto
                        follows the language of the description
  --ui-lang UI_LANG     your interface language, such as ja or en; used when
                        --instruction-lang is auto and the description does
                        not decide it, and saved with the work
  --defaults {none,web}
                        none (default): send only the flags you write; web:
                        fill every flag you did not write from your Web
                        drawing defaults (Settings, per input tab; read from
                        GET /api/auth/me), so the work is drawn as the Web
                        would draw it. A flag you write always wins; --route
                        stages gets no --placement, --composition or --kotei,
                        and a child (--parent) gets no --kotei. An older
                        Server that does not return the defaults is refused

```

### `inku-cli review`

```
usage: inku-cli review [-h] [--base-url BASE_URL]
                       [--timeout-seconds TIMEOUT_SECONDS]
                       {unread} ...

positional arguments:
  {unread}
    unread              submit an unread word feedback to server

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)

```

### `inku-cli review unread`

```
usage: inku-cli review unread [-h] --context CONTEXT word

positional arguments:
  word               the word that failed interpretation

options:
  -h, --help         show this help message and exit
  --context CONTEXT  surrounding sentence or prompt context

```

### `inku-cli user`

```
usage: inku-cli user [-h] [--base-url BASE_URL]
                     [--timeout-seconds TIMEOUT_SECONDS]
                     {list,create,update,delete} ...

positional arguments:
  {list,create,update,delete}
    list                list user accounts
    create              create a user account
    update              update a user account
    delete              delete a user account

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)

```

### `inku-cli user list`

```
usage: inku-cli user list [-h]

options:
  -h, --help  show this help message and exit

```

### `inku-cli user create`

```
usage: inku-cli user create [-h] [--permission-group {users,leaders,admins}]
                            [--group-id GROUP_ID]
                            username email password

positional arguments:
  username              new username
  email                 email address
  password              password (min 8 chars)

options:
  -h, --help            show this help message and exit
  --permission-group {users,leaders,admins}
                        what the new member may do; repeat to grant several
                        (default: users)
  --group-id GROUP_ID   assign to a group ID

```

### `inku-cli user update`

```
usage: inku-cli user update [-h] [--username USERNAME] [--email EMAIL]
                            [--password PASSWORD]
                            [--permission-group {users,leaders,admins}]
                            [--group-id GROUP_ID]
                            user_id

positional arguments:
  user_id               target user ID

options:
  -h, --help            show this help message and exit
  --username USERNAME   update username
  --email EMAIL         update email
  --password PASSWORD   update password. Works only when an administrator
                        changes another account; any other change needs the
                        current password, which this command cannot send
  --permission-group {users,leaders,admins}
                        replace what the member may do; repeat to grant
                        several
  --group-id GROUP_ID   update group ID

```

### `inku-cli user delete`

```
usage: inku-cli user delete [-h] [--cascade] user_id

positional arguments:
  user_id     target user ID

options:
  -h, --help  show this help message and exit
  --cascade   also delete the account's generation history; without it, an
              account that has history is refused with 409

```

### `inku-cli single-user`

```
usage: inku-cli single-user [-h] [--base-url BASE_URL]
                            [--timeout-seconds TIMEOUT_SECONDS]
                            {show,set} ...

positional arguments:
  {show,set}
    show                show which account the app opens as, and who else
                        could
    set                 hand the server to another account from the next
                        automatic login on

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)

```

### `inku-cli single-user show`

```
usage: inku-cli single-user show [-h]

options:
  -h, --help  show this help message and exit

```

### `inku-cli single-user set`

```
usage: inku-cli single-user set [-h] user_id

positional arguments:
  user_id     the account to open as; it must hold the admins permission group

options:
  -h, --help  show this help message and exit

```

### `inku-cli group`

```
usage: inku-cli group [-h] [--base-url BASE_URL]
                      [--timeout-seconds TIMEOUT_SECONDS]
                      {list,create,update,delete} ...

positional arguments:
  {list,create,update,delete}
    list                list user groups
    create              create a user group
    update              update a user group
    delete              delete a user group (refused while accounts belong to
                        it)

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)

```

### `inku-cli group list`

```
usage: inku-cli group list [-h]

options:
  -h, --help  show this help message and exit

```

### `inku-cli group create`

```
usage: inku-cli group create [-h] name

positional arguments:
  name        new group name

options:
  -h, --help  show this help message and exit

```

### `inku-cli group update`

```
usage: inku-cli group update [-h] group_id name

positional arguments:
  group_id    target group ID
  name        new name

options:
  -h, --help  show this help message and exit

```

### `inku-cli group delete`

```
usage: inku-cli group delete [-h] group_id

positional arguments:
  group_id    target group ID

options:
  -h, --help  show this help message and exit

```

### `inku-cli config`

```
usage: inku-cli config [-h] [--base-url BASE_URL]
                       [--timeout-seconds TIMEOUT_SECONDS]
                       {show,update} ...

positional arguments:
  {show,update}
    show                show current system configurations
    update              update system configurations

options:
  -h, --help            show this help message and exit
  --base-url BASE_URL   inku API base URL (default: the saved URL, or
                        http://127.0.0.1:8100)
  --timeout-seconds TIMEOUT_SECONDS
                        HTTP timeout in seconds (default: the saved value, or
                        600)

```

### `inku-cli config show`

```
usage: inku-cli config show [-h]

options:
  -h, --help  show this help message and exit

```

### `inku-cli config update`

```
usage: inku-cli config update [-h] [--local-auth {true,false}]
                              [--backup-interval BACKUP_INTERVAL]
                              [--backup-generations BACKUP_GENERATIONS]
                              [--log-retention-days LOG_RETENTION_DAYS]
                              [--log-retention-enabled {true,false}]
                              [--log-compress {true,false}]
                              [--limit-max-expanded-primitives LIMIT_MAX_EXPANDED_PRIMITIVES]
                              [--limit-max-expanded-per-instruction LIMIT_MAX_EXPANDED_PER_INSTRUCTION]
                              [--limit-max-instructions LIMIT_MAX_INSTRUCTIONS]
                              [--limit-literal-count-threshold LIMIT_LITERAL_COUNT_THRESHOLD]
                              [--limit-represented-count-min LIMIT_REPRESENTED_COUNT_MIN]
                              [--limit-represented-count-max LIMIT_REPRESENTED_COUNT_MAX]
                              [--limit-ddl-count-max LIMIT_DDL_COUNT_MAX]
                              [--limit-ddl-count-max-grid LIMIT_DDL_COUNT_MAX_GRID]
                              [--limit-schema-count-max LIMIT_SCHEMA_COUNT_MAX]
                              [--limit-max-generated-svg-mib LIMIT_MAX_GENERATED_SVG_MIB]
                              [--limits-reset]

options:
  -h, --help            show this help message and exit
  --local-auth {true,false}
                        local sign-in cannot be turned off; only true is
                        accepted (false is refused with 409)
  --backup-interval BACKUP_INTERVAL
                        DB backup interval in days
  --backup-generations BACKUP_GENERATIONS
                        DB backup retention generations
  --log-retention-days LOG_RETENTION_DAYS
                        log retention days
  --log-retention-enabled {true,false}
                        enable/disable log retention
  --log-compress {true,false}
                        compress log files

render limits:
  Resource ceilings for the shared compiler, recorded on each work. The four
  current ceilings (max_expanded_primitives, max_expanded_per_instruction,
  max_instructions, schema_count_max) are enforced on the work; the legacy
  five are kept for saved works and do not rewrite counts.

  --limit-max-expanded-primitives LIMIT_MAX_EXPANDED_PRIMITIVES
                        maximum primitive marks per work; a sentence that
                        would pass it is drawn up to the number that still
                        fits when it is a plain repeated figure, and left out
                        otherwise
  --limit-max-expanded-per-instruction LIMIT_MAX_EXPANDED_PER_INSTRUCTION
                        maximum primitive marks per template, bounded by the
                        per-work ceiling
  --limit-max-instructions LIMIT_MAX_INSTRUCTIONS
                        maximum object templates per work; a compiler resource
                        ceiling
  --limit-literal-count-threshold LIMIT_LITERAL_COUNT_THRESHOLD
                        legacy literal-count threshold; does not replace
                        counts with bands in the current pipeline
  --limit-represented-count-min LIMIT_REPRESENTED_COUNT_MIN
                        legacy lower representation bound, retained for saved-
                        work compatibility
  --limit-represented-count-max LIMIT_REPRESENTED_COUNT_MAX
                        legacy upper representation bound; normalized against
                        the literal threshold
  --limit-ddl-count-max LIMIT_DDL_COUNT_MAX
                        legacy description-count bound; not a count-rewriting
                        rule in the current pipeline
  --limit-ddl-count-max-grid LIMIT_DDL_COUNT_MAX_GRID
                        legacy grid-count bound, retained for saved-work
                        compatibility
  --limit-schema-count-max LIMIT_SCHEMA_COUNT_MAX
                        largest count one arrangement may draw (default 2000);
                        the number in the DDL text is not changed
  --limit-max-generated-svg-mib LIMIT_MAX_GENERATED_SVG_MIB
                        largest SVG a fresh render may produce, in MiB, from 1
                        to 32 (default 12). A safety ceiling for saving new
                        works: it is not a mark budget, is not recorded on
                        works, and paint --limits does not take it
  --limits-reset        put every render limit back to its default, ignoring
                        the other --limit-* flags

```

<!-- HELP_END -->

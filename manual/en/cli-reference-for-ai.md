# inku-cli AI Autonomous Operation & Testing Reference

This document serves as a guideline for AI agents to operate the `inku-server` via command line and paint works autonomously, evaluate them visually, and refine them while tracking lineage nodes.

It covers inku v2.15.758 (Web Build 1851). The full flag list lives in the `inku-cli Reference`.

## Writing positions in words

`inku-cli paint "TEXT" --route read_and_draw --placement words` requests quoted words with coordinates or an angle during writing and review. `--placement words` needs `--route read_and_draw`: the server refuses it on `stages` (the default), so the CLI refuses it before sending. With DDL input it has no effect and the CLI warns and sends. With `--route read_and_draw` and `--defaults none` (the default), omitting `--placement` selects `words` independently of your settings (with `--defaults web`, your Web setting is used). Use `--placement numbers` for coordinates alone. Drawing after editing the quoted words asks for that position or orientation again.

`inku-cli reposition WORK_ID --index 0 --index 2` hides the coordinates of the first and third phrases and saves the new placement as a child. Indices start at zero. Omit `--index` to select all eligible phrases. Use `--model` to choose the placer. A failed request or a wholly rejected answer creates no child.

## Exporting Onpu

`inku-cli onpu --work <work-id> --out onpu.json` saves the Server's Onpu JSON bytes. A refusal (404, 422 or 429) exits 2 with `HTTP <code>: <reason>`; a 429 also shows `Retry-After`.

Future tests and comparisons that call a real provider use these models (two routes: Sign in with ChatGPT and Gemini API (Cloud)). Exclude NVIDIA NIM from candidates, defaults, fallbacks, and Vision evaluation.

| Role | Connection and model | Explicit model reference |
|---|---|---|
| Primary | Sign in with ChatGPT / GPT-6.2-Sol | `chatgpt:gpt-6.2-sol` |
| Secondary | Gemini API (Cloud) / Gemma 4 31B IT | `gemini:gemma-4-31b-it` |
| Quick | Sign in with ChatGPT / GPT-6.1-Terra | `chatgpt:gpt-6.1-terra` |
| Vision | Sign in with ChatGPT / GPT-6.1-Sol | `chatgpt:gpt-6.1-sol` |
| Vision | Sign in with ChatGPT / GPT-6-Astra | `chatgpt:gpt-6-astra` |

Use the two Vision models in this order for tests that read pictures, such as Vision-assisted inspection of exported pictures. Use GPT-6-Luna only when the author names it.

Before running, confirm the person's connection, published models, and available allowance. Follow the [connection guide](../../docs/guide/chatgpt-plan.md) for Sign in with ChatGPT requirements. Secondary uses the Gemini API connection; do not substitute NIM's `google/`-prefixed ID or a local Gemma. Stop if an entry point cannot select the model explicitly or its connection fails; do not switch to NIM. Keep the description, seeds, and other comparison conditions fixed, and record the actual provider, model, and result.

---

## AI Autonomous & Quality Improvement Workflow (Testing Procedure)

The standard operational procedure for an AI agent to refine a work step by step.

### Step 1: Establish Connection and Verify Session
Verify that the API server is reachable and inspect the permission groups of the current session.

For HTTPS with a private CA, specify the CA's PEM file with the `ca_file` setting or the `INKU_CA_FILE` environment variable. See the [inku-cli reference](cli-reference.md) for per-server settings.

```sh
uv run inku-cli me
```
* **Expected Output (JSON)**: A JSON object containing the user profile, with `permission_groups` as a list of names such as `["admins"]` or `["users"]`.
* **AI Decision Logic**: Connection is successful if the response contains `id` and `username`.

### Step 2: Paint the Initial Work (Root Node)
Paint the first work from a description (Shikishi text) and save it to the server history.

```sh
uv run inku-cli paint "Draw one wave line with a thick black brush on white space." --stage1-model chatgpt:gpt-6.2-sol -o ./test_output --png --save-history
```
`--stage1-model` selects the drawing model, shared by writing the instructions and completion (the option keeps its earlier `Stage 1` name). Explicitly use `gemini:gemma-4-31b-it` when testing Secondary. Do not omit the selector and inherit a server or saved CLI default.

* **Expected Output (JSON)**:
  A JSON object representing the generated work's metadata.
  * `history_id`: `"d5989732-9f3a-4dd2-82df-c49c50761119"` (example)
  * `render_hash`: Unique rendering hash
  * `paths.json`, `paths.svg`, `paths.png`: Local paths for exported files
* **AI Decision Logic**: Extract the `"history_id"` and store it as the `PARENT_ID` variable.

### Step 3: Refine the Work
Refine one element of the work and attach the resulting work as a child node in the lineage tree.

```sh
# Refine the placement of PARENT_ID (e.g., d5989732-9f3a-4dd2-82df-c49c50761119)
uv run inku-cli refine perform PARENT_ID --kind layout -o ./test_output --png
```
* **Choosing the `--kind` parameter**:
  * `layout`: Reconstruct coordinates and size balance. It sets a new `composition_seed` and chooses again the ranges and angles written as numbers in the instructions (no model; completion runs only when holes remain).
  * `color`: Apply a different color catalog, which the CLI picks at random from the others (no LLM call).
  * `arrangement`: another arrangement of colors within the same catalog (`--index N`; `--list` shows the plan). `ground`: another ground (`--material NAME`; `--list`). `tool`: other tools (`--mode`, `--tool IDX=WORD`, `--index`; `--list`; the `--index` of `tool` is another candidate at every call, so pass the tools you saw with `--list` through `--tool IDX=WORD`; the `--index` of `arrangement` is stable). `fit`: fit onto another paper (`--canvas-aspect ID`). These four are drawn by the Server from the saved work and saved with the `derivation_metadata` it returned, as it came (for `arrangement`, `ground` and `tool`, wild only when `--wild` is written, on the save too: a parent drawn wild does not make the child wild; `fit` keeps the parent's setting).
* **Expected Output**: Without `-o`, a JSON object with the refined child work's metadata. With `-o DIR`, the command writes `refine-<kind>-<render_hash_short>.json` and `.svg` (and `.png` with `--png`) to DIR and prints a `Saved:` line instead of JSON. `--png` does nothing without `-o`.

`--kind` is recorded on the server as `derivation_kind`: `layout` / `color` / `arrangement` / `ground` / `tool` / `fit` become `layout_change` / `catalog_change` / `color_arrangement_change` / `ground_change` / `tool_change` / `canvas_fit`. Read that value when verifying a lineage edge. Older works may also carry edges of the kinds `touch_change` and `reinterpretation`, which no command makes.

### Step 4: Traverse and Verify the Lineage Tree
Verify that the newly generated child node is correctly connected to the parent node.

```sh
uv run inku-cli lineage show PARENT_ID
```
* **Expected Output (Hierarchical Tree View)**:
  ```text
  Work lineage:
  - (Root) dfced380 work=d5989732 [Displayed] : Draw one wave line with a thick black brush on white space.
    - (layout_change) b91ae625 work=7c31f0a2  : Draw one wave line with a thick black brush on white space.
  ```
* **AI Decision Logic**: Parse the output to verify that a child node (e.g., `b91ae625`) is nested under the parent (e.g., `dfced380`) with the expected `derivation_kind` edge label. `work=` is the first eight characters of the work ID; it is missing for a deleted work or one you may not see.

### Step 5: Inspect the exported pictures and select a work
Compare the exported PNGs under the same viewing conditions. Check the description, composition, colours, omissions, and regressions, and record the selection reason. If Vision is also used, choose a Web/API entry point that explicitly selects a published Vision model (or the Primary or Secondary model), and confirm the actual connection and model.

If no entry point can select the required model, record the visual inspection and stop.

---

## CLI Command Quick Reference for AI Agents

### 0.5 `plugin`

* **`plugin list`** — Returns loaded and rejected v2 packages with reasons as JSON.
* **`plugin validate <FILE>`** — Sends a local v2 JSON or zip to the management API for all three checks.
* **`plugin preview <FILE>`** — Draws a v2 package, definition or DDL export without installing it, writing SVGs and `index.html` to `--out-dir` (`plugin-preview` by default). `--ddl` or `--ddl-file`, `--before`, `--lang`, `--seed` (repeatable; 1 2 3 4 by default), `--canvas-aspect`, `--color-catalog`, `--png`, `--strict`. Exit 1 when a drawing cannot be made, or with `--strict` when any drawing reports diagnostics.
* `plugin validate` requires an administrator session; `plugin list` and `plugin preview` require only a signed-in session. Keep test artifacts untracked.

### 0.6 `reference`

* **`reference [--md | --json] [-o FILE]`** — Fetches a machine-generated dump of the in-implementation vocabulary and constant tables. Markdown is the default; `--json` returns structured JSON; `-o` writes to a file.
* The output begins with APP_VERSION / BUILD_NUMBER / git short hash / generation time / the namespace, name, version, and status of each plugin package (rejected ones included).
* It covers seven sections (saijiki, normalized-DDL phrases, Score schema, color resolution, weight properties, performance, verification), all pulled from the implementation modules. It is a mirror that hardcodes no values and connects to no generation, acceptance, or coercion decision.
* Use it to attach one Markdown page at the start of a design or writing session. It runs on any logged-in session.

### 0.7 Beware the silent sender

**`paint` and `batch` paint under the server default for every flag you omit**, and the server default is not always the Web UI default. When comparing autonomous runs against Web UI results, **make `--defaults web` the first answer**: it reads your Settings "drawing defaults" (`GET /api/auth/me`) and fills only the flags you did not write with the Web UI's values (a flag you write wins; an older Server that does not return `draw_defaults` is refused). To draw with the choices of a saved work, use `--like WORK_ID` (not together with `--defaults web`). To pin the flags one by one instead, write these explicitly; `--wild` has no off form, so leave it out to keep it off.

| Flag | Server default | Web UI default |
|---|---|---|
| `--sketch` | off | user setting, on for a new user |
| `--route` | `stages` | user setting, `read_and_draw` for a new user |
| `--composition` | off | user setting, on for a new user |
| `--wild` | off | user setting, off by default |
| `--catalog-mode` | `fixed` | user setting, `auto` for a new user |

```sh
uv run inku-cli paint "TEXT" --defaults web -o ./out --png
# pinning the flags instead
uv run inku-cli paint "TEXT" --stage1-model chatgpt:gpt-6.2-sol --sketch --route read_and_draw --composition on --catalog-mode auto -o ./out --png
```

A test work drawn entirely by an AI can take its note as it is saved: `--save-history --note "test data"` (`--note` leaves the star as it is).

Variation is retired. Do not use its old amplitude or seed flags. Refinement covers placement, color catalog, color arrangement, ground, tools and paper fit. Saved variation metadata remains a historical record and is never sent in new requests or saves. Pipeline work IDs and Score variation are separate contracts and are unchanged.

### 1. `lineage`
* **`lineage show <ITEM_ID> [--depth D] [--limit L] [--json]`**
  * Displays the parent-child derivation tree of the work.
  * `--depth` is how many generations of descendants to follow (default 2); `--limit` is the largest number of nodes to read, 1 to 200 (default 200).
  * Use `--json` to print the raw response, including all nodes and edges (each edge carries `parent_node_id` and `child_node_id`).

### 2. `refine`
* **`refine perform <ITEM_ID> --kind {layout|color|arrangement|ground|tool|fit} [-o DIR] [--png] [--no-save]`**
  * Draws an option from the target work's saved instructions (DDL), connects it to the parent, and saves it to history unless `--no-save` is given. The description is not read again (`layout` chooses the positions and ranges again under a new composition seed, so the numbers in the DDL can change; `color` changes only the color catalog). The flags of `arrangement`, `ground`, `tool` and `fit` are in the main reference's refinement section.
* **`refine save <PARENT_NODE_ID> --kind layout|color --file SCORE_JSON --input-text T`** (`arrangement`, `ground`, `tool` and `fit` are saved by `refine perform --kind`; `refine save` accepts `layout` and `color` only)
  * Manually imports a Score JSON as a child node connected to a parent.

### 2.5 `colophon`

* **`colophon <ITEM_ID|NODE_ID> [--vision-model M] [--language ja|en] [--dry-run] [--json] [-o FILE]`**
  * Reads one root-to-target branch sequentially through a vision-capable model and writes a first-person recitation.
  * By default it appends a signed record. `--dry-run` prints without saving.
  * This is an observational mirror, not an evaluation or selection command, and must not feed generation, refinement, or branch choice.

### 2.6 `execution`
* **`execution show <VARIATION_ID>`**, **`execution approve|decline|edit|perform|cancel <EXECUTION_ID>`**
  * If `paint` ends with a 503 `render capacity is full` whose message names an `execution_id`, run `inku-cli execution perform EXECUTION_ID` with that ID. Do not resubmit the original request. That starts a new run and calls the AI again. The CLI never resubmits it automatically. `execution perform` prints JSON. If the original request omitted `--save-history`, read the drawing from `result.svg` in that JSON. A failed `batch` line names no `execution_id`; draw that line again.
  * When `paint` / `batch` stops on a 409 for a patch approval or the author's DDL, continue the run instead of sending the generation again. The end of the 409 message names `variation_id`, `execution_id` and `revision`. `approve` takes `--revision R --digest D`, `decline` takes `--digest D`, `edit` takes `--revision R --file DDL`, and every one takes `--wait` (poll until busy is false). Use the revision and digest you read with `execution show`; reread after a 409 `authority_conflict` / `stale_result`.

### 2.7 `history mark`, `history trash`, `history restore`
* **`history mark <ITEM_ID> [--star|--no-star] [--note T] [--for-revision|--no-for-revision] [--title T] [--for-share|--no-for-share] [--share-group-id ID]`**
  * With `--note` alone it reads the present star and sends it with the note (the Server's `/star` takes `starred` with a default of false, so a note alone would take the star off).
* **`history trash|restore <WORK_ID>...`** (full UUIDs)

### 2.8 Catch-up flags (`history`, `models`, `paint`, `render-score`, `config`)
* **`history [--batch-run-id ID] [--trashed] [--model M ...]`**: narrow to your works of one batch (the `batch_run_id` in the `batch` summary JSON), to the trash, or to the models used.
* **`models --list [--purpose drawing|vision]`**: the models the Server offers now, and whether each can be used. `--stage1-model` and `--vision-model` are checked with the Server before saving (only an unreadable reference or a provider the Server does not know is refused; a model missing from this list or unusable now is saved with a warning, because the list is narrowed by developer mode and the like). The saved model takes effect in `paint` and `batch` (the Vision one in `paint --image` and `colophon`); other commands take a flag or the Server's default.
* **`paint --composition-form F --main-law L | --thesis T`**: needs `--route read_and_draw --composition on` (`--defaults web` works too), and goes without `--parent`; `--thesis` goes without the other two. Sent as a pipeline run only when written; the result has the shape of `/api/paint`.
* **`paint --image`**: with no Vision model written or saved, none is sent and the Server uses the Vision setting of the Web.
* **`render-score --wild`**: sent only when written; without it, a work drawn wild is drawn with the ceiling, with `--from-work` too.
* **`config update --limit-max-generated-svg-mib N`** (1 to 32): the SVG safety ceiling. It is not a work limit, so `--limits` does not take it.

### 3. `inspect`
* **`inspect <TEXT> --models <MODEL_A,MODEL_B,...> -o DIR [--png]`** (also takes `--route`, `--composition`, `--placement`, `--sketch`, `--catalog-mode`, `--color-catalog`, `--catalog-id`, `--canvas-aspect`, `--instruction-lang`, `--ui-lang`, `--defaults`, `--render-seed` and `--composition-seed`; without them only the description and the model are sent)
  * Runs the LLM backends one after another (not in parallel) to inspect and compare DDL interpretations and drawings for the same input text. Each model serves every stage that writes the instructions and completion.
  * A model that fails is reported on standard error and recorded in `inspection-summary.json` with `"success": false`; the exit code stays 0, so read that file.
  * Use it to compare which LLM model produces the most expressive output.
  * Future comparisons use `--models chatgpt:gpt-6.2-sol,gemini:gemma-4-31b-it`. Do not include NIM.

### 4. `review`
* **`review unread <WORD> --context <CONTEXT>`**
  * Reports a failed vocabulary interpretation word to the server.

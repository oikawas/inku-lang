# From a description to an SVG — decision by decision

Where `ddl-processing-pipeline.md` shows the order of the layers, this document follows the **decisions** — under which condition an entered description is treated which way, what is decided where, how failures are absorbed, and what gets recorded, at the level of the implementing functions. On the Server, the primary evidence is `pipeline_compat.py` (with `paint_events` for the stream, the compatibility projection behind `/api/paint`, `/api/paint/stream`, `/api/interpret`, and `/api/compose`), `pipeline_api.py:PipelineService`, and `pipeline_product.py:ProductPipelineEffects`; in the shared core it is `core/crates/inku-pipeline/src/machine.rs` (plus `machine/written.rs`, `machine/description.rs`, and `machine/image.rs`) and `inku-ddl/src/compiler_execution.rs`. Android and Apple (macOS / iPad / iPhone) go through the same shared core, so apart from host-specific parts they follow the same decisions. The snapshot and versions live in `README.md` and `evidence-inventory.md`.

Drawing from a description has two routes: the default **In words** route (`read_and_draw`, `machine/written.rs`) and the **With a plan** route (`stages`, `machine.rs`). Both converge at the CAS save of visible DDL, and every stage after that — typed compile, completion, intermediate filter, Plan, resource selection, materialization, performance, and persistence — follows one shared path.

## Overall flow

The full decision graph is split into two diagrams: the first covers entry, host preparation, and the two description authoring routes up to the CAS save; the second covers compilation, completion, performance, and persistence after the CAS save.

### 1. Entry, preparation, and description authoring to CAS save

```mermaid
flowchart TD
    subgraph ENTRY["Entry and preparation (Host + shared core)"]
        REQ["POST /api/paint(/stream) or /api/pipeline/variations"]
        BLANK{"Whitespace only?"}
        E422["422 rejected"]
        IDEM{"Idempotency-Key matches?"}
        REPLAY["Return saved work (409 if text differs)"]
        LABEL{"Empty once labels are cut?"}
        E400["400: label-only"]
        PREP["Host preparation\noptions, language, Macros, canvas, seeds, colors"]
        AUTO{"catalog_mode=auto?"}
        CAT["Color catalog selection effect\n(2-step catalog_reading)"]
        CATF["Fall back to default\nauto_fallback_default"]
        SK{"Sketch from life on?"}
        SKE["Sketch from life effect\n(generate_sketch)"]
        SKF["Continue with description alone\nsketch_state=fallback"]
        ROUTE{"Description route"}
    end

    subgraph WORDS["In words (read_and_draw / machine/written.rs)"]
        W_COMP["Composition and laws (when enabled)\nfalls back to defaults on failure"]
        W_WRITE["Writing effect (direct DDL)\ncompile check and retry"]
        W_REV["Review effect (optional)\ncompare rendered image and refine"]
        W_COL["Color stage (when enabled)\nkeeps prior DDL on failure"]
        W_FAIL["Stop: undrawable"]
    end

    subgraph PLAN["With a plan (stages / machine.rs)"]
        S1["Fill the plan effect\nunderdrawing JSON → normalize and print"]
        LOCK1{"canonical_ready?"}
        CORR{"Budget left?"}
        RESID{"Drawable residual?"}
        S1F["Stop: stage1_failed"]
        READ_COMP["Composition reading effect\ndefault reading on failure or device Vision"]
        LAWS_ST["Laws stage effect\nkeeps composition when no law fits"]
        COLORS_ST["Color stage effect\nkeeps laws document when no colors fit"]
    end

    CAS["CAS save of visible DDL and authority\n(first sentence declares ratio for new works)"]

    REQ --> BLANK
    BLANK -->|"yes"| E422
    BLANK -->|"no"| IDEM
    IDEM -->|"yes"| REPLAY
    IDEM -->|"no"| LABEL
    LABEL -->|"yes"| E400
    LABEL -->|"no"| PREP --> AUTO
    AUTO -->|"yes"| CAT
    CAT -->|"failure / budget spent"| CATF --> SK
    CAT -->|"selected"| SK
    AUTO -->|"no"| SK
    SK -->|"on"| SKE
    SKE -->|"failure / budget spent"| SKF --> ROUTE
    SKE -->|"supplemented / not_needed"| ROUTE
    SK -->|"off / author supplement"| ROUTE

    ROUTE -->|"In words"| W_COMP --> W_WRITE
    W_WRITE -->|"valid DDL"| W_REV --> W_COL --> CAS
    W_WRITE -->|"budget spent / no residual"| W_FAIL

    ROUTE -->|"With a plan"| S1 --> LOCK1
    LOCK1 -->|"yes"| READ_COMP --> LAWS_ST --> COLORS_ST --> CAS
    LOCK1 -->|"no"| CORR
    CORR -->|"yes: retry with reasons and spans"| S1
    CORR -->|"no"| RESID
    RESID -->|"yes"| CAS
    RESID -->|"no"| S1F
```

### 2. Compilation, completion, performance, and persistence after CAS save

```mermaid
flowchart TD
    CAS_IN["CAS-saved visible DDL and authority"]

    subgraph COMPILE["Typed compile and completion"]
        COMP["compile_committed\ntyped compile + intermediate filter + Plan + resource selection + materialization"]
        HOLE{"Known hole?"}
        SAFE["If a Score exists,\nsave the safe performance first"]
        HREQ["Completion effect\n(hole_completion)"]
        APPR{"Author approval?"}
        E409["Awaiting approval\n409 on compat routes / commands on /api/pipeline"]
        SCORE{"Score exists?"}
        EDIT["Stop: needs_user_edit"]
    end

    subgraph DELIVER["Performance, persistence, and response"]
        RENDER["render_delivery\nRender Engine 104"]
        SAVE{"save_history?"}
        ROW["History row + lineage\n+ history-link sidecar"]
        TITLE["Work title (optional)\nwork_title effect"]
        QUEUE["Work-file and thumbnail queues\n(best-effort)"]
        RESP["PaintResponse / done event"]
    end

    CAS_IN --> COMP --> HOLE
    HOLE -->|"yes"| SAFE --> HREQ --> APPR
    APPR -->|"approve"| CAS_IN
    APPR -->|"awaiting"| E409
    APPR -->|"decline / fail"| EDIT
    HOLE -->|"no"| SCORE
    SCORE -->|"no"| EDIT
    SCORE -->|"yes"| RENDER --> SAVE
    SAVE -->|"yes"| ROW --> QUEUE --> RESP
    ROW -.->|"optional"| TITLE
    SAVE -->|"no"| RESP
```

## What the entry point settles

There are four drawing entry points: `/api/paint` (one response), `/api/paint/stream` (the same generation with an NDJSON event as each layer settles), `/api/interpret` (up to the saved DDL), and `/api/compose` (starts from the DDL it receives and does not count a work). All four let `pipeline_compat.py` map the request to shared-pipeline options, call `PipelineService.start`, re-read the saved state until the execution settles, and project `view["result"]`. The response also carries the pipeline's variation ID, execution ID, and revision.

The optional `recompose_mode` (`principled` or `chance`) on `/api/compose` chooses the saved DDL's numeric ranges before rebuilding, whoever wrote them, keeping corners and place words. The pure `pipeline_recompose` call and the following direct-DDL run share the configuration and context that `prepare_for` prepared once. The response carries the mode and moves or unchanged reason in `recomposition`, and returns the full DDL actually drawn. A compatible wheel without the function, a core error or an invalid reply rebuilds the original source as before; omitting the mode keeps the old call. Saving a chosen Web option records `composition_seed` and `recompose_mode` on its `layout_change` edge. The original work's database values and the storage of composition readings do not change.

Authenticated `GET /api/composition/ranges` returns the core's `pipeline_composition_ranges()` table (schema `inku.composition-ranges.v1`), preserving names in both languages, rational bounds and the corner flag. It creates no run or drawing. A compatible wheel without the function or an unreadable table returns an empty table. Web folds the display only when a name and its numbers match the same entry, and overlays a rectangle on the work's displayed bounds. Numeric edits enter the existing DDL editing state; invalid numbers keep the rectangle and matching numbers update the name. Saving, copying and text editing use the full source, and generation waits for the explicit redraw.

Before the first LLM call, the request and the host settle the following.

- **Whitespace-only description** — the `PaintRequest` validator rejects it with 422.
- **Cutting labels** — leading numbers and bracketed comments are the author's document, not the description. `PipelineService.start` cuts them once with `description_labels.pipeline_description`, and only the cut description reaches Sketch from life, color catalog selection, In words / Fill the plan, and instruction-language detection. The work and its display keep the description as written. Input that is not empty but becomes empty once cut is refused with 400 before any layer runs. Regeneration from a description (`generate_from_description`) follows the same rule.
- **Idempotent resend** — when `Idempotency-Key` matches a work the same user already saved, that work is returned without creating a new variation. A different description is rejected with 409.
- **Accepted options** — `RunOptions` validates with `extra="forbid"`. The old request fields `stage1_input`, `auto_repair`, and `sketch_grain` remain in the request model, but the compatibility projection does not pass them to the pipeline.
- **Instruction language** — `_resolve_instruction_lang` detects it from the description itself and falls back to the UI language when there is no signal.
- **Models** — `resolved_stage_model` resolves Writing / Fill the plan (Sketch from life, color catalog selection, composition reading, laws stage, color stage, and review use the same model) and completion (formerly Stage 2) separately. The order is the request, then the user's Stage setting, then the manifest default. Composition reading, laws stage, color stage, and review keep their time and send records apart from the primary writing stage.
- **Stages run** — the shared shipping defaults (`inku-app-logic/src/shipping_defaults.rs`) carry composition reading (`composition.read`), laws (`laws`), and colors (`colors`, since 2026-10-20). Cloud models on Server, Android, and Apple run them by default (on-device Vision models skip composition reading). A refinement from a saved work follows its saved settings, so a work saved before the color stage became a default does not take it.
- **Macro catalog** — for a new work only, `resolve_new_work_macro_catalog` resolves the Macro definitions and localized summaries from the enabled plugin documents. A derivation from a saved configuration uses that configuration's definitions unchanged.
- **Resource limits** — the manifest's hard policy and operational budget (four existing limits plus six structural limits) owned by `shipping_defaults.rs` are combined with the administrator's limit settings; a derivation from a saved work keeps that work's budget.
- **Color catalog** — `fixed` uses the explicit ID, `random` picks one other than the current one, and `auto` delegates to the color catalog selection effect. Every catalog's colors are resolved with the render seed in advance, and only the selected one is used.
- **Seeds** — an explicit `render_seed` is used, or else a new 53-bit (JavaScript-safe) seed is drawn; either way it is recorded. `composition_seed` is set only when given.
- **Retired variation** — new requests carry no amplitude or seed, and there is no seed allocation API. Old focus, amplitude and seed remain only in history reads and are never written by new saves. Saved configurations are preserved; only the copy for the next execution omits `stage15_variation`.
- **Retry budgets** — defaults live in `inku-app-logic/src/shipping_defaults.rs`: color catalog selection and completion default to 120 seconds per attempt and up to 4 attempts; Fill the plan defaults to 300 seconds per attempt, 540 seconds in total, and up to 4 attempts (overridable on Server with `INKU_LLM_*`). Sketch from life, composition reading, laws, colors, and In words stages use the default budget unless configured otherwise. When a response hits the output limit (`output_limit_reached`), `provider_wire` retries within the budget with reduced thinking (`thinking: "reduced"`). In developer mode, `developer_disable_llm_retries` limits every stage to one attempt.

## Automatic color catalog selection

Only for a description start with `catalog_mode=auto`, automatic color catalog selection runs before description authoring (`catalog_reading.rs`, `inku.description-color-reading-prompt.v1`, `inku.description-catalog-choice-prompt.v1`). It reads the description's color cues in two steps and chooses a catalog ID among the candidates, and core checks that the ID is valid. Schema violations and transport failures retry within the budget; when the budget is spent or the provider rejects, core selects `default`, records `auto_fallback_default`, and continues the drawing.

## Sketch from life

Only when the author chooses it, one `generate_sketch` effect runs before description authoring (prompt `inku.sketch-supplement-prompt.v1`). The result is one of three, and none stops the drawing.

1. **A supplement** — `supplemented`. The Sketch from life supplement sits beside the description, and In words (or Fill the plan) reads both. The description is never rewritten.
2. **Nothing to supplement** — `not_needed`. The next stage proceeds with the description alone.
3. **Failure or budget spent** — `fallback`. The next stage proceeds with the description alone.

A supplement the author edited, or one already saved, is used as it stands without a model call (`supplied`). The old Stage 0.5 `fine` / `coarse` remain only to display saved works (`sketch.py`).

## Drawing in words (read_and_draw)

The `read_and_draw` route (`machine/written.rs`, `description_{ddl,composition,laws,colors}.rs`, SPEC §12.6.7) lets the model write visible DDL directly from the Saijiki v4 vocabulary and validated Macro definitions without going through an underdrawing JSON.

- **Composition and laws (when selected)** — when enabled, the model first sets composition guidance and selects laws from the description (`description_composition.rs`, `description_laws.rs`). Failures or spent budgets fall back cleanly and continue.
- **Writing (`description_ddl.rs`)** — the model writes visible DDL from the description (plus any sketch supplement and composition guidance). Core compiles and validates the draft, retrying within the budget with compiler reasons and spans if needed; if a drawable residual exists after budget exhaustion it adopts the residual, otherwise it stops.
- **Review (optional)** — when enabled, the host rasterizes the drafted DDL and asks the model once to compare the description, rendered image, and DDL and refine it. If rasterization or review fails, the drafted DDL stands.
- **Colors (when selected, `description_colors.rs`)** — when composition and laws are enabled, a color pass adjusts colors under color laws; if it cannot apply them, the prior DDL proceeds unchanged to the CAS save.

## Fill the plan (formerly Stage 1) — underdrawing and printing

The Fill the plan model on the `stages` route writes no visible DDL string; it returns a closed-typed **underdrawing JSON** (prompt `inku.typed-stage1-work-plan-prompt.v3`). The prompt carries only the finite vocabulary derived from the saijiki, the resolved canvas and catalog identities, and the signatures and localized summaries of validated Macros. It never passes Macro bodies or expanded DDL.

- **Normalization** — `normalize_work_plan` checks each value against the capability matrix (`work-plan-capabilities-v5.json`, generated by asking the compiler one sentence at a time). An out-of-range value becomes unspecified field by field, and a layer without a form is dropped alone. When no layer remains, it counts as a schema violation and retries within the budget.
- **Printing** — `print_work_plan` prints the underdrawing deterministically as visible DDL in the requested language. Only that string reaches the compiler; the underdrawing is transient.
- **Replay of saved executions** — an older response that carries `normalized_ddl` is read unchanged.

## Renormalization and residual adoption

The printed DDL is compiled once before it is saved. When the lock is not `canonical_ready`, the following order applies.

1. **Renormalization** — while the Fill the plan budget (attempts and total time) remains, core asks for a complete replacement DDL, attaching the description, the rejected DDL, the compiler's reasons and source spans, and the corresponding source excerpts. The changed payload gives it a new action identity, but it spends the same Fill the plan budget.
2. **Residual adoption** — once the budget is spent, if `residual_execution_preflight` finds a drawable residual in the sealed execution projection, the full candidate is proposed for CAS save unchanged (save reason `stage1_residual_execution`). The lock does not become `canonical_ready`, and completion never starts from this revision.
3. **Stop** — otherwise the run stops as `stage1_failed` and creates no new work.

A provider rejection (`provider_rejected`) or a semantic violation is never retried. Only unavailable transport, timeouts, rate limits, output-limit truncation (`output_limit_reached`, retried with `thinking: "reduced"`), malformed payloads, and schema violations use the next attempt within the budget.

## Composition reading

The reading receives fixed-layer markers without coordinates and returns roles, relations, tension and joints (`read_composition`, `inku.composition-reading-prompt.v5`). `composition::check` checks the answer. Composition fills open places and prints words and numbers for placements and a point or two endpoints for joints. An omitted or unusable reading uses defaults (`composition_fallback` for a failed reading). If composition fails, the underdrawing stands (`composition_skipped`). Residual adoption bypasses composition.

## Laws stage

After the composition, a reader chooses the laws the work uses from laws of painting, design and music (the golden section, equal repetition, principal and subordinate, patterns, jo-ha-kyū and others; `choose_laws`, prompt `inku.laws-prompt.v2`; their number is not fixed). Core checks the answer against the response schema and the laws' rules and asks again within the same budget with a refused answer's text and reason (from the third request on, with the reasons it refused earlier answers for). Only the layers the laws change are printed again in numbers (numeric points, ends, ranges, angles and sizes), and a document that cannot draw is not committed. When no law can be laid, the composition goes on as it is (`laws_fallback`). The work keeps the laws record (`laws_layers`, `laws_basis`) in its history-link sidecar. The laws move from a saved work (input `SavedLaws`, autonomous refinement) was removed from all apps on 2026-11-13; only the records of earlier children remain.

## Color stage

After the laws stage, a reader chooses the work's colors from laws of color (contrast of hue, harmony of analogous colors, masses of light and dark and others; `choose_colors`, prompt `inku.colors-prompt.v3`). Core estimates how each layer of the Score looks from the renderer's editable SVG (`appearance.rs`) and has the reader choose again a color visible against neither the ground nor the supporting layer or with which the law would not hold. The colors of the layers the description names and a ground color it names are kept; where the description names no ground, the ground's color may be chosen too. When no colors can be laid, the document after the laws stage goes on as it is (`colors_fallback`).

## Saving visible DDL and authority

Core hands the host the visible DDL and the next authority state as one CAS save effect. The host saves the document and the authority in one transaction only when the expected revision matches, and returns the DDL digest, the new revision, and the authority digest. Core checks the match and then reparses only the saved bytes.

- A description-origin variation starts as `stage1_generated` / `description_authoritative`. The first author confirmation that changes the exact source bytes locks it to DDL authority, and reverting the text does not unlock it.
- Direct DDL is `user_authored_ddl` / `ddl_authoritative` from the start.
- A new DDL (a commit from a description, a residual commit, a new direct DDL without a parent) declares the paper's ratio as its first sentence (`Aspect ratio W:H.` / `画面比W:H。`, DDL 26 onward). The declaration makes no instruction, takes no sentence number and is not seed material; it goes into the Score's `canvas.declared_ratio`. Editing or redrawing a saved work adds none.
- A host save failure stops as `host_commit_failed` and keeps the last acknowledged document and authority.
- A resend of the same action identity causes no second revision change (idempotent action acknowledgment).

## Typed compile — the four lock states

`compile_committed` compiles the saved document once and leaves the source digest, semantic digest, compiler lock, Score, demand, and four diagnostic channels in the delivery. The compiler lock has four states, handled as follows.

| Lock state | Meaning | Next |
|---|---|---|
| `canonical_ready` | The whole document became canonical meaning | Intermediate filter |
| `incomplete_known_hole` | There is an unresolved phrase whose exact bounds the compiler can fix | Completion. The independent remainder can still be drawn through the sealed projection |
| `blocked_conflict` | There is a conflict of meaning | Only the independent remainder is drawn through the sealed projection. Not sent for completion |
| `blocked_diagnostic` | Stopped by a diagnostic such as integrity | Stops unless the sealed projection can draw something |

An ambiguous reference, a reference with no candidate, or several candidates are never guessed by first/nearest/last; they fail closed as typed issues. When the state is not `canonical_ready`, `execution_projection` still delivers independent instructions by omitting established local units, and records the omissions as upstream diagnostics. Omitting every drawing unit, or an integrity failure, stops. A sentence without a shape (a surface, tool or sway word written as a shape, for example) that no hole, conflict or blocking diagnostic in it holds is named once by a blocking diagnostic with its span (`missing_entity_head` and the like) and left out (DDL engine 71 onward, and since 89 whatever is wrong in the other sentences; until then the whole document stopped with `missing_canonical_semantic_identity`, which carries no span).

## Completion (formerly Stage 2)

When the lock of the saved DDL carries known holes, or the work's record shows a range whose words alone were edited (A3), core requests the completion effect without waiting for a separate author command (prompt `inku.visible-ddl-hole-completion-prompt.v5`). Before that request, the host saves the safe performance if a Score exists (Server, Android and Apple alike).

- The request carries only the target source text, confirmed typed facts, the finite vocabulary, and the accepted syntax. It carries no description, unrelated clauses, Score, or renderer instructions.
- The response is one correction or unresolved reason per short target ID. Core checks that the IDs match, with no duplicates or omissions, and restores the actual hole IDs, allowed spans, and digests from the saved request and the lock.
- A candidate is recompiled as a whole and checked against meaning and diagnostics outside its range. Only units proven independent can be adopted partially.
- A valid candidate waits for the author in `awaiting_patch_approval`. Approval revalidates the base revision and the proposal digest and CAS-saves; a decline leaves the saved DDL unchanged. Neither repeats the request automatically on the same revision.
- A failed or exhausted completion request becomes `needs_user_edit` and keeps the saved DDL.

A compatibility route (such as `/api/paint`) answers 409 with the current view when it reaches the approval wait; approval and decline go through `/api/pipeline/executions/{id}/commands`.

## Intermediate filter (formerly Stage 1.5) — settling meaning

No model call. It takes only `canonical_ready` meaning (anything else goes through the sealed projection), verifies its input, and fixes the identity of effective meaning. Mapping `place:center` to focus candidates was removed on 2026-09-27, and explicit variation was retired on 2026-10-04; a `stage15_variation` that a saved configuration or an older host still carries is read and ignored. The identity of effective meaning is bound to the lock-verified pre and expanded meaning digests and the attested optional `composition_seed`; it never mixes in the render seed or the source spelling. The same input and the same seeds give the same effective meaning.

## Plan, resource selection, materialization

- **Plan** — `plan_verified_stage15_with_policy` makes one symbolic Plan per instruction and per declared Macro Emit. It carries the exact count, resolved size, appearance, angle, position, layout formula, and origin, and makes no instance arrays or copies of Score instructions. A field, relation, or coordination that cannot hold is omitted at its smallest unit and recorded as a diagnostic.
- **Resource selection** — `select_composition_plan_resources` checks demand against both the hard policy and the operational budget before any instance is made. When an explicit count on a single primitive exceeds it, the largest safely executable prefix in source order is delivered, and the requested count, the executed count, and the reason go into the resource diagnostic. A coordinated placement or Macro whose partial execution would break its structure is omitted as a whole unit, and independent successors continue.
- **Materialization** — `materialize_selected_composition` writes the Plan as a replayable compact recipe. From the Score 0.10 baseline, only works with additional fields use later versions (a numeric attachment position 0.11, an endpoint target or ink spread 0.12, attachment partway 0.13, member cycles 0.14, mirroring 0.15, the thick side 0.16, intensity off flat fills 0.17, a numeric fill range's origin 0.18, cells for copies 0.19, joints 0.20, the free line 0.21, brushmarks 0.22, object templates 0.23, Saijiki v3 onward touches 0.24). The Score carries a snapshot of the resource policy but no self-declared demand.
- **Outcome** — `complete` with no omissions, `complete_with_omissions` with some. If the omissions leave nothing to draw (no instruction and no ground), the outcome is `stopped`; a background-only empty work is never a success.

## Performance — Render Engine

The host supplies trusted render options (resolved color map, render seed, Lift the stroke limit (`wild`), canvas, profile, clip policy). The core's `render_delivery` checks that the compiler options used for compilation, the canvas registry, the catalog, the resolved colors, the Score digest, and the resource authority all match before it calls `render_with_resources`.

- For a compact Score, `finalize_saved_score` recomputes demand against the saved policy, and typed performance samples instances from the recipe. The Score holds no instance coordinates.
- A unit whose fill boundary cannot be clipped, or exceeds the clip limits, is omitted as its whole source or coordinated group, and the performance is repeated. No part of a count is left behind.
- On a paper of another ratio than the declaration, the host's `canvas_fit: contain` centres the largest frame of the declared ratio that fits the paper and lays the composition out in it. The background and ground cover the whole paper, and marks are not cut at the frame (Render Engine 104).
- Render Engine 104 is the same on the Server, Android and Apple (macOS / iPad / iPhone). **The same Score, seeds, and drawing conditions reproduce the same work.** There is no runtime fallback or past-engine selector, and history display SVG returns the saved copy.

## Identity and persistence

- `dh1` — the hash of the normalized description.
- `rh3` — the edition identity. Its inputs are **Score, render seed, Lift the stroke limit (`wild`), engine ID/version, and color catalog ID** only (`db.py:render_hash_for_item`). The SVG string, the description, the DDL, and the raw model response are not included.
- `save_result` saves. With `save_history`, `db.add_item` writes the history row and the lineage node (and an edge only when an explicit parent and `derivation_kind` exist), and `VariationAuthorityStore.link_history` ties the variation, revision, and source digest to the fork sidecar (configuration, host context, the four diagnostic channels, renderer diagnostics, `resource_execution`). Then the work-file and thumbnail jobs go to best-effort queues. Optional work naming (`work_title.rs`, `inku.work-title-prompt.v1`) runs after save and never blocks persistence if it fails.
- The idempotency key is the request's `Idempotency-Key`, or else a value derived from the variation, the revision, and `rh3`. A matching resend creates no new row; if the link points to another variation or revision, the resend is rejected as `idempotency_conflict`.
- Without `save_history`, no history is written; the work count still increases unless `count_generation` is false.

## Response and diagnostics

`PaintResponse` (the `done` event in the stream) returns the record of decisions along with the picture — the models used, the seeds, the color catalog and the actual colors, the canvas, the limits, the DDL and engine versions, `rh3`, the Sketch from life state, and `compiler_outcome` with `pipeline_diagnostics` (upstream, downstream, resource omissions, relation omissions, renderer diagnostics, `resource_execution`).

- The diagnostics are also saved in the history sidecar, so reopening the history restores that revision's diagnostics. If a sidecar is corrupt, only that work shows a warning, and the saved DDL, Score, and SVG stay visible.
- The log receives only `pipeline_compiler_outcome`: diagnostic counts and a safe projection that excludes the source text.
- Raw provider traffic is kept only for an execution run in developer mode with `developer_capture_provider_io`, as an owner-scoped record readable through `/api/pipeline/executions/{id}/provider-observations`. It never enters ordinary history, responses, or logs.
- The system prompts sent to the provider across up to 16 stages (two-step color catalog selection, Sketch from life, In words stages, Fill the plan, composition reading, laws, colors, image writing and review, completion, and work title) are kept in the execution's context, the last send of each stage per execution (on a retry, the last send with compiler feedback). Stages such as Sketch from life, composition reading, laws, and colors keep the sent messages too. Only the owner reads them through `/api/pipeline/variations/{id}/system-prompts`, and the Web provenance drawer's Prompts tab shows them. A stage that called no model is null, and an execution saved before this record reads `recorded: false`.
- The stream re-reads the execution and reports, in order, `sketch` (when Sketch from life ran), `stage1` (the saved DDL), `score` (the instruction count), and `done` (the ordinary response). A failure before the first event arrives as its HTTP status, and a failure after it (including an approval wait for a completion proposal) as an in-band `error` event. The `tokens_in` and `tokens_out` of `sketch`, `stage1`, and `score` are null. The Server counts every send's tokens by stage into the execution's `provider_usage` (SPEC §12.5), but the stream reports the running counts in the `progress` event (`stage_tokens`, `total`) and the work's counts in `done` (`tokens_in_stage1` through `tokens_out_stage2`, and `provider_usage`).
- While a model call is awaited, the running view carries `provider_attempt`: the effect, the one-based attempt, the stage's most attempts, and the wait and time limit. The shared core counts and bounds them from the saved snapshot (`pipeline_provider_attempt`), and the Server adds the deadline `deadline_at` (epoch ms) only to an attempt it began itself. The stream sends `attempt` whenever an attempt begins and once the last one has ended (null).
- While nothing settles it still sends `wait` every 10 seconds, so that a proxy does not drop a silent body, and it cancels the run of a reader that has left (a stop, a closed page). The three plain entry points ask every second while they wait whether their reader is still there and cancel the run of one that has gone. The Web's proxy aborts its API request once the browser's connection closes (SvelteKit's request signal works only while the request body is arriving). The Web running indicator shows the count, as awaiting a reply on the first attempt and as retrying on any later one.

## The decisions, in one table

| # | Where | Condition | Consequence | Record |
|---|---|---|---|---|
| 1 | Entry | Whitespace-only description | 422; nothing runs | — |
| 1a | Entry | Description that is empty once labels are cut | 400; nothing runs | — |
| 2 | Entry | `Idempotency-Key` matches a saved work | Returns the saved work (409 if the description differs) | — |
| 3 | Entry | `seed_text` present | Not read (Another performance was removed on 2026-10-14) | — |
| 4 | Pool | Retained runs at the limit and all busy | 429 `pipeline_capacity_reached` | — |
| 5 | Color catalog | Selection failure or budget spent | Continues with `default` | `catalog_mode=auto_fallback_default` |
| 6 | Sketch from life | Request failure or budget spent | Continues with the description alone | `sketch_state=fallback` |
| 7 | Sketch from life | Nothing to supplement | Continues with the description alone | `sketch_state=not_needed` |
| 7a | In words | Composition, laws, colors, or review fails or spends budget | Continues with the prior valid state/DDL | stage fallback record |
| 7b | In words | Writing produces no drawable DDL | Adopts residual if drawable; otherwise stops | upstream diagnostics / stop reason |
| 8 | Fill the plan / Writing | Transport/schema failure or output limit reached | Retries within budget (`thinking: "reduced"` on output limit) | `retry_scheduled` event |
| 9 | Fill the plan | Provider rejection or budget spent | Stops; no work is created | `stage1_failed`, provider failure class |
| 10 | Fill the plan | Compiler does not fully accept; budget left | Renormalizes with reasons and spans | `retry_scheduled` (`semantic_violation`) |
| 11 | Fill the plan | Same, budget spent, residual exists | Saves the full candidate; draws only the residual | `complete_with_omissions`, upstream diagnostics |
| 11a | Composition reading | Unusable answer or budget spent, or an on-device Vision model | Places the layers with the default reading and goes on | `composition_fallback` / `composition_skipped` |
| 11b | Laws stage | No law can be laid, or budget spent | Goes on with the composition | `laws_fallback` |
| 11c | Color stage | No colors can be laid, or budget spent | Goes on with the document after the laws stage | `colors_fallback` |
| 12 | Save | CAS mismatch or save failure | Stops; keeps the last document and authority | `host_commit_failed` |
| 13 | Compile | Known holes present | Saves the safe performance first, then requests completion | `typed_ddl_parsed`, hole IDs |
| 14 | Completion | Valid candidate | Waits for the author (409 on compatibility routes) | `awaiting_patch_approval` |
| 15 | Completion | Failure or decline | Keeps the saved DDL and waits for the author's edit | `needs_user_edit` |
| 16 | Lower | Part cannot hold | Omits the smallest unit and continues | Downstream diagnostics, `complete_with_omissions` |
| 16a | Compile | A sentence without a shape that no hole, conflict or blocking diagnostic in it holds | Names that sentence alone with its span and leaves it out | `missing_entity_head` and the like, `complete_with_omissions` |
| 17 | Resources | A single primitive's count exceeds the limit | Delivers the largest executable prefix | Resource diagnostic (requested, executed, reason) |
| 18 | Resources | A coordinated unit exceeds the limit | Omits the whole unit | Resource omission |
| 19 | Lower | Nothing left to draw | Stops | `stopped`, `needs_user_edit` |
| 20 | Performance | Fill cannot be clipped or exceeds clip limits | Omits the whole source and performs again | Renderer diagnostics |
| 21 | Save | Queue full | Skips the file only; the DB is written | — |
| 21a | Work title | `work_title` fails or is skipped | Work save finishes normally | untitled work |
| 22 | Save | Idempotency key matches | Creates no new row | `_idempotent_replay` |
| 23 | Stream | Failure after the first event | An `error` event rather than HTTP | Status and detail |

## Works written from an image

This entry starts from an image instead of a description (the Server/Web image tab, the CLI's `paint --image`, and the image entry in the Android and Apple apps; SPEC §12.6.6). On the Server, `POST /api/pipeline/images` reads the image (JPEG, PNG, GIF or TIFF, up to 32 MiB) with Pillow (a GIF's first frame, with EXIF orientation applied), shrinks it under the core's policy (`inku.image-input-policy.v1`: a long side of 1568 pixels, JPEG quality 90, up to 4 MiB), and returns an owner-scoped temporary ID, a thumbnail, the dimensions and the nearest paper. `POST /api/pipeline/variations` (`kind: image`) starts the run (Android and Apple start from the device host with the same input), and core decides in this order.

1. With the color catalog set to `Choose from image automatically`, it compares each candidate's nine colors with the image and chooses a catalog (the default catalog when that fails, `catalog_fallback`).
2. The Vision model writes the DDL (`write_image_ddl`). Core declares the image's ratio as the first sentence, names each line not drawn as written with its reason and hint, and asks once again. The compile leaves out a sentence without a shape; a sentence that still stops the whole work is named by compiling each line alone and dropped.
3. The host draws the written DDL (`draw_image_review`, a PNG with a long side of 1024 pixels), and the model, shown the image, the drawing and the DDL, corrects it once (`review_image_ddl`). When it cannot be drawn, the written DDL stands.
4. The remaining DDL is committed as a DDL edit (reason `image_ddl`). With no readable answer the run stops as `image_ddl_failed`, and with nothing to draw as `image_ddl_undrawable`. Unread lines are not completed after the commit.

The work keeps its source note (`image_provenance`) and the core's record (`image_ddl`, with the DDL before review), with `input` and `source_text` empty; the image is not saved. On a paper of another ratio it is fitted without a question (`canvas_fit: contain`).

## Replaying older Scores

`/api/render-score` and `/api/render-svg` perform a saved or external Score again; they read neither a description nor DDL.

- **Compact Score (0.10 through 0.24)** — `ProductPipelineEffects.replay` calls the shared core's `render_saved`. The saved resource policy is used only for a work with a Server-owned history link; otherwise the installation default applies. A Score cannot declare its own budget.
- **Older Score below 0.10** — Stored Server Scores are normalized once with the previous structural compatibility. Normal redraw and save pass the Score directly to core and return a refusal as 422.
- Either way, naming a work (`work_id`) uses that work's color snapshot (`render_color_map`) and limits, never today's catalog definition.

## Diagram evidence

`PIPE-HOST`, `PIPE-MACHINE`, `PIPE-CATALOG`, `PIPE-SKETCH`, `PIPE-S1`, `PIPE-COMPOSITION`, `PIPE-LAWS`, `PIPE-COLORS`, `PIPE-CANVAS`, `PIPE-TYPED-DDL`, `PIPE-HOLE`, `PIPE-IMAGE`, `PIPE-WIRE`, `PIPE-S15`, `PIPE-LOWER`, `PIPE-LIMITS`, `PIPE-RENDER`, `PIPE-COMPAT`, `PIPE-HISTORY`, `DATA-AUTHORITY`, `DATA-IMAGE`, `API-LIMIT`, `DATA-DH1`, `DATA-RH3`, `DATA-FALLBACK`. The primary evidence is `pipeline_compat.py:{paint,paint_events}`, `description_labels.py`, `pipeline_api.py:PipelineService`, `pipeline_product.py:{prepare,provider_for,render_options,save_result,replay}`, `pipeline_images.py`, `inku-app-logic/src/shipping_defaults.rs`, `inku-pipeline/src/machine.rs`, `machine/{written,description,image}.rs`, `catalog_reading.rs`, `work_title.rs`, `protocol.rs:RetryPolicy`, `inku-ddl/src/compiler_execution.rs:execute_compilation_with_resources`, `inku-render/src/render.rs:render_with_resources`, `persistence/legacy_score_backfill.py`, and `db.py:render_hash_for_item`.

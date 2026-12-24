# DDL Processing Pipeline

Normal Server/Web, Android, and Apple (macOS / iPadOS / iOS) share the same Rust authoring state machine, typed compiler, lowerer, renderer, and provider wire layer (`provider_wire`). The former Python and Kotlin plan-filling, intermediate-filter, completion, and coerce paths (old Stage 1, Stage 1.5, Stage 2, and coerce) left the new-work path on 2026-09-14, with no runtime switch or Python fallback.

## Stages and Owners

Drawing has four entry paths. Prose descriptions take either the default **"In words" (`read_and_draw`)** route or structured **"With a plan" (`stages`)**; **"From an image" (`image`)** and **Direct DDL** converge into the same shared state machine and deterministic compile-to-render pipeline (see [SPEC.md](../../SPEC.md) §12.6–§12.7).

| Stage | Input → Output | Contract | Owning Module |
|---|---|---|---|
| Host input | Description, image, or direct DDL → typed command | Strips leading sequence numbers and bracketed labels before entering core while retaining verbatim source on the work (label contents feed "In words" reading). Direct DDL is never converted back to prose | Server / Android / Apple pipeline host |
| Authoring state machine | Snapshot + command / effect result → next snapshot + events + at most 1 effect | Deterministic. Externalizes provider calls, review-picture drawing, and atomic saves as typed effects; core decides retries, fallbacks, and authority transitions | `core/crates/inku-pipeline` |
| Automatic work title effect (optional) | Description → short title | Runs on prose starts when `auto_title=true` (`inku.work-title-prompt.v1`). Failure falls back without blocking drawing | `inku-pipeline/src/work_title.rs` |
| Color-catalog selection effect (optional) | Description or image + catalog candidates → catalog ID | For prose with `catalog_mode=auto`, runs in **two steps** (`catalog_reading`: read light/color with verified quotes → pick from anonymous 9-color swatches, or seed-select if empty with `catalog_seed`). One step for images. Exhaustion falls back to `default` | `inku-pipeline/src/catalog_reading.rs`; `inku-pipeline/src/machine/image.rs` |
| In words (`read_and_draw`, Web/app default) | Description → reading (opt.) → composition & laws (opt.) → direct DDL → review (opt.) → colors (when composed) | Reads speaker viewpoint and core images with anchor checks (`read_description`), chooses 1 of 7 forms and 19 laws (`compose_description`), writes numeric DDL with law checks, C1–C6 card expansion, and one compiler retry, optionally revises against host-drawn `draw_image_review` (`review_description_ddl`), and finishes with `choose_colors` | `inku-pipeline/src/machine/description.rs`; `description_{ddl,composition,laws,colors}.rs` |
| With a plan: sketch + underdrawing (`stages`) | Description → sketch (opt.) → underdrawing JSON → visible normalized DDL | Optional `generate_sketch` (failure continues with prose alone). Underdrawing (`inku.work-plan.v2`, capability matrix `v3`) uses closed enums only and prints deterministically to target-language DDL. Rejected candidates re-normalize within budget or propose drawable remainder via residual adoption | `inku-pipeline/src/machine.rs`; `prompts.rs`; `inku-ddl/src/work_plan.rs` |
| With a plan: composition, laws, colors | Settled underdrawing DDL + description → DDL printed with numeric ranges, laws, and colors | Composition reading (`read_composition` v4) → laws stage (`choose_laws` v2, 19 laws, recording `laws_layers`/`laws_basis`) → color stage (`choose_colors` v2, 18 color laws). Default on Server, Apple, and Android cloud models (excluded on Android on-device local models) | `inku-pipeline/src/{composition_reading,composition,laws,laws_record,colors,appearance}.rs` |
| From an image (`image`, all apps) | Image ref + DDL guide → Vision DDL → reviewed DDL | Skips sketch, underdrawing, composition, laws, and colors. Optional `select_image_catalog` → `write_image_ddl` (one compiler retry) → `draw_image_review` → `review_image_ddl`. Image bytes never enter the core | `inku-pipeline/src/{image_ddl,machine/image}.rs` |
| CAS save | DDL candidate + revision → stored visible DDL | Advances source and authority only after matching atomic save acknowledgment, then re-parses saved bytes. New DDLs declare paper/image aspect ratio on line 1 (DDL 26+); composed "In words" commits also print per-thing title lines (DDL 27+) | Authority store / pipeline host |
| Typed compiler | Visible DDL + definition locks → verified meaning + diagnostics | Verifies source, provenance, and plugin definitions (`inku.macro-definition.v2` / bundled `Nature.leaves` `2.1.0`) and runs bounded expansion over Saijiki v4 (16 categories + 11 relations). Lock is one of 4 states (`canonical_ready`, `incomplete_known_hole`, `blocked_conflict`, `blocked_diagnostic`) | `core/crates/inku-ddl` |
| Completion (known holes) | Known hole → patch candidate → author approval | Never called when no hole exists. Proposes span- and digest-bounded patches; approved patches re-enter CAS save and re-parse (skipped on residual adoption and image-authored works) | Shared state machine + host provider/store |
| Intermediate filter, Plan, resource selection, materialization | Verified meaning + `composition_seed` → compact Score (0.10–0.24) | Fixes effective-meaning identity without an LLM, runs pure resource-ceiling preflight before materialization, and lowers to the minimum compatible Score version (10 primitives, 13 color catalogs) | `core/crates/inku-ddl`; `core/crates/inku-score` |
| Render Engine 104 | Score + policy + `render_seed` + host options → SVG + metadata | Supports 4 SVG profiles (`display`, `editable`, `compat`, `live`) and `canvas_fit`. Unclippable units trigger whole-source omission replay. Same Score, seed, and options reproduce the same performance | `core/crates/inku-render` |
| History, lineage, sidecars | DDL / Score / SVG / authority context → DB rows, nodes, edges | Preserves exact revision source, config, seeds, catalog, budget, definition locks, 4 diagnostic families, completion record, laws records, and image provenance; never infers lineage from similarity | Server SQLite (v10) / Android Room (v18) / Apple GRDB (v13) |

Decision contracts are canonical in [SPEC.md](../../SPEC.md) §12.6–§12.8; step-by-step decision flow lives in `description-to-svg.md`.

## Normal Authoring

```mermaid
flowchart TD
    subgraph ENTRY["Entry Paths (Shared Host Protocol)"]
        DESC["Description input"]
        IMAGE_IN["Image input\n(Web / CLI / Android / Apple)"]
        DIRECT["Direct DDL"]
    end

    subgraph DESC_PRE["Shared Prose Pre-Stages (Optional, Non-Blocking)"]
        PRE_TITLE["Auto work title (work_title)"]
        PRE_CAT["Two-step color catalog\n(catalog_reading → anonymous 9-color choice)"]
    end

    subgraph ROUTE_WORDS["Route A: In Words (read_and_draw, Web/App Default)"]
        RD_READ["Reading / sketch (opt., anchor-checked)"]
        RD_COMP["Composition & laws (opt., 7 forms / 19 laws)"]
        RD_WRITE["Direct DDL write + 1 retry\n(law check, C1–C6 card expansion)"]
        RD_REV["Review picture + visual revise (opt.)"]
        RD_COL["Colors (when composed)"]
    end

    subgraph ROUTE_PLAN["Route B: With a Plan (stages, API/CLI Default / On-Device)"]
        PL_SK["Sketch from life (opt.)"]
        PL_S1["Underdrawing JSON → print DDL\n(budgeted re-normalization / residual adoption)"]
        PL_COMP["Composition reading → Laws → Colors\n(default on Server / Apple / Android cloud)"]
    end

    subgraph ROUTE_IMG["Route C: From an Image (image)"]
        IMG_CAT["Image color catalog (opt.)"]
        IMG_WRITE["Vision DDL write + 1 retry"]
        IMG_REV["Review picture + visual revise"]
    end

    subgraph SHARED_DET["Shared Deterministic Pipeline (Post-CAS Convergence)"]
        DDL["Saved visible DDL\n(authority + revision + aspect / title lines)"]
        COMPILER["Typed Compiler (inku-ddl engine 79)\n4-state lock + bounded Macro expansion"]
        HOLE{"known hole?"}
        COMPLETE["Completion patch candidate → author approval"]
        EDIT["Retain DDL and await author edit"]
        LOWER["Intermediate filter → Plan → resource select → materialize\n(compact Score 0.10–0.24)"]
        RENDER["Render Engine 104\n(display / editable / compat / live, canvas_fit)"]
        HISTORY[("History / Lineage / Sidecars")]
        FAIL["Typed stop (no new work saved)"]
    end

    DESC --> PRE_TITLE --> PRE_CAT
    PRE_CAT -->|"In words"| RD_READ --> RD_COMP --> RD_WRITE --> RD_REV --> RD_COL -->|"CAS save"| DDL
    PRE_CAT -->|"With a plan"| PL_SK --> PL_S1
    PL_S1 -->|"Full acceptance"| PL_COMP -->|"CAS save"| DDL
    PL_S1 -->|"Residual adoption"| DDL
    PL_S1 -->|"Unusable / budget spent"| FAIL

    IMAGE_IN --> IMG_CAT --> IMG_WRITE --> IMG_REV -->|"CAS save"| DDL
    IMG_WRITE -->|"Undrawable"| FAIL
    DIRECT -->|"CAS save"| DDL

    DDL --> COMPILER --> HOLE
    HOLE -->|"Yes"| COMPLETE
    COMPLETE -->|"Approved: CAS re-save"| DDL
    COMPLETE -->|"Declined / failed"| EDIT
    HOLE -->|"No"| LOWER --> RENDER --> HISTORY
```

Provider patches are proposals only and are never applied directly by the host. A host calls the provider once per effect and returns any failure to the core. Shared `provider_wire` (`inku.provider-wire.v1`) builds request payloads and parses replies; hosts hold only credentials, HTTP transport, rate limiting, and observations. The core also names the headers a request goes with, and the hosts add the key and send the rest as they are. Since 2026-12-10 a Sign in with ChatGPT request (the drawing stages and Vision) puts the system prompt whole in the first `input` message, with the role `developer`, instead of a top-level `instructions`, and carries a `session-id` header with the same value as the body's `prompt_cache_key`, so that the plan reads the requests with the same key from its cache (SPEC §12.5). The core decides the next effect or bounded termination.

Composition reading, laws, and colors never abort a drawing on unusable replies or exhausted budgets: composition falls back to the default reading (`composition_fallback`), while laws and colors commit the prior stage's document. Residual adoption never opens hole completion and carries `complete_with_omissions` plus original diagnostics into persistence. When a hole exists alongside a valid Score, hosts save a safe performance before requesting completion (across Server, Android, and Apple). Neither image-authored nor "In words" runs auto-complete unread lines after commit.

## API and Platform Boundaries

```mermaid
sequenceDiagram
    participant C as Web / CLI / Android / Apple UI
    participant H as Host Adapter (Python / Kotlin / Swift)
    participant A as Shared Authoring Core (inku-app-logic / inku-pipeline)
    participant L as LLM Provider
    participant P as Persistence (SQLite / Room / GRDB)
    participant R as Shared Renderer & Raster (inku-render / resvg)

    C->>H: Authoring command
    H->>A: Snapshot bytes + input envelope
    loop While core returns an effect
        alt Provider effect (provider_wire)
            A-->>H: Typed effect action (with request payload)
            H->>L: Single transport attempt (no host retry)
            L-->>H: Response or transport failure
            H->>A: Identity-preserving effect result
        else Review-picture effect (draw_image_review)
            A-->>H: Draft DDL, paper, dimensions
            H->>R: image_review_svg → PNG raster
            R-->>H: PNG reference
            H->>A: image_review_drawn / undrawn
        else Save effect (CAS)
            A-->>H: Visible DDL + authority revision
            H->>P: Atomic save (document + authority)
            P-->>H: Matching save ack
            H->>A: Save result
        end
        H->>P: Execution snapshot (CAS)
    end
    A-->>H: Compiled delivery (Score + diagnostics) or typed stop
    H->>A: Render input (trusted options + clip policy)
    A->>R: render_delivery (Render Engine 104)
    R-->>A: SVG + metadata
    A-->>H: Step result + rendered SVG
    H->>P: History row + authority link + sidecar
    H-->>C: Response / view
```

The Server's Python adapter, Android's Kotlin/JNI adapter, and Apple's (macOS / iPadOS / iOS) Swift/UniFFI adapter are thin host layers that never duplicate semantics. Android routes through `InkuRepository` → `AndroidWorkPipeline` → `SharedPipelineHost` → JNI, and Apple routes through `PipelineHost.swift` → UniFFI. The `draw_image_review` effect is shared by both image-authored runs and "In words" visual review.

Web and CLI use the same server pipeline service through existing HTTP routes: `/api/interpret` runs through saved DDL, `/api/compose` from direct DDL through rendering, and `/api/paint` from description through rendering (plus history save when `save_history` is set). When patch approval is needed, compatibility routes return 409 with the current view and author commands continue via `/api/pipeline/executions/{id}/commands`.

## Re-entry Points

| Action | Preserved | Re-entry Point |
|---|---|---|
| DDL edit | Authoring origin, CAS, original history | Same settings: CAS save of author DDL then compiler; changed settings: parent-linked direct-DDL variation |
| Patch approval / decline | Base revision and proposal digest | Approval re-validates base and CAS-saves; decline keeps saved DDL |
| Change the placement (layout / place a thing) | Saved visible DDL, original meaning, render attributes | Works with titled chunks move one thing via `chunk_moves` (`place`) as a direct-DDL fork; others recompose numeric ranges via `pipeline_recompose` (By principle / By chance) |
| Change composition and laws (form / main law / thesis) | Description, reading, things named by description | Re-enters "In words" with `composition_form`, `composition_main_law`, or `composition_thesis` (AI thesis proposals via `POST /api/composition/theses`) as `composition_form_change` |
| Model comparison, sketch toggle, catalog / canvas change | Original variation untouched | New parent-linked variation with only the targeted option changed |
| Touch / ground / color-arrangement variants | Saved Score, DDL, seeds, description lock | Shared core `saved_variants` swaps only the targeted Score slice and saves a child without starting an execution |
| Canvas fit | Saved Score, version, DDL, seeds | Re-renders saved Score into a fitted frame on another paper (`fit_render`) as a `canvas_fit` child |
| Paint from pre-review DDL (image work) | Original work and `image_ddl.before_review` | Runs that text as a parent-linked `ddl_edit` |
| Work pack (`.inkupack`) import & legacy fork | Original history and saved authority | Work packs import with saved authority for further refinement; legacy works fork via `legacy/{history_id}/fork` |

Note: AI autonomous refinement (`laws_change`, `chunk_move`) and juxtaposition (`juxtaposition`) were removed from all apps on 2026-11-13; they have no new-run entry points and remain read-compatible only for historical children and lineage edges. Selecting past history always uses that revision's persisted context rather than inferring from the latest snapshot.

## Persistence Compatibility and Platform Boundaries

- Saved SVGs are the display record of their edition; old Scores and artifacts stay readable.
- Shared Rust decides meaning for new works. Legacy works prioritize saved Score/SVG and saved context rather than reinterpreting old DDL.
- Saved Score replay splits by version: compact Scores (0.10–0.24) go to shared core `render_saved` with saved resource policy and recomputed demand. Scores below 0.10 are normalized once and then passed directly to checked performance. Neither re-reads descriptions or DDL.
- Plugin vocabulary uses `inku.plugin-package.v2` / `inku.macro-definition.v2` (including bundled `Nature.leaves` `2.1.0`), validated and supplied by `inku-app-logic`; saved works retain definition and lock copies.
- The Server ships `inku-app-logic`, authoring pipeline, renderer, and `resvg` in one native wheel (`inku-render-python`); Android binds via JNI and Apple (macOS / iPadOS / iOS) via UniFFI (XCFramework).
- Image-authored works (the Image tab) are implemented across Server, Web, CLI, Android, and Apple.

## Generation Conditions and Identity

The direct materials of `rh3` are Score, `render_seed`, `wild`, engine identity, and rendered color catalog ID. Other settings affect edition identity only when they change Score or direct materials.

| Condition | Resolved By | Stored In |
|---|---|---|
| Visible DDL source / authority / revision | Authoring state machine + CAS store | Snapshot / history link |
| Macro definitions / catalog / canvas identity | Compiler lock verification, host option resolution | Definition lock / config / history |
| Automatic work title | Optional `work_title` effect | History `title` column (Server DB v8+) |
| Color catalog (incl. auto) | Two-step `catalog_reading` / image catalog effect + host resolution (13 catalogs) | `catalog_id` / `catalog_mode` / `render_color_map` |
| Sketch / reading | `read_description` (In words), `generate_sketch` (With a plan), or author text | `sketch_text` / `sketch_state` / `description_ddl` |
| Composition, laws, colors | Stage effects print numeric ranges, laws, and colors into visible DDL | Visible DDL / sidecar `laws_layers` & `laws_basis` / prompt records |
| Declared aspect ratio / fit | Line 1 of DDL (DDL 26+) and host `canvas_fit` | Score `canvas.declared_ratio` / `canvas.fit` |
| Image input | Image effects and temporary host memory store | History `image_provenance` / `image_ddl` |
| `composition_seed` | Intermediate filter + lowerer | Config / render metadata |
| Resource policy / operational budget | Materializer + checked performance | Score policy / history |
| `render_seed` / `wild` / resolved color map | Render Engine 104 | Render metadata / history |
| Model selection | Host transport per provider effect (one drawing model + separate Vision) | Effect metadata / history |

## Implementation Locations

| Boundary | Primary Implementation |
|---|---|
| Shared app rules / unified facade | `core/crates/inku-app-logic` (`shipping_defaults.rs`, `pipeline_manifest.rs`, `saved_work.rs`, `plugin_package.rs`, `plugin_work.rs`, `workpack.rs`) |
| Shared state machine / protocol / pre-stages | `core/crates/inku-pipeline` (`machine.rs`, `machine/description.rs`, `machine/image.rs`, `protocol.rs`, `catalog_reading.rs`, `work_title.rs`) |
| In words / composition theses & rules | `inku-pipeline/src/{description_ddl,description_composition,description_laws,description_colors,composition_theses,composition_rules}.rs` |
| Composition, laws, colors (With a plan) | `inku-pipeline/src/{composition_reading,composition,recompose,laws,laws_record,colors,appearance}.rs` |
| Image-authored works | `inku-pipeline/src/{image_ddl,machine/image}.rs` |
| Provider wire formatting & parsing | `inku-pipeline/src/provider_wire.rs`, `provider_wire/chatgpt.rs` |
| Saved-work variants, moves, identity, 3D | `inku-pipeline/src/{saved_variants,retouch,chunk_moves,identity,ddl3d}.rs` |
| Typed compiler / underdrawing / filter / lowerer | `core/crates/inku-ddl` (`work_plan.rs`, `canvas_ratio.rs`, `completion_record.rs`, `assets/saijiki-v4.json`, `assets/nature-leaves-v2/`) |
| Score schema / compatibility / resource policy | `core/crates/inku-score` |
| SVG rendering / raster / display | `core/crates/inku-render`, `inku-svg-raster`, `inku-display`, `inku-display-gpu` |
| Server host | `server/src/inku_server/pipeline_{runtime,api,candidate,defaults,product,provider,compat,images}.py`, `saved_work.py`, `persistence/legacy_score_backfill.py` |
| Android host | `android/.../pipeline/{SharedAuthoringPipeline,SharedPipelineHost,AndroidWorkPipeline,NativePipelineBridge}.kt`, `core/crates/inku-render-android` |
| Apple host | `apple/Packages/InkuHost/Sources/InkuHost/PipelineHost.swift`, `apple/Packages/InkuCore/`, `core/crates/inku-pipeline-uniffi` |
| Product contract | [SPEC.md](../../SPEC.md) §12.6–§12.8, §12.11, §18, §19 |

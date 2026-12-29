# Server components

## API surface

`api.py` owns process-wide assembly (FastAPI app, lifespan, and middleware), while endpoint bodies live in purpose-specific routers and the shared pipeline router. Router-level default dependencies and per-route dependencies both participate in authorization. `test_route_module_split.py` checks live routes' `endpoint.__module__` so endpoints do not regress back into `api.py`. The personal ChatGPT router exposes the OAuth/profile/catalog boundary and delegates to dedicated auth, store, transfer, runtime and provider modules.

```mermaid
flowchart LR
    API_PY["api.py\napp / lifespan / middleware"]

    subgraph R_PUB["Public and auth routers"]
        PUB["public (12)"]
        AUTH["auth (4)"]
    end

    subgraph R_WORK["Drawing, work, and lineage routers"]
        RENDER["render (17)"]
        PIPELINE["pipeline_api.py (22)\n/api/pipeline"]
        HISTORY["history (24)"]
        LINEAGE["lineage (9)"]
        DESC["description (2)"]
        FEEDBACK["feedback (3)"]
    end

    subgraph R_USER["Personal and extension routers"]
        ME["me (15)"]
        CHATGPT["chatgpt (12)"]
        PLUGINS["plugins (9)"]
    end

    subgraph R_ADMIN["Admin routers"]
        SETTINGS["settings (24)"]
        USERS["users (8)"]
    end

    subgraph INFRA["Authorization and shared base"]
        DEPS["api_core/deps.py\nsession and permission guards"]
        SHARED["api_core shared modules\nstate / models / common / rendering"]
        COMPAT["pipeline_compat.py\ncompatibility projection"]
        SERVICE["pipeline_runtime.py\nPipelineService singleton"]
        DB["db.py\ncompatibility / composition facade"]
    end

    API_PY --> R_PUB
    API_PY --> R_WORK
    API_PY --> R_USER
    API_PY --> R_ADMIN

    AUTH --> DEPS
    R_WORK --> DEPS
    R_USER --> DEPS
    R_ADMIN --> DEPS

    PUB --> SHARED
    HISTORY --> SHARED
    LINEAGE --> SHARED
    RENDER --> SHARED
    RENDER --> COMPAT --> SERVICE
    PIPELINE --> SERVICE
    SHARED --> DB
```

The dependency direction is `api.py → routers → api_core shared modules / domain modules`. A search for imports of `inku_server.api` from `server/src/inku_server/api_core/routers/` returned zero results. The shared pipeline service is an in-process singleton that `pipeline_runtime.py` creates lazily; the render router's compatibility routes and the `/api/pipeline` router both use the same service.

## Processing surface

```mermaid
flowchart LR
    subgraph ENTRY["API entry points (3 lanes)"]
        RENDER_ROUTER["render router (compat draw)\n/api/paint(/stream), interpret, compose"]
        PIPE_ROUTER["/api/pipeline router\nvariations, commands, images, export"]
        VARIANT_ROUTE["render router (direct core calls)\nreplacements, fit, composition ranges, DDL import"]
        SCORE_ROUTE["render router (older Score replay)\n/api/render-score, render-svg"]
    end

    subgraph HOST["Pipeline host (Python)"]
        COMPAT["pipeline_compat.py\noptions mapping, result projection, idempotent resend"]
        SERVICE["PipelineService\nthread pool, retained runs"]
        EXEC["CandidateExecution\nserializes one execution"]
        EFFECTS["ProductPipelineEffects\nprepare / provider_for / render_options / save_result / replay"]
        HELPERS["Host helpers\npipeline_settings / pipeline_defaults\nmacro_catalog / pipeline_provider"]
        IMAGES["pipeline_images.py\nimage intake and review drawing"]
        OBS["provider_observation.py\ndeveloper-mode traffic log"]
    end

    subgraph NATIVE["Native binding and shared core"]
        BINDING["PipelineBinding\ninku_render wheel (_native)"]
        SAVED["default/adapter.py (below 0.10)"]
        CORE["Shared Rust core\ninku-app-logic + inku-pipeline\n+ inku-ddl + inku-render + inku-svg-raster"]
    end

    subgraph PERSIST["Persistence and artifacts"]
        STORE["VariationAuthorityStore\nCAS save, snapshots, history links"]
        DB["db.py\nadd_item / render_hash_for_item"]
        FILES["api_core/rendering.py\nwork-file and thumbnail queues"]
    end

    RENDER_ROUTER --> COMPAT --> SERVICE
    PIPE_ROUTER --> SERVICE
    PIPE_ROUTER -->|"POST /images"| IMAGES
    SERVICE --> EXEC --> BINDING --> CORE
    SERVICE --> EFFECTS
    EFFECTS --> HELPERS
    EFFECTS -->|"image refs, review drawing"| IMAGES
    HELPERS -.->|"only when requested"| OBS
    VARIANT_ROUTE -->|"saved_variants / ddl_export"| BINDING
    SCORE_ROUTE -->|"0.10 to 0.24"| EFFECTS
    SCORE_ROUTE -->|"below 0.10"| SAVED --> BINDING

    EXEC --> STORE
    EFFECTS --> DB
    EFFECTS --> STORE
    EFFECTS --> FILES
```

The canonical path is router → `pipeline_compat.py` (or HTTP `/api/pipeline`) → `PipelineService` → `CandidateExecution` → `step` in the native wheel. `CandidateExecution` serializes the calls for one execution, hands each effect the core returns to `ProductPipelineEffects` to perform once, and returns the result to the core. The next snapshot after each effect is saved to `VariationAuthorityStore` by compare-and-set, so a replacement worker resumes from the saved snapshot. A client cannot send snapshots, authority sidecars, effect results, or resource policies, and the `render` command is never accepted directly (only `perform`, to which the host attaches trusted options).

`ProductPipelineEffects` has five host responsibilities, none of which decides meaning. `prepare` validates options and resolves the instruction language, the Macro catalog, the canvas, seeds, the color catalog and its resolved colors, and the stage models (an image run adds the Vision model and the `image` configuration). `pipeline_defaults.py` delegates shipping defaults directly to `inku-app-logic/src/shipping_defaults.rs` instead of duplicating them. `provider_for` sends each action the core requests once through `SingleAttemptProvider` and records elapsed time and provider failures in the execution context; the shared core's `provider_wire` builds the request body and reads the answer, and in an image run the image held in the run's memory is attached as its reference names it.

`render_options` builds trusted render options from the saved snapshot. `save_result` saves a performance as a history row and a history link (and, for a work written from an image, its source note and `image_ddl`). `replay` performs a compact Score again under its saved policy. `pipeline_images.py` receives the image, keeps it in the run's memory, and answers the core's `draw_image_review` effect with the review drawing drawn under the actual drawing's settings (`pipeline_image_review_svg` → a resvg PNG).

Replacing a saved work's touches, ground or color arrangement, fitting it (`/api/render-tool-variant`, `/api/render-ground-variant`, `/api/render-color-arrangement` with their `plan` routes, `/api/render-canvas-fit`), reading composition ranges (`/api/composition/ranges`), and importing or migrating DDL exports (`/api/ddl-export/import`, `/api/ddl-export/migrate-v2`) call the shared core's rules (`saved_variants`, `inku-app-logic` `saved_work`, etc.) through the native wheel without creating a pipeline run. Juxtaposition and autonomous refinement were removed on 2026-11-13. The move record on the edges of earlier autonomous-refinement children (`ai_move`) and the derivation kinds `laws_change` and `chunk_move` remain, and their held description still applies.

Scores below 0.10 are normalized once; replay passes them directly through `api_core/rendering.py` → the `render_engines` registry → `default/adapter.py` → one `render` call in the native wheel. `renderer.py` is a compatibility façade for existing callers that need SVG only, and it delegates to the same registry. The old `interpreter.py`, `composer.py`, `ddl_expander.py`, `coerce/compose.py`, and `coerce/normalize.py` have been deleted; all that remains in `coerce/` is compatibility for saved observation records (`observability.py`).

## Persistence surface

```mermaid
flowchart LR
    CALLERS["routers / services / tests"]
    FACADE["db.py\ncompatibility and composition facade"]

    subgraph MODULES["persistence/ domain modules"]
        STARTUP["Startup and safety\nconfig / engine / schema\nmigrations / legacy_schema\ninvariants / backup / legacy_restore"]
        SECURITY["Auth and access\naccess / accounts / groups\nsessions"]
        PRODUCT["Works, search, and lineage\nsettings / history / search\nhistory_search_index / lineage / ancestry\nokugaki / feedback / work_title\nbatch_runs / composition_rules\nworkpack_history_fields"]
        MIGRATE["Vocabulary and saved migration\nsaijiki_migration / saijiki_v4_*\nddl_migration / plugin_name_migration\nsaved_work_migration"]
    end

    subgraph DIRECT["Direct pipeline owners"]
        AUTHORITY["variation_authority.py\nauthority, action ACK, execution snapshots, history links"]
        OBSERVATION["provider_observation.py\ndeveloper-mode provider traffic"]
    end

    SQLITE[("canonical SQLite\n(schema v10)")]

    CALLERS --> FACADE
    FACADE --> STARTUP
    FACADE --> SECURITY
    FACADE --> PRODUCT
    FACADE --> MIGRATE
    CALLERS -->|"pipeline host"| AUTHORITY
    CALLERS -->|"pipeline host"| OBSERVATION
    STARTUP --> SQLITE
    SECURITY --> SQLITE
    PRODUCT --> SQLITE
    MIGRATE --> SQLITE
    AUTHORITY --> SQLITE
    OBSERVATION --> SQLITE
```

`db.py` is the public compatibility façade that lets existing callers keep their imports and call shapes, and it is also the composition seam that resolves call-time dependencies. `persistence/schema.py` owns the ORM schema, `config.py` and `engine.py` own SQLite-only configuration and connection PRAGMAs, `migrations.py` owns the versioned registry (currently v10) and startup decision, and `backup.py` plus `invariants.py` own snapshots and data-loss guards. Domain CRUD and queries live in modules divided by reason for change (including `history_search_index.py`, `work_title.py`, `workpack_history_fields.py`, `batch_runs.py`, and `composition_rules.py`). Shared-pipeline state (variation authority, action acknowledgments, execution snapshots, history links) is owned by `persistence/variation_authority.py`, and developer-mode provider traffic by `provider_observation.py`, without going through the façade.

The current `db.py` no longer owns direct SQL, transactions, migration sessions, metadata creation, commits, or flushes. Compatibility re-exports and thin delegates are intentional boundaries; remove only those proven to have no readers. Preventing new persistence behavior from returning to the façade matters more than reducing line count.

## Rust core internals

```mermaid
flowchart LR
    subgraph BINDINGS["Host bindings and helper process (4 crates)"]
        PYBIND["inku-render-python\nCPython: render + pipeline_* + resvg"]
        JNI["inku-render-android\nJNI: render + raster + pipeline"]
        UNIFFI["inku-pipeline-uniffi\nUniFFI byte facade"]
        DISPLAY_GPU["inku-display-gpu\nmacOS zoomed windows (Graphite helper)"]
    end

    subgraph APPLAYER["Shared app rules (1 crate)"]
        APPLOGIC["inku-app-logic\ndefaults, Work packs, plugins\nsaved-work rules, meter (sudachi off-Android)"]
    end

    subgraph DOMAIN["Generation, compile, render, and display (5 crates)"]
        PIPE["inku-pipeline\nstate machine, prompts, provider_wire\ncomposition/laws/colors/image/title/3D, refinement"]
        DDL["inku-ddl\ntyped compiler, intermediate filter\nPlan, resources, materialization, Saijiki v4"]
        RENDER["inku-render\nRender Engine 104\nchecked / typed performance, SVG"]
        DISPLAY["inku-display\nSkia screen display (skia / graphite features)"]
        RASTER["inku-svg-raster\nSVG → premultiplied RGBA8"]
    end

    subgraph BASE["Lowest data types (1 crate)"]
        SCORE["inku-score\nScore types, canonical digest, compat\ncanvas registry, resource authority"]
    end

    PYBIND --> APPLOGIC
    PYBIND --> RENDER
    PYBIND --> SCORE
    PYBIND --> RASTER

    JNI --> APPLOGIC
    JNI --> RENDER
    JNI --> RASTER
    JNI -.->|"display feature"| DISPLAY

    UNIFFI --> APPLOGIC
    UNIFFI --> RASTER
    UNIFFI -.->|"display feature"| DISPLAY

    DISPLAY_GPU -->|"graphite feature"| DISPLAY

    APPLOGIC --> PIPE
    APPLOGIC --> DDL
    APPLOGIC --> RENDER
    APPLOGIC --> SCORE
    APPLOGIC --> RASTER

    PIPE --> DDL
    PIPE --> RENDER
    PIPE --> SCORE
    DISPLAY --> RASTER
    DDL --> SCORE
    RENDER --> SCORE
```

Of the eleven crates, the seven host-neutral ones (`inku-score`, `inku-ddl`, `inku-pipeline`, `inku-app-logic`, `inku-render`, `inku-svg-raster`, `inku-display`) use `#![forbid(unsafe_code)]`, and the remaining four (`inku-pipeline-uniffi`, `inku-render-python`, `inku-render-android`, `inku-display-gpu`) are thin adapters or host programs. All three host bindings (Python, Android JNI, Apple UniFFI) enter the shared pipeline and application rules through `inku-app-logic`; Python and Android JNI do not depend on `inku-pipeline-uniffi`. Skia in `inku-display` is optional: Apple enables it through UniFFI and Android through JNI's `display` feature. macOS starts `inku-display-gpu` as a separate process and passes window requests and pixels through its standard input and output.

Dependencies run one way. `inku-score` is the lowest layer; `inku-ddl` and `inku-render` do not depend on each other. `inku-pipeline` joins them, and `inku-app-logic` bundles shared application rules and shipping defaults outside the generation machine. Python, JNI, and UniFFI are facades over these crates and do not duplicate semantic branches. A panic is closed into a stable `internal_invariant` error envelope rather than a platform exception.

```mermaid
flowchart LR
    subgraph FRONT["Parse, semantics, and lock"]
        SRC["document / parser / clause\nnumeric_range / chunk_title\nsource-preserving lexemes and clauses"]
        EVID["noun_phrase / attachment\nrelation_reference\nmeaning-neutral evidence"]
        MACRO["macro_resolution / parameter_binding\nmacro_expansion / macro_seed\nmacro_definition / plugin_names"]
        SEM["semantic_association / instruction / document\ncomposition / geometry\nshape_constraint / fluctuation"]
        LOCK["compiler_lock\ncanonical meaning, four lock states"]
    end

    subgraph LOWER["Projection, plan, and Score"]
        PROJ["execution_projection\nsealed projection when not canonical"]
        S15["stage15_transform\nsettling meaning (intermediate filter)"]
        PLAN["composition_plan / group_quantity\nplan_reference_extent"]
        RES["plan_resources\nhard policy + operational budget"]
        MAT["score_materialization / score_lowering\nscore_angle → compact Score"]
    end

    subgraph AUXBOX["Authoring aids and assets"]
        AUX["work_plan / visible_patch / completion_record\ncanvas_ratio / saijiki (v4)\nsaijiki_migration / nature-leaves-v2"]
    end

    SRC --> EVID --> MACRO --> SEM --> LOCK
    LOCK -->|"canonical_ready"| S15
    LOCK -->|"otherwise"| PROJ --> S15
    S15 --> PLAN --> RES --> MAT
    AUX -.->|"underdrawing printing, hole patches, vocabulary, plugins"| SRC
```

The entry point of `inku-ddl` is `compile_ddl_to_score_with_resources` (`compiler_execution.rs`). It compiles the original `NormalizedDdlDocument` once, then runs the intermediate filter (`stage15_transform`), the Plan, resource selection, and materialization in order. Source, provenance, and Macro definitions (including `plugin_names` and `nature-leaves-v2`) are checked when the lock is built; only lock-verified meaning reaches the intermediate filter.

In `inku-render`, `render.rs` is the only overall orchestrator. `render_with_resources` lets `checked_performance` tell Score versions apart, sending compact Scores to `typed_performance` (instances from the recipe and `arrangement_performance`) and older Scores to the established `anchor_execution` (dependency order from `anchor_schedule`). The geometry group (`geometry`, `affine`, `affine_geometry`, `arc`, `cloudform`, `fill_geometry`, `surface_geometry`, `free_line`, `joint_relation`) computes side-effect-free point sequences; the material group (`marks`, `mark_paths`, `stroke`, `flat_brush`, `fills`, `accepted_fills`, `surfaces`, `support`, `materials`, `ink_spread`) owns mark/stroke/surface and support interaction; the canvas group (`ground`, `ground_patterns`, `layers`, `palette`) owns ground, presence, and color assignment; `compat_clip` and `render_fill_scopes` own fill-boundary clipping and paint order; and `svg.rs` owns the small document tree and final serialization. `geometry_export` is a read-only geometry boundary that the normal SVG path never calls. `determinism.rs` is used across the crate but never creates host entropy.

## Router classification

| Router | Endpoints | Main responsibility | Default guard |
|---|---:|---|---|
| `public` | 12 | Health, info, catalog, models, saijiki, plugin preview, reference, client config, demo, third-party notices | None; routes other than health, info, and third-party notices have explicit guards |
| `auth` | 4 | Auth config and login/logout | None; routes other than login have explicit guards |
| `me` | 15 | Profile, user settings, per-user storage | `_current_user` |
| `plugins` | 9 | Plugin read/validation/CRUD/enable; checking, installing, and exporting packages (JSON or zip) from the Web and replacing their Saijiki pictures | `_current_user`; mutation requires admin |
| `settings` | 24 | Server-wide settings, backup, and the picture upload warning | `_admin_user` |
| `users` | 8 | User/group management | `_user_manager` |
| `history` | 24 | History, SVG, thumbnails, marks, trash, sharing, artifact rebuild, animation, card and Work pack export, the boxes of a work's things, work titles | `_current_user` |
| `lineage` | 9 | Lineage graph/group, description groups, promote, colophon | `_current_user` |
| `render` | 17 | Compose, interpret, render-score/svg, paint, paint stream, composition ranges, declared canvas ratio, DDL export import and v2 migration, candidates and replacements of touches, ground and color arrangement, fit | `_current_user` |
| `feedback` | 3 | Unread words | `_current_user` |
| `description` | 2 | Description mora and syllable counts | `_current_user` |
| `chatgpt` | 12 | Personal connection state, authorization, profiles, and model publication settings | `_current_user`; actions also check the owner |
| `pipeline` | 22 | Canvas formats; image intake; start and read variations and fork them from a description; the system prompts a variation sent; execution commands; author DDL; completion range states; history links and forks; DDL export of a work (with the plugin definitions it names); reading and forking older works; provider observations | `_current_user` on each route; provider observations also require developer mode |

Total in router definitions: 161 (including `POST /api/ddl-export/import` on `render`). Refinement variation seed allocation and the Vision advice entry are retired. The public allowlist contains five paths: `/health`, `/api/info`, `/api/auth/login`, `/api/notices`, and `/api/notices/{notice_id}` (`test_route_authorization.py`). The two notice routes only read fixed distribution licenses and return neither arbitrary files nor personal data. The other public routes are limited to those needed for login.

The automated gate's `EXPECTED_ROUTE_COUNT` in `test_route_authorization.py` and `tests/data/api-surface-baseline.json` (generated from the live app's OpenAPI) record 160 operations (229 schemas); the one-route delta for `POST /api/ddl-export/import` is tracked in `known-differences.md`. The OpenAPI (`/docs`) gives each router one tag (13) and carries a summary and a description for every route, and English descriptions for the parameters and the request and response fields (since v2.15.243).

## Main flows

- `/api/paint`, `/api/paint/stream`, `/api/interpret`, and `/api/compose` go through `pipeline_compat.py` to the same `PipelineService`. The stream re-reads the execution, reports `sketch`, `stage1`, `score`, and `done` in order, and returns a failure after the first event as an in-band `error` event. When a completion proposal needs approval, the three other routes answer 409 with the current view, and the stream answers 409 before its first event or an `error` event after it. A description start hands only the label-cut description to the core and refuses a label-only description with 400.
- `/api/pipeline/variations` starts a variation from a description, direct DDL or an image (`kind: image`, with the temporary ID `/api/pipeline/images` holds); `/executions/{id}/commands` accepts author commands (approve, decline, request completion, regenerate, perform, cancel), and `/executions/{id}/author-ddl` accepts DDL edits. A DDL edit that changes settings leaves the original intact and creates a parent-linked variation. `/variations/{id}/fork-description` makes a child with a changed description. `/placement-states` returns placement phrase states. `/placement-rewrite` returns the source after a `drag`, a rebound record, or both source and record after `refit`. Neither operation stores drafts or starts a run. Web carries the owner-signed `placement_draft` in subsequent requests. Interactive repositioning returns an execution for existing progress, cancellation and rendering commands. The child's stroke limit follows the request's `wild`; omitted or null keeps the limit. Web sends the work's recorded value.
- Replacing a saved work's parts (`/api/render-tool-variant` and the like) and fitting it (`/api/render-canvas-fit`) draw a child with the shared core's `saved_variants`, without a run.
- `/api/pipeline/history/{id}` returns the variation and revision of a work saved through the shared pipeline, and `/history/{id}/fork` derives from that moment's configuration, host context, and Macro definitions. `/history/{id}/ddl-export` exports the work's visible DDL together with the plugin definitions it names. `/legacy/{id}` and `/legacy/{id}/fork` read an older work without a link and derive from it without changing the original row.
- `/api/render-score` and `/api/render-svg` branch on the Score version: compact Scores go through `ProductPipelineEffects.replay`, and those below 0.10 directly to core plain render.
- Provider/model selection resolves the request, the user's Stage settings, and the manifest default through `resolved_stage_model`.

## Evidence mapping

| Diagram element | Evidence ID | Evidence |
|---|---|---|
| App/router/deps | `SYS-API`, `API-ROUTERS`, `API-AUTH` | `api.py`, `api_core/routers`, `pipeline_api.py:pipeline_router`, `deps.py` |
| Pipeline host | `PIPE-HOST`, `PIPE-LIMITS`, `API-LIMIT`, `PIPE-IMAGE` | `pipeline_runtime.py`, `pipeline_api.py`, `pipeline_candidate.py`, `pipeline_product.py`, `pipeline_settings.py`, `pipeline_defaults.py`, `pipeline_images.py` |
| Replacements | `PIPE-REFINE` | `routers/render.py` |
| Shared Rust core | `SYS-CORE`, `PIPE-MACHINE`, `PIPE-TYPED-DDL`, `PIPE-LOWER`, `PIPE-RENDER`, `PIPE-WIRE`, `PIPE-DISPLAY` | `core/Cargo.toml`, each crate's `Cargo.toml` and `lib.rs` |
| Older Score compatibility | `PIPE-COMPAT` | `persistence/legacy_score_backfill.py`, `render_engines/default/adapter.py` |
| Persistence | `PIPE-HISTORY`, `SYS-DB`, `DATA-MIGRATION`, `DATA-AUTHORITY` | `pipeline_product.py:save_result`, `db.py`, `persistence/*`, `provider_observation.py` |
| Shared rasterizer | `SYS-FILES` | `shared/src/inku_analysis/rasterizer.py`, `api_core/thumbnails.py` |

# Client boundaries

## Different responsibilities

```mermaid
flowchart LR
    USER["Author"]

    subgraph SERVER_CLIENTS["Server-backed clients (over HTTP)"]
        WEB["Web\nSvelteKit UI"]
        CLI["CLI\nHTTP client + bench instrument"]
        API["Public Server HTTP API"]
        SERVER_HOST["Server host\nPython + inku_render wheel"]
        SERVER_DB[("Canonical SQLite\n(v10)")]
    end

    subgraph DEVICE_CLIENTS["Standalone device clients (no Server needed)"]
        ANDROID["Android\nKotlin UI + host + JNI"]
        ROOM[("Room DB\n(v18)")]
        APPLE["Apple (macOS / iPad / iPhone)\nSwiftUI + InkuHost + UniFFI"]
        GRDB[("GRDB\n(v13)")]
    end

    subgraph SHARED["Shared Rust core (11 crates)"]
        CORE["inku-app-logic + inku-pipeline\n+ inku-ddl + inku-render\n+ inku-display + inku-svg-raster"]
    end

    LLM["LLM providers\n(Cloud APIs / ChatGPT / local LLMs)"]

    USER --> WEB
    USER --> CLI
    USER --> ANDROID
    USER --> APPLE

    WEB -->|"HTTP"| API
    CLI -->|"HTTP only"| API
    API --> SERVER_HOST
    SERVER_HOST --> SERVER_DB
    SERVER_HOST -->|"native wheel"| CORE
    SERVER_HOST --> LLM

    ANDROID --> ROOM
    ANDROID -->|"JNI"| CORE
    ANDROID --> LLM

    APPLE --> GRDB
    APPLE -->|"UniFFI"| CORE
    APPLE --> LLM
```

Web is the reference UI for Server works. The CLI measures the public API. Android and Apple (macOS / iPad / iPhone) are hosts that run every stage on the device. The same shared Rust core makes every decision about meaning from the description to the SVG, owns shared defaults and application rules (`inku-app-logic`), owns saved-work refinement rules, and builds provider request bodies and reads their answers (`provider_wire`) on the Server, Android, and Apple alike; the hosts hold only provider transport, persistence, and UI. There is no ordinary Android or Apple path that calls the Server API as its pipeline. Drawing in words, drawing with a plan, drawing from an image, and direct DDL editing all pass through the same shared core on every host.

## Web internals

```mermaid
flowchart LR
    subgraph SHELL["Route shell"]
        PAGE["+page.svelte\nlifecycle, shell state, owner wiring"]
    end

    subgraph OWNERS["Route-instance domain owners (constructed once)"]
        SESSION["session/state.svelte.ts\nauth, profile, member prefs"]
        WORK["work/state.svelte.ts\nsingle-work input, submit/replay/stop, image tab"]
        PIPE_RUN["pipeline/{controller,api,diagnostics}.ts\n+ run/current-work.ts"]
        BATCH_DEMO["batch/state.svelte.ts\n+ demo/state.svelte.ts"]
        HISTORY["history/* + library/* + work-title/*\nbrowsing, lineage, mutations, stateless actions"]
        CANVAS_OWN["canvas/{viewport,refinement-session,\nrefinement-coordinator,refinement-fanout,refinement-actions}"]
        SETTINGS["settings/state.svelte.ts\naggregate + 5 slices\n(navigation / server / model / user / chatgpt)"]
    end

    subgraph VIEWS["Focused views and auxiliary features"]
        CANVAS_UI["CanvasPanel.svelte\n→ ArtworkWorkspace / GenerationInfo\n/ PresentationOverlay / RefinementWorkspace"]
        REFINE_VIEWS["7 refinement views\nAdjust / Place / ColorCatalog / Ground\n/ Tool / ModelCompare / Composition"]
        SETTINGS_UI["SettingsModal.svelte\n→ 13 focused settings views"]
        AUX_FEATS["Auxiliary features\nddl-editor (CodeMirror 6) / experimental-3d\ncomposition-record / image-provenance / export"]
    end

    subgraph IO["Transport and browser storage"]
        TRANSPORT["transport/api-fetch.ts\nauthenticated HTTP transport"]
        REGISTRIES["persisted-settings / user-settings\n/ render-payload"]
        LOCAL[("localStorage / IndexedDB")]
        API["Server API"]
    end

    PAGE --> SESSION
    PAGE --> WORK
    PAGE --> BATCH_DEMO
    PAGE --> HISTORY
    PAGE --> CANVAS_OWN
    PAGE --> SETTINGS
    PAGE --> CANVAS_UI
    PAGE --> SETTINGS_UI
    PAGE --> AUX_FEATS

    WORK --> PIPE_RUN
    WORK --> BATCH_DEMO
    WORK --> HISTORY
    WORK --> CANVAS_OWN
    CANVAS_OWN --> HISTORY

    CANVAS_UI --> REFINE_VIEWS
    CANVAS_UI --> CANVAS_OWN
    SETTINGS_UI --> SETTINGS

    SESSION --> TRANSPORT
    PIPE_RUN --> TRANSPORT
    HISTORY --> TRANSPORT
    CANVAS_OWN --> TRANSPORT
    SETTINGS --> TRANSPORT
    TRANSPORT --> API
    REGISTRIES --> LOCAL
    REGISTRIES --> API
```

## Web state and persistence

| Owner | Examples | Boundary |
|---|---|---|
| Route shell memory | Output tab, modal visibility, short presentation projections, and lifecycle wiring | Lost on reload; not Server-canonical. Domain workflows are constructed once and are not copied back into the route |
| Route-instance Session owner | Login/logout, current actor, profile editing, member UI/history preferences, and download-folder preference | One `createSessionState` per route; authentication callbacks cross a named boundary and password values stay inside the operation |
| Route-instance Work owner | Single-work input, the image tab (source note, image intake, re-sending the file held in browser memory, the instructions before review), submit/replay/stop, current DDL/result/sketch projection, timer/token totals, and one-work Paint coordination with Batch/Demo | One `createWorkState` per route; it owns single-work AbortControllers and stale-run decisions. Single-work submission and DDL edits go to `PipelineController`; one-work Paint for Batch, Demo, and refinement goes to the stateless Paint operation |
| Route-instance pipeline controller | Current variation, execution, revision, and phase; approving and declining completion proposals; forks from a description; mapping between history and variations; display projection of diagnostics | Work constructs one `PipelineController`. The Server snapshot and revision are authoritative; the controller only re-reads saved state, forwards author commands, and asks for a performance of a completed delivery. It never retries provider effects |
| Route-instance Batch owner | Description history, resume/retry plans, line progress, stopping, failures, and latest-result following | One `BatchState` per route; a private run identity rejects late results, and the owner borrows only one-work Paint plus focused history callbacks from Work |
| Route-instance Demo owner | Demo settings, demo description selection, repetition, timeout/stop, token/elapsed totals, and current-result saving | One `DemoState` per route; a private run identity rejects results from stopped runs, and the owner borrows only one-work Paint plus focused projections from Work |
| Stateless run feature | One Paint request (`/api/paint/stream`), the stream result, and immediate saved-work projection | `runCurrentWork` receives resolved defaults and named capabilities from Work. Batch, Demo, and refinement use it. Route/component state and outer run ownership do not enter the operation |
| Route-instance lineage query owner | Lineage graph/loading/error, stale-response identity, and branch/overview merge | One `LineageQueryState` per route; query state is not copied into a history action module or the page |
| Route-instance history browsing owner | Strip items/count/offset/selection, filters, paging/resize, stale-response identity, trash summary, external refresh, mark projections, and manager coordination | One `HistoryBrowsingState` per route constructs exactly one existing `HistoryManagerState`; manager request/cache/page-size semantics are not copied |
| Route-instance history mutation coordinator | Optimistic star/revision/share mutations and bulk trash/restore/permanent-delete coordination | One `HistoryMutations` per route; it duplicates no state and sends only named projections to the browsing/lineage owners and the current-work capability |
| Stateless history work operations | Save-oriented history payload, saved-work replay, history-to-current-work projection, and saved-child/promote/note coordination | `save.ts`, `replay.ts`, `current-work.ts`, and `lineage-actions.ts` receive only typed inputs and named capabilities; route UI and the relevant Work or Refinement owner retain state and application decisions |
| Route-instance Canvas viewport owner | Zoom, measured fit zoom, pan, pointer capture, and keyboard zoom/pan | One `CanvasViewportState` per route; `CanvasPanel` receives the typed owner, while the page wires only global-shortcut eligibility and `fit()` requests when work changes |
| Route-instance refinement session owner | Single/grid/save busy state, elapsed/tokens, fan-out slots, AbortController, and candidate selection | One `RefinementSessionState` per route; only the active controller commits progress/errors/finish, and the coordinator and Canvas views share that typed owner |
| Route-instance refinement coordinator | Target identity, preconditions, candidate request transport, fan-out/session coordination, redraw adoption, save adoption, history reseating, and Canvas fit | One `createRefinementCoordinator` per route; it receives an explicit typed Work subset and named history/render/catalog capabilities. No mutable state or request is duplicated |
| Stateless refinement fan-out | Four-kind candidate plans, composition-seed exclusion, alternate-catalog order, labels, and bounded indexed execution | `refinement-fanout.ts` receives a typed snapshot, one AbortSignal, and named candidate factories from the coordinator. It owns no route/session state or HTTP transport |
| Stateless refinement candidate actions | Candidate-to-current-Canvas projection, sequential history saves for a selected snapshot, and stale/identity coordination | `refinement-actions.ts` receives typed candidates plus named save/context capabilities. The coordinator applies the projection and saved identity to the canonical Work owner |
| Canvas current-work focused view | Current work, corner controls, status marks, navigation, export, caption, empty motif, and zoom presentation | `CanvasArtworkWorkspace.svelte` receives typed display props and the one `CanvasViewportState`; `CanvasPanel` retains tab/overlay composition and shared work selection |
| Canvas generation-information focused view | Details, prompts, and score tabs; recorded-work presentation; and drawer-local scroll elements | `CanvasGenerationInfo.svelte` renders typed display props. `CanvasPanel` owns open/close, outside/Escape handling, per-tab scroll memory, and the shared SVG measurement |
| Canvas presentation focused view | Fullscreen work image, caption, and navigation, star, caption, and close controls | `CanvasPresentationOverlay.svelte` renders a minimal work mark plus typed display props and callbacks. `CanvasPanel` owns open state, the toolbar, Escape, the current work, and mutations |
| Canvas refinement workspace focused views | Stateless workspace shell plus 7 capability-local views (`Adjust`, `Place`, `ColorCatalog`, `Ground`, `Tool`, `ModelCompare`, `Composition`) | `CanvasRefinementWorkspace.svelte` composes 7 capability-local views (the old `RefinementLanguageCompareView.svelte` was removed). Each view receives only its own typed state/actions; shared styles remain one feature stylesheet |
| Route-instance Settings aggregate and slices | Navigation/detail, Server/plugin operations, model-provider operations, user/group operations, and personal ChatGPT connection (`chatgpt.svelte.ts`) | `createSettingsController` composes 5 route-instance slices once. The aggregate is the only domain entry point and mirrors no slice state |
| Focused Settings views | Model selection/administration, ChatGPT, draw defaults, image settings, plugin administration, export and clipboard export, appearance, database, runtime, limits, and users (13 views) | `SettingsModal.svelte` is a tab shell. Each focused view owns only its local drafts and markup and receives a typed sub-capability rather than the whole aggregate |
| Auxiliary feature modules | DDL editor (`features/ddl-editor/`, CodeMirror 6), experimental 3D view (`features/experimental-3d/`), composition record (`features/composition-record/`), work title (`features/work-title/`), image provenance (`features/image-provenance/`), fullscreen Library (`features/library/`), export (`features/export/`) | Keep feature-scoped state and transformations isolated without bloating the route shell |
| localStorage | UI language, Settings detail level, Lift the stroke limit (`wild`), batch retry, result log, export and orientation settings | Browser-local |
| IndexedDB | File System Access folder handle | Needs structured clone, outside localStorage |
| User Server settings | Catalog and model-inspection `model_settings` slices | Per login user through `user-settings.ts` |
| Render payload | Catalog, Lift the stroke limit (`wild`), and related request fields | Contributors grouped by request kind in `render-payload.ts` |
| Server DB | History, SVG, Score, lineage | A client does not choose trusted SVG content |

`+page.svelte` is now the route composition shell: it constructs route-instance owners once, keeps top-level lifecycle, authenticated switching, modal/view visibility, build presentation, and short cross-owner projections, and wires named capabilities. `features/work/state.svelte.ts` owns current single-work state plus submit/replay/stop; `features/batch/state.svelte.ts` and `features/demo/state.svelte.ts` own their asynchronous run lifecycles. Work lends each owner only one-work Paint and focused callbacks. `features/run/current-work.ts` remains the stateless one-Paint operation. `features/session/state.svelte.ts` owns authentication and member preferences. `features/canvas/refinement-coordinator.svelte.ts` owns target identity and refinement orchestration while reusing the existing session and stateless action modules.

The connection to the shared pipeline on 2026-09-13 added `features/pipeline/`. `PipelineController` represents a Server-owned execution as one browser tab sees it: it starts with `POST /api/pipeline/variations` and re-reads the saved view until the execution settles. DDL edits are sent from `DdlEditorDialog` (CodeMirror 6 under `features/ddl-editor/`); depending on the selected work, they become a fork from the history link (a work saved through the shared pipeline), `legacy/{id}/fork` (an older work), `author-ddl` (an active variation), or otherwise a new direct-DDL variation. `PipelineStatus` shows a completion proposal next to the saved DDL and sends only the author's approval or decline to `/executions/{id}/commands`; the same `PipelineStatus` shows that revision's diagnostics. Selecting a saved work maps a work saved through the shared pipeline to its variation through the history link, and any other work to `/legacy/{id}` as an older work. A pending, failed, or stale selection is never treated as a new work. `diagnostics.ts` displays diagnostics in six channels: upstream, downstream, resource, relation, renderer, and catalog. On the image tab (2026-10-24), Work deposits the image through `POST /api/pipeline/images` and starts a `kind: image` variation with `PipelineController.fromImage`. The experimental 3D view lives in `features/experimental-3d/`. Autonomous refinement and juxtaposition left the Web on 2026-11-13; `features/history/ai-move.ts` shows the move record of earlier autonomous-refinement children in the lineage card's details.

The following Stage 5-7 paragraphs record the boundary after each historical cut. The Stage 10 paragraph and ownership table above describe the current converged boundary.

Stage 5A places lineage and nearby-work query state in one route-instance `LineageQueryState`. It owns request identity, loading/error, graph replacement, branch/overview merge, reset invalidation, and same-history neighbor deduplication. `runCurrentWork` receives its `loadNearby` method directly.

On 2026-09-22, retiring Nearby works from the web UI removed nearby state, `loadNearby`, calls on work changes and generation completion, and the dedicated neighbors API and candidate reader. The current `LineageQueryState` owns only Lineage queries; Work and `runCurrentWork` no longer receive a nearby-loading capability. The nearby portion of Stage 5A above records the earlier boundary.

Stage 5B places history browsing in one route-instance `HistoryBrowsingState`. It owns strip and trash queries, paging, selection synchronization, filters, resize alignment, stale-response identity, external-save refresh, save/run listing refresh, and mark projections. It constructs exactly one existing `HistoryManagerState` and seeds or refreshes that owner without duplicating its request suppression, cache, or measured page-size rules. The page supplies current-work and browser-lifecycle capabilities.

Stage 5C makes `HistoryMutations` own optimistic star/revision/share PATCH and rollback, plus bulk trash/restore/permanent-delete POST and refresh ordering. It duplicates no mutable state: named projections go to `HistoryBrowsingState` and `LineageQueryState`, while current-canvas reseating returns through a page capability.

Stage 5D assigns four stateless modules the save-oriented `POST /api/history` payload and listing reconciliation, saved-work replay request and version comparison, typed history-item-to-current-work projection, and saved-child/promote/note coordination across existing owners. The page supplies resolved browser preferences, localized messages, and route-target identity. It retains modal/tab/loading state, AbortControllers, Svelte assignments, Canvas application and late-SVG handling, and draw/refinement actions launched from lineage. History modules do not copy state from `HistoryBrowsingState`, `HistoryMutations`, or `LineageQueryState`.

Stage 6A makes one route-instance `CanvasViewportState` own zoom, fit zoom, pan, drag origins, pointer capture, and keyboard mapping. `CanvasPanel` receives the typed owner instead of individual state and callback props, and passes ResizeObserver measurements plus wheel and pointer events to named operations. The page retains the global shortcut gate that excludes inputs and modals, plus composition calls that return the viewport to fit when the work or result changes. Refinement, variations, the current result, and Canvas markup do not move in this Stage.

Stage 6B makes one route-instance `RefinementSessionState` own single/grid/save busy state, elapsed and token totals, fan-out waiting/running/done progress, cancellation identity, status, and candidate selection. A target reset aborts and invalidates the active controller, so late callbacks cannot write into a replacement session. `CanvasPanel` receives the typed owner instead of individual session props. Candidate endpoints and planning, history saves, Canvas application, fallback confirmation, target-context versioning, and single-redraw result mapping stay with the page.

Stage 6C makes stateless `refinement-actions.ts` own candidate-to-current-Canvas field projection plus the payload and order for sequentially saving a selected snapshot. A page-owned context predicate stops stale work immediately after each save, and only the exact result still displayed receives the saved identity. The page retains the session lock and status, target version, history operation, current-state assignment, history sync, output tab, and viewport. Candidate-generation transport, planning, fan-out, and single-redraw result mapping stay with the page.

Stage 6D makes stateless `refinement-fanout.ts` own the four candidate-kind plans, composition-seed exclusion, alternate-catalog shuffle/cycle, labels, factory dispatch, and bounded indexed execution. The page passes current snapshots, localized labels, one AbortSignal, the resolved render limit, and named candidate factories. It retains candidate HTTP transport, input/fallback/target validation, session begin/timer/progress/finish, cancellation ownership, token/status handling, and current-Canvas application. Variation operations and seed allocation are retired.

Stage 6E makes stateless `refinement-redraw.ts` own touch/layout/reading single-redraw seed selection, the touch `render-svg` request and derived result identity, layout/reading Paint options, and the shared current-result projection. The page passes resolved work/catalog/render inputs and named transport, seed, and Paint capabilities. It retains preconditions, fallback confirmation, visible lineage-parent materialization, single-session and loading/error state, history reseating, interpretation diff, final Svelte assignments, output tab, timer, and viewport coordination. Candidate-grid request transport does not move in this Stage.

On 2026-09-28 the Canvas's in-place performance, layout, and reading redraws, whose buttons had gone on 2026-07-11, were removed together with `refinement-redraw.ts`, the reading diff display, and the manual refinement dialog that nothing opened. The Stage 6E paragraph above records that time.

Stage 7A makes `CanvasGenerationInfo.svelte` own the generation-information drawer's details, prompts, and score presentation, recorded-work display projections, and drawer-local styles. `CanvasPanel` retains open/close, outside/Escape handling, the active tab, per-tab scroll memory, and the shared SVG measurement for the displayed work, and passes only typed props and named callbacks. The extracted view owns no route or session state, HTTP, or current-work mutation.

Stage 7B makes `CanvasPresentationOverlay.svelte` own the fullscreen work image, caption, control markup, and presentation-only styles. `CanvasPanel` retains open/close, the toolbar, Escape priority, the current work, and navigation, star, and caption mutations, and passes only a minimal mark projection plus named callbacks. The extracted view owns no mutable owner, route state, or HTTP.

Stage 7C makes `CanvasRefinementWorkspace.svelte` own the backdrop, shell, adjust and candidate presentation, model and language comparison presentation, and refinement-only styles. `CanvasPanel` retains output/view/open state, refinement-kind persistence and DDL-origin correction, amplitude and touch-word ownership, Escape/close, the current work image URL, and all operations. The focused view receives the existing typed refinement-session and model-inspection owners plus resolved display props and named callbacks; it adds no mutable owner or transport.

Stage 10 converges the five high-change Web surfaces by responsibility rather than size. The refinement workspace has capability-local views (currently 7) under one stateless shell; Canvas current-work presentation has one focused workspace; Settings state is route-instance slices (currently 5) behind one aggregate; Settings presentation is a tab shell over focused views (currently 13); and the route delegates Session, Work, and Refinement workflows to one owner each. The split introduces no forwarding-only layer, copied rune state, request, serialization, polling, or additional await boundary.

The Settings aggregate in `features/settings/state.svelte.ts` constructs navigation, Server, model-provider, user/group, and personal ChatGPT slices once. The page supplies the signed-in actor and named external loaders. `SettingsModal.svelte` now performs only modal/tab composition and passes typed sub-capabilities to focused views. Account/password, API-key, plugin, export, and appearance drafts remain only in the focused view that renders them. Secret values cross only their existing operation boundary and are not copied into aggregate state, confirmation, or error output.

## CLI boundary

- `ApiClient` uses `urllib.request` for `/api/*` and `/health`.
- Runtime code does not import `inku_server`. Shared `inku_analysis` is used for rasterization/analysis, not to bypass the Server pipeline.
- Natural-language `paint`/`batch` uses `/api/paint`; DDL mode uses `/api/compose`; history persistence uses `/api/history`. Both go through the shared pipeline inside the Server and receive 409 with the current view when a completion proposal needs approval. Painting from an image (`paint --image`) deposits the image through `/api/pipeline/images`, starts with `/api/pipeline/variations` (`kind: image`), and asks for the performance through `/api/pipeline/executions/{id}/commands`. Exporting a work's DDL uses `/api/pipeline/history/{id}/ddl-export`, and plugin validation/preview uses `plugin --base-url ... validate|preview`.
- `test_cli_sender_census.py` treats the CLI as the functional sender.

## Android boundary

- Flow: `InkuRepository` → `AndroidWorkPipeline` → `SharedAuthoringPipeline` / `SharedPipelineHost` → `NativePipelineBridge` (JNI) → shared `inku-app-logic` / `inku-pipeline` / `inku-ddl` / `inku-render` / `inku-display` / `inku-svg-raster` → Room (schema v18).
- `SharedPipelineHost` serializes the calls for one execution and performs the effects the core returns. `SingleAttemptModelEffectProvider` sends each provider effect once; retry, fallback, and response judgment stay in Rust. `RoomSharedPipelineStore` holds the CAS save of visible DDL and authority, action acknowledgments, and execution snapshots.
- `RoutingModelProvider` selects local LiteRT-LM (Gemma models, With a plan only), Gemini, Anthropic, or an OpenAI-compatible remote provider. Android calls the shared core's `provider_wire` (`inku.provider-wire.v1`) through JNI for pipeline and text request bodies and response parsing, including temperature, thinking, schema conversion, output limits and refusal redaction. Kotlin adds the key and owns HTTP, rate limits and observations. LiteRT-LM stays on the host. Since 2026-10-17, the Sign in with ChatGPT request bodies, SSE reading, failure classes and personal model-list reading use the same `provider_wire` (since 2026-11-15 as `sign_in_request` and the like with `service: "chatgpt"`; the core refuses the old `chatgpt_*` names).
- On-device Vision models do not read composition (the author's decision, 2026-10-17). `composition.read` is `!isLocalVisionModel(modelId)` and stays true for external providers. This intentionally differs from Server's always-true setting; provider resolution remains aligned with Server.
- Replay of a saved Score uses `renderSaved` under the restored resource policy. Only the device-only legacy 9:5 format uses `AndroidRenderHost` (the JNI `renderWithSvgLimit`).
- Engine identity and renderer reference come from the packaged Rust core; Kotlin keeps no version literal.
- Ordinary screen display uses Skia from the shared `inku-display` (`AndroidDisplayRenderer`, `NativeDisplayBridge`), so works look as they do in the Web's Chrome. Thumbnails, refinement, and PNG export rasterize saved/current SVG through `inku-svg-raster`. There is no AndroidSVG or Kotlin renderer fallback.
- Description runs go through the laws stage (`choose_laws`) and the color stage (`choose_colors`) after the composition reading, as on the Server (since 2026-10-21). Autonomous refinement and juxtaposition were removed from all apps on 2026-11-13. Old work records remain readable.
- Description identity `dh1`, render identity `rh3`, canonical JSON, and instruction-language normalization/detection call the shared core through `NativePipelineBridge` (JNI). Kotlin holds no copy of these rules; lineage canonical JSON uses the same entry point.
- Saved-work touch, ground and color-arrangement options and replacements delegate to shared-core `inku.saved-variants.v1` through JNI `savedVariants`. Kotlin transports and saves JSON with large integers intact and holds no rule copy. A color child saves the core's `{color_arrangement_index, catalog_id}`.
- Android does not permanently install user plugins; it resolves bundled definitions temporarily when loading a DDL file (the bundled `Nature.leaves` plugin is available). It also includes the 3D viewer, work backups, and launching the image tab from the standard camera.
- Kotlin owns the UI, provider settings and transport, camera image preparation and the on-device local LLM, host options, Room/history, and JSON transport to the core. No migration rewrites stored hashes. The old Kotlin Stage 1 / 1.5 / 2 and Score coerce are retired, with no runtime fallback.

## Apple boundary (macOS / iPad / iPhone)

- Four Swift packages (`Packages/InkuCore`, `Packages/InkuHost`, `Packages/InkuPersistence`, `Packages/InkuExport`) sit beneath the shared UI (`Sources/InkuUI`), launched by platform shells (`Sources/InkuMac` for macOS and `Sources/InkuIOS` for iPad / iPhone).
- Execution flow: `SwiftUI (InkuUI)` → `PipelineHost.swift` (`InkuHost`) → UniFFI (`InkuCore` XCFramework) → shared `inku-app-logic` / `inku-pipeline` / `inku-ddl` / `inku-render` / `inku-display` / `inku-svg-raster` → GRDB (`InkuPersistence`, schema v13). It runs entirely on the device and never calls the Server API.
- Provider transport is owned by `InkuHost` using `URLSession` and Keychain (for API keys and OAuth tokens), supporting OpenAI, Sign in with ChatGPT, Anthropic, Gemini, Ollama, LM Studio, and MLX. Request-body construction, SSE reading, and failure classification all delegate through UniFFI to the shared core's `provider_wire` (`inku.provider-wire.v1`).
- Work identity (`dh1`, `rh3`, canonical JSON), instruction language, description labels, saved-work touches, ground and color arrangement (`inku.saved-variants.v1`), shipping defaults and limits (`shipping_defaults.rs`), and Work pack (`.inku`) rules all call the shared core through UniFFI. Swift copies none of these rules.
- Description runs support both In words and With a plan, including composition reading, laws, and colors (matching the Server defaults). Works written from an image also run on the device host.
- Ordinary screen display uses Skia from `inku-display`. On macOS with Apple silicon only, zoomed windows start `inku-display-gpu` as a separate process and pass window requests and pixels through its standard input and output (a GPU driver that ends that process does not end the app; the 100% picture stays on the CPU).
- `InkuExport` handles SVG (`display`, `editable`, `compat`, and `live` profiles), PNG, cards, animations, and Work pack (`.inku`) export/import. macOS additionally supports installing and managing v2 plugin packages (JSON / zip) and bundling the Web-registered 3D viewer (`Sources/InkuUI/Resources/ddl3d`).
- Swift owns the UI, provider settings and transport (URLSession, Keychain), GRDB persistence and SQLite Backup API backups, host options, and the OS lifecycle. The Apple apps' version (`apple/VERSION` = `1.1.6`, `apple/BUILD_NUMBER` = `22`) is numbered apart from Server/Web.

## Language and UI sources

| Source | Implementation |
|---|---|
| Japanese/English UI packs | `web/src/lib/i18n/ja.ts`, `en.ts`, `types.ts` |
| English terminology | `docs/i18n/glossary.md` (correspondence table); `web/src/lib/i18n/GLOSSARY.md` (rules); `npm run lint:i18n` |
| Saijiki display | `GET /api/saijiki` after login |
| Button dimensions and action/accent tokens | `:root` in `web/src/routes/+page.svelte` |

## Evidence map

Evidence: `SYS-WEB`, `SYS-CLI`, `SYS-ANDROID`, `SYS-MACOS`, `PIPE-HOST`, `PIPE-MACHINE`, `PIPE-WIRE`, `PIPE-REFINE`, `PIPE-DISPLAY`, `PIPE-IMAGE`, `WEB-FEATURES`, `WEB-REGISTRY`, `WEB-I18N`.

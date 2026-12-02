# System Context

Web and CLI use the server's HTTP API. Android and Apple (macOS / iPadOS / iOS) do not go through the server: their on-device hosts call the same shared Rust core directly (Kotlin via JNI on Android, Swift via UniFFI on Apple) and persist into their own local SQLite databases (Room and GRDB). Semantic decisions from descriptions and images to visible DDL, Score, and SVG, provider wire formatting and parsing, work identity, and saved-work refinement rules are owned by the shared Rust core across every host. Python, Kotlin, and Swift hosts own provider transport, credential storage, atomic persistence, native UI, and host-specific configuration resolution.

```mermaid
flowchart LR
    SYS_USER["Author / User"]

    subgraph SERVER_ZONE["Server Boundary (Web / CLI / FastAPI)"]
        SYS_WEB["Web UI (SvelteKit)\nRoute shell + feature owners + 3D viewer"]
        SYS_CLI["inku-cli\nPublic HTTP API (+ dev render-local)"]
        SYS_API["inku Server (FastAPI)\n12 domain routers + /api/pipeline"]
        SYS_DB[("Server Canonical SQLite\n(history / authority / lineage / settings)")]
        SYS_FILES[("Work files / thumbnails\n(optional derived outputs)")]
    end

    subgraph DEVICE_ZONE["Standalone Device Hosts (No Server)"]
        SYS_ANDROID["Android Host (Kotlin / Compose)\nJNI + on-device LiteRT-LM + 3D viewer"]
        ANDROID_DB[("Android Room DB\n(canonical, v18)")]
        SYS_MACOS["Apple Host (macOS / iPadOS / iOS)\nSwiftUI (InkuUI) + InkuHost / InkuExport\nUniFFI + 3D viewer"]
        MACOS_DB[("Apple GRDB SQLite\n(canonical, v13)")]
    end

    subgraph CORE_ZONE["Shared Rust Core (11 crates)"]
        APP_LOGIC["inku-app-logic\nShared app rules, manifest, work packs, plugin checks"]
        SYS_CORE["inku-pipeline / inku-ddl / inku-score / inku-render\nState machine, typed compiler, Render Engine 104"]
        SYS_RASTER["inku-display (Skia) / inku-svg-raster (resvg)\n+ macOS zoom process inku-display-gpu (Graphite)"]
    end

    subgraph LLM_ZONE["LLM Providers"]
        SYS_LLM["Cloud APIs (OpenAI / Anthropic / Gemini)\nSign in with ChatGPT\nLocal LLMs (Ollama / MLX)"]
    end

    SYS_USER -->|"UI, prose, images, DDL"| SYS_WEB
    SYS_USER -->|"Commands, prose, images"| SYS_CLI
    SYS_USER -->|"App UI, prose, images, DDL"| SYS_ANDROID
    SYS_USER -->|"App UI, prose, images, DDL"| SYS_MACOS

    SYS_WEB -->|"Same-origin HTTP API"| SYS_API
    SYS_CLI -->|"Public HTTP API"| SYS_API

    SYS_API -->|"native wheel (PyO3)"| APP_LOGIC
    SYS_ANDROID -->|"JNI"| APP_LOGIC
    SYS_MACOS -->|"UniFFI (XCFramework)"| APP_LOGIC

    APP_LOGIC --> SYS_CORE
    SYS_API -->|"PNG, thumbnails, review image (resvg)"| SYS_RASTER
    SYS_ANDROID -->|"Screen display (Skia) / PNG (resvg)"| SYS_RASTER
    SYS_MACOS -->|"Screen display (Skia / Graphite) / PNG (resvg)"| SYS_RASTER

    SYS_API -->|"1 effect = 1 transport call"| SYS_LLM
    SYS_ANDROID -->|"1 effect = 1 transport call"| SYS_LLM
    SYS_MACOS -->|"1 effect = 1 transport call"| SYS_LLM

    SYS_API --> SYS_DB
    SYS_API -.->|"Best effort"| SYS_FILES
    SYS_ANDROID --> ANDROID_DB
    SYS_MACOS --> MACOS_DB
```

The shared Rust core consists of seven host-independent crates (`inku-score`, `inku-ddl`, `inku-pipeline`, `inku-render`, `inku-svg-raster`, `inku-display`, `inku-app-logic`) and four binding/host crates (`inku-render-python`, `inku-render-android`, `inku-pipeline-uniffi`, `inku-display-gpu`). The authoring state machine (`inku-pipeline`) takes a snapshot and input envelope and returns the next snapshot, progress events, and at most one effect. The host executes that effect (an LLM call, a visible-DDL CAS save, or rendering a review picture) once and returns an identity-preserving result.

Provider request bodies and response parsing also live in the shared core (`provider_wire`); hosts keep only credentials and HTTP transport. Retries, fallbacks, authority transitions, and compile triggers are decided by the core. The typed compiler (`inku-ddl`) lowers visible DDL to Score once, and the Render Engine (`inku-render`) performs SVG. The Server (and CLI's `inku_analysis`) uses `inku-svg-raster` (vendored `resvg`) for thumbnails, PNG exports, and review images; Android and Apple use Skia (`inku-display`, plus the separate `inku-display-gpu` process on Apple silicon macOS for zoomed windows) for screen display and `resvg` for thumbnails and PNG export.

Inside Web, `+page.svelte` owns route lifecycle, screen composition, and owner wiring, separating Session, Work, Batch, Demo, Refinement, Settings, history/lineage, and viewport into route-scoped owners. Shared-pipeline execution (DDL edits, patch approval, description forks) is driven by controllers in `features/pipeline/` that display persisted state and send only author actions to the server. See `client-boundaries.md` for the detailed Web ownership map and `server-components.md` for server internals and the 11-crate Rust dependency graph.

## External and Trust Boundaries

| Boundary | Contract | Evidence |
|---|---|---|
| Browser → Web | UI state lives in route-scoped feature owners; localStorage, IndexedDB, and File System Access stay browser-local | `+page.svelte`; `features/session/state.svelte.ts`; `features/work/state.svelte.ts`; `features/canvas/refinement-coordinator.svelte.ts`; `features/export/save-target.ts` |
| Web → API | Vite proxy in dev, SvelteKit server-hook proxy in deployment. Clients cannot send snapshots, authority sidecars, effect results, or resource policies | `vite.config.ts`; `web/src/hooks.server.ts`; `pipeline_candidate.py` |
| CLI → API | Normal commands use `urllib` against the public HTTP API only (never importing server internals). Only development `render-local` calls the local core and `inku_analysis` | `cli/src/inku_cli/cli.py`; `cli/src/inku_cli/local_render.py` |
| API → Rust core | Passes trusted config and snapshot via owned byte buffers into `inku-render-python` wheel and receives next snapshot, render outputs, and PNGs (`resvg`). Startup requires matching binding and protocol versions | `pipeline_candidate.py:PipelineBinding`; `core/crates/inku-render-python`; `core/crates/inku-app-logic` |
| API / Device host → Providers | After resolving a model reference, executes each core-requested effect in one transport attempt without host retries. Shared `provider_wire` builds request bodies and reads replies for cloud APIs, Sign in with ChatGPT, and local LLMs (Ollama / MLX) | `pipeline_provider.py:SingleAttemptProvider`; `ProviderTransport.swift`; `provider_wire.rs`; `pipeline_images.py` |
| Android → Rust core | Sends the same byte protocol over JNI (`inku-render-android`). New performances use core render input; saved Score replays use `renderSaved` under restored resource policies. On-device LiteRT-LM (Gemma) connects locally on host | `SharedPipelineHost.kt`; `NativePipelineBridge.kt`; `AndroidWorkPipeline.kt`; `core/crates/inku-render-android` |
| Android display & raster | Passes canonical SVG and target dimensions to receive premultiplied RGBA8. Normal display uses Skia (`inku-display`); thumbnails, PNGs, and review pictures use `resvg` (`inku-svg-raster`). Bundles the experimental 3D viewer | `RustArtworkRasterizer.kt`; `AndroidDisplayRenderer.kt`; `core/crates/inku-svg-raster`; `core/crates/inku-display` |
| Apple → Rust core | Sends the same byte protocol over UniFFI (`inku-pipeline-uniffi` XCFramework). Four Swift packages (`InkuCore`, `InkuHost`, `InkuPersistence`, `InkuExport`) plus shared `InkuUI` (`InkuMac` / `InkuIOS`) run standalone without a server | `apple/Package.swift`; `PipelineHost.swift`; `apple/Packages/InkuCore/`; `core/crates/inku-pipeline-uniffi` |
| Apple display & raster | Normal display uses Skia (`inku-display`); PNGs and thumbnails use `resvg`. On Apple silicon macOS, zoomed windows render in a separate `inku-display-gpu` process (Skia Graphite) so GPU faults do not crash the app. Bundles the experimental 3D viewer | `DisplayComposite.swift`; `Ddl3DWebHost.swift`; `core/crates/inku-display-gpu` |
| API → DB / Files | DB is the canonical store for visible DDL and authority CAS, action ACKs, execution snapshots, history, lineage, settings, and auth. Work-file output uses an independent best-effort queue | `persistence/variation_authority.py`; `db.py`; `pipeline_product.py:save_result`; `rendering.py` |
| Android storage boundary | Independent single-user boundary separate from the server. Semantics, rendering, and `dh1`/`rh3` come from shared Rust; Room (v18), provider config, and Android Keystore belong to the host | `InkuRepository.kt`; `InkuDatabase.kt`; `RoomSharedPipelineStore.kt` |
| Apple storage boundary | Independent single-user boundary separate from server and Android. Semantics, rendering, and identity come from shared Rust; GRDB SQLite (v13), provider config, macOS/iOS Keychain, and ChatGPT vault belong to the host | `apple/Packages/InkuPersistence/`; `ProviderSettings.swift`; `ChatGPTPlanStore.swift` |

## Node / Edge Evidence

| Diagram Element | Evidence ID | Primary Evidence |
|---|---|---|
| User / Web / CLI / Android / Apple | `SYS-USER`, `SYS-WEB`, `SYS-CLI`, `SYS-ANDROID`, `SYS-MACOS` | Entry points, UIs, Swift packages |
| FastAPI / Providers | `SYS-API`, `PIPE-HOST`, `SYS-LLM` | `api.py`, `pipeline_runtime.py`, `pipeline_provider.py`, `ProviderTransport.swift` |
| Shared Rust core (incl. `inku-app-logic`) | `SYS-CORE`, `PIPE-MACHINE`, `PIPE-TYPED-DDL`, `PIPE-RENDER`, `PIPE-WIRE`, `PIPE-REFINE` | `core/Cargo.toml`, `inku-app-logic`, `inku-pipeline`, `inku-ddl`, `inku-score`, `inku-render` |
| Rasterization / Display / 3D | `PIPE-RASTER`, `PIPE-DISPLAY`, `PIPE-3D` | `inku-svg-raster`, `inku-display`, `inku-display-gpu`, `ddl3d.rs` |
| Server DB / Files | `SYS-DB`, `DATA-AUTHORITY`, `SYS-FILES` | `db.py`, `variation_authority.py`, `rendering.py` |
| Android Room / Apple GRDB | `SYS-ANDROID`, `SYS-MACOS`, `DATA-MIGRATION` | `InkuDatabase.kt`, `apple/Packages/InkuPersistence/`, `persistence/contract.json` |

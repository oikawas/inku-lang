# Appendix: technology stack

This appendix gives one place to survey the languages, frameworks, main runtime components, and build/test tools that the current implementation uses directly. It follows the implementation baseline `c2a788590ca7b1356c48240e47d76181ad2f136a` (`v2.15.453 / Build 1529`; Apple `1.1.6 / Build 22`; Android `2.1.4-android.106 / Build 148533`). This is not a complete list of transitive dependencies. Manifests and lock files remain canonical for versions; the numbers here are an architecture snapshot.

## Stack overview

```mermaid
flowchart TB
    subgraph CLIENTS["Clients and UI layer"]
        WEB["Web\nSvelte 5 / SvelteKit 2 / CodeMirror 6 / Node.js 22"]
        CLI["CLI\nPython 3.12 (HTTP only)"]
        ANDROID_UI["Android app\nKotlin 2.3 / Compose / LiteRT-LM"]
        APPLE_UI["Apple apps (macOS / iPad / iPhone)\nSwift 6 / SwiftUI / WebKit (3D)"]
    end

    subgraph HOSTS["Host runtimes and native bindings"]
        SERVER["Server API\nPython 3.12 / FastAPI / Uvicorn\n+ inku-render-python (PyO3 / resvg)"]
        ANDROID_BIND["Android JNI binding\ninku-render-android (NDK 29 / Skia)"]
        APPLE_BIND["Apple UniFFI binding\ninku-pipeline-uniffi (XCFramework / Skia)\n+ inku-display-gpu (macOS Graphite)"]
    end

    subgraph RUSTCORE["Host-neutral shared Rust core (Rust 2024 / 7 crates)"]
        CORE_TOP["inku-app-logic (defaults, plugins, Work packs, meter)"]
        CORE_MID["inku-pipeline / inku-ddl / inku-render / inku-display / inku-svg-raster"]
        CORE_BASE["inku-score (Score types, canvas, resource authority, libm)"]
    end

    subgraph STORAGE["Persistence (logical contract v2)"]
        SDB[("Server SQLite\nSQLAlchemy 2 / v10")]
        ADB[("Android Room\nRoom 2.8.4 / v18")]
        APDB[("Apple GRDB\nGRDB 7.11.1 / v13")]
    end

    WEB -->|"HTTP"| SERVER
    CLI -->|"HTTP"| SERVER
    ANDROID_UI --> ANDROID_BIND
    APPLE_UI --> APPLE_BIND

    SERVER --> CORE_TOP
    ANDROID_BIND --> CORE_TOP
    APPLE_BIND --> CORE_TOP
    CORE_TOP --> CORE_MID --> CORE_BASE

    SERVER --> SDB
    ANDROID_UI --> ADB
    APPLE_UI --> APDB
```

## Runtime components

| Component | Primary language | Framework / library | Responsibility | Canonical source |
|---|---|---|---|---|
| Browser UI | TypeScript, Svelte, HTML/CSS | Svelte 5, SvelteKit 2, CodeMirror 6 (DDL editor), experimental 3D viewer | SPA for descriptions, images, works, history, lineage, settings, and shared-pipeline execution view | `web/package.json`; `web/src/` |
| Web process | JavaScript (build output) | SvelteKit adapter-node, Node.js 22 (runtime image) | Static/UI serving and same-origin `/api` proxy | `web/Dockerfile`; `web/src/hooks.server.ts` |
| Server API | Python 3.12 | FastAPI, Pydantic, Uvicorn | HTTP API, authentication, the shared-pipeline host, and operational status | `server/pyproject.toml`; `server/src/inku_server/api.py` |
| Server persistence | Python, SQL | SQLAlchemy 2, SQLite (schema v10) | Canonical schema, domain stores, variation authority, versioned migration, and backup | `server/src/inku_server/persistence/`; `persistence/` |
| Model access | Python / Kotlin / Swift | Server `httpx` (shared-pipeline provider effects, colophon via `vision_client.py`, demo instructions, Sign in with ChatGPT auth/transfer), Android `HttpURLConnection` and LiteRT-LM, Apple URLSession and Keychain. Request bodies and response parsing live in shared core `provider_wire` | Sketch from life, color catalog selection, Fill the plan (underdrawing), writing in words (`description_ddl`: Writing and Review), composition reading, laws stage, color stage, work title (`work_title`), known-hole completion, image catalog choice / DDL writing / review, colophon, and local inference (Ollama / LM Studio / MLX / LiteRT-LM) | `server/pyproject.toml`; `server/src/inku_server/pipeline_provider.py`; `server/src/inku_server/vision_client.py`; `core/crates/inku-pipeline/src/provider_wire.rs`; `android/app/build.gradle.kts`; `apple/Packages/InkuHost/Sources/InkuHost/ProviderTransport.swift` |
| Shared app-logic core | Rust 2024 | `serde` / `serde_json`, `regex`, `flate2`, `base64`, `png`, `sha2`, off-Android `sudachi` | Cross-host shipping defaults and limits (`shipping_defaults.rs`), plugin package v2 and pictures, saved-work rules, description mora/syllable counting (Sudachi dictionary off-Android) | `core/crates/inku-app-logic/` |
| Authoring pipeline core | Rust 2024 | `serde` / `serde_json`, `sha2`, `roxmltree`, `unicode-normalization` | Authoring state machine, effect protocol, authority transitions, prompt construction (composition, laws, colors, writing in words, work title, image, 3D input), provider wire, work identity, saved-work refinement rules, Work packs, compile/render boundary | `core/crates/inku-pipeline/` |
| DDL compiler core | Rust 2024 | `serde` / `serde_json`, `sha2` | Typed compiler, Macros, intermediate filter, Plan, resource selection, materialization, underdrawing, and Saijiki v4 asset | `core/crates/inku-ddl/` |
| Score core | Rust 2024 | `serde` / `serde_json`, `sha2`, `libm` | Score types, canonical digest, compatibility reader, canvas registry, resource authority | `core/crates/inku-score/` |
| Render core | Rust 2024 | `serde` / `serde_json`, vendored `kurbo` (`libm`), vendored `svgtypes` (`libm`), `sha2` | Host-independent planning, geometry, marks, surfaces, and SVG (Render Engine 104) | `core/crates/inku-render/` |
| SVG raster core | Rust 2024 | `resvg` (`core/vendor/resvg`) | Host-neutral rasterization of saved or current SVG to premultiplied RGBA8 | `core/crates/inku-svg-raster/` |
| Display core | Rust 2024 | Skia (`skia-safe`, SVG/WebP; feature `skia`), `roxmltree` | Draws saved or current SVG on screen so it looks as it does in the Web's Chrome; works outside the support table use `inku-svg-raster` | `core/crates/inku-display/` |
| GPU display process | Rust 2024 | Skia Graphite/Metal (feature `graphite`) | Draws the macOS app's zoomed windows in a separate process on Apple silicon | `core/crates/inku-display-gpu/` |
| Apple byte façade | Rust 2024 | UniFFI, `inku-app-logic`, `inku-svg-raster`, optional `inku-display` | Entry points passing owned JSON byte buffers for pipeline and app rules; feature `display` adds Skia display | `core/crates/inku-pipeline-uniffi/` |
| Python binding | Rust / Python | PyO3, maturin, `inku-app-logic`, `resvg` (text feature) | Coarse CPython wheel boundary from Server and CLI to shared app rules, pipeline, render core, and PNG conversion | `core/crates/inku-render-python/`; `server/Dockerfile` |
| Android binding | Rust / Kotlin | JNI, `inku-app-logic`, `inku-render`, `inku-svg-raster`, optional `inku-display` | Calls shared app rules, pipeline, render core, SVG raster core, and Skia display from Android | `core/crates/inku-render-android/` |
| Android app | Kotlin, Gradle Kotlin DSL | Jetpack Compose, Room 2.8.4 (schema v18), KSP, AndroidX, standard camera integration | Device UI, shared-pipeline host, Room history, provider/model management, and capture through the standard camera | `android/app/build.gradle.kts`; `android/app/src/` |
| Apple apps (macOS / iPad / iPhone) | Swift 6, SQL | SwiftUI, Observation, UniFFI, GRDB 7.11.1 (schema v13), system SQLite, URLSession, Keychain, CoreGraphics, WebKit (3D viewer) | Native UI (`InkuUI`) for macOS (`InkuMac`) and iPad/iPhone (`InkuIOS`), shared-pipeline host, GRDB persistence, providers, Skia display and macOS zoomed windows, macOS plugin management, and export | `apple/Package.swift`; `apple/project.yml`; `apple/Packages/`; `apple/Sources/{InkuUI,InkuMac,InkuIOS}/` |
| CLI | Python 3.12 | Standard HTTP client, Pillow, `inku-analysis` | Public HTTP API operations, batch, plugin validation/preview, artifact save, and functional testing | `cli/pyproject.toml`; `cli/src/inku_cli/` |
| Shared analysis | Python 3.12 | `inku_render` core wheel, Pillow | Read-only composition mirror, SVG raster/measurement, thumbnails | `shared/pyproject.toml`; `shared/src/inku_analysis/` |
| Distribution | Dockerfile, YAML | Docker Compose (root `compose.yaml` and `deploy/compose.yaml`), GHCR, GitHub Actions | API/Web images, persistent volume, CI and manual multi-arch build check | `compose.yaml`; `deploy/compose.yaml`; Dockerfiles; `.github/workflows/` |

## Languages and formats

| Language / format | Main locations | Boundary role |
|---|---|---|
| Python | `server/`, `cli/`, `shared/` | API, pipeline host, provider transport, persistence, CLI, and analysis |
| TypeScript / JavaScript | `web/` | Svelte components, browser state, Node runtime, and unit tests |
| Kotlin / Kotlin DSL | `android/` | Android production code, Compose UI, pipeline host, and Gradle build |
| Swift | `apple/` | Apple native UI (macOS / iPad / iPhone), pipeline host, provider transport, GRDB persistence, OS lifecycle |
| Rust | `core/` | Shared app logic, authoring pipeline, typed compiler, Score types, render engine, SVG raster, Skia screen display, and CPython/JNI/UniFFI bindings |
| SQL / SQLite DDL | `persistence/`, Server migration, Room export, Apple `InkuPersistence` migration SQL | Portable logical constraints, physical schemas, and migration verification |
| HTML / CSS / Svelte markup | `web/src/` | Browser presentation |
| Markdown / Mermaid | `SPEC*`, `docs/`, manuals, plugin documents | Product contracts, architecture, diagrams, and plugin documents |
| JSON | Score, API, pipeline envelopes and snapshots, saijiki and underdrawing assets, portable contract, Work packs (JSONL), fixtures | Structured data boundary between hosts |
| TOML / YAML / KTS | Python/Rust/Android/Apple (`project.yml`)/CI manifests | Dependencies, builds, and workflow settings |
| Shell | `scripts/`, `apple/scripts/` | Product build and check entry points |

## Frameworks and key direct dependencies

### Server / CLI / shared

- FastAPI `>=0.141.1`, Pydantic `>=2.13.4`, and Uvicorn `>=0.52.1`.
- SQLAlchemy `>=2.0.51`. The Server backend is SQLite only; a PostgreSQL adapter is not part of the current support surface. The distributed image pins SQLite to Ubuntu 22.04's `libsqlite3` (3.37.2) and rebuilds only CPython's `_sqlite3` module against its headers (`server/runtime/sqlite.json`).
- `httpx` `>=0.28.1` (provider transport for the shared pipeline), `cryptography` `>=50.0.0`, `PyJWT[crypto]` `>=2.10.1` (Sign in with ChatGPT authorization), `python-dotenv` `>=1.2.2`, `python-multipart` `>=0.0.22` (multipart upload intake for images and files), Pillow `>=12.3.0`, and `sudachipy` `>=0.6.10` with `sudachidict-small` (the morae and syllables of a description).
- The native wheel (`inku-render-python`) stays out of the Server package's dependency graph and is injected only for image builds and checks.
- `uv_build` builds Python packages; `uv` manages lock and sync.

### Web

- Svelte `^5.55.2`, SvelteKit `^2.57.0`, Vite `^8.0.7`, and TypeScript `^6.0.2`.
- CodeMirror 6 (`@codemirror/state`, `view`, `commands`, `autocomplete`) carries the DDL editor and its completion-range display. The experimental 3D viewer (`features/experimental-3d/`) is registered in Web and copied unchanged into the Apple apps.
- `@sveltejs/adapter-node` produces the Node bundle. The distributed image runs Node.js 22 (the Web CI job runs Node.js 24).
- Browser-side rendering is the boundary; `+layout.ts` sets `ssr = false`.

### Rust / native

- Rust `1.99.1`, edition 2024. The workspace has eleven crates: seven host-neutral crates — `inku-score`, `inku-ddl`, `inku-pipeline`, `inku-app-logic`, `inku-render`, `inku-svg-raster`, and `inku-display` — and four binding/host crates: `inku-pipeline-uniffi`, `inku-render-python`, `inku-render-android`, and `inku-display-gpu`.
- All three host bindings (Python, Android JNI, Apple UniFFI) depend on `inku-app-logic`; Python and Android JNI do not depend on `inku-pipeline-uniffi`. `sudachi` is a non-Android dependency of `inku-app-logic`.
- UniFFI `0.32.0` provides the Apple byte façade, PyO3 `0.29.2` the CPython 3.12 abi3 wheel, `jni` `0.21.1` direct Android JNI, `resvg` `0.48.1` (`core/vendor/resvg`) host-neutral raster presentation, `libm` `0.2.16` deterministic math in `inku-score` and vendored `kurbo` `0.13.1` / `svgtypes` `0.16.1`, `sha2` `0.11.0` digests, `roxmltree` `0.21.1` SVG reading, and `unicode-normalization` `0.1.25` string normalization.
- For deterministic rendering, `core/Cargo.toml` patches `kurbo` and `svgtypes` through `[patch.crates-io]` to vendored copies under `core/vendor/` that compute with `libm` in every build, preventing floating-point bit drift across hosts.
- Skia is `skia-safe` `=0.153.3`, which only a displaying host enables through a feature. Android's and Apple's CPU display use the published prebuilt binaries (Android's includes Ganesh and Vulkan, but the display draws on CPU raster surfaces and never creates a GPU context); macOS's Graphite/Metal uses a copy built once by `scripts/skia-graphite-binaries.sh`. Both are checked against SHA-256 digests (`skia-binaries.sha256`). The Server build and CI's Rust workspace checks (`cargo test --workspace`) leave Skia out; CI's Android native gate (`checkRustNative`) builds the JNI library with `display` from the verified Android prebuilt.
- The host-neutral crates have no host SDK, DB, network, or provider client. `provider_wire` only writes request bodies and reads answers; the host sends them.

### Android

- Android Gradle Plugin 8.9.1, Kotlin 2.3.0, JVM toolchain 21, compile/target SDK 36, and min SDK 35.
- Jetpack Compose (BOM 2026.04.01), Material 3, Lifecycle/ViewModel, Room 2.8.4 (schema v18), and KSP. CameraX for in-app capture was removed in favor of the platform's standard camera.
- LiteRT-LM 0.17.1 runs device models. The shared Rust library (a JNI library that includes render, raster, and the Skia display) is built for arm64-v8a with NDK 29.

### Apple apps (macOS / iPad / iPhone)

- Swift tools 6.1; the minimum OS is macOS 15/iOS 18. They use SwiftUI and Observation, GRDB 7.11.1 (schema v13) with system SQLite, and URLSession and Keychain. Shared UI lives in `apple/Sources/InkuUI`, the macOS app in `apple/Sources/InkuMac`, and the iPad/iPhone app in `apple/Sources/InkuIOS`.
- The shared Rust is embedded as a UniFFI XCFramework (feature `display` includes the Skia display), and `inku-display-gpu` is built for arm64 and shipped in the macOS app's `Contents/MacOS/`.
- For description counts, Sudachi small, the reading settings, and CMUdict are hash-verified and copied into InkuHost's resources; the 3D viewer the Web registers is copied unchanged into InkuUI's resources and opened with WebKit.

## Build, test, and quality gates

XcodeGen (`apple/project.yml`)/Xcode build the macOS (arm64/x86_64 Universal) and iPad/iPhone (`InkuIOS`) apps, and the distributed macOS app is a dmg signed with Developer ID and notarized (versions in `apple/VERSION` and `apple/BUILD_NUMBER`). Rust is packaged as platform-specific XCFramework slices. Python, uv, and Node.js are needed only at build time, to build resources from Server-owned source and prepare the fixed dictionaries, and are not embedded in the apps. See the [build guide and current scope](../../apple/README.md).

| Area | Build / package | Main checks |
|---|---|---|
| Server / CLI / shared | `uv`, `uv_build`, CPython wheel | pytest, Ruff, portable persistence verifier |
| Web | npm, Vite, adapter-node | Node test runner, `svelte-check`, i18n/model lint |
| Rust | pinned rustup/Cargo, maturin, UniFFI | `cargo test`, fmt, clippy, wheel/import smoke, matching binding and protocol versions. Tests that include Skia (`--features skia`, `graphite`) run on macOS |
| Android | Gradle, KSP, Room schema export, NDK | JVM units, Compose/Room instrumentation, device acceptance of the shared pipeline, native parity, Skia display comparison (instrumentation) |
| Swift | SwiftPM, XcodeGen, Xcode, UniFFI/XCFramework | Change-specific core/host/DB checks, `InkuAppCheck` (Skia display, zoomed windows, 3D viewer), Universal linking, macOS/iOS native UI |
| Documentation | Markdown, Mermaid, JSON | Bilingual checker (`check_docs.py`), link/path checks, portable mapping checks |
| Distribution | Docker Buildx, Compose, GitHub Actions | Manual `release.yml` multi-architecture build check (`push: false`), `api` health check |

## Intentional non-sharing

- Server, Android, and Apple (macOS, iPad, and iPhone) share the Rust core (shared app logic, authoring pipeline, typed compiler, Score types, render, raster, and provider request bodies and answer reading; Android and Apple also share the Skia screen display) and the logical meaning of portable persistence; they do not share DB files, ORM/DAO code, UI frameworks, or provider transport (the sending).
- Web and the CLI use only the public HTTP API and do not import Server Python modules at runtime.
- Swift, SwiftUI, and GRDB are part of the current stack for both the macOS app (`InkuMac`) and the iPad/iPhone app (`InkuIOS`).
- A PostgreSQL compatibility layer, past Render Engine runtimes, and the old Python/Kotlin Stage 1, intermediate-filter predecessor (Stage 1.5), Stage 2, and coerce are not part of the current architecture.

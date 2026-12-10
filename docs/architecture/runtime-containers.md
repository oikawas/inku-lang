# Runtime Containers

"Container" is separated into C4 runtime units and Docker Compose deployment services. In development, the runtime units are the Web process and the FastAPI process, with the backend owning DB, outputs, backups, and logs. In Compose deployment, those two services run in separate images with only the API's persistent data placed on a volume. Standalone device clients (Android and Apple) run no server process and connect from a single app process (plus the separate macOS zoom process `inku-display-gpu`) directly to the shared Rust core and local SQLite.

## Logical Runtime Units

```mermaid
flowchart LR
    subgraph EDGE["Entry Processes"]
        BROWSER["Browser"]
        WEB_PROC["SvelteKit Process\n(dev: Vite / deploy: adapter-node)"]
    end

    subgraph API_PROC["FastAPI Process (inku-server)"]
        ROUTER["HTTP Router Layer\n(12 domain routers + /api/pipeline)"]
        MIGRATION["Startup Migration\n(registry v10 check / single writer)"]
        PIPE_POOL["PipelineService Pool\n(default 4 threads / 8 retained / 32 steps)"]
        IMAGE_STORE["Temporary Image Store\n(in-memory, 32 MiB / 15-min TTL)"]
        NATIVE["inku-render-python wheel\ninku-app-logic / pipeline / ddl / score / render / resvg"]
        BG["Async Background\nArtifact save queue / lifespan backup"]
    end

    subgraph CHILD["Child Processes"]
        THUMB_POOL["Thumbnail Process Pool\n(SVG → PNG rasterization)"]
    end

    subgraph STORAGE["Server Persistent Storage"]
        DB[("Canonical SQLite")]
        THUMBS[("thumbs.db\n(derived cache)")]
        OUTPUTS[("Work files\n(optional derived)")]
        BACKUPS[("SQLite replicas")]
        LOGS[("Rotating logs + stdout")]
        CHATGPT_VOL[("ChatGPT auth store\n(optional, 0700/0600)")]
    end

    subgraph EXTERNAL["External / Local LLMs"]
        PROVIDERS["Cloud APIs / ChatGPT Plan\nLocal LLMs (Ollama / MLX)"]
    end

    BROWSER -->|"HTTP"| WEB_PROC
    WEB_PROC -->|"/api proxy"| ROUTER

    ROUTER -->|"Once before serving"| MIGRATION
    ROUTER -->|"Start / commands"| PIPE_POOL
    ROUTER -->|"Upload bytes"| IMAGE_STORE
    ROUTER -->|"Replay, variants, fit"| NATIVE
    ROUTER -->|"Transactions"| DB

    MIGRATION -->|"Single writer"| DB
    MIGRATION -.->|"On version upgrade only"| BACKUPS

    PIPE_POOL -->|"Resolve image ref"| IMAGE_STORE
    PIPE_POOL -->|"step(snapshot, input)"| NATIVE
    PIPE_POOL -->|"1 effect = 1 transport"| PROVIDERS
    PIPE_POOL -->|"CAS save, snapshot, history"| DB
    PIPE_POOL -.->|"Best effort"| BG
    PIPE_POOL -.->|"Thumbnail job"| THUMB_POOL

    THUMB_POOL -->|"PNG (parent writes DB)"| THUMBS
    BG -->|"SVG/JSON/DDL/PNG"| OUTPUTS
    BG -->|"Scheduled / manual replica"| BACKUPS
    ROUTER -->|"Write"| LOGS
    ROUTER -.->|"When self-hosted enabled"| CHATGPT_VOL
```

Normal drawing requests (`/api/paint`, `/api/paint/stream`, `/api/interpret`, `/api/compose`, `/api/pipeline/*`) run in `PipelineService`'s thread pool. Calls targeting one execution are serialized, and a worker advances core-emitted effects up to `max_effect_steps` (default 32). Execution snapshots are persisted to the DB with compare-and-set after each effect so a run can resume across worker handoff. When retained executions reach `max_retained_runs` (default 8) and all are active, new starts return 429. Compatibility HTTP routes poll persisted state briefly until the execution settles before replying.

Legacy Score replays (Scores below 0.10 on `/api/render-score` and `/api/render-svg`) bypass the pipeline pool and invoke the native wheel once on the request thread under the render-slot guard. Compact Score replays (0.10–0.24) call shared core `render_saved` on the request thread. Saved-work touch/ground/color-arrangement variants (`/api/render-tool-variant`, etc.) and canvas fitting (`/api/render-canvas-fit`) likewise invoke the shared core directly on the request thread.

For image-authored works, `POST /api/pipeline/images` shrinks the uploaded image (up to 32 MiB) and holds it in process memory under an owner-scoped temporary ID. Unused uploads expire after 15 minutes; starting a run consumes the ID, and finishing releases both source and review PNG bytes. Because no image enters the DB or snapshot, a replacement worker without the in-memory image stops with `image_missing`.

The AI autonomous refinement runner and its separate SQLite file (`<name>-autonomous-runs.db`) were removed on 2026-11-13. The server neither opens that file nor reads `INKU_AUTONOMOUS_RUNS_DB_URL`; records of prior children remain on their lineage edges.

## Deployed Compose

```mermaid
flowchart LR
    CLIENT["Browser / CLI"]

    subgraph COMPOSE["Docker Compose (compose.yaml / deploy/compose.yaml)"]
        WEB_IMG["web service (Node 22)\nExposed port :5173"]
        API_IMG["api service (Python 3.12)\nInternal :8100 / mem_limit 4g / healthcheck\nAudited inku-render-python wheel"]
        DATA_VOL[("inku-data volume\nSQLite / thumbs / outputs / backups / logs / chatgpt")]
    end

    WHEEL_BUILDER["Multi-stage Rust / maturin builder\n(server/Dockerfile build time only)"]
    CLOUD_LLM["Cloud LLMs / ChatGPT Plan"]
    HOST_LLM["Host Local LLM\n(Ollama, etc. via host.docker.internal)"]

    CLIENT -->|"HTTP"| WEB_IMG
    WEB_IMG -->|"Internal API URL"| API_IMG
    WHEEL_BUILDER -.->|"Audited wheel copied in"| API_IMG
    API_IMG --> DATA_VOL
    API_IMG --> CLOUD_LLM
    API_IMG -.->|"deploy/compose.yaml (extra_hosts)"| HOST_LLM
```

## Development vs Deployment

When Sign in with ChatGPT is explicitly enabled via `INKU_CHATGPT_PLAN_ENABLED=1` and `INKU_CHATGPT_SELF_HOSTED=1`, the API image's `inku-server` uses the same validation entry point as `inku-chatgpt serve --self-hosted` and starts with one worker and no reload. The published `deploy/compose.yaml` stays in normal multi-user, non-developer mode (`INKU_SINGLE_USER=0`, `INKU_DEVELOPER_MODE=0`). The OAuth callback runs on the operator's host loopback and transfers one credential securely; the container then solely owns refresh and stores credentials under UID 10001 at `/data/chatgpt` (0700 dir / 0600 files), preserving host ID and key across container recreations. Docker Desktop's two compose files (`deploy/docker-desktop/compose.yaml` and the top-level `compose.yaml`) instead set `INKU_CHATGPT_CALLBACK_PORT` (default 18455) with `INKU_CHATGPT_CALLBACK_BIND=0.0.0.0` and publish that port on the PC's `127.0.0.1` only, with the same number on both sides: the browser on that PC returns to the container, and the API receives the callback itself, with no transfer. The LAN `deploy/compose.yaml` publishes no such port. See the [Sign in with ChatGPT guide](../guide/chatgpt-plan.md).

| Aspect | Development (From Source) | Source-Build Compose (`compose.yaml`) | Published-Image Compose (`deploy/compose.yaml`) | Evidence |
|---|---|---|---|---|
| Web | Vite / SvelteKit dev process (`0.0.0.0:5173`), proxying `/api` to API | Builds `web/Dockerfile` locally and runs Node 22 (`ORIGIN` ← `INKU_ORIGIN`) | Runs `ghcr.io/oikawas/inku-web` on Node 22 | `vite.config.ts`; `web/Dockerfile`; `compose.yaml`; `deploy/compose.yaml` |
| API | `uv run --no-sync inku-server` (default `127.0.0.1:8100`) + locally built wheel | Builds `server/Dockerfile` locally; API port defaults to `:8101` | Runs `ghcr.io/oikawas/inku-api`; API binds `127.0.0.1:8100`, `mem_limit: 4g` | `server/pyproject.toml`; `server/Dockerfile`; `compose.yaml`; `deploy/compose.yaml` |
| Default modes | `INKU_SINGLE_USER=0`, `INKU_DEVELOPER_MODE=0` | `INKU_SINGLE_USER:-1`, `INKU_DEVELOPER_MODE:-1` | `INKU_SINGLE_USER:-0`, `INKU_DEVELOPER_MODE:-0` (bootstrap admin password required) | `compose.yaml`; `deploy/compose.yaml` |
| Native artifact | Pinned Rust (`1.99.1`) and maturin build the wheel outside the server build backend; the wheel directly links `inku-app-logic`, `inku-score`, `inku-render`, and `inku-svg-raster` (vendored `resvg`) | Multi-stage builder builds and audits the wheel; runtime image keeps no Rust toolchain | Audited wheel embedded in maintainer-built release images | `core/rust-toolchain.toml`; `core/crates/inku-render-python/Cargo.toml`; `server/Dockerfile` |
| Pipeline config | Shared Rust core `inku-app-logic` (`shipping_defaults.rs` / `pipeline_manifest.rs`) builds the default manifest, bridged by `pipeline_defaults.py`; overridable via `INKU_PIPELINE_CONFIG` | Same | Same | `pipeline_runtime.py`; `pipeline_defaults.py`; `inku-app-logic` |
| Local LLM access | Direct `localhost:11434/v1` on the same machine | Add `OLLAMA_BASE_URL` and `extra_hosts` to compose if needed | Defines `OLLAMA_BASE_URL` and `extra_hosts: host.docker.internal:host-gateway` | `deploy/compose.yaml`; `SETUP.md` |
| DB & persistence | `INKU_DB_URL` accepts SQLite URLs only (non-SQLite rejected before engine creation) | Single persistent volume (`/data`) | Single persistent volume (`/data`, `json-file` log rotation `10m × 5`) | `persistence/config.py`; `compose.yaml`; `deploy/compose.yaml` |
| Release check | Out of scope (environment-specific) | Local `docker compose up --build` | `.github/workflows/release.yml` is a manual (`workflow_dispatch`) multi-arch build check with no push | `.github/workflows/release.yml` |

The server's physical persistence owner is SQLAlchemy/SQLite (v10), Android's is Room/SQLite (v18), and Apple's (macOS / iPadOS / iOS) is shared GRDB/SQLite (v13). What they share is not file names or table layouts, but the language-neutral logical contract in [`persistence/README.md`](../../persistence/README.md) and [`persistence/contract.json`](../../persistence/contract.json). Server-only auth/admin tables and device-only provider/model/cache tables are host extensions, not parity gaps.

FastAPI refuses ordinary requests until versioned startup (registry v10 verification) finishes. The current registry checks version, checksum, and absence of legacy FTS without repeating legacy full-table scans. Only accepted pre-registry and prior-version DBs (v4–v9) take a WAL-safe snapshot and run a single-writer migration; on failure, startup stops and keeps the verified snapshot. The pipeline service and manifest initialize lazily on first pipeline request, while the native wheel itself is required to start the server.

## Evidence Mapping

| Diagram Element | Evidence ID | Implementation |
|---|---|---|
| Web / API processes | `SYS-WEB`, `SYS-API` | `hooks.server.ts`, `api.py` |
| Pipeline worker pool | `PIPE-HOST`, `API-LIMIT` | `pipeline_api.py:PipelineService`, `pipeline_runtime.py`, `pipeline_defaults.py`, `inku-app-logic` |
| Temporary image store | `PIPE-IMAGE`, `API-LIMIT`, `DATA-IMAGE` | `pipeline_images.py` |
| Native boundary | `PIPE-MACHINE`, `PIPE-RENDER`, `PIPE-RASTER` | `pipeline_candidate.py:PipelineBinding`, `core/crates/inku-render-python`, `core/crates/inku-app-logic` |
| Artifact & thumbnail pools | `API-LIMIT`, `SYS-FILES` | `api_core/state.py`, `rendering.py`, `api_core/thumbnails.py` |
| Migrations, backups, logs | `DATA-MIGRATION`, `SYS-BACKUP`, `SYS-LOG` | `persistence/{migrations,backup,invariants}.py`, `api.py:_db.init_db`, `api.py:_lifespan`, `logging_setup.py` |
| Compose | `OPS-COMPOSE` | `compose.yaml`, `deploy/compose.yaml`, `server/Dockerfile`, `web/Dockerfile` |

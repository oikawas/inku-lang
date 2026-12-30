# Operations and security

## Authentication and authorization

- When local authentication is enabled, login passes a sliding-window rate limit keyed by client identifier and username.
- Passwords use salted PBKDF2-SHA256. A missing user still runs a dummy hash to reduce a simple timing distinction.
- The DB stores a session-token hash. Clients present a Bearer token or `HttpOnly`, `SameSite=Lax` cookie; the secure flag is configured by environment. Single-user setups (`INKU_SINGLE_USER`) can skip the login screen and resolve to one account.
- The permission groups are `admins`, `leaders`, and `users`, and one user may hold several. `_current_user`, `_user_manager`, and `_admin_user` guard routes, and each guard asks a single predicate about membership. The `role` column remains as a mirror derived from the memberships and is read by no decision. A leader who is not an administrator sees and manages only the accounts in their own user group: they can create only members whose sole permission group is `users`, and cannot move a member out of their group with any `group_id`, null included (403). A change that would remove the last administrator is refused with 409.
- Across all routes (161 in router definitions; 160 in the automated baseline), only the reasoned five-path allowlist (`/health`, `/api/info`, `/api/auth/login`, `/api/notices`, `/api/notices/{notice_id}`) has no guard; a live-route test enumerates it. The shared pipeline's `/api/pipeline/*` requires `_current_user` on each route and passes the authenticated user to every operation as the owner of the execution, variation, and history. Another user's executions and history links are invisible because the owner does not match.
- Sign in with ChatGPT connection APIs add explicit enablement, mode, startup, and owner checks to the existing session guard. HTTP returns only personal nonsecret state; self-hosted authorization uses local loopback and encrypted transfer of one registration record. On Docker Desktop, the API container's fixed callback port is published on the PC's `127.0.0.1` alone, so only a browser on that PC reaches it, and the container receives the callback itself. Host-owned keys, exclusive refresh ownership, pinned profile/generation, and communication cancellation are specified in the [connection guide](../guide/chatgpt-plan.md).
- A client cannot send snapshots, authority sidecars, effect results, resource policies, or the `render` command. Resource limits resolve from the installation manifest and administrator settings, and a work's saved budget cannot be raised. A saved Score cannot declare its own budget either; only a work with a Server-owned history link is replayed under its saved policy.
- `/api/pipeline/images` receives an image input (up to 32 MiB; beyond that, 413 `image_too_large`), and the pixels stay only in that worker's memory. An image waiting to start expires after 15 minutes, and a start after expiry stops with `image_missing`. Only the reference (format, pixel size, SHA-256, byte count) and the source note cross the durable boundary into the history row; the image bytes are saved neither in the DB nor in work files. For an effect that sends an image, the provider observation keeps only the request body's SHA-256 and byte count, and a provider's refusal body is not read either (it may echo the image).
- Only with `INKU_DEVELOPER_MODE` enabled can a request set `developer_disable_llm_retries` (limits every LLM stage to one attempt), `developer_capture_provider_io` (records raw provider traffic), and `developer_colors_stage` (gives the color stage, a default, also to a run whose saved configuration has none). The request is sent only if its record could be created first; the record holds no URL, header, credential, connection configuration, or exception text, and only the same owner reads it through `/api/pipeline/executions/{id}/provider-observations`. Outside developer mode these options are rejected.
- The HTTP middleware layer independently enforces request concurrency (`ConcurrencyLimitMiddleware`), SQLite write locking (`DbWriteLockMiddleware`), cross-site write protection (`CrossSiteWriteGuardMiddleware`), request body size limits (`RequestBodyLimitMiddleware`, default 16 MiB and 256 MiB + 64 KiB for Work pack import), alongside separate render concurrency limits.
- Standalone device hosts (Android and Apple) have no server session layer; API keys and ChatGPT OAuth tokens live only in OS-protected storage (Apple Keychain / Android encrypted storage), and no data leaves the device outside configured provider traffic.

```mermaid
flowchart LR
    CLIENT["Client\n(Web / CLI)"]

    subgraph MW["HTTP middleware layer (api.py)"]
        CONC["ConcurrencyLimit\nin-flight cap → 503"]
        WLOCK["DbWriteLock\nSQLite write guard"]
        CSW["CrossSiteWriteGuard\nOrigin / CORS check"]
        BODY["RequestBodyLimit\n16 MiB default / 256 MiB+ workpack"]
    end

    subgraph AUTHZ["Authentication and authorization (api_core/deps.py)"]
        ALLOW{"Public 5-path\nallowlist?"}
        SESS["Session resolution\nBearer / Cookie / INKU_SINGLE_USER"]
        DB[("Session and user DB")]
        PERM["Permission group + owner guard\n_current_user / _user_manager / _admin_user"]
    end

    subgraph DEST["Destination"]
        PUB_EP["5 public paths\n/health, /api/info, /api/auth/login, /api/notices*"]
        PROT_EP["Protected endpoints\n(/api/pipeline/*, history, admin, etc.)"]
    end

    CLIENT --> CONC --> WLOCK --> CSW --> BODY --> ALLOW
    ALLOW -->|"yes"| PUB_EP
    ALLOW -->|"no"| SESS
    SESS <-->|"token hash check"| DB
    SESS --> PERM --> PROT_EP
```

## Workers, queues, and persistence priority

| Owner | Capacity | On full queue or timeout |
|---|---|---|
| HTTP middleware | In-flight request limit and request body cap (16 MiB default / 256 MiB + 64 KiB workpack) | 503 with `Retry-After`, or 413 |
| Render capacity | Concurrent render limit, mutable through DB settings. Replay of saved Scores goes through the same limit | After AI processing, up to 180 seconds total for turn and slot. Replay waits up to 30 seconds for a turn only. Failure to acquire returns 503 |
| Pipeline worker pool | `max_workers` threads (default 4), retained runs `max_retained_runs` (default 8), effects advanced per run `max_effect_steps` (default 32) | 429 `pipeline_capacity_reached` when every retained run is busy. The effect-step cap stops as `pipeline_effect_limit` (it is not a replacement retry policy) |
| Pipeline envelope | 16 MiB input, 32 MiB snapshot, 64 MiB output, 1 MiB provider response | The core rejects oversize input before any state change |
| Image intake | 32 MiB per image, 15 minutes waiting to start, pixels in the worker's memory until the run ends | 413 `image_too_large` when over; a start after expiry stops with `image_missing` |
| Thumbnail pool | A pool of spawned child processes (`INKU_THUMBNAIL_WORKERS`) and a bounded queue | A work that is not accepted or fails is not baked; the listing draws the saved SVG. The parent process writes |
| Work-file executor | Bounded workers and slots | Preserve DB history; skip only the file job |

## DB backup, logs, and output

```mermaid
flowchart LR
    API["FastAPI process\n(lifespan / routers)"]

    subgraph DURABLE["Durable storage, backups, and plugins"]
        DB[("Canonical SQLite\n(single file)")]
        SCHED["Lifespan scheduler\nensure_scheduled_db_backup"]
        BACKUP[("SQLite replica generations\n(file DB only)")]
        PLUGINS[("Plugin packages\nINKU_PLUGIN_PACKAGE_DIR")]
    end

    subgraph QUEUES["Async derivative queues (best-effort)"]
        SAVEQ["Work-file queue"]
        OUTPUT[("Work files\ntext/DDL/Score/SVG/PNG")]
        THUMBQ["Thumbnail child-process pool"]
        THUMBS[("Thumbnail cache")]
    end

    subgraph LOGS["Logs and personal integration"]
        LOGPOL["Log retention policy in DB"]
        LOGFILE[("Rotating application log")]
        STDOUT["stdout / container log"]
        CHATGPT["Personal ChatGPT OAuth\nencrypted transfer and host key"]
    end

    API --> DB
    API --> SCHED
    SCHED -->|"due check"| DB
    SCHED -->|"SQLite replica"| BACKUP
    API --> PLUGINS

    API --> SAVEQ -.-> OUTPUT
    API --> THUMBQ -.-> THUMBS

    DB --> LOGPOL --> LOGFILE
    API --> STDOUT
    API --> CHATGPT
```

- Lifespan owns the scheduler and periodically calls `ensure_scheduled_db_backup`; manual and scheduled generations remain distinct.
- Replica backup is unsupported for non-file DBs.
- Since 2026-11-13 the Server no longer opens the separate SQLite that kept where autonomous refinement runs stood (`<name>-autonomous-runs.db`). Each past autonomous-refinement move record (`ai_move`) stays on its child's lineage edge, and the DB backup copies only the canonical DB file.
- The application applies log retention and also keeps stdout; container-daemon limits are another layer.
- The shared pipeline's compiler results go to the log as `pipeline_compiler_outcome`, with only diagnostic counts and a safe projection limited to short ASCII identifiers. Source text, provider responses, and prompts are never written.
- Work-file output covers description, DDL, Score with metadata, SVG, and PNG. This document does not record actual deployment paths or values.

## Distribution visible in the public repository

Environment-specific local deployment is outside this document. Public sources confirm that:

1. Git is canonical for public source.
2. Root `compose.yaml` (local build) and `deploy/compose.yaml` (published images) define the `api` and `web` services and `api` persistent storage.
3. The Compose health check is defined on the `api` service; `web` waits for `api` (`condition: service_healthy`).
4. `.github/workflows/release.yml` is a manual (`workflow_dispatch`) multi-architecture build check (`push: false`, `outputs: type=cacheonly`); it does not publish images automatically or on tag pushes.

## Environment-variable categories

Values were not examined.

| Category | Examples of names |
|---|---|
| DB and backup | `INKU_DB_URL`, `INKU_DB_BACKUP_DIR`, `INKU_DB_BACKUP_SCHEDULER` |
| Output and logs | `INKU_OUTPUT_DIR`, `INKU_OUTPUT_SAVE_WORKERS`, `INKU_LOG_DIR` |
| Plugins | `INKU_PLUGIN_PACKAGE_DIR` |
| Capacity and HTTP | `INKU_MAX_CONCURRENT_REQUESTS`, `INKU_MAX_REQUEST_BODY_BYTES`, `INKU_RENDER_CONCURRENCY`, `INKU_THUMBNAIL_WORKERS`, `INKU_THUMBNAIL_QUEUE_LIMIT`, `INKU_CORS_ORIGINS` |
| Pipeline | `INKU_PIPELINE_CONFIG`, `INKU_DEVELOPER_MODE`, `INKU_LLM_REQUEST_TIMEOUT_SECONDS`, `INKU_LLM_RETRY_ATTEMPTS`, `INKU_LLM_RETRY_BASE_DELAY`, `INKU_LLM_STAGE1_ATTEMPT_TIMEOUT_SECONDS`, `INKU_LLM_STAGE1_TOTAL_TIMEOUT_SECONDS`, `INKU_IMAGE_DDL_MAX_TOKENS` |
| Auth and bootstrap | `INKU_SINGLE_USER`, `INKU_BOOTSTRAP_ADMIN_USERNAME`, `INKU_BOOTSTRAP_ADMIN_PASSWORD`, `INKU_SESSION_COOKIE_SECURE`, `INKU_LOGIN_RATE_ATTEMPTS`, `INKU_REDIS_URL` |
| ChatGPT and providers | `INKU_CHATGPT_*` and provider API-key/base-URL variable names only; never values |

## Evidence map

Evidence: `API-AUTH`, `API-LIMIT`, `PIPE-HOST`, `PIPE-LIMITS`, `PIPE-IMAGE`, `PIPE-REFINE`, `DATA-IMAGE`, `SYS-BACKUP`, `SYS-LOG`, `SYS-FILES`, `OPS-COMPOSE`; implementation in `api.py`, `api_core/deps.py`, `api_core/routers/auth.py`, `api_core/routers/users.py`, `security.py`, `state.py`, `pipeline_api.py`, `pipeline_defaults.py`, `pipeline_product.py`, `pipeline_images.py`, `provider_observation.py`, `db.py`, `logging_setup.py`, `compose.yaml`, `deploy/compose.yaml`, and `.github/workflows/release.yml`.

# Known differences and unknowns

## Specification and implementation differences

### Open differences (confirmed 2026-12-02)

| ID | Area | Summary | Status |
|---|---|---|---|
| F-15 | `render.py` and API baseline | `server/src/inku_server/api_core/routers/render.py` defines `POST /api/ddl-export/import`, bringing router definitions to 161, while `EXPECTED_ROUTE_COUNT` in `test_route_authorization.py` and `tests/data/api-surface-baseline.json` still record 160 (`render`: 16). | **Open** (pending code/test sync) |
| F-16 | Portable persistence contract vs Android/Server schemas | Android (`InkuDatabase.kt`) is on Room schema v18, while `persistence/contract.json` still references `17.json` and `persistence/README.md` still mentions Android `16.json` and Server `v7` (Server implementation is v10). | **Open** (pending `persistence/` contract sync) |
| F-17 | `technology-stack` checker registration | `docs/architecture/technology-stack.{ja.,}md` is not yet registered in `PAIRS` inside `server/scripts/check_docs.py`. | **Open** (pending checker addition) |
| F-18 | Package version vs app version | `server/pyproject.toml` (`2.15.387`) and `web/APP_VERSION` (`v2.15.453`) advance on separate schedules. | **Separate namespaces** (noted for clarity) |

### Resolved historical differences (F-01 through F-14)

| ID | Area | Summary | Resolution |
|---|---|---|---|
| F-01 | Render Engine version | Initial `PROJECT_CONTEXT` (28) vs implementation (29) | Resolved (`8b4d43cc`) |
| F-02 | Android spec-note versions | Replaced hardcoded Render Engine / DDL numbers with canonical constants | Resolved (2026-09-25, `ddb1e19a`) |
| F-03 | Android external providers | Removed from "not implemented"; aligned Gemini / OpenAI-compatible / Anthropic | Resolved (2026-09-25 to 10-06) |
| F-04 | Legacy Stage 1.5 prose | Rewrote `SPEC.md` §12.11 as the typed intermediate filter | Resolved |
| F-05 | Stale Project Context entries | Refreshed version table, Android section, test surfaces, and vocabulary source | Resolved (2026-09-25) |
| F-06 | Route-count test constants | Synced 95 → 105 after cutover and regenerated baseline | Resolved (2026-09-25) |
| F-07 | Label-only description gate | Restored `description_labels.py` and 400 refusal (Android unified via JNI 2026-10-06) | Resolved (2026-09-25 / 10-06) |
| F-08 | Stream progress events | Restored ordered `sketch` / `stage1` / `score` / `done` and `error` events | Resolved (2026-09-25) |
| F-09 | Stale comments inside code | Updated `core/crates/inku-pipeline/README.md`, `variation_authority.py`, and `inku-ddl` docs | Resolved (2026-09-25) |
| F-10 | Leftover Stage executor | Removed unused `INKU_STAGE_*` executor and wired shared pool metrics | Resolved (2026-09-25) |
| F-11 | Android device parity corpus | Switched to comparing against same-commit host core expectations | Resolved (2026-09-25, `ddb1e19a`) |
| F-12 | Hole-completion API fake provider | Aligned fake provider with current prompt contract and residual Score retention | Resolved (2026-09-25) |
| F-13 | Project Context version table | Switched to naming canonical constants and refreshed `render-engine-history` | Resolved (2026-10-24) |
| F-14 | Project Context Score / Saijiki | Switched to referencing `ScoreVersion`, SPEC §18, and the shared asset | Resolved (2026-10-24) |

## Terms that need care across documents

- SPEC phrases such as "the Renderer is nondeterministic" and "different SVG from the same Score" describe performances with different render seeds. The Project Context and implementation contract is "the same Score + same seed + same drawing conditions produce the same work"; this documentation uses the latter for reproducibility.
- In the 2026-12-02 revision, `SPEC.md` aligned its baseline to the canonical app version (`web/APP_VERSION` = `v2.15.453`). Independent document versions seen in earlier snapshots (such as `v1.92.0`) are historical notation.
- On 2026-11-04 stage names were renamed: the former "Stage 1" is now "Fill the plan", the former "Stage 1.5" is "intermediate filter", and the former "Stage 2" is "completion". Writing in words (`read_and_draw`, `description_ddl`, SPEC §12.6.7) also adds the "Writing" and "Review" stages. In the old implementation "Stage 2" meant the LLM stage that wrote a Score from DDL; current "completion" means the LLM stage that only produces visible patch proposals for known holes. The shared Rust lowerer structures the Score.
- "Coerce" remains in the one-time old-Score migration and saved observation records (`coerce/observability.py`); normal redraw passes the Score directly to the core.
- Server migrates old Scores after registered schema upgrades and before accepting API requests. It records the completion marker atomically and rolls back and stops startup on failure.
- For newly supplied Scores below 0.10 or without a version, Server no longer clamps counts and resources with the old Python limits: for example, arrangement count 600 reaches core unchanged. The old `render_limits` and source fields remain in responses but do not mean this plain render clamped the Score. Stored Scores are normalized once using their recorded limits, or the Server settings at migration time when none were recorded.
- "Sketch from life" (always written "Sketch from life", never bare "Sketch") means different things for the old Stage 0.5 (a layer that passed a sketch downstream in place of the description) and the current optional effect (supplementing place and light beside the description). The `fine` / `coarse` records of older works belong to the former.

## Possible concentration points

### C-01 `web/src/routes/+page.svelte`

Session, current-work submit/replay/stop, Batch/Demo asynchronous lifecycles, refinement orchestration and target identity, Settings administration slices (5 slices), the largest Canvas/Settings views, and the shared-pipeline execution view now have route-instance or focused owners. The page keeps route lifecycle, modal/view state, component wiring, history/lineage cross-owner actions, the hand-off from DDL editing to the pipeline, and short display projections. It remains a composition seam, but it is no longer the canonical writer for high-change workflows.

Remaining line count alone does not show an ownership violation. Consider another split only when one reason for change crosses several owners, mutable state is duplicated, or an asynchronous failure boundary returns to the page.

### C-02 `server/src/inku_server/db.py`

The current `db.py` is the public compatibility and composition façade. Schema declaration, versioned startup, legacy-column coordination, baseline callbacks, backup, auth, settings, history, lineage, search, and variation authority have implementation owners under `persistence/`; the façade composes live dependencies and delegates existing import names.

Remaining line count or compatibility re-exports alone do not show an ownership violation. Future reductions should target only wrappers proven to have zero readers and should not remove public imports or call-time composition for line-count reasons.

### C-03 Large modules in the shared core

The old concentration in `api_core/routers/render.py` dissolved with the cutover; the router now holds only the compatibility projection, direct core calls, and the entry for replaying older Scores. The crossing point for changes has moved into the shared core. `inku-ddl/src/score_lowering.rs`, `semantic_association.rs`, `compiler_lock.rs`, `inku-pipeline/src/laws.rs`, `colors.rs`, and `machine.rs` (with parts split into `machine/{written,description,image}.rs`) are large, and on the Server side `pipeline_product.py:ProductPipelineEffects` holds five host responsibilities — preparation, provider, render options, save, and replay — in one class.

Line count alone does not show an ownership violation. Consider a split only when independent reasons for change collide in the same module.

## Not confirmed from implementation

- Deployed processes, DB backend, queue utilization, and actual backup/log/output settings were not inspected because secrets and live environments were out of scope.
- External LLM provider reachability, model availability, and latency were not measured; only static routing was checked.
- Whether the Redis rate limiter is active in deployment is unknown because `INKU_REDIS_URL` values were not read.
- Compose runtime health and volume persistence were not started; only configuration was checked.
- Browser rendering of the Mermaid diagrams. All 48 diagrams in this set (24 Japanese and 24 English) were checked for syntax structure, but live display on GitHub or Gitea was not inspected.

## Specification-only parts

All major nodes and edges have public-source implementation evidence. No node represents live deployment state.

## Follow-up questions

F-01 through F-14 are resolved, and the open differences confirmed as of 2026-12-02 (F-15 through F-18) are recorded in the table above. New differences are added here when found.

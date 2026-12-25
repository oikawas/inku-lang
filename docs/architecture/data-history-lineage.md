# Data, history, and lineage

## Canonical data and derivatives

```mermaid
flowchart LR
    subgraph GEN["Shared pipeline performance (Server / Android / Apple)"]
        PAINT["Shared core performance\ninku-pipeline + inku-ddl + inku-render"]
    end

    subgraph CANON["Canonical DB (Server v10 / Android Room v18 / Apple GRDB v13)"]
        ROW[("History row\nHistoryRow")]
        LINK[("History link\npipeline_history_links")]
        NODE[("Lineage node\nLineageNodeRow")]
        EDGE[("Lineage edge\nLineageEdgeRow")]
    end

    subgraph DERIV["Derivatives (regenerable and portable)"]
        SVG["Saved display SVG\n(returned verbatim)"]
        EXPORT["editable / compat / live rerender\n+ PNG / Skia display"]
        FILES["Automatic work files and thumbnails\n(best-effort)"]
        PACK["Work pack\n(.inkupack canonical JSONL)"]
    end

    PAINT -->|"description, visible DDL, raw Score, SVG, metadata"| ROW
    PAINT -->|"variation, revision, source digest, diagnostics"| LINK
    LINK -->|"at most 1 link per history"| ROW
    ROW -->|"1 history = 1 node"| NODE
    NODE -->|"explicit parent + derivation_kind"| EDGE

    ROW -->|"display profile"| SVG
    ROW -->|"saved Score + current engine"| EXPORT
    ROW -.->|"async queue"| FILES
    ROW -.->|"shared core export"| PACK
```

A DB row stores the input, work title (`title` on Server), visible DDL, Score, generated SVG, model/version/seed/color/time metadata, drawing conditions (`draw_route`, `sketch_requested`, `composition_requested`, and on Server the process words `kotei_requested`), the device and app build that drew the work (`render_platform` and `render_build_number`, read as a pair because each device numbers its builds separately; a work saved through Server records `server`, an imported work keeps the pack's values), marks, and display state. For a work drawn through the shared pipeline, `ddl` is the saved and acknowledged visible DDL, `score` is the raw compact Score produced by the shared lowerer, and `render_limits` is a copy of the four existing limits derived from the work's operational budget. The Sketch from life stays in `sketch_text` / `sketch_state` (`supplemented` / `not_needed` / `fallback` / `off`).

A work written from an image keeps its source note in `image_provenance` and the core's record (the image's reference and original pixel size, the declared ratio, the nearest paper, each answer's stage, the DDL before review, the drawing's reference, the dropped lines) in `image_ddl`, with `input` empty. Neither the image bytes nor the review PNG enter any column (registry v5 onward).

Instruction text is unified into `ddl`; only a transfer from the old expanded text records `ddl_source_origin=legacy_expanded`. The old Stage 1 / 2 fallback columns (`interpret_fallback` / `compose_fallback`), `score_pre_coerce`, and `coerce_trace` remain for older works; new works do not write them (NULL). In Web's reading, a new work's `compose_fallback` is "not recorded", so no fallback mark appears. Fallbacks are not backfilled. Disabling automatic files or overflowing their queue does not remove DB history.

As a derivative for carrying saved works together with their lineage, annotations, colophons, and refinement records across hosts, inku defines the Work pack (`.inkupack`, UTF-8 LF-delimited JSON Lines). Line validation, import planning, and canonical JSON encoding live in the shared core (`workpack_read_line`, `workpack_plan`, `workpack_encode_line`), and saved SVG, JSON strings, and hashes are never rewritten ([`persistence/workpack.md`](../../persistence/workpack.md)).

## Shared pipeline state

```mermaid
erDiagram
    VARIATION_AUTHORITY ||--o{ VARIATION_AUTHORITY_ACTIONS : acknowledges
    VARIATION_AUTHORITY ||--o{ PIPELINE_CANDIDATE_EXECUTIONS : latest_snapshot
    VARIATION_AUTHORITY ||--o{ PIPELINE_HISTORY_LINKS : performed_as
    PIPELINE_HISTORY_LINKS ||--|| HISTORY : links
    PIPELINE_CANDIDATE_EXECUTIONS ||--o{ PROVIDER_OBSERVATIONS : developer_capture

    VARIATION_AUTHORITY {
      string owner_id PK
      string variation_id PK
      string revision
      string origin
      string authority
      text source
      string ddl_digest
      string authority_digest
      string derivation_kind
      string parent_variation_id
      string parent_legacy_history_id
    }
    VARIATION_AUTHORITY_ACTIONS {
      string owner_id PK
      string action_id PK
      string variation_id
      string request_digest
      string revision
      string authority_digest
    }
    PIPELINE_CANDIDATE_EXECUTIONS {
      string owner_id PK
      string execution_id PK
      string variation_id
      string sequence
      blob state_bytes
      string state_digest
    }
    PIPELINE_HISTORY_LINKS {
      string owner_id PK
      string history_id PK
      string variation_id
      string revision
      string ddl_digest
      blob fork_context_bytes
      string fork_context_digest
    }
    PROVIDER_OBSERVATIONS {
      string owner_id PK
      string execution_id PK
      string action_id PK
      string stage
      text request_body
      text response_body
    }
```

Shared-pipeline state lives in tables separate from the history row, owned by `persistence/variation_authority.py:VariationAuthorityStore`.

- **Variation authority (`variation_authority`)** — each variation's current source, origin (`stage1_generated` / `user_authored_ddl`), authority (`description_authoritative` / `ddl_authoritative` / `legacy_unknown`), and decimal-string revision. It changes only when the next state proposed by the core is saved by compare-and-set on the expected revision, and authority only moves forward. Permanently deleting a work deletes its row unless another work or a run uses it or it was written on after the save. While a variation forked from it remains, the row stays for the fork to point at, with its description and DDL emptied.
- **Action acknowledgment (`variation_authority_actions`)** — records the result of one logical commit action. A resend of the same action causes no second revision change and returns the same result.
- **Execution snapshot (`pipeline_candidate_executions`)** — saves the core snapshot and host context as opaque bytes by compare-and-set on the sequence. It is the latest state of a variation, not material for restoring an earlier revision.
- **History link (`pipeline_history_links`)** — ties one saved performance to its variation, revision, and source digest, and immutably keeps that moment's configuration, host context, Macro definitions, the four diagnostic channels, renderer diagnostics, `resource_execution`, the placement record (`placement_record`, formerly `completion_ranges`), and the laws record (`laws_layers`, `laws_basis`) as the fork sidecar (v2, with `fork_context_digest`). The host context keeps, when the run made it, the tokens its sends used by stage (`provider_usage`, since 2026-10-26), and since 2026-12-10 each stage's same counts by the action that sent (`actions`, nested in the stage); a work saved before carries no `actions`, and the totals read the stages only (SPEC §12.5). Selecting a past work derives from this sidecar and never replaces it with the latest snapshot of the same variation. A v1 sidecar carries no diagnostics. A corrupt sidecar shows a warning on that work only, and the saved DDL, Score, and SVG stay visible.
- **Provider observation (`provider_observations`)** — only for an execution run in developer mode with capture requested, keeps the raw provider traffic per owner, execution, and action. It never enters ordinary history, responses, or logs.

An older work (history without a link) is treated as `legacy_unknown`; origin and authority are never inferred from its text. A derivation from an older work leaves the original row unchanged and becomes a new variation with `parent_legacy_history_id`.

## Portable persistence boundary

The physical owners are Server SQLAlchemy/SQLite (schema v10), Android Room/SQLite (schema v18), and Apple GRDB/SQLite (schema v13, shared by macOS `apple/Sources/InkuMac` and iPad/iPhone `apple/Sources/InkuIOS`). The canonical shared meaning and host mapping live in [`persistence/README.md`](../../persistence/README.md) and [`persistence/contract.json`](../../persistence/contract.json), which do not require the same database file, table names, or column placement. Server-only authentication/administration tables and device-only provider/model/cache tables are host extensions, not parity gaps. This mapping does not change the meaning of saved SVG, Score, hashes, or NULL.

- **Android (Room v18)** — stores shared-pipeline state (authority, action acknowledgments, opaque execution snapshots, and immutable history revision context) in Room tables and commits saves and acknowledgments atomically. v10→v11 added shared-pipeline state, v11→v12 added requested `catalog_mode`, v12→v13 made DDL nullable, v13→v14 unified the DDL body, v14→v15 split large payloads (`history_payloads`), v15→v16 added drawing conditions (`draw_route`, `sketch_requested`, `composition_requested`), v16→v17 made identity columns nullable, and v17→v18 added work annotations (`work_annotations`), independently of Server's `title` column and `history_search` index.
- **Apple (GRDB v13)** — `Packages/InkuPersistence` maps independent physical schema v13 (11 tables) to logical contract v2, owning shared-pipeline state, history, lineage, annotations, unread words, and provider rate state. Backups use the SQLite Backup API, alongside Work pack support (`WorkPackDatabase`, `WorkPackReader`) and Saijiki v3/v4 and plugin-name migrations.
- **Cross-host transfer** — transfers between hosts use the Work pack (`.inkupack`, [`persistence/workpack.md`](../../persistence/workpack.md)).

## Server SQLite lifecycle

```mermaid
flowchart TD
    START["Startup check\nconfig.py (URL check) → engine.py (PRAGMAs) → migrations.py (state check)"]

    START -->|"Fresh DB"| FRESH["Create current schema in one transaction\nrecord registry v10"]
    START -->|"Current DB (v10)"| CURR["Verify version, checksums, absence of retired columns/FTS\n(no full-table scan)"]
    START -->|"v4 to v9 DB"| SNAP["Create WAL-safe snapshot (backup.py)\nmigration-backups/{stem}-pre-v{n}-{ns}.db"]
    START -->|"v3 or older / unknown / future / corrupt"| REFUSE["Refuse ordinary startup\nv3 or older requires manual migration (ddl_migration.py)\nor frozen restore (legacy_restore.py)"]

    SNAP --> STEP["Step forward v5 → v6 → v7 → v8 → v9 → v10\nroll back and keep snapshot on failure"]
    STEP --> INV["Verify invariants (invariants.py)"]

    FRESH --> READY["Normal operation\ndb.py facade → persistence/* domain owners → canonical SQLite"]
    CURR --> READY
    INV --> READY
```

`db.py` preserves existing import and call shapes; it does not own direct SQL or migrations. The owner modules in `persistence/` are divided by reason for change: configuration, engine, schema, migration, backup, and invariants, and then access, accounts, groups, sessions, settings, history, search (`search`, `history_search_index`), lineage (`lineage`, `ancestry`), colophon, feedback, batch runs (`batch_runs`), composition rules (`composition_rules`), variation authority, work title (`work_title`), work-pack history fields (`workpack_history_fields`), the description lock (`description_lock`), the manual migration to one DDL text (`ddl_migration`, `ddl_source`), restoring frozen v3 data (`legacy_restore`, `legacy_v3_*`), and saijiki, plugin, and saved-work migrations (`saijiki_migration`, `saijiki_v4_*`, `plugin_name_migration`, `saved_work_migration`). The juxtaposition settings (`juxtaposition`) and the separate SQLite store outside the canonical one that kept where autonomous refinement runs stood (`<name>-autonomous-runs.db`) were removed on 2026-11-13.

Startup takes these paths. A fresh DB creates schema and registry v13 `render_platform_history` in one transaction. A DB at v4 or later makes a verified snapshot (`migration-backups/<stem>-pre-v<n>-<ns>.db`) at ordinary startup and steps forward in order (v5 `image_input_provenance` for image source columns, v6 `all_works_in_history` to unify history visibility, v7 `draw_options_history` for drawing-condition columns `draw_route`, `sketch_requested`, and `composition_requested`, v8 `work_title_history` for the `title` column, v9 `history_search_text` for the versioned search-text index `history_search`, v10 `remove_legacy_history_fts` to remove the retired FTS tables, v11 `saved_context_bodies` for the saved context bodies stored by content, v12 `kotei_history` for the nullable process-words column `kotei_requested`, which rewrites no row, and v13 `render_platform_history` for the nullable column `render_platform`, the device that drew a work, which once sets `server` on the works with a non-empty `render_build_number` and is not repeated at a later start). On failure the step rolls back and the snapshot remains. A current DB (v13) checks version/checksums, the origin column and retired column's absence, the drawing-condition, title, process-words and device columns, and the v9/v10 search-text layout (absence of legacy FTS) without repeating full data scans.

Ordinary startup refuses old two-text databases (v3 or earlier) with a manual-migration reason. Manual migration checks a known v3 fingerprint and registry, then selects text and drops the retired column in one transaction only when the verified snapshot matches the preimage under the writer lock. It compares protected values in every persistent table, history rowids, primary keys, selected text bytes, saved link digests, and quick/foreign-key checks; the v3 registry row is retained and v4 appended. Unknown, partial, future-version, and checksum-mismatched states are refused. Accepted older backups pass through the frozen v3 adapter in a new explicit copy with the original retained before unification. See the [portable persistence contract](../../persistence/README.md).

On Android Room, the bounded v1–9 reset discards old DBs and derived thumbnails while preserving model files, and future or unreadable DBs remain untouched. This lifecycle difference is explicit host-adapter ownership, not a portable contract gap.

## Identity values

| ID | Identifies | May differ even when related | Implementation |
|---|---|---|---|
| History ID | One DB history row | Separate saves of the same description or edition | `HistoryRow.id` |
| `dh1` | Description after NFC, line-ending, and outer-whitespace normalization | History, render, lineage node | Shared core `inku-pipeline/src/identity.rs` (Server calls it from `identity.py:description_hash`) |
| `rh3` | Score + render seed + wild + engine ID/version + catalog ID | Description, SVG string, build, composition seed | Shared core `identity.rs` (Server calls it from `db.py:render_hash_for_item`) |
| Legacy `rh2` | Older edition payload | Recalculated differently from `rh3` | `db.py:_legacy_render_hash_for_item` |
| Lineage node ID | One node in the lineage graph | History ID, `dh1`, `rh3` | `LineageNodeRow.id` |
| Variation ID / revision | The editable unit of work in the shared pipeline and the version of its source | Several performances (histories) of the same variation | `VariationAuthorityRow` |

`rh2` rows are preserved, and only missing hashes are backfilled with `rh3`. `render_hash_short` is a four-character display suffix, not an independent identity. A variation is not a performance identity; it is the unit of editing that shares one source and authority. One variation and revision can be saved as several performances (different render seeds and so on), each as its own history.

## Lineage

```mermaid
flowchart LR
    subgraph ALLOWED["Allowed: explicit creation in one transaction"]
        ROOT_H["History A"] --> ROOT_N["Node A (root)"]
        CHILD_H["History B"] --> CHILD_N["Node B"]
        ROOT_N -->|"explicit parent + derivation_kind"| EDGE["Edge A → B"]
        EDGE --> CHILD_N
    end

    subgraph FORBIDDEN["Forbidden: inferred automatic edges"]
        SAME_DH["Same dh1"]
        SAME_RH["Same rh3"]
        TIME["Nearby time or similar Score"]
        SAME_VAR["Same variation"]
    end

    SAME_DH -.->|"never creates an edge"| EDGE
    SAME_RH -.->|"never creates an edge"| EDGE
    TIME -.->|"never creates an edge"| EDGE
    SAME_VAR -.->|"never creates an edge"| EDGE
```

`db.add_item` rejects a parent without a kind and a kind without a parent. With a parent, it checks for a same-user non-tombstoned node and writes history, node, and edge in one transaction. Similarity, time, hash equality, or belonging to the same variation never creates an edge. A shared-pipeline derivation (description fork, DDL fork, fork from an older work) becomes an edge only when the original work's lineage node is passed as an explicit parent; without an explicit kind it becomes `description_edit` or `ddl_edit`. A child from a saved work's replacement, a fit or the instructions before review also becomes an edge only with an explicit parent and kind. Children of autonomous refinement (laws moves, juxtaposition moves and chunk moves), removed on 2026-11-13, keep their edge kind (`laws_change`, `chunk_move` and the like) and the record of their move (`ai_move`). A chunk move's child that failed its checks stays in the lineage on an edge with no `ai_move`.

## Stored SVG and a new performance

| Operation | Source | Engine |
|---|---|---|
| History display SVG | Saved `HistoryRow.svg` | Saved at performance time; not rerendered |
| Editable / compat / live export | Saved Score plus the work's own saved color map | Current engine |
| Replay / render-score (compact Score) | Saved Score, saved resource policy, explicit seeds, and so on | Current engine (`render_saved`) |
| Replay / render-score (below 0.10) | Saved Score after structural compatibility, explicit seeds, and so on | Current engine (the established checked performance) |
| PNG | Raster derivative of SVG | Rasterizer, not a Render Engine version |

`GET /api/history/{item_id}/svg?profile=display` returns the saved SVG; only other profiles call `_render_score_svg`. No past-engine registry or selection API was found.

Android and Apple (macOS, iPad, and iPhone) follow the same rule: they do not rerender Room- or GRDB-saved canonical SVG. On-screen display uses `inku-display` (Skia, with resvg outside the support table), and thumbnails and PNG export derive pixels through `inku-svg-raster`. Neither the display nor the raster API owns work identity or Render Engine versioning.

## Implemented schema

```mermaid
erDiagram
    USER_ACCOUNTS ||--o{ HISTORY : owns
    USER_ACCOUNTS ||--o{ LINEAGE_NODES : owns
    USER_ACCOUNTS ||--o{ LINEAGE_EDGES : owns
    HISTORY ||--o| LINEAGE_NODES : represented_by
    HISTORY ||--o{ HISTORY_ACL : shared_with
    HISTORY ||--o| HISTORY_SEARCH : indexed_by
    LINEAGE_NODES ||--o{ LINEAGE_EDGES : parent
    LINEAGE_NODES ||--o| LINEAGE_EDGES : child
    LINEAGE_NODES ||--o{ OKUGAKI : target

    HISTORY {
      string id PK
      string user_id FK
      text title
      text input
      text ddl
      text ddl_source_origin
      text score
      text svg
      string draw_route
      string sketch_requested
      string composition_requested
      string kotei_requested
      string render_platform
      string render_build_number
      string description_hash
      string render_hash
      string lineage_node_id
      text image_provenance
      text image_ddl
    }
    LINEAGE_NODES {
      string id PK
      string user_id FK
      string history_id
      string state
      string root_node_id
    }
    LINEAGE_EDGES {
      string id PK
      string parent_node_id FK
      string child_node_id FK
      string derivation_kind
      text metadata_json
    }
    OKUGAKI {
      string id PK
      string user_id FK
      string target_node_id FK
      string model
      string language
      text body
      string idempotency_key
    }
    HISTORY_ACL {
      string id PK
      string history_id FK
      string subject_type
      string subject_id
      string permission
    }
    HISTORY_SEARCH {
      string history_id PK
      string rule_version
      text search_text
    }
```

The diagram shows the main attributes present in `HistoryRow` (`sketch_requested`, `composition_requested` and `kotei_requested` are string columns), `LineageNodeRow`, `LineageEdgeRow`, `OkugakiRow` (the colophon table; the physical table name `okugaki` and ORM class name remain frozen), `HistoryAclRow`, and the versioned search index table `history_search`. The shared-pipeline tables appear in the "Shared pipeline state" diagram above.

## Evidence map

`SYS-DB`, `SYS-FILES`, `DATA-AUTHORITY`, `DATA-MIGRATION`, `DATA-DH1`, `DATA-RH3`, `DATA-RH2`, `DATA-LINEAGE`, `DATA-FALLBACK`, `DATA-IMAGE`. Implementation evidence: `db.py`, `identity.py`, `persistence/schema.py`, `persistence/variation_authority.py`, `persistence/migrations.py`, `persistence/work_title.py`, `persistence/workpack_history_fields.py`, `persistence/history_search_index.py`, `pipeline_product.py:save_result`, `routers/history.py`, `android/.../InkuDatabase.kt`, `apple/Packages/InkuPersistence/`, `test_lineage_acceptance.py`, `test_render_hash.py`, `test_persistence_variation_authority.py`.

# Data, history, and lineage

## Canonical data and derivatives

```mermaid
flowchart LR
    PAINT["Server-side performance\n(shared pipeline)"]
    ROW[("HistoryRow\ncanonical DB")]
    LINK[("pipeline_history_links\nrevision + fork sidecar")]
    SVG["Saved display SVG"]
    EXPORT["Editable / compat / live rerender"]
    FILES["Automatic work files"]
    PACK["Work pack\n(.inkupack)"]
    NODE[("LineageNodeRow")]
    EDGE[("LineageEdgeRow")]

    PAINT -->|"description, visible DDL, raw Score, SVG, metadata"| ROW
    PAINT -->|"variation, revision, source digest, diagnostics"| LINK
    LINK -->|"at most one link per history"| ROW
    ROW -->|"display profile returned as saved"| SVG
    ROW -->|"saved Score + current engine"| EXPORT
    ROW -.->|"best-effort derivative"| FILES
    ROW -.->|"canonical JSONL export"| PACK
    ROW -->|"one history = one node"| NODE
    NODE -->|"explicit parent + derivation kind"| EDGE
```

A DB row stores the input, work title (`title`), visible DDL, Score, Server SVG, model/version/seed/color/time metadata, drawing conditions (`draw_route`, `sketch_requested`, `composition_requested`), marks, and display state. For a work drawn through the shared pipeline, `ddl` is the saved and acknowledged visible DDL, `score` is the raw compact Score produced by the shared lowerer, and `render_limits` is a copy of the four existing limits derived from the work's operational budget. The Sketch from life stays in `sketch_text` / `sketch_state` (`supplemented` / `not_needed` / `fallback` / `off`).

A work written from an image keeps its source note in `image_provenance` and the core's record (the image's reference and original pixel size, the declared ratio, the nearest paper, each answer's stage, the DDL before review, the drawing's reference, the dropped lines) in `image_ddl`, with `input` empty. Neither the image bytes nor the review PNG enter any column (registry v5 onward).

Instruction text is unified into `ddl`; only a transfer from the old expanded text records `ddl_source_origin=legacy_expanded`. The old Stage 1 / 2 fallback columns (`interpret_fallback` / `compose_fallback`), `score_pre_coerce`, and `coerce_trace` remain for older works; new works do not write them (NULL). In Web's reading, a new work's `compose_fallback` is "not recorded", so no fallback mark appears. Fallbacks are not backfilled. Disabling automatic files or overflowing their queue does not remove DB history.

As a derivative for carrying saved works together with their lineage, annotations, colophons, and refinement records across hosts, inku defines the Work pack (`.inkupack`, UTF-8 LF-delimited JSON Lines). Line validation, import planning, and canonical JSON encoding live in the shared core (`workpack_read_line`, `workpack_plan`, `workpack_encode_line`), and saved SVG, JSON strings, and hashes are never rewritten ([`persistence/workpack.md`](../../persistence/workpack.md)).

## Shared pipeline state

```mermaid
erDiagram
    VARIATION_AUTHORITY ||--o{ VARIATION_AUTHORITY_ACTION : acknowledges
    VARIATION_AUTHORITY ||--o{ PIPELINE_EXECUTION : latest_snapshot
    VARIATION_AUTHORITY ||--o{ PIPELINE_HISTORY_LINK : performed_as
    PIPELINE_HISTORY_LINK ||--|| HISTORY : links
    PIPELINE_EXECUTION ||--o{ PROVIDER_OBSERVATION : developer_capture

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
    VARIATION_AUTHORITY_ACTION {
      string owner_id PK
      string action_id PK
      string request_digest
      string revision
      string authority_digest
    }
    PIPELINE_EXECUTION {
      string owner_id PK
      string execution_id PK
      string variation_id
      string sequence
      blob state_bytes
      string state_digest
    }
    PIPELINE_HISTORY_LINK {
      string owner_id PK
      string history_id PK
      string variation_id
      string revision
      string ddl_digest
      blob fork_context_bytes
    }
    PROVIDER_OBSERVATION {
      string owner_id PK
      string execution_id PK
      string action_id PK
      string stage
      text request_body
      text response_body
    }
```

Shared-pipeline state lives in tables separate from the history row, owned by `persistence/variation_authority.py:VariationAuthorityStore`.

- **Variation authority** — each variation's current source, origin (`stage1_generated` / `user_authored_ddl`), authority (`description_authoritative` / `ddl_authoritative` / `legacy_unknown`), and decimal-string revision. It changes only when the next state proposed by the core is saved by compare-and-set on the expected revision, and authority only moves forward.
- **Action acknowledgment** — records the result of one logical commit action. A resend of the same action causes no second revision change and returns the same result.
- **Execution snapshot** — saves the core snapshot and host context as opaque bytes by compare-and-set on the sequence. It is the latest state of a variation, not material for restoring an earlier revision.
- **History link** — ties one saved performance to its variation, revision, and source digest, and immutably keeps that moment's configuration, host context, Macro definitions, the four diagnostic channels, renderer diagnostics, `resource_execution`, the completion record (`completion_ranges`), and the laws record (`laws_layers`, `laws_basis`) as the fork sidecar (v2). Selecting a past work derives from this sidecar and never replaces it with the latest snapshot of the same variation. A v1 sidecar carries no diagnostics. A corrupt sidecar shows a warning on that work only, and the saved DDL, Score, and SVG stay visible.
- **Provider observation** — only for an execution run in developer mode with capture requested, keeps the raw provider traffic per owner, execution, and action. It never enters ordinary history, responses, or logs.

An older work (history without a link) is treated as `legacy_unknown`; origin and authority are never inferred from its text. A derivation from an older work leaves the original row unchanged and becomes a new variation with `parent_legacy_history_id`.

## Portable persistence boundary

The physical owners are Server SQLAlchemy/SQLite, Android Room/SQLite, and Apple GRDB/SQLite (macOS `apple/Sources/InkuMac` and iPad/iPhone `apple/Sources/InkuIOS`). The canonical shared meaning and host mapping live in [`persistence/README.md`](../../persistence/README.md) and [`persistence/contract.json`](../../persistence/contract.json), which do not require the same database file, table names, or column placement. Apple maps independent physical schema v13 to logical contract v2. Server-only authentication/administration tables and device-only provider/model/cache tables are host extensions, not parity gaps. This mapping does not change the meaning of saved SVG, Score, hashes, or NULL. Android holds shared-pipeline state in Room and Apple in execution/ACK tables: authority, action acknowledgments, opaque execution snapshots, and immutable history revision context. Saving and acknowledgment are committed atomically. Cross-host transfer uses the Work pack (`.inkupack`, [`persistence/workpack.md`](../../persistence/workpack.md)).

## Server SQLite lifecycle

```mermaid
flowchart LR
    CONFIG["config.py\nvalidate both SQLite URLs first"]
    ENGINE["engine.py\nengine + connection PRAGMAs"]
    FACADE["db.py\ncompatibility / composition façade"]
    MIGRATION["migrations.py\nregistry v10 / fingerprints / writer lock"]
    SNAPSHOT["backup.py\nWAL-safe SQLite snapshot"]
    INVARIANTS["invariants.py\nPK + canonical history digest"]
    SCHEMA["schema.py / ddl_migration.py / legacy_v3_*\ncurrent schema / manual migration / frozen restore"]
    DOMAIN["domain owners\naccounts / settings / history / lineage / search / variation_authority …"]
    DB[("canonical SQLite")]

    CONFIG --> ENGINE
    FACADE --> MIGRATION
    MIGRATION --> SNAPSHOT
    MIGRATION --> INVARIANTS
    MIGRATION --> SCHEMA
    MIGRATION --> DB
    DOMAIN --> DB
```

`db.py` preserves existing import and call shapes; it does not own direct SQL or migrations. The 36 owner modules in `persistence/` (plus `__init__.py`) are divided by reason for change: configuration, engine, schema, migration, backup, and invariants, and then access, accounts, groups, sessions, identities, settings, history, search (`search`, `history_search_index`), lineage (`lineage`, `ancestry`), colophon, feedback, batch runs (`batch_runs`), composition rules (`composition_rules`), variation authority, work title (`work_title`), work-pack history fields (`workpack_history_fields`), the description lock (`description_lock`), the manual migration to one DDL text (`ddl_migration`, `ddl_source`), restoring frozen v3 data (`legacy_restore`, `legacy_v3_*`), and saijiki, plugin, and saved-work migrations (`saijiki_migration`, `saijiki_v4_*`, `plugin_name_migration`, `saved_work_migration`). The juxtaposition settings (`juxtaposition`) and the separate SQLite store outside the canonical one that kept where autonomous refinement runs stood (`<name>-autonomous-runs.db`) were removed on 2026-11-13.

Startup takes these paths. A fresh DB creates schema and registry v10 `remove_legacy_history_fts` in one transaction. A DB at v4 or later makes a verified snapshot (`migration-backups/<stem>-pre-v<n>-<ns>.db`) at ordinary startup and steps forward in order (v5 `image_input_provenance` for image source columns, v6 `all_works_in_history` to unify history visibility, v7 `draw_options_history` for drawing-condition columns `draw_route`, `sketch_requested`, and `composition_requested`, v8 `work_title_history` for the `title` column, v9 `history_search_text` for the versioned search-text index, and v10 `remove_legacy_history_fts` to remove the retired FTS tables). On failure the step rolls back and the snapshot remains. A current DB (v10) checks version/checksums, the origin column and retired column's absence, and the v9/v10 search-text layout (absence of legacy FTS) without repeating full data scans.

Ordinary startup refuses old two-text databases (v3 or earlier) with a manual-migration reason. Manual migration checks a known v3 fingerprint and registry, then selects text and drops the retired column in one transaction only when the verified snapshot matches the preimage under the writer lock. It compares protected values in every persistent table, history rowids, primary keys, selected text bytes, saved link digests, and quick/foreign-key checks; the v3 registry row is retained and v4 appended. Unknown, partial, future-version, and checksum-mismatched states are refused. Accepted older backups pass through the frozen v3 adapter in a new explicit copy with the original retained before unification. See the [portable persistence contract](../../persistence/README.md).

Android Room v18 satisfies the same logical contract v2 with a different physical schema. v10→v11 added shared-pipeline state, v11→v12 added the requested `catalog_mode`, v12→v13 made DDL nullable, v13→v14 unified the DDL body, and v15–v18 followed the additions for drawing options, work title, search, and the shared contract. Saved Score/SVG and the protected values of existing works remain intact. The bounded v1–9 reset discards old DBs and derived thumbnails but preserves model files. Future or unreadable DBs remain untouched. This lifecycle difference is explicit host-adapter ownership, not a portable contract gap.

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
flowchart TD
    ROOT_H["History A"] --> ROOT_N["Node A / root"]
    CHILD_H["History B"] --> CHILD_N["Node B"]
    ROOT_N -->|"explicit derivation_kind"| EDGE["Edge A→B"]
    EDGE --> CHILD_N
    SAME_DH["Same dh1"] -.->|"no automatic edge"| ROOT_N
    SAME_RH["Same rh3"] -.->|"no automatic edge"| CHILD_N
    TIME["Nearby time or similar Score"] -.->|"no automatic edge"| EDGE
    SAME_VAR["Same variation"] -.->|"no automatic edge"| EDGE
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
    USER_ACCOUNT ||--o{ HISTORY : owns
    USER_ACCOUNT ||--o{ LINEAGE_NODE : owns
    USER_ACCOUNT ||--o{ LINEAGE_EDGE : owns
    HISTORY ||--o| LINEAGE_NODE : represented_by
    LINEAGE_NODE ||--o{ LINEAGE_EDGE : parent
    LINEAGE_NODE ||--o| LINEAGE_EDGE : child
    LINEAGE_NODE ||--o{ OKUGAKI : target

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
      int sketch_requested
      int composition_requested
      string description_hash
      string render_hash
      string lineage_node_id
      text image_provenance
      text image_ddl
    }
    LINEAGE_NODE {
      string id PK
      string user_id FK
      string history_id
      string state
      string root_node_id
    }
    LINEAGE_EDGE {
      string id PK
      string parent_node_id FK
      string child_node_id FK
      string derivation_kind
      text metadata_json
    }
```

The diagram shows the main attributes present in `HistoryRow`, `LineageNodeRow`, `LineageEdgeRow`, and `OkugakiRow` (the colophon table; the physical table name `OKUGAKI` and ORM class name remain frozen). The shared-pipeline tables appear in the "Shared pipeline state" diagram above.

## Evidence map

`SYS-DB`, `SYS-FILES`, `DATA-AUTHORITY`, `DATA-MIGRATION`, `DATA-DH1`, `DATA-RH3`, `DATA-RH2`, `DATA-LINEAGE`, `DATA-FALLBACK`, `DATA-IMAGE`. Implementation evidence: `db.py`, `identity.py`, `persistence/schema.py`, `persistence/variation_authority.py`, `persistence/migrations.py`, `persistence/work_title.py`, `persistence/workpack_history_fields.py`, `persistence/history_search_index.py`, `pipeline_product.py:save_result`, `routers/history.py`, `test_lineage_acceptance.py`, `test_render_hash.py`, `test_persistence_variation_authority.py`.

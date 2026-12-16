# Saved work context

The record a host saves with each work so the work can be refined, redrawn and exported. Its name is `inku.saved-work-context.v1`. The shared core's `saved_work` owns the shape and its conversions; hosts keep only database reads and writes, transactions, thumbnails and ID remapping.

The exports are UniFFI `saved_work`, Python `inku_render.pipeline_saved_work` and JNI `NativePipelineBridge.savedWork`. Each takes JSON bytes `{"action": ...}` and returns JSON bytes `{"outcome":"ok",...}` or `{"outcome":"refused","code":...,"reason":...}`.

Context bytes are the core's canonical JSON (keys in lexicographic order, no spaces, UTF-8 unescaped). An answer's `bytes` is that text; the host stores it as UTF-8. `digest` is the lowercase hexadecimal SHA-256 of those bytes.

The usable form for core actions remains v1 and contains complete definitions. The database storage form `inku.saved-work-context.v2` replaces `config.definitions` with equally ordered `{qualified_name, version, body}` labels and sets `config.catalogs` to `[]`. `body` is the SHA-256 of the full definition's canonical JSON text in UTF-8, distinct from the lock digest. All other fields are unchanged. Hosts store each body text without rewriting it.

## 1. Fields

| Field | Required | Content |
| --- | --- | --- |
| `schema` | Yes | `inku.saved-work-context.v1` |
| `variation_id` | Yes | The variation the work was drawn in |
| `revision` | Yes | The revision when saved (decimal text), equal to `authority.revision` |
| `ddl_digest` | Yes | SHA-256 of `document.source` in UTF-8 |
| `authority` | Yes | `VariationAuthorityState` (`protocol_version`, `revision`, `origin`, `authority`) |
| `document` | Yes | `VisibleDocument` (`source`, `language`, `macro_locks`, `saijiki`; v1 omits `saijiki`) |
| `config` | Yes | The snapshot's `PipelineConfig` |
| `render` | Yes | `canvas` (`width`, `height`) and `clip` (`ClipPolicy`) |
| `placement_record`, `completion_ranges`, `laws_layers`, `laws_basis`, `description_ddl`, `image_ddl`, `catalog_reading` | No | Core record types, omitted when the work has none |
| `image_provenance` | No | Where an image work came from |
| `diagnostics` | No | Diagnostics of the drawing (six required keys, optional `plugin_diagnostics` and `render_warnings`) |
| `host` | Yes | The host's own records, which the core does not read; `{}` for an imported work |

Prefer `placement_record` (`inku.placement-record.v1`). Read legacy `completion_ranges` as a fallback and write new records only to `placement_record`. Preserve unknown entries and additional top-level fields.

- Refinement, redraw and export read only the common fields and the work's history columns. Nothing a refinement reads belongs in `host`.
- There is no `macro_catalog.definition_locks`: it is the set of `document.macro_locks`, which the core makes from `config.definitions`.
- Redraw seeds, wild, colour catalog, canvas ratio and colour map are read from history columns (§3). `error_policy` and the resource policy and budget are in `config.compiler`.
- The route, sketch, composition and catalog choices of the drawing are the history columns `draw_route`, `sketch_requested`, `composition_requested` and `catalog_mode` (contract `optional_common`). The process words are the column `kotei_requested` (P9, 2026-12-06): written when a work is saved and taken by a child (`read` with `derivation_kind`), never derived for an older work, so a work saved before it stays null.
- The device and build that drew the work are the history columns `render_platform` and `render_build_number` (contract `optional_common`, 2026-12-07). They are not in the saved context or in `host_options`: each host writes them where it writes the row, with its own device and build, so a child never takes its parent's from the context, and the context bytes and digest stay as they were.
- Records and `config` are read as core types. A work that does not read is refused by the upgrade (§5).

## 2. Build, derive and read

- `build`: from `snapshot` (`PipelineSnapshot`), `render`, optional `image_provenance` and `diagnostics`, and `host`. `delivery.source_digest` must equal the SHA-256 of `document.source`. The answer carries `bytes`, `digest`, `variation_id`, `revision` and `ddl_digest`; the host writes the last four to its link row.
- `derive`: a child from `parent` (the bytes text). `changes` may hold:
  - `variation_id`
  - `config` (replaces the whole saved config, for a redraw that changes the colour catalog, catalogs or composition seed)
  - `records` (a map from a record name to its new value, or to null to remove it; values are checked as core types)
  - `authority` (which also sets `revision`)
  - `source` (`ddl_digest` is recomputed)
  - `canvas_format_id` and `canvas_fit` (written to `config.compiler.host`)
  - `render`, `diagnostics` and `host`
  - `drop` (names of records to remove)

  Records are kept unless named in `drop` or set to null in `records`. `canvas_format_id` and `canvas_fit` apply after a `config` change.
- `read`: checks `bytes` and optional `expected` (`digest`, `variation_id`, `revision`, `ddl_digest`, the work's `ddl`) and returns `context`. An old shape is refused with `legacy_saved_context`, with the shape as `reason`.
- `compact`: accepts usable `bytes` and returns storage `bytes`, their `digest`, and `bodies: [{sha256, text}]` in definition order. The same input gives the same bytes.
- For v2 `bytes`, `read` also accepts `bodies`, checks each text's SHA-256 and its label's name and version, and returns usable `context` and canonical `bytes`. Missing bodies give `definition_missing` with `need_bodies`; a mismatch gives `definition_mismatch`. The v1 answer is unchanged. Hosts pass the usable `bytes` to downstream actions.

With `row_input`, `build` requires `host_options`, `performance_options`, and `render_metadata`; it also accepts `input_kind`, `committed_description`, `metrics`, `provider_usage`, `plugin_context` (`enabled`, `disabled`, `plugin_names`), `image_ddl`, `image_provenance`, `sketch_request`, `has_parent`, `derivation_kind`, `render_limits_source`, `interpretation_seed`, and `seed_text`. `row_facts` contains facts for history columns, or null when omitted. It excludes the wall-clock elapsed time and `ddl_source_origin`.

`read` also accepts optional `diagnostics`. `plugin_diagnostics` is either an array or an object with schema `inku.plugin-diagnostics.v1` and a `plugins` array; the returned `diagnostics` uses the array. The host supplies diagnostics from its own opaque `host` field. The context is unchanged.

`read` accepts `derivation_kind` and `history` and returns `inherit`. A child that reads the description again does not inherit the image record or provenance; other children do. The parent title is used unless the child names itself. Omission of the kind returns null; `render_options` is null if the history cannot supply the render requirements.

`edit_decision` accepts `old_config`, `new_config`, `old_options`, `new_options` (each with `runtime` and optional `record`), `old_source` (nullable), and `new_source`. `decision` is `commit` or `fork`; `runtime_keys` lists the keys the core compares.

## 3. Redraw

`render_request` makes the request for `render_saved` from `bytes`, the work's `history` columns (`score`, `render_seed`, `composition_seed`, `render_wild`, `render_color_catalog_id` or else `catalog_id`, `render_canvas_aspect_id` or else `render_canvas_aspect`, `render_color_map`) and optional `overrides`.

- `overrides` may hold `render_seed`, `composition_seed`, `wild` and `svg_profile`, the pair `catalog_id` and `color_map`, and the pair `canvas_aspect_id` and `canvas_height`.
- When the canvas changes, its width is height × the format's ratio, rounded half to even.
- `svg_profile` defaults to `display`. Seeds are given in `render_saved`'s number form.

## 4. Work packs

- `export_refinement`: from `bytes` and the work's columns (`id`, `catalog_mode`, `draw_route`, `ui_lang`), the refinement record for `workpack_encode_line`.
  - `saijiki`: `inku.saijiki.v1` when the document has no edition.
  - `authority`: only `{authority, origin}`.
  - `definition_locks`: `document.macro_locks`.
  - `options.route` and `options.catalog_mode`: written for older readers.
  - A context that does not read gives `{"outcome":"omit"}`, except missing or mismatched v2 bodies are refused as `definition_missing` or `definition_mismatch`. A context restored from v2 has `config.catalogs: []`.
- `import_work`: from a pack `history` line, an optional `refinement` line, a host-made `variation_id`, the host's `render_defaults` (`canvas_height`, `clip`) and optional `color_maps` (catalog id to its render color map), it returns:
  - `history`: the columns to write: `draw_route`, `sketch_requested`, `composition_requested` and `catalog_mode`; `ui_lang`, `image_ddl` and `image_provenance`; `ddl` when the edition moved; and `render_color_map` when it was filled.
  - `context`: the context bytes and their link values.
  - `variation`: the variation row values (`revision` "1", `document_json`, `authority_digest` and others).
  - `definitions`: `config.definitions` when the edition moved.

  Rules:
  - A retired Saijiki edition is moved to the current one with the core's migrations. A DDL past the input limit (`INPUT_MAX_CHARACTERS`, 100,000 characters, counted as code points) is not moved, and `context_skipped` is `ddl_too_long`: the migration takes time in proportion to the DDL (about 5 s for 4 MiB), and no work is drawn from a DDL past the limit.
  - When no context can be made (no refinement, no edition, an edition that does not move, a DDL too long to move, no DDL, or a record that does not read), the answer has `context: null` and `context_skipped`, and the work is imported without refinement records.
  - When `render_color_map` is absent, null or empty text and the work's `render_color_catalog_id` (else `catalog_id`) is in `color_maps`, that map is returned as canonical JSON text. A redraw request refuses a work without this column, so works from older packs can then be redrawn. Nothing is returned without the maps or when the catalog is not among them.
  - The four history fields are used as recorded when present. Only when one is absent is it decided as follows:

| Column | When absent |
| --- | --- |
| `draw_route` | `options.route` |
| `catalog_mode` | `options.catalog_mode` |
| `sketch_requested` | Only for a work with a route: 0 when `sketch_state` is `off`, null when it is null, otherwise 1 |
| `composition_requested` | Null for a work with `image_ddl`. 1 for `stages`; for `read_and_draw`, 1 when `description_ddl.composition` is an object, otherwise 0 |

## 5. Rewriting old shapes (database migration)

`upgrade` takes `from` (`server_v1`, `server_v2`, `server_v3`, `android_v2`, `swift_performance_v1`), the old `context` and the host's row `facts`, and returns the new bytes.

- `facts` holds:
  - Server and Android: `link` (`variation_id`, `revision`, `ddl_digest`), `history`, `variation` (`revision`, `origin`, `authority`, `document_json`) and `render_defaults`.
  - Swift: `variation_id` and `history`.
- How each shape is rewritten:
  - The Server document is made from the work's `ddl`, `config.language`, the locks of `config.definitions` and the variation's edition. When the variation is still at the work's revision, its document must have the same source, language and edition, and the same locks as a set of name, version and digest (order, `sha256:` and aliases do not count); the variation's saved document is then kept as it is.
  - Android records move from `render_metadata_json`.
  - A Swift imported work without a revision gets "1". The saved redraw options must equal those §3 rebuilds.
- The Saijiki edition does not change.
- Refusals are named: `definition_locks_mismatch`, `document_mismatch`, `render_options_mismatch`, `record_unreadable`, `ddl_mismatch`, `link_mismatch`, `document_missing`, `canvas_unknown`. A host migration counts them, stops and asks the author.
- For a work with `facts.fill` true (imported works and Android works), `history_fill` gives values for empty columns only, by the table in §4.

## 6. Work ID search

`history_id_search` answers whether `query` matches a work ID as a whole, a prefix or a suffix: `{exact, prefix, suffix}`. Case does not matter.

- UUID shape: 1 to 36 characters, `-` at zero-based positions 8, 13, 18 and 23, hexadecimal elsewhere.
- Swift shape:
  - Whole: 32 or 64 hexadecimal characters followed by `_` and digits.
  - Prefix: `^[0-9a-f]{1,64}(?:_[0-9]*)?$`.
  - Suffix: `^[0-9a-f]{0,64}_[0-9]+$`.

## 7. Shared fixture

[saved-context/](fixtures/saved-context/) holds pairs `<name>.request.json` and `<name>.answer.json`. Each host passes the request to its export and checks the answer byte for byte. To rewrite the core's answers, run the core test with `INKU_BLESS_SAVED_WORK=1` and read the difference before saving.

## 8. Server migration with writers stopped

Server registry v11 adds owner-scoped definition bodies and references from work links. The migration requires the `saved_work_context_v1` marker and compacts only v1 links. It counts and skips orphan links and other schemas; any refusal rolls back the entire transaction. It does not VACUUM.

For deployment, stop all Server writers and install the new build. While stopped, set `INKU_DB_URL=sqlite:////absolute/path/inku.db` and run `python -c 'from inku_server import db; db.init_db()'` in the new build environment to install the v11 tables. The registry upgrade retains a pre-upgrade backup. Then, from `server/`, run `python scripts/migrate_saved_context_compact.py apply /absolute/path/inku.db /absolute/path/new-backup.db`. This script exclusively creates another pre-compaction backup and writes under `BEGIN IMMEDIATE`. Using `recover` with the same paths checks backup integrity and the completion marker. Verify success and the report before starting Server.

An older build cannot read v2 or the v11 registry. To return to it, restore the pre-registry-upgrade backup while stopped; saves since that backup are lost. A rollback that keeps v2 requires a build that supports v11 and v2. Future plugin-name or Saijiki migrations must also handle the body and reference tables.

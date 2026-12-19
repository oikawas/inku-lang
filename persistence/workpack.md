# Work pack v1

The shared core exports `workpack_read_line`, `workpack_plan`, and `workpack_encode_line` for line validation, import selection and lineage roots, and canonical JSON lines. The core enforces the 64 MiB limit per line. The host enforces the 256 MiB file limit, splits and stages lines, and owns database reads, writes and transactions.

An `.inkupack` file is UTF-8 JSON Lines separated by LF. The first line contains `format: "inku.workpack"`, `format_version: 1`, `persistence_contract_version: 2`, `exported_at` (Unix milliseconds), `producer` (host, app_version, build, schema_version), and `counts`. Following lines carry `kind` in this order: history, lineage_node, lineage_edge, annotation, colophon, refinement. Counts give the number of each kind; a mismatch indicates an incomplete file. The first five counts are required. An omitted `counts.refinement` means zero. Ignore unknown fields and kinds in the same format version; reject a newer format version.

The Server producer uses host `server` and its `MIGRATION_VERSION` as schema_version.

The history, lineage_node and lineage_edge fields are the logical names classified `required_common` or `optional_common` in the corresponding records in [contract.json](contract.json). Required fields include explicit nulls. Do not carry host_only fields. Preserve stored SVG, JSON strings and hashes unchanged. A history row may also carry the fields in the contract's `pack_fields` (`pack_optional`): pack-only fields that no host maps to a column of its own. Today this is only `migration_placement`, the Saijiki v5 migration marker (an object with `words` and `consumed`; each word is non-empty and at most 200 characters; both the reader and the writer check the content). Server and Swift keep it as a migration record, not a work column.

## Encoding and JSON types

| encoding | JSON type |
| --- | --- |
| text, utf8_text, utf8_svg | string |
| unix_epoch_milliseconds, integer_milliseconds | integer |
| unsigned_decimal_text | decimal string |
| canonical_json_object | string containing a JSON object |
| boolean_0_1 | integer 0 or 1 |
| finite_number | finite number |
| null_or_legacy_expanded | null or the string `legacy_expanded` |
| rh3_or_legacy_text, dh1_or_legacy_text | string |

Add new encodings to this table before using them. Nullable fields may also contain null. Convert Server's text 0/1 to integers.

An annotation contains `history_id`, `note` (null or a string of at most 240 characters with surrounding whitespace removed), and `for_revision` (0/1). Do not carry the former `for_share`. A colophon contains `id`, `target_node_id`, `branch_snapshot` (JSON string), `model`, `at`, `language` (ja/en), `body`, `warnings_json`, and `fact_sheet_json`. Swift may add optional `generated_body`, `adopted_body`, and `signature`; body is the adopted text if present, otherwise the generated text. Hosts unable to read annotations or colophons may skip them.

Skip works whose work or node ID already exists, preserving existing marks and notes. Trashed works are skipped as existing, and the number skipped because they are in the trash is counted separately. A work whose ID is absent but whose node remains as a tombstone of a permanent deletion is imported: the node becomes live again under the same ID and its stored root, and no new edge is added to it. An edge touching that node whose parent and child match a stored edge gets its metadata back from the pack. An edge from a restored parent to a child that is not in the pack keeps its empty metadata. Do not insert nodes without works. Insert edges only when both ends exist and the child has no parent, and recompute roots in the destination. Validate all lines before importing in a single transaction. The limits are 256 MiB per file and 64 MiB per line. Exports omit trashed works; imports preserve `trashed`. Connection details, settings, execution records and thumbnails are excluded.

## Refinement records

Allow at most one `refinement` row per work, with a matching history row in the same pack. When import skips an existing work, it also skips its refinement. Older readers can skip the trailing rows as an unknown kind.

| Field | Required | JSON type and constraints |
| --- | --- | --- |
| `history_id` | Yes | Nonempty string |
| `saijiki` | No | Nonempty string. Writers accept `inku.saijiki.v1` through `inku.saijiki.v4`. If absent, import the work without refinement context |
| `config` | Yes | Saved `PipelineConfig` object |
| `options` | Yes | Object with optional keys `catalog_mode` (`fixed`, `auto`, `random`), `route` (`stages`, `read_and_draw`), and `ui_lang` (`ja`, `en`) |
| `authority` | Yes | Object with `authority` (`description_authoritative`, `ddl_authoritative`, or `legacy_unknown`) and `origin` (`stage1_generated` or `user_authored_ddl`) |
| `definition_locks` | No | Array. Each lock has nonempty strings `qualified_name` and `version`, and a `digest` consisting of `sha256:` and 64 lowercase hexadecimal digits. Optional `aliases` is an array of strings |
| `placement_record`, `completion_ranges`, `laws_layers`, `laws_basis`, `description_ddl`, `image_ddl` | No | Saved record objects |
| `image_provenance` | No | String |

Prefer `placement_record` (`inku.placement-record.v1`). Read legacy `completion_ranges` as a fallback and write new records only to `placement_record`. Preserve unknown entries and additional top-level fields.

On import the core checks that `config` and the saved records are objects. It checks their contents when the destination refines the work. Readers ignore unknown fields. Writers reject unknown fields and unknown `options` keys.

| Server choices | Export location |
| --- | --- |
| `stage1_model`, `stage2_model`, `catalog_id`, `render_seed`, `composition_seed` | Fields of the same name in history |
| `instruction_lang`, `instruction_lang_resolved` | `instruction_lang_requested` and `instruction_lang_resolved` in history |
| `canvas_aspect` | `render_canvas_aspect` and `render_canvas_aspect_id` in history |
| `wild` | `render_wild` in history |
| `sketch` | `sketch_requested` in history; the sketch text is `sketch_text`, `sketch_grain`, `sketch_state` |
| `composition` | `composition_requested` in history (the composition switch; the form, main law and thesis choices are not inherited and not carried) |
| `kotei` | `kotei_requested` in history (the process words as they took effect; 0 for a work drawn with a plan) |
| `route`, `catalog_mode` | `draw_route` and `catalog_mode` in history, also written to the keys of the same name in `refinement.options` for older readers |
| `canvas_fit` | `config.compiler.host.canvas_fit` |
| `ui_lang` | `refinement.options.ui_lang` |

Exclude diagnostics, provider usage and metrics, personal provider context, ChatGPT pins, batch, save, counting and developer keys, `catalog_reading`, `chunk_plugin_offers`, `presentation` and `clip`. The destination rebuilds host values `variation_id`, `revision`, `ddl_digest`, `score_sha256` and `protocol_version`.

On export, copy the document's `saijiki`. If the saved document omits it, write `inku.saijiki.v1` explicitly. If the refinement omits the edition, import the work, lineage nodes and edges, annotation, and colophon as usual and skip the refinement context. Do not infer an edition. `workpack_plan` still returns those rows, so the host checks for null in the `saijiki` identity field returned by `workpack_read_line`.

To reconstruct the document, use history's `ddl` as `source`, history's `instruction_lang_resolved` as `language` (falling back to `config.language`), `definition_locks` as `macro_locks`, and the refinement's edition as `saijiki`. For `inku.saijiki.v1`, omit `saijiki` from the reconstructed document and use the existing migration path for saved v1 documents.

## Drawing choices in history

`draw_route` (`stages`, `read_and_draw`), `sketch_requested`, `composition_requested` and `kotei_requested` (0/1), and `catalog_mode` (`fixed`, `auto`, `random`) are `optional_common` history fields that carry what was recorded when the work was drawn. Server and Swift text 0/1 is converted to integers. `workpack_read_line` refuses values outside these lists. Server writes these fields only when a work has them, so a pack of works without them keeps its bytes. A reader ignores a history field its contract does not name, so a build from before `kotei_requested` (P9, 2026-12-06) reads a pack that has it.

## The device and build that drew a work

`render_platform` and `render_build_number` (both text, 2026-12-07) are `optional_common` history fields: the device that drew the work and the build number of the app on it. The device is one of `server`, `android`, `apple-macos` and `apple-ios`, spelled as the header's `producer.host` (iPhone and iPad are both `apple-ios`; the Web, the CLI and batches are all `server`). Each device numbers its builds separately (Server `web/BUILD_NUMBER`, Android `BuildConfig.BUILD_NUMBER`, Apple `CFBundleVersion`), so a number is read with its device. They are facts of the drawing: a child of any kind records the device and build that drew it, never its parent's, and neither is part of `rh3`.

`workpack_encode_line` refuses a device outside the four names; `workpack_read_line` checks only that the value is text, so a device added later does not make an older build refuse a pack. A work without them omits them: a host writes neither `null` nor `""` for an absent value, so a pack of works without them keeps its bytes. An importing host stores the pack's values as they are and does not fill them with its own device or build.

An importing host reads the history fields first. For older packs without them (Build 1478, 1479, Mac Build 409 and similar), the core's `saved_work` `import_work` decides them from the refinement and its records ([saved work context](saved-work-context.md), §4).

Shared fixtures include the [original minimal pack](fixtures/workpack-minimal.inkupack) and the [pack with refinement records](fixtures/workpack-refinement.inkupack).

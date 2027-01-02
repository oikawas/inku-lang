# Shared authoring pipeline

This crate owns authoring decisions. Hosts perform the requested provider or
storage effect and return its result; they do not retry, select a fallback,
modify DDL, or reconstruct compiler decisions independently.

The ordinary Server/Web and Android runtimes use this crate through
`inku-pipeline-uniffi`; there is no other runtime path for new works.

## Byte boundary

### Lineage generations

`lineage_generations::lineage_generations` accepts and returns UTF-8 JSON
bytes. The UniFFI, Python and JNI exports are `lineage_generations`,
`pipeline_lineage_generations` and `lineageGenerations`, respectively.

```json
{"action":"generations","nodes":["b","a"],"edges":[{"child":"b","parent":"a"}],"trees":[{"root":"a","nodes":["a","b"]}]}
```

```json
{"outcome":"ok","generations":{"a":1,"b":2},"max_generations":{"a":2}}
```

Starting from each node in input order, the core follows primary parent edges
until it reaches a counted node, runs out of edges, or revisits a node in the
current chain. It assigns generations in reverse order from the stop, starting
from the counted value there or zero. The result includes visited ancestors.
Hosts supply readable edges and can call separately for distinct edge sets.

`trees` is optional. Each root's maximum is at least one, and its member IDs
must be in the generation map. Omitting `trees` omits `max_generations`.
Refusals carry `outcome: "refused"`, a `code` and a `reason`. Empty IDs,
duplicate roots and malformed requests use `invalid`. Multiple edges for one
child use `duplicate_child`, and an uncounted tree member uses
`unknown_tree_node`. See the [shared fixture](../../../persistence/fixtures/lineage-generations.json).

### Authoring execution

`inku-pipeline-uniffi` exports `step(snapshot_bytes, input_envelope_bytes)` and
`version_report()`. Both arguments to `step` and its result are owned byte buffers
containing UTF-8 JSON. An empty snapshot starts an execution. Every successful
reply contains the complete next snapshot; the host serializes calls for that
execution and retains that snapshot for its next call.

An input uses the following envelope. `payload` is a `PipelineInput` variant
with its additional integer `version: 1` field.

```json
{
  "protocol": "inku.pipeline",
  "version": "1.0.0",
  "kind": "input",
  "execution_id": "new",
  "message_id": "host-message-id",
  "sequence": "0",
  "payload": {"tag": "cancel", "version": 1}
}
```

The example shows the envelope shape; the first input must be `start`, not
`cancel`. A start supplies variation identity, an authoring nonce, resolved host
options, explicit resource and envelope limits, retry policies, definitions and
their separate localized summaries, and the authoring authority sidecar. It
selects either direct DDL or description input. Later inputs echo the assigned
execution identity and increment the previous sequence exactly once. Seeds,
revisions, and ordinals use canonical unsigned decimal strings.

Successful output has `kind: "output"` and
`payload: {"tag": "step_result", "version": 1, "result": ...}`. The result
contains `snapshot`, ordered output-only `events`, and optional `rendered` data.
Errors have `kind: "error"` and
`payload: {"tag": "error", "version": 1, "code": ...}`; their correlation
fields are null. The host associates them with the synchronous call and retains
its previous snapshot. Unknown protocol versions, tags, semantic fields, stale
results, and malformed exact integers are rejected before state mutation.

The initial configuration declares `envelope_limits`; subsequent calls retain
those values in the snapshot. Hosts must also enforce their transport byte cap
before allocating ABI buffers. Snapshots are trusted host state with consistency
digests, not authenticated bearer tokens for an untrusted client.

## Work packs

UniFFI exposes `workpack_read_line(line, line_number)`, `workpack_plan(request)`
and `workpack_encode_line(request)`. Python exposes the same functions with a
`pipeline_` prefix in `inku_render`. Android's JNI exposes `workpackReadLine`,
`workpackPlan` and `workpackEncodeLine`; the last returns one JSON answer,
`{"line":"<canonical line text>"}` or the refusal or omit JSON. Request and response metadata use UTF-8
JSON bytes. Line bytes exclude the newline.

- `workpack_read_line` validates a raw line of up to 64 MiB. Line 1 returns
  `outcome: "header"`, `format_version`, `counts`, and `producer`. Known records
  return `outcome: "record"`, `kind`, `key`, and a small `identity` object.
  A refinement identity includes `history_id` and `saijiki` (string or null).
  The host uses the edition to decide whether it can restore refinement
  context. Unknown record kinds return `outcome: "unknown_kind"`. A refusal includes
  `outcome: "refused"`, `code`, `reason`, and `line`.
- `workpack_plan` takes `action: "plan"`, header `counts`, and a file-ordered
  `records` array of the `kind`, `key`, and `identity` values from the reader.
  `existing` holds `works` (IDs), `node_roots` (node ID to root ID) and `parents`
  (child ID to parent ID), limited to IDs relevant to the pack, all nodes
  including tombstones. Optional `tombstones` lists the tombstone node IDs among
  `node_roots`, and optional `trashed` lists the trashed work IDs among `works`. Pass
  `existing: {}` for file validation. On success, `works`, `edges`,
  `annotations`, `colophons` and `refinements` are ID arrays in file order, `node_roots`
  maps each imported node to its destination root, and `skipped` counts
  skipped works. A work whose ID is absent but whose node is a tombstone is
  imported: its node is in `node_roots` under the stored root, so the host
  overwrites that row as a live node; no edge is added to it. `restored_edges`
  lists pack edges that touch such a node and match a stored edge with the same
  parent and child; the host rewrites that stored edge's `metadata_json` from
  the pack. `skipped_trashed` counts works skipped because their ID is in
  `trashed`; they are also in `skipped`. A live existing node never appears in
  `node_roots`. Annotation and refinement IDs are history IDs. A refinement
  requires a history row in the pack and is included only for an imported work.
- `workpack_encode_line` takes `kind: "header"` with `exported_at`, `producer`
  and `counts`, or a record `kind` with `record` containing the logical fields.
  The result contains optional `line` and `error` byte buffers (a dict in Python).
  `line` is the canonical JSON line. `error` contains refusal JSON or
  `{"outcome":"omit"}` for a blank, unmarked annotation. The host uses the
  number of emitted lines per kind for the header counts.

The host splits the file, limits it to 256 MiB, and stages the original
payloads separately from record identities. Import writes run in one host
database transaction, where database constraints still apply. See the
[work pack format](../../../persistence/workpack.md).

History lines may carry the drawing choices `draw_route`, `sketch_requested`,
`composition_requested`, `kotei_requested` and `catalog_mode`
(`optional_common`); the reader refuses values outside their lists. A reader
ignores a history field its contract does not name. They may also carry the
device and build that drew the work, `render_platform` and
`render_build_number` (text, 2026-12-07). The writer refuses a device other
than `server`, `android`, `apple-macos` and `apple-ios`; the reader takes any
text, so a device added later does not make an older build refuse the pack.

## Saved work context

`inku_pipeline_uniffi::saved_work` (UniFFI `saved_work`, Python
`pipeline_saved_work`, JNI `savedWork`) takes JSON bytes with an `action`:
`build`, `derive`, `read`, `upgrade`, `render_request`, `export_refinement`,
`import_work` or `history_id_search`. It owns the saved work context
`inku.saved-work-context.v1`, its rewrite from the Server v1–v3, Android v2 and
Swift performance v1 shapes, the redraw request, the work pack refinement
conversions and the work ID search rule. See the
[saved work context](../../../persistence/saved-work-context.md) and its shared
fixture `persistence/fixtures/saved-context/`.

## Effects and commit authority

The eight effect tags are `select_description_catalog`, `generate_sketch`,
`generate_normalized_ddl`, `read_composition`, `choose_laws`, `choose_colors`,
`commit_visible_normalized_ddl`, and `complete_visible_ddl_holes`.
`generate_sketch` runs only when the start or a
regeneration asks for a sketch; its failure continues Stage 1 with the
description alone. `read_composition` runs only when the configuration's
`composition` sets `read`: it asks how the settled Stage 1 plan is composed, and
the core places the layers whose place the description does not state on ranges
of the thirds grid before the commit. With `read` false the default reading
places them without a request; without `composition` Stage 1 is committed as it
printed it. `choose_laws` runs only when the configuration has `laws` and the plan
was composed: a reader chooses laws of placement, size, arrangement and hand and
the cards (C1 to C6: sparse and dense, patterns, polyrhythm, motif and variation,
jo-ha-kyu, shin-gyo-so) for the composed layers, and the core applies them to the
composed document's Score and prints the layers they change in numbers (a numeric
point, the ends of a row or a line, a numeric range, a numeric size, a numeric
angle) before the commit; a moved line is printed by its ends, cut where the
canvas cuts it, a grid as a numeric range the core tiles, a layer a progression or
beat groups open as one sentence per mark, a layer a card rebuilds as one
sentence per instruction, and a pair whose marks turn as its two marks. An
arranged layer's marks are fitted to their spacing, but a layer that would shrink
below the floor keeps its size. The printed document is compiled as the run
compiles it before it is committed. An answer the core refuses is asked again
with that answer and the reason as a new action within the same budget, also
when a mark it places at a numeric point does not lie wholly on the canvas;
from the third request on, the request also lists the reasons the answers
before it were refused with. A layer a refused answer named with the
description's words as one whose count the description writes keeps that count
in the answers after it. An arc's sagitta is printed at most half its
printed chord. `choose_colors`
runs only when the configuration has `colors`, once the laws stage ends for a
composed plan (also when the laws fell back or the run has none): a reader
chooses color laws among the eighteen (B11, B13, B14, B16 to B20, C7 to C9, D1
to D7) for the work, their number not fixed, shown its layers as the core estimates them drawn
(each layer's drawn contrast and chroma and the colors it would not be seen in,
from the renderer's editable SVG) and its paints' places on Itten's wheel. A
law that works on a layer names it in its values (C9, D1, D2 and D5 `layer`,
B19 `layers`, B20 the base `layer`), and an answer may choose a ground the
description does not state; such an answer is checked and painted on the Score
drawn again on that ground, and the background sentence is printed with it. The
core recognizes 72 Japanese color terms and 56 whole English words. A term
can protect multiple colors on layers and on the ground. A new ground that
hides a protected layer is refused unless that layer rests on earlier marks.
At least half of its marked cells must overlap earlier marks, counted before
the adjacency grid expands. A faint wash counts too.

On those layers, the visibility check and C9's `keep` leave unnamed colors
alone unless the answer uses C8, B17 or B19 or the layer is distant in B15.
In `inku.colors-prompt.v3`, the table and the answer check also consider
contrast against the most frequent visible layer underneath. The table uses
its current colors and the check uses its colors after applying the answer.
A supported layer may keep its present color by name. B19, colors fixed by
B15 or C2 and marks on object words use the ground alone. C9's `neutral`
keeps a supported or otherwise unseeable layer if the neutral would hide it.
D1, D2, D5 and D7 can still recolor eligible supported layers. In D1, D5
and D7 the tool also considers visibility against the support, avoids losing
existing contrast there and tries keeping visible neutrals first. B17, B19
and C8 retain the ground-only search. Outside B19, one distinguishable ink
can keep an unnamed multicolor row from being recolored wholesale.

The fixed table explains `part` only when present. These layers continue
the ground (an area or lines), veil the color under them (faint, watercolor
or fading inside a broad face, in any color), run beneath a line of another
color on the same path, or mark an object with small neutral points. Every law preserves them even on a new ground.
Reprinting carries polygon side counts and unchanged cycles and shifts.
Sentences that fail the print-and-read comparison allow only in-place
color edits and stay out of choices requiring a rewrite. The core keeps
plugged-in layers and stated colors, recolors a layer the
laws stage colored (aerial perspective, a pattern) only in colors that keep its
law, checks the laws of lightness by the drawn lightness and D2 once every law
is applied, fades only a layer of three marks or more, refuses an answer that
changes nothing, and where a law leaves the colors to the tool takes the most
harmonious combination. It prints the layers the colors change (a color, colors in turn
or shifting, a fade, a handling, a numeric size, a kasane's lower colors before
the layer) and compiles the printed document as the run compiles it before it
is committed; the record of the laws follows the sentences printed again. A run
that applies its laws keeps their basis in its snapshot (`laws_basis`: the
composed document, the digest of the committed document, the answer), which a
host saves with the work. The start `saved_laws`, which ran the laws stage
from a saved work for the AI refinement's laws move, was removed with the AI
refinement (2026-11-13); a stored snapshot that still holds its `laws_move`
mark is read and given back unchanged, and no run writes it.
Each result echoes action ID, attempt, and request
digest. Retries preserve the logical action ID and increase its attempt; a new
action receives a new identity. Corrective Stage 1 normalization is a new action
because compiler feedback changes its payload and request digest. The host
enforces the supplied delay and timeout and reports elapsed time including its
provider attempt, but not a delay already accounted for by the core.

| Result | Core decision |
| --- | --- |
| Temporary transport, timeout, rate limit, or response schema failure | Retry within the explicit attempt and total-time budget |
| Compiler rejection of an uncommitted core-generated Stage 1 candidate | Request complete DDL again from the same Stage 1 with the original description, rejected DDL, and bounded reason/span diagnostics with corresponding exact source excerpts, using a new logical action within the same Stage 1 `max_attempts` and `total_timeout_ms` budget |
| Provider rejection or any other semantic validation failure | No retry |
| Catalog selection exhausted or rejected | Resolve `default`, record `auto_fallback_default`, then construct Stage 1 |
| Stage 1 exhausted or rejected | Fail without a new semantic artifact |
| Composition reading exhausted or rejected | Place the layers from the default reading and commit; a plan that cannot be composed is committed as Stage 1 printed it |
| Laws answer refused by the core's rules | Request the laws again with the original message, the refused answer as written (not one too long to read) and the reason, and from the third request on the reasons the answers before it were refused with, using a new logical action within the same laws `max_attempts` and `total_timeout_ms` budget |
| Laws answer whose printed mark at a numeric point leaves the canvas | Request the laws again with the reason that names the layer and its laws, within the same budget |
| Laws exhausted, or a laws document that compiles to no Score or to more diagnostics or omissions than the composed document | Commit the composed document as the composition printed it (`laws_fallback`) |
| The laws stage from a saved work cannot start, is exhausted, or prints a document that fails its check | Fail with the reason (`laws_basis_stale`, `laws_without_basis`, `not_faithful`, `no_law`, `laws_refused`, `laws_compile`, `laws_unavailable` and the others of SPEC §12.6.4); never commit the base unchanged |
| Colors answer refused by the core's rules (its schema, a law it cannot take, a color not seen when drawn) | Request the colors again with the original message and the reason, using a new logical action within the same colors `max_attempts` and `total_timeout_ms` budget |
| No law the work can take as the main one (the description states every layer's color, for one) | Send no colors request; commit the document the laws left (`colors_fallback` with `failure: "nothing_to_choose"`, from 2026-12-07) |
| A colors request that cannot be built otherwise | Commit the document the laws left (`colors_fallback` with `failure: "prompt"` and the kind of the failure in `cause`) |
| Colors exhausted, or a colors document that does not compile to the colors chosen or compiles to more diagnostics or omissions than the document the laws left | Commit the document the laws left (`colors_fallback`). For `failure: compile`, `detail` is `not_compiled` (including no Score), `colors_differ` (including fade or ground), or `more_shortfalls` (more diagnostics and omissions in total) |
| Hole completion exhausted or rejected | Keep committed DDL and require user editing |
| Host commit failure | Fail and retain the last acknowledged document and authority |
| Cancellation | Invalidate the outstanding action; later results are stale |

The corrective Stage 1 path uses the same model and response schema and returns
a complete replacement DDL. The rejected candidate is not committed as the
visible document or as a work; it remains only in request context retained for
durable execution replay. This path does not apply to direct or already accepted
author DDL, or to Macro expansion budget or integrity failures after the source
already has canonical pre-expansion meaning. Provider-reported generic semantic
failure and hole-patch validation are also terminal. The host does not repair DDL
or decide to retry, and the correction does not relax the compiler, reduce counts,
patch Score, or delegate hidden meaning changes to a later LLM.

`commit_visible_normalized_ddl` carries the exact visible document, its digest,
and an authority proposal with an expected revision. The host makes these bytes
visible and durably commits the document and authority in one compare-and-set
transaction. It acknowledges the document digest, new revision, and authority
digest only after success. The core then reparses the acknowledged document and
compiles its Score. It never releases a new Score before that acknowledgment.
Host adapters must make commit effects idempotent by action identity so that a
lost acknowledgment can be recovered without a second revision mutation.

The first committed user DDL change locks description authority monotonically
within that variation. Undoing the text does not unlock it. Origin remains a
separate immutable sidecar field. `legacy_unknown` requires a compatibility
decision; neither origin nor authority is inferred from old text. Starting from
a description after a lock requires a new variation owned by the host.

## Known-hole completion and rendering

Description generation must finish as visible DDL without deferred holes.
After a visible commit is acknowledged, an `IncompleteKnownHole` parse starts
a bounded completion request automatically, without a separate user operation.
No hole means no Stage 2 LLM call; unknowns, conflicts, and integrity failures
are not sent for completion. `complete_holes` remains an optional retry command.
The request carries compiler-reported source ranges and locks. The provider
returns a constrained source patch, never a Score. A valid proposal
emits its visible base and candidate, then waits for `approve_patch`. Approval
revalidates the base revision and patch before requesting the same atomic
commit. Declining the proposal leaves committed DDL unchanged. Declines and
exhausted failures do not automatically repeat the request on that revision.
A newly committed source is parsed again; an approved subset patch may leave
other known holes that enter the same bounded completion path.

Stage 1 receives bounded macro signatures, parameter schemas, and localized
summaries. It receives no definition bodies or expanded DDL. The typed prompt
edition preserves the distinct meanings of fill, scatter, tile, and background.
The model returns a closed-typed underdrawing; the core prints it as visible DDL,
and only that DDL reaches the compiler.

`render` is an explicit input after a committed compilation has a Score. Its
strict options carry exact seeds and resolved rendering values. The adapter
checks compiler options, canvas registry and geometry, catalog, palette, Score
digest, and resource authority before calling the existing renderer. Resource
and relation recovery remains the compiler/renderer's existing local recovery.
The pipeline does not invent shipping values for new resource dimensions.

`replay::replay` applies a recorded typed input/result sequence through the same
state machine. Events are observations and cannot drive transitions. A transcript
that includes `render` invokes the renderer and requires a permitted rendering
environment; pure authoring replay does not generate images.

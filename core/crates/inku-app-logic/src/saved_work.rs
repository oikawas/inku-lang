//! The saved work context `inku.saved-work-context.v1` and the work pack conversions.
//!
//! One host entry, [`saved_work`], takes `{"action": ..., ...}` and answers JSON:
//! `{"outcome":"ok",...}` or `{"outcome":"refused","code":...,"reason":...}`.
//!
//! | action | what it does |
//! | --- | --- |
//! | `build` | a context from the pipeline snapshot of a saved work |
//! | `derive` | a child context from its parent's, with a closed list of changes |
//! | `compact` | convert a usable context to a storage context and definition bodies |
//! | `read` | checks a stored context and returns its contents |
//! | `upgrade` | rewrites a Server v1–v3, Android v2 or Swift performance v1 context |
//! | `render_request` | the request `render_saved` redraws a saved work with |
//! | `export_refinement` | the work pack `refinement` record of a saved work |
//! | `import_work` | the history columns, context and variation of an imported work; with the host's `color_maps`, an empty `render_color_map` from the work's catalog; a work with no recorded route but a `description_ddl` (or a `config.description_ddl` flag object) is `read_and_draw` (the same rule as the `upgrade` fill) |
//! | `authority_commit_check` | whether a host may write a variation authority commit: the stored row and the commit's origin, authority and expected revision in, `{outcome:ok, step}` or `{outcome:refused, code}` out (the revision compare stays the host's) |
//! | `usage_totals`, `usage_add`, `system_prompt_record` | a work's provider usage totals, one send added to its stage's usage, and the system prompt (and, for every stage but Stage 1 and 2, the message) a send keeps; the Server's records, with Android and Swift keeping their own (no tokens) |
//! | `colophon_fact_sheet` | the okugaki fact sheet of a lineage branch: `nodes[{id,state,at,child_count,source_text,input,score}]` and `edges[{derivation_kind,metadata}]` (edge `i-1` joins node `i-1` to node `i`) in, `{fact_sheet:{target_node_id,branch_snapshot,generations,invariants}}` out; a primitive or color that is not a non-empty string reads `unknown`, and a place that is not a number reads as absent without refusing |
//! | `colophon_request` | the prefix-only request of generation `index` from a `fact_sheet` and the `prior_observations`: `{request:{generation_index,known_generations,prior_observations,current}}` |
//! | `colophon_first_person` | a reading (`text`, `language`) with the echoed guidance removed and the first-person opening added: `{text}` |
//! | `colophon_warnings` | the evaluation words and numeric evaluation found in a `body` of that `language`: `{warnings}` |
//! | `card_headnote_lines` | the share card's headnote lines: `text`, `max_em` and `max_lines` (default 6) in, `{lines,truncated}` out; a character is a grapheme cluster (width of its first scalar), a cut text ends its last line with an ellipsis in place of that line's last cluster |
//! | `card_svg` | compose `work_svg`, `headnote`, `seal`, and optional `title`, `date`, `model` into `{svg,width,height}` |
//! | `history_id_search` | whether a search term is matched against work IDs |
//! | `library_search_plan` | how a library search query is matched: the case rule, the fields and the rule version (`query` in) |
//! | `library_search_text` | the text of one work (`history`, `annotation`) a library search matches a query against |
//! | `lineage_window` | the part of a lineage tree a window shows around a node, with its depth and child counts |
//! | `step_svg_limited_v2` | one pipeline step with a byte limit on the SVG it may return (`snapshot`, `input`, `max_svg_bytes`): `{envelope, svg}` |
//! | `edit_decision` | whether an edit of a work is kept as a variation or replaces it (the shared decision rule) |
//! | `watermark_defaults`, `watermark_svg`, `watermark_png`, `watermark_png_chunks`, `watermark_read` | the watermark's defaults, the mark added to an SVG or a PNG (or only its PNG chunks), and the mark read back |
//! | `pipeline_view` | what a run's screen shows and what it may do next, from a pipeline snapshot and the host's facts |
//! | `work_plugin_context`, `ddl_export`, `ddl_import` | the plugin definitions a work carries, and the DDL plus plugin package a host exports or imports |
//! | `pipeline_defaults` | the shipping defaults of the retry budgets, limits and sizes (`inku_app_logic::shipping_defaults`) |
//! | `normalize_limits` | the render limits rounded (`mode` `round`) or refused (`refuse`) |
//! | `normalize_svg_limit` | the generated SVG limit in MiB, rounded or refused |
//! | `settings_defaults` | export, demo, history and example description defaults and limits |
//! | `normalize_export_templates`, `normalize_batch_prompt_history`, `normalize_demo_settings` | normalize in `refuse` or `round` mode |
//! | `normalize_example_descriptions` | the example descriptions of both languages to show (`examples`) and the languages to store (`saved`), in `refuse` or `round` mode |
//! | `normalize_history_strip_fields` | restore the allowed strip fields and their order |
//! | `batch_lines` | normalize line breaks and return every numbered physical line, trimmed of Unicode White_Space and U+FEFF |
//! | `batch_line_positions` | the same lines and original-text scalar and UTF-16 line starts; CRLF is one break |
//! | `editor_text_spans` | title and description-label ranges as scalar and UTF-16 offsets, with their name or kind in `value` |
//! | `instruction_sections` | unique titles in DDL order and their phrases in description order (half-open UTF-16 offsets) |
//! | `draw_flow` | route step identifiers and kinds for the requested sketch and composition switches |
//! | `editor_text_limits` | work-title and composition-thesis character limits |
//! | `sketch_states` | recorded sketch state identifiers, including legacy states |
//! | `migrate_ddl_v2_export` | migrate a portable export and return its result and both journal entries |
//! | `png_stamp_capture_date` | a PNG (`png_base64`) with its generation date (`epoch_ms`, `utc_offset_minutes`) written as `eXIf` and `tEXt` "Creation Time" chunks after IHDR; when the chunks right after IHDR are that pair as the core writes it (by shape, not date), the new pair replaces it, so the same date gives the same bytes |
//! | `image_exif_facts` | the shooting facts (`taken_at`, `make`, `model`, `lens`, `f_number`, `exposure_time`, `iso`, `focal_length`; `facts` null when none) of a JPEG, PNG (`eXIf`) or TIFF given as `image_base64`; the GPS directory is never opened |
//! | `image_provenance_lines` | the note parts of those `facts`: `first` (capture time) and `second` (camera, `f/`, shutter, `ISO`, `mm`); the host adds its file name label and joins with " · " |
//! | `color_catalogs` | all catalogs, renames, swatches and render color maps |
//! | `color_catalog` | resolve a current or renamed catalog ID |
//! | `pipeline_manifest` | build a pipeline config and render template from host selections |
//! | `render_options` | complete render options from a delivery's compiler options and color maps |
//!
//! Everything a refinement, redraw or export reads is a common field. A host keeps
//! only its own records in `host`, which the core does not read. The bytes are the
//! canonical JSON Server hashes (`identity::canonical_json`), returned as the text
//! `bytes`; `digest` is the SHA-256 of those bytes.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

use inku_ddl::{CompletionRangeRecord, SAIJIKI_ASSET_ID, SAIJIKI_V1_ASSET_ID};
use inku_pipeline::authority::VariationAuthorityState;
use inku_pipeline::catalog_reading::CatalogReadingRecord;
use inku_pipeline::core_boundary::ClipPolicy;
use inku_pipeline::identity::canonical_json;
use inku_pipeline::laws_record::{LawsBasis, LawsLayerRecord};
use inku_pipeline::machine::{
    DescriptionDdlRecord, ImageDdlRecord, LockedDefinition, PipelineConfig, PipelineRenderCanvas,
    VisibleDocument,
};
use inku_pipeline::protocol::value_digest;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::shipping_defaults::INPUT_MAX_CHARACTERS;

pub const SAVED_WORK_CONTEXT_SCHEMA: &str = "inku.saved-work-context.v1";
pub(crate) const STORED_WORK_CONTEXT_SCHEMA: &str = "inku.saved-work-context.v2";
const AUTHORITY_PROTOCOL: &str = "inku.variation-authority.v1";
const MAXIMUM_INPUT_BYTES: usize = 256 * 1024 * 1024;

/// The core records a context may keep, each only when the work has it.
const RECORDS: [&str; 7] = [
    "placement_record",
    "completion_ranges",
    "laws_layers",
    "laws_basis",
    "description_ddl",
    "image_ddl",
    "catalog_reading",
];
/// The records a work pack carries (the Server's `RECORDS`, with the image records).
const PACK_RECORDS: [&str; 6] = [
    "placement_record",
    "completion_ranges",
    "laws_layers",
    "laws_basis",
    "description_ddl",
    "image_ddl",
];
const DROPPABLE: [&str; 9] = [
    "placement_record",
    "completion_ranges",
    "laws_layers",
    "laws_basis",
    "description_ddl",
    "image_ddl",
    "catalog_reading",
    "image_provenance",
    "diagnostics",
];
const CONTEXT_KEYS: [&str; 18] = [
    "schema",
    "variation_id",
    "revision",
    "ddl_digest",
    "authority",
    "document",
    "config",
    "render",
    "placement_record",
    "completion_ranges",
    "laws_layers",
    "laws_basis",
    "description_ddl",
    "image_ddl",
    "catalog_reading",
    "image_provenance",
    "diagnostics",
    "host",
];
const DIAGNOSTIC_KEYS: [&str; 6] = [
    "upstream_diagnostics",
    "downstream_diagnostics",
    "resource_omissions",
    "relation_omissions",
    "render_diagnostics",
    "resource_execution",
];
const DIAGNOSTIC_LISTS: [&str; 4] = [
    "upstream_diagnostics",
    "downstream_diagnostics",
    "resource_omissions",
    "relation_omissions",
];
const OPTIONAL_DIAGNOSTIC_LISTS: [&str; 2] = ["plugin_diagnostics", "render_warnings"];
const LEGACY_SCHEMAS: [(&str, &str); 4] = [
    ("inku.pipeline-history-fork-context.v1", "server_v1"),
    (
        "inku.pipeline-history-fork-context.v2",
        "server_v2_or_android_v2",
    ),
    ("inku.pipeline-history-fork-context.v3", "server_v3"),
    ("inku.swift-saved-performance.v1", "swift_performance_v1"),
];

#[derive(Debug)]
struct Refusal {
    code: &'static str,
    reason: String,
    need_bodies: Option<Vec<String>>,
}

type Check<T> = Result<T, Refusal>;

fn refuse(code: &'static str, reason: impl Into<String>) -> Refusal {
    Refusal {
        code,
        reason: reason.into(),
        need_bodies: None,
    }
}

fn invalid(reason: impl Into<String>) -> Refusal {
    refuse("invalid", reason)
}

/// The host entry: one JSON request in, one JSON answer out.
pub fn saved_work(input_bytes: Vec<u8>) -> Vec<u8> {
    saved_work_bytes(&input_bytes)
}

pub fn saved_work_bytes(input_bytes: &[u8]) -> Vec<u8> {
    let answer = catch_unwind(AssertUnwindSafe(|| dispatch(input_bytes)))
        .unwrap_or_else(|_| Err(refuse("internal_invariant", "panic")));
    let value = answer.unwrap_or_else(|failure| {
        let mut result = json!({"outcome":"refused","code":failure.code,"reason":failure.reason});
        if let Some(needed) = failure.need_bodies {
            result["need_bodies"] = json!(needed);
        }
        result
    });
    serde_json::to_vec(&value).expect("saved work answers serialize")
}

fn dispatch(input: &[u8]) -> Check<Value> {
    if input.len() > MAXIMUM_INPUT_BYTES {
        return Err(refuse("too_large", "input"));
    }
    let request: Map<String, Value> =
        serde_json::from_slice(input).map_err(|_| invalid("request JSON object"))?;
    let action = request
        .get("action")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("action"))?;
    match action {
        "build" => build(&request),
        "derive" => derive(&request),
        "compact" => compact(&request),
        "read" => read(&request),
        "upgrade" => upgrade(&request),
        "render_request" => render_request(&request),
        "export_refinement" => export_refinement(&request),
        "import_work" => import_work(&request),
        "history_id_search" => history_id_search(&request),
        "library_search_plan" => library_search_plan(&request),
        "library_search_text" => library_search_text(&request),
        "lineage_window" => crate::lineage_window::answer(&request).map_err(invalid),
        "step_svg_limited_v2" => {
            let bytes = |value: &Value| -> Check<Vec<u8>> {
                match value {
                    Value::Null => Ok(Vec::new()),
                    Value::String(text) => Ok(text.as_bytes().to_vec()),
                    Value::Object(_) => serde_json::to_vec(value).map_err(|_| invalid("JSON")),
                    _ => Err(invalid("JSON")),
                }
            };
            let snapshot = bytes(request.get("snapshot").unwrap_or(&Value::Null))?;
            let input = bytes(request.get("input").ok_or_else(|| invalid("input"))?)?;
            let limit = request
                .get("max_svg_bytes")
                .and_then(Value::as_u64)
                .ok_or_else(|| invalid("max_svg_bytes"))?;
            if limit == 0 || limit > inku_svg_raster::MAX_SVG_BYTES as u64 {
                return Err(invalid("max_svg_bytes"));
            }
            let (output, svg) = inku_pipeline::byte_envelope::step_owned_with_svg_limit_v2(
                &snapshot,
                &input,
                limit as usize,
            );
            let envelope: Value = serde_json::from_slice(&output).map_err(|_| invalid("output"))?;
            Ok(json!({"outcome":"ok","envelope":envelope,"svg":svg}))
        }
        "authority_commit_check" => crate::authority_commit::answer(&request).map_err(invalid),
        "usage_totals" => crate::provider_usage::totals_answer(&request).map_err(invalid),
        "usage_add" => crate::provider_usage::add_answer(&request).map_err(invalid),
        "system_prompt_record" => crate::provider_usage::prompt_answer(&request)
            .map_err(|(code, reason)| refuse(code, reason)),
        "colophon_fact_sheet"
        | "colophon_request"
        | "colophon_first_person"
        | "colophon_warnings" => crate::colophon::answer(action, &request)
            .unwrap_or_else(|| Err("action".into()))
            .map_err(invalid),
        "card_headnote_lines" => {
            let text = text(&request, "text").ok_or_else(|| invalid("text must be a string"))?;
            let max_em = request
                .get("max_em")
                .and_then(Value::as_f64)
                .filter(|value| value.is_finite() && *value > 0.0)
                .ok_or_else(|| invalid("max_em must be a positive number"))?;
            let max_lines = match request.get("max_lines") {
                None | Some(Value::Null) => 6,
                Some(value) => value
                    .as_u64()
                    .filter(|count| *count >= 1)
                    .ok_or_else(|| invalid("max_lines must be a positive integer"))?
                    as usize,
            };
            let (lines, truncated) =
                inku_pipeline::card_headnote::headnote_lines(text, max_em, max_lines);
            Ok(json!({"outcome":"ok","lines":lines,"truncated":truncated}))
        }
        "card_svg" => crate::share_card::answer(&request).map_err(invalid),
        "edit_decision" => crate::edit_decision::answer(&request).map_err(invalid),
        "png_stamp_capture_date" => crate::png_provenance::answer(&request).map_err(invalid),
        "watermark_defaults"
        | "watermark_svg"
        | "watermark_png"
        | "watermark_png_chunks"
        | "watermark_read" => crate::watermark::answer(action, &request).map_err(invalid),
        "image_exif_facts" => crate::image_provenance::facts_answer(&request).map_err(invalid),
        "image_provenance_lines" => {
            crate::image_provenance::lines_answer(&request).map_err(invalid)
        }
        "pipeline_view" => {
            let raw = request.get("snapshot").ok_or_else(|| invalid("snapshot"))?;
            let snapshot: inku_pipeline::machine::PipelineSnapshot = match raw {
                Value::String(text) => serde_json::from_str(text),
                value => serde_json::from_value(value.clone()),
            }
            .map_err(|_| invalid("snapshot"))?;
            snapshot.run_progress().map_err(|_| invalid("snapshot"))?;
            let facts: inku_pipeline::pipeline_view::HostFacts = serde_json::from_value(
                request
                    .get("host_facts")
                    .cloned()
                    .unwrap_or_else(|| json!({})),
            )
            .map_err(|_| invalid("host_facts"))?;
            if !facts.valid() {
                return Err(invalid("host_facts"));
            }
            let (view, next) = inku_pipeline::pipeline_view::project(&snapshot, &facts);
            Ok(json!({"outcome":"ok","view":view,"next":next}))
        }
        "work_plugin_context" | "ddl_export" | "ddl_import" | "migrate_ddl_v2_export" => {
            crate::plugin_work::answer(action, &request)
                .map_err(|refused| refuse(refused.code, refused.reason))
        }
        _ => match crate::shipping_defaults::answer(action, &request) {
            Some(answer) => answer.map_err(|refused| refuse(refused.code, refused.reason)),
            None => Err(invalid("action")),
        },
    }
}

// ---------------------------------------------------------------------------
// Small readers

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn object<'a>(value: &'a Value, name: &str) -> Check<&'a Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| invalid(format!("{name} must be an object")))
}

fn field<'a>(map: &'a Map<String, Value>, name: &str) -> Check<&'a Value> {
    map.get(name)
        .ok_or_else(|| invalid(format!("missing {name}")))
}

fn text<'a>(map: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    map.get(name).and_then(Value::as_str)
}

fn present<'a>(map: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    map.get(name).filter(|value| !value.is_null())
}

fn typed<T: DeserializeOwned>(value: &Value, name: &str) -> Check<T> {
    serde_json::from_value(value.clone())
        .map_err(|error| refuse("record_unreadable", format!("{name}: {error}")))
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_decimal(text: &str) -> bool {
    !text.is_empty()
        && text.bytes().all(|b| b.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'))
        && text.parse::<u64>().is_ok()
}

/// A JSON object stored as text (Server's `image_ddl`, Android's metadata) or as an object.
fn stored_object(value: Option<&Value>, name: &str) -> Check<Option<Value>> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => serde_json::from_str::<Value>(text)
            .ok()
            .filter(Value::is_object)
            .map(Some)
            .ok_or_else(|| invalid(format!("{name} must hold a JSON object"))),
        Some(value @ Value::Object(_)) => Ok(Some(value.clone())),
        Some(_) => Err(invalid(format!("{name} must be an object"))),
    }
}

fn encode(value: &Value) -> Check<(String, String)> {
    let text = serde_json::to_string(value).map_err(|_| invalid("context serializes"))?;
    let canonical = canonical_json(&text).map_err(|_| invalid("context canonical JSON"))?;
    let digest = sha256_hex(canonical.as_bytes());
    Ok((canonical, digest))
}

// ---------------------------------------------------------------------------
// The context

/// Check a context in the new form; return it with the link identity it holds.
fn check_context(value: &Value) -> Check<()> {
    let map = object(value, "context")?;
    if let Some(schema) = text(map, "protocol_version").or_else(|| text(map, "schema"))
        && let Some((_, from)) = LEGACY_SCHEMAS.iter().find(|(name, _)| *name == schema)
    {
        return Err(refuse("legacy_saved_context", *from));
    }
    if text(map, "schema") != Some(SAVED_WORK_CONTEXT_SCHEMA) {
        return Err(invalid("schema"));
    }
    if let Some(key) = map.keys().find(|key| !CONTEXT_KEYS.contains(&key.as_str())) {
        return Err(invalid(format!("unknown field {key}")));
    }
    if !text(map, "variation_id").is_some_and(|id| !id.is_empty()) {
        return Err(invalid("variation_id"));
    }
    let revision = text(map, "revision")
        .filter(|revision| is_decimal(revision))
        .ok_or_else(|| invalid("revision"))?;
    let ddl_digest = text(map, "ddl_digest")
        .filter(|digest| is_hex64(digest))
        .ok_or_else(|| invalid("ddl_digest"))?;
    let authority: VariationAuthorityState = typed(field(map, "authority")?, "authority")?;
    if authority.revision().to_string() != revision {
        return Err(invalid("authority revision"));
    }
    let document: VisibleDocument = typed(field(map, "document")?, "document")?;
    if sha256_hex(document.source.as_bytes()) != ddl_digest {
        return Err(refuse(
            "ddl_mismatch",
            "ddl_digest does not identify document.source",
        ));
    }
    typed::<PipelineConfig>(field(map, "config")?, "config")?;
    check_render(field(map, "render")?)?;
    for name in RECORDS {
        if let Some(record) = present(map, name) {
            check_record(name, record)?;
        } else if map.contains_key(name) {
            return Err(invalid(format!("{name} must be omitted when absent")));
        }
    }
    if map
        .get("image_provenance")
        .is_some_and(|value| !value.is_string())
    {
        return Err(invalid("image_provenance"));
    }
    if let Some(diagnostics) = map.get("diagnostics") {
        check_diagnostics(diagnostics)?;
    }
    object(field(map, "host")?, "host")?;
    Ok(())
}

fn check_render(value: &Value) -> Check<()> {
    let map = object(value, "render")?;
    if map.len() != 2 {
        return Err(invalid("render holds canvas and clip"));
    }
    let canvas: PipelineRenderCanvas = typed(field(map, "canvas")?, "render.canvas")?;
    if !(canvas.width.is_finite() && canvas.height.is_finite())
        || canvas.width <= 0.0
        || canvas.height <= 0.0
    {
        return Err(invalid("render.canvas"));
    }
    typed::<ClipPolicy>(field(map, "clip")?, "render.clip")?;
    Ok(())
}

fn check_record(name: &str, record: &Value) -> Check<()> {
    match name {
        "placement_record" => Ok(()),
        "completion_ranges" => typed::<CompletionRangeRecord>(record, name).map(drop),
        "laws_layers" => typed::<LawsLayerRecord>(record, name).map(drop),
        "laws_basis" => typed::<LawsBasis>(record, name).map(drop),
        "description_ddl" => typed::<DescriptionDdlRecord>(record, name).map(drop),
        "image_ddl" => typed::<ImageDdlRecord>(record, name).map(drop),
        "catalog_reading" => typed::<CatalogReadingRecord>(record, name).map(drop),
        _ => Err(invalid(name.to_owned())),
    }
}

/// The Server's `_validate_pipeline_diagnostics`.
fn check_diagnostics(value: &Value) -> Check<()> {
    let map = object(value, "diagnostics")?;
    let allowed =
        |key: &str| DIAGNOSTIC_KEYS.contains(&key) || OPTIONAL_DIAGNOSTIC_LISTS.contains(&key);
    if DIAGNOSTIC_KEYS.iter().any(|key| !map.contains_key(*key))
        || map.keys().any(|key| !allowed(key))
        || DIAGNOSTIC_LISTS
            .iter()
            .chain(["render_warnings"].iter())
            .any(|key| map.get(*key).is_some_and(|value| !value.is_array()))
        || map.get("plugin_diagnostics").is_some_and(|value| {
            !value.is_array()
                && !(value["schema"] == "inku.plugin-diagnostics.v1" && value["plugins"].is_array())
        })
        || ["render_diagnostics", "resource_execution"]
            .iter()
            .any(|key| !matches!(map.get(*key), Some(Value::Null | Value::Object(_))))
    {
        return Err(invalid("diagnostics"));
    }
    Ok(())
}

fn normalized_diagnostics(value: &Value) -> Check<Value> {
    check_diagnostics(value)?;
    let mut result = value.clone();
    if result["plugin_diagnostics"].is_object() {
        result["plugin_diagnostics"] = result["plugin_diagnostics"]["plugins"].clone();
    }
    Ok(result)
}

/// Encode a checked context and answer with the link identity a host stores.
fn answer_context(mut context: Value) -> Check<Value> {
    prefer_placements(&mut context);
    check_context(&context)?;
    let (bytes, digest) = encode(&context)?;
    Ok(json!({
        "outcome": "ok",
        "bytes": bytes,
        "digest": digest,
        "variation_id": context["variation_id"],
        "revision": context["revision"],
        "ddl_digest": context["ddl_digest"],
    }))
}

fn context_skeleton(
    variation_id: &str,
    authority: Value,
    document: Value,
    config: Value,
    render: Value,
    host: Value,
) -> Check<Map<String, Value>> {
    let revision = object(&authority, "authority")?
        .get("revision")
        .cloned()
        .ok_or_else(|| invalid("authority revision"))?;
    let source = document
        .get("source")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("document.source"))?;
    // One number form for every host: the canvas as the core's type writes it.
    let mut render = render;
    if let Some(canvas) = render.get("canvas") {
        let canvas: PipelineRenderCanvas = typed(canvas, "render.canvas")?;
        render["canvas"] = serde_json::to_value(canvas).expect("canvas serializes");
    }
    let mut map = Map::new();
    map.insert("schema".into(), json!(SAVED_WORK_CONTEXT_SCHEMA));
    map.insert("variation_id".into(), json!(variation_id));
    map.insert("revision".into(), revision);
    map.insert("ddl_digest".into(), json!(sha256_hex(source.as_bytes())));
    map.insert("authority".into(), authority);
    map.insert("document".into(), document);
    map.insert("config".into(), config);
    map.insert("render".into(), render);
    map.insert("host".into(), host);
    Ok(map)
}

// Preserve legacy-only input for old readers. Never emit both records.
fn prefer_placements(value: &mut Value) {
    if inku_ddl::placement_record::readable(&value["placement_record"]) {
        value.as_object_mut().unwrap().remove("completion_ranges");
    }
}

fn put_records(context: &mut Map<String, Value>, source: &Map<String, Value>) {
    for name in RECORDS {
        if let Some(record) = present(source, name) {
            context.insert(name.into(), record.clone());
        }
    }
}

// ---------------------------------------------------------------------------
// build, derive, read

fn build(request: &Map<String, Value>) -> Check<Value> {
    let snapshot = object(field(request, "snapshot")?, "snapshot")?;
    let document = present(snapshot, "document").ok_or_else(|| invalid("snapshot.document"))?;
    let delivery = object(
        present(snapshot, "delivery").ok_or_else(|| invalid("snapshot.delivery"))?,
        "snapshot.delivery",
    )?;
    let source = document
        .get("source")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("document.source"))?;
    if text(delivery, "source_digest") != Some(sha256_hex(source.as_bytes()).as_str()) {
        return Err(refuse(
            "ddl_mismatch",
            "delivery.source_digest does not identify document.source",
        ));
    }
    let variation_id = text(snapshot, "variation_id").ok_or_else(|| invalid("variation_id"))?;
    let mut context = context_skeleton(
        variation_id,
        field(snapshot, "authority")?.clone(),
        document.clone(),
        field(snapshot, "config")?.clone(),
        field(request, "render")?.clone(),
        request.get("host").cloned().unwrap_or_else(|| json!({})),
    )?;
    put_records(&mut context, snapshot);
    for name in ["image_provenance", "diagnostics"] {
        if let Some(value) = present(request, name) {
            context.insert(name.into(), value.clone());
        }
    }
    let mut answer = answer_context(Value::Object(context))?;
    if let Some(input) = request.get("row_input") {
        answer["row_facts"] =
            crate::saved_row::project(&Value::Object(snapshot.clone()), input).map_err(invalid)?;
    } else {
        answer["row_facts"] = Value::Null;
    }
    Ok(answer)
}

fn derive(request: &Map<String, Value>) -> Check<Value> {
    let parent = read_bytes(request, "parent")?;
    let mut context = parent.as_object().cloned().expect("checked context object");
    let changes = object(request.get("changes").unwrap_or(&Value::Null), "changes")
        .cloned()
        .unwrap_or_default();
    const CHANGES: [&str; 11] = [
        "variation_id",
        "config",
        "records",
        "authority",
        "source",
        "canvas_format_id",
        "canvas_fit",
        "render",
        "diagnostics",
        "host",
        "drop",
    ];
    if let Some(key) = changes.keys().find(|key| !CHANGES.contains(&key.as_str())) {
        return Err(invalid(format!("unknown change {key}")));
    }
    if let Some(dropped) = changes.get("drop") {
        let names: Vec<String> =
            serde_json::from_value(dropped.clone()).map_err(|_| invalid("drop must list names"))?;
        for name in names {
            if !DROPPABLE.contains(&name.as_str()) {
                return Err(invalid(format!("drop {name}")));
            }
            context.remove(&name);
        }
    }
    // `config` replaces the whole saved config (a redraw that changes the colour catalog,
    // the catalogs or the composition seed); the canvas changes below apply on top of it.
    for name in ["variation_id", "config", "render", "diagnostics", "host"] {
        if let Some(value) = changes.get(name) {
            context.insert(name.into(), value.clone());
        }
    }
    // `records` maps a record name to its new value, or to null to remove it.
    if let Some(records) = changes.get("records") {
        for (name, value) in object(records, "records")? {
            if !DROPPABLE.contains(&name.as_str()) || name == "diagnostics" {
                return Err(invalid(format!("record {name}")));
            }
            if value.is_null() {
                context.remove(name);
            } else {
                context.insert(name.clone(), value.clone());
            }
        }
    }
    if let Some(authority) = changes.get("authority") {
        let revision = authority
            .get("revision")
            .cloned()
            .ok_or_else(|| invalid("authority revision"))?;
        context.insert("authority".into(), authority.clone());
        context.insert("revision".into(), revision);
    }
    if let Some(source) = changes.get("source") {
        let source = source.as_str().ok_or_else(|| invalid("source"))?;
        context["document"]["source"] = json!(source);
        context.insert("ddl_digest".into(), json!(sha256_hex(source.as_bytes())));
    }
    for name in ["canvas_format_id", "canvas_fit"] {
        if let Some(value) = changes.get(name) {
            let host = context
                .get_mut("config")
                .and_then(|config| config.get_mut("compiler"))
                .and_then(|compiler| compiler.get_mut("host"))
                .and_then(Value::as_object_mut)
                .ok_or_else(|| invalid("config.compiler.host"))?;
            host.insert(name.into(), value.clone());
        }
    }
    answer_context(Value::Object(context))
}

fn definition_name_version(value: &Value) -> Check<(String, String)> {
    let definition: inku_ddl::MacroDefinition = typed(value, "definition")?;
    let name = definition
        .qualified_name()
        .ok_or_else(|| invalid("definition name"))?;
    Ok((name, definition.version))
}

fn compact(request: &Map<String, Value>) -> Check<Value> {
    let bytes = text(request, "bytes").ok_or_else(|| invalid("bytes must be the context text"))?;
    let mut context: Value =
        serde_json::from_str(bytes).map_err(|_| invalid("bytes is not JSON"))?;
    check_context(&context)?;
    let definitions = context["config"]["definitions"]
        .as_array()
        .ok_or_else(|| invalid("definitions"))?;
    let mut labels = Vec::with_capacity(definitions.len());
    let mut bodies = Vec::with_capacity(definitions.len());
    for definition in definitions {
        let (name, version) = definition_name_version(definition)?;
        let (body, digest) = encode(definition)?;
        labels.push(json!({"qualified_name":name, "version":version, "body":digest}));
        bodies.push(json!({"sha256":digest, "text":body}));
    }
    context["schema"] = json!(STORED_WORK_CONTEXT_SCHEMA);
    context["config"]["definitions"] = json!(labels);
    context["config"]["catalogs"] = json!([]);
    let (bytes, digest) = encode(&context)?;
    Ok(json!({"outcome":"ok", "bytes":bytes, "digest":digest, "bodies":bodies}))
}

fn expand_stored_context(mut context: Value, request: &Map<String, Value>) -> Check<Value> {
    let definitions = context["config"]["definitions"]
        .as_array()
        .ok_or_else(|| invalid("definitions"))?;
    if context["config"]["catalogs"] != json!([]) {
        return Err(invalid("stored catalogs"));
    }
    let mut bodies = BTreeMap::new();
    if let Some(input) = request.get("bodies") {
        for body in input.as_array().ok_or_else(|| invalid("bodies"))? {
            let item = object(body, "body")?;
            if item.len() != 2 {
                return Err(invalid("body fields"));
            }
            let digest = text(item, "sha256")
                .filter(|value| is_hex64(value))
                .ok_or_else(|| invalid("body sha256"))?;
            let content = text(item, "text").ok_or_else(|| invalid("body text"))?;
            if sha256_hex(content.as_bytes()) != digest {
                return Err(refuse("definition_mismatch", digest));
            }
            if let Some(previous) = bodies.insert(digest, content)
                && previous != content
            {
                return Err(refuse("definition_mismatch", digest));
            }
        }
    }
    let mut missing = Vec::new();
    let mut expanded = Vec::with_capacity(definitions.len());
    for label in definitions {
        let label = object(label, "definition label")?;
        if label.len() != 3 {
            return Err(invalid("definition label fields"));
        }
        let name = text(label, "qualified_name").ok_or_else(|| invalid("definition label name"))?;
        let version = text(label, "version").ok_or_else(|| invalid("definition label version"))?;
        let digest = text(label, "body")
            .filter(|value| is_hex64(value))
            .ok_or_else(|| invalid("definition label body"))?;
        let Some(content) = bodies.get(digest) else {
            if !missing.iter().any(|value| value == digest) {
                missing.push(digest.to_owned());
            }
            continue;
        };
        let value: Value =
            serde_json::from_str(content).map_err(|_| refuse("definition_mismatch", digest))?;
        let (actual_name, actual_version) =
            definition_name_version(&value).map_err(|_| refuse("definition_mismatch", digest))?;
        if actual_name != name || actual_version != version {
            return Err(refuse("definition_mismatch", digest));
        }
        expanded.push(value);
    }
    if !missing.is_empty() {
        let mut failure = refuse("definition_missing", "definition bodies missing");
        failure.need_bodies = Some(missing);
        return Err(failure);
    }
    context["schema"] = json!(SAVED_WORK_CONTEXT_SCHEMA);
    context["config"]["definitions"] = json!(expanded);
    Ok(context)
}

/// Read `bytes` (the stored context text) and check it against the host's expectations.
fn read_bytes(request: &Map<String, Value>, name: &str) -> Check<Value> {
    let bytes =
        text(request, name).ok_or_else(|| invalid(format!("{name} must be the context text")))?;
    let mut context: Value =
        serde_json::from_str(bytes).map_err(|_| invalid(format!("{name} is not JSON")))?;
    if context["schema"] == STORED_WORK_CONTEXT_SCHEMA {
        if let Some(expected) = request.get("expected").and_then(Value::as_object)
            && let Some(digest) = text(expected, "digest")
            && sha256_hex(bytes.as_bytes()) != digest
        {
            return Err(refuse("digest_mismatch", "digest"));
        }
        context = expand_stored_context(context, request)?;
    }
    check_context(&context)?;
    if let Some(expected) = request.get("expected") {
        let expected = object(expected, "expected")?;
        if let Some(digest) = text(expected, "digest")
            && sha256_hex(bytes.as_bytes()) != digest
        {
            return Err(refuse("digest_mismatch", "digest"));
        }
        for key in ["variation_id", "revision", "ddl_digest"] {
            if let Some(value) = text(expected, key)
                && context[key].as_str() != Some(value)
            {
                return Err(refuse("link_mismatch", key));
            }
        }
        if let Some(ddl) = expected.get("ddl")
            && sha256_hex(ddl.as_str().unwrap_or("").as_bytes()) != context["ddl_digest"]
        {
            return Err(refuse("ddl_mismatch", "ddl"));
        }
    }
    Ok(context)
}

fn read(request: &Map<String, Value>) -> Check<Value> {
    let context = read_bytes(request, "bytes")?;
    let mut answer = json!({"outcome":"ok","context":context});
    if text(request, "bytes")
        .and_then(|bytes| serde_json::from_str::<Value>(bytes).ok())
        .is_some_and(|stored| stored["schema"] == STORED_WORK_CONTEXT_SCHEMA)
    {
        answer["bytes"] = json!(encode(&context)?.0);
    }
    if let Some(diagnostics) = request
        .get("diagnostics")
        .or_else(|| context.get("diagnostics"))
    {
        answer["diagnostics"] = normalized_diagnostics(diagnostics)?;
    }
    if let Some(kind) = text(request, "derivation_kind") {
        let table: Value =
            serde_json::from_slice(&inku_pipeline::composition_rules::composition_rules_json(
                br#"{"action":"derivation_kinds"}"#,
            ))
            .expect("the composition table is JSON");
        let info = table["result"]["kinds"]
            .as_array()
            .and_then(|items| items.iter().find(|item| item["kind"] == kind))
            .ok_or_else(|| invalid("derivation_kind"))?;
        let history = request.get("history").and_then(Value::as_object);
        let mut inherited = Map::new();
        for key in [
            "completion_ranges",
            "laws_layers",
            "laws_basis",
            "config",
            "render",
        ] {
            inherited.insert(key.into(), context.get(key).cloned().unwrap_or(Value::Null));
        }
        if let Some(record) = context.get("placement_record") {
            inherited.insert("placement_record".into(), record.clone());
        }
        if info["copies_composition_record"] == true
            && let Some(d) = context.get("description_ddl")
            && d.get("composition").is_some()
        {
            inherited.insert("description_ddl".into(), d.clone());
        }
        let reads_description = info["reads_description"] == true;
        for key in ["image_ddl", "image_provenance"] {
            inherited.insert(
                key.into(),
                if reads_description {
                    Value::Null
                } else {
                    context
                        .get(key)
                        .cloned()
                        .or_else(|| history.and_then(|h| h.get(key).cloned()))
                        .unwrap_or(Value::Null)
                },
            );
        }
        for key in [
            "title",
            "render_seed",
            "render_wild",
            "composition_seed",
            "instruction_lang_requested",
            "instruction_lang_resolved",
            "ui_lang",
            "catalog_id",
            "render_color_catalog_id",
            "render_color_map",
            "render_canvas_aspect_id",
            "render_canvas_aspect",
            "catalog_mode",
            "interpretation_seed",
            "seed_text",
            "draw_route",
            "sketch_requested",
            "composition_requested",
            "kotei_requested",
            "render_limits",
            "render_limits_source",
        ] {
            inherited.insert(
                key.into(),
                history
                    .and_then(|h| h.get(key).cloned())
                    .unwrap_or(Value::Null),
            );
        }
        if let Some(history) = history {
            let mut draw_record = history.clone();
            if let Some(value) = history.get("render_wild") {
                let normalized = match value {
                    Value::Bool(value) => Some(if *value { "1" } else { "0" }),
                    Value::Number(value) if value.as_i64() == Some(1) => Some("1"),
                    Value::Number(value) if value.as_i64() == Some(0) => Some("0"),
                    _ => None,
                };
                if let Some(normalized) = normalized {
                    draw_record.insert("render_wild".into(), json!(normalized));
                }
            }
            inherited.insert(
                "draw_options".into(),
                inku_pipeline::draw_options::options_of_work(&Value::Object(draw_record)),
            );
            inherited.insert(
                "render_options".into(),
                render_options(&context, history, &Map::new()).map_or(Value::Null, Value::Object),
            );
        } else {
            inherited.insert("draw_options".into(), Value::Null);
            inherited.insert("render_options".into(), Value::Null);
        }
        answer["inherit"] = Value::Object(inherited);
    } else {
        answer["inherit"] = Value::Null;
    }
    Ok(answer)
}

// ---------------------------------------------------------------------------
// The document, locks and canvas of a saved work

/// The locks the core gives a document made from `definitions` (`new_document`).
fn locks_of(config: &PipelineConfig) -> Check<Vec<LockedDefinition>> {
    config
        .definitions
        .iter()
        .map(|definition| {
            let identity = definition
                .identity()
                .map_err(|_| refuse("record_unreadable", "config.definitions"))?;
            Ok(LockedDefinition {
                qualified_name: identity.qualified_name().to_owned(),
                version: identity.version().to_owned(),
                digest: format!("sha256:{}", identity.full_digest_hex()),
                aliases: definition.alias_qualified_names(),
            })
        })
        .collect()
}

/// Locks compared by name, version and digest; `sha256:` and aliases do not count.
fn lock_set(locks: &Value) -> Check<BTreeSet<(String, String, String)>> {
    let locks = locks
        .as_array()
        .ok_or_else(|| invalid("definition_locks"))?;
    locks
        .iter()
        .map(|lock| {
            let get = |key| lock.get(key).and_then(Value::as_str);
            match (get("qualified_name"), get("version"), get("digest")) {
                (Some(name), Some(version), Some(digest)) => Ok((
                    name.to_owned(),
                    version.to_owned(),
                    digest.strip_prefix("sha256:").unwrap_or(digest).to_owned(),
                )),
                _ => Err(invalid("definition_locks")),
            }
        })
        .collect()
}

fn document_value(source: &str, language: &Value, locks: Value, edition: &str) -> Value {
    let mut document = json!({"source": source, "language": language, "macro_locks": locks});
    if edition != SAIJIKI_V1_ASSET_ID {
        document["saijiki"] = json!(edition);
    }
    document
}

/// The edition a stored document was written with: its field, or v1 without one.
fn edition_of(document: Option<&Value>) -> String {
    document
        .and_then(|document| document.get("saijiki"))
        .and_then(Value::as_str)
        .unwrap_or(SAIJIKI_V1_ASSET_ID)
        .to_owned()
}

fn canvas_ratio(history: &Map<String, Value>) -> Option<f64> {
    if let Some(ratio) = history
        .get("render_canvas_aspect_ratio")
        .and_then(Value::as_f64)
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
    {
        return Some(ratio);
    }
    let id = text(history, "render_canvas_aspect_id")
        .or_else(|| text(history, "render_canvas_aspect"))?;
    inku_score::CANVAS_FORMAT_REGISTRY
        .iter()
        .find(|format| format.id == id)
        .map(|format| f64::from(format.width_units) / f64::from(format.height_units))
}

/// The host's canvas height and the work's ratio, the width rounded half to even.
fn render_from_defaults(defaults: &Value, history: &Map<String, Value>) -> Check<Value> {
    let defaults = object(defaults, "render_defaults")?;
    let height = defaults
        .get("canvas_height")
        .and_then(Value::as_f64)
        .filter(|height| height.is_finite() && *height > 0.0)
        .ok_or_else(|| invalid("render_defaults.canvas_height"))?;
    let ratio = canvas_ratio(history).ok_or_else(|| refuse("canvas_unknown", "canvas ratio"))?;
    let width = (height * ratio).round_ties_even();
    if !(1.0..=f64::from(u32::MAX)).contains(&width) {
        return Err(refuse("canvas_unknown", "canvas width"));
    }
    Ok(json!({"canvas":{"width":width,"height":height},"clip":field(defaults, "clip")?}))
}

// ---------------------------------------------------------------------------
// Draw facts (contract optional_common history fields)

fn toggle(value: bool) -> Value {
    json!(if value { "1" } else { "0" })
}

/// §4-3 of the plan: what a refinement and the work's records say about the drawing,
/// used only when the history field is absent.
fn derived_draw_facts(
    history: &Map<String, Value>,
    route: Option<&str>,
    catalog_mode: Option<&str>,
    description_ddl: Option<&Value>,
    config: Option<&Value>,
    image_ddl: bool,
) -> Map<String, Value> {
    let mut facts = Map::new();
    // A work with no recorded route but a description record, or the `read_and_draw` flag
    // `config.description_ddl` (an object, written only for that route), was read and drawn.
    let route = route
        .filter(|route| ["stages", "read_and_draw"].contains(route))
        .or_else(|| {
            let record = description_ddl.is_some_and(|record| !record.is_null());
            let flag = config
                .and_then(|config| config.get("description_ddl"))
                .is_some_and(Value::is_object);
            (record || flag).then_some("read_and_draw")
        });
    facts.insert("draw_route".into(), route.map_or(Value::Null, |r| json!(r)));
    facts.insert(
        "catalog_mode".into(),
        catalog_mode
            .filter(|mode| ["fixed", "auto", "random"].contains(mode))
            .map_or(Value::Null, |m| json!(m)),
    );
    let sketch = match (route, text(history, "sketch_state")) {
        (Some(_), Some("off")) => toggle(false),
        (Some(_), Some(_)) => toggle(true),
        _ => Value::Null,
    };
    facts.insert("sketch_requested".into(), sketch);
    let composition = match route {
        _ if image_ddl => Value::Null,
        Some("stages") => toggle(true),
        Some(_) => toggle(
            description_ddl
                .and_then(|record| record.get("composition"))
                .is_some_and(Value::is_object),
        ),
        None => Value::Null,
    };
    facts.insert("composition_requested".into(), composition);
    facts
}

const DRAW_FACTS: [&str; 4] = [
    "draw_route",
    "sketch_requested",
    "composition_requested",
    "catalog_mode",
];

/// A recorded history value wins; a derived value fills only an absent or null one.
fn merge_draw_facts(
    history: &Map<String, Value>,
    derived: &Map<String, Value>,
) -> Map<String, Value> {
    DRAW_FACTS
        .iter()
        .map(|name| {
            let recorded = present(history, name).map(|value| match value {
                Value::Number(n) if *name != "draw_route" && *name != "catalog_mode" => {
                    toggle(n.as_i64() == Some(1))
                }
                other => other.clone(),
            });
            (
                (*name).to_owned(),
                recorded.unwrap_or_else(|| derived[*name].clone()),
            )
        })
        .collect()
}

// ---------------------------------------------------------------------------
// upgrade

fn upgrade(request: &Map<String, Value>) -> Check<Value> {
    let from = text(request, "from").ok_or_else(|| invalid("from"))?;
    let old = object(field(request, "context")?, "context")?;
    let facts = object(field(request, "facts")?, "facts")?;
    let history = object(field(facts, "history")?, "facts.history")?;
    let (context, fill_source) = match from {
        "server_v1" | "server_v2" | "server_v3" => upgrade_server(from, old, facts, history)?,
        "android_v2" => upgrade_android(old, facts, history)?,
        "swift_performance_v1" => upgrade_swift(old, facts, history)?,
        _ => return Err(invalid("from")),
    };
    let mut answer = answer_context(Value::Object(context.clone()))?;
    if facts.get("fill").and_then(Value::as_bool) == Some(true) {
        let FillSource {
            route,
            catalog_mode,
        } = fill_source;
        let derived = derived_draw_facts(
            history,
            route.as_deref(),
            catalog_mode.as_deref(),
            context.get("description_ddl"),
            context.get("config"),
            context.contains_key("image_ddl"),
        );
        let fill: Map<String, Value> = DRAW_FACTS
            .iter()
            .filter(|name| present(history, name).is_none())
            .filter(|name| !derived[**name].is_null())
            .map(|name| ((*name).to_owned(), derived[*name].clone()))
            .collect();
        answer["history_fill"] = Value::Object(fill);
    }
    Ok(answer)
}

#[derive(Default)]
struct FillSource {
    route: Option<String>,
    catalog_mode: Option<String>,
}

fn link_of(facts: &Map<String, Value>) -> Check<(String, String, String)> {
    let link = object(field(facts, "link")?, "facts.link")?;
    let get = |key| {
        text(link, key)
            .map(str::to_owned)
            .ok_or_else(|| invalid(format!("facts.link.{key}")))
    };
    Ok((get("variation_id")?, get("revision")?, get("ddl_digest")?))
}

/// The document of a Server or Android work, which the old context did not keep:
/// rebuilt from the work's DDL and the saved definitions, and checked against the
/// variation's document when the variation is still at the work's revision.
fn rebuilt_document(
    config_value: &Value,
    ddl: &str,
    variation: &Map<String, Value>,
    revision: &str,
    catalog_locks: Option<&Value>,
) -> Check<Value> {
    let config: PipelineConfig = typed(config_value, "config")?;
    let locks = locks_of(&config)?;
    let stored = stored_object(variation.get("document_json"), "variation.document_json")?;
    let locks_value = serde_json::to_value(&locks).expect("locks serialize");
    if let Some(catalog) = catalog_locks
        && lock_set(catalog)? != lock_set(&locks_value)?
    {
        return Err(refuse(
            "definition_locks_mismatch",
            "macro_catalog.definition_locks and config.definitions differ",
        ));
    }
    let language = config_value
        .get("language")
        .cloned()
        .ok_or_else(|| invalid("config.language"))?;
    let document = document_value(ddl, &language, locks_value, &edition_of(stored.as_ref()));
    if text(variation, "revision") == Some(revision)
        && let Some(stored) = stored
    {
        // The saved document is the one the variation committed. It may list its locks in
        // another order, or without aliases, than the core makes them from the definitions;
        // those are the same locks, and the saved document is kept as it is.
        let rebuilt: VisibleDocument = typed(&document, "document")?;
        let saved: VisibleDocument = typed(&stored, "variation.document_json")?;
        if rebuilt.source != saved.source
            || rebuilt.language != saved.language
            || rebuilt.saijiki != saved.saijiki
            || lock_set(&document["macro_locks"])? != lock_set(&stored["macro_locks"])?
        {
            return Err(refuse(
                "document_mismatch",
                "the variation's document differs from the rebuilt one",
            ));
        }
        return Ok(stored);
    }
    Ok(document)
}

fn upgrade_server(
    from: &str,
    old: &Map<String, Value>,
    facts: &Map<String, Value>,
    history: &Map<String, Value>,
) -> Check<(Map<String, Value>, FillSource)> {
    let protocol = match from {
        "server_v1" => "inku.pipeline-history-fork-context.v1",
        "server_v2" => "inku.pipeline-history-fork-context.v2",
        _ => "inku.pipeline-history-fork-context.v3",
    };
    if text(old, "protocol_version") != Some(protocol) {
        return Err(invalid("protocol_version"));
    }
    let (variation_id, revision, ddl_digest) = link_of(facts)?;
    for (key, expected) in [
        ("variation_id", &variation_id),
        ("revision", &revision),
        ("ddl_digest", &ddl_digest),
    ] {
        if text(old, key) != Some(expected.as_str()) {
            return Err(refuse("link_mismatch", key));
        }
    }
    let ddl = text(history, "ddl").unwrap_or("");
    if sha256_hex(ddl.as_bytes()) != ddl_digest {
        return Err(refuse("ddl_mismatch", "history.ddl"));
    }
    let variation = object(field(facts, "variation")?, "facts.variation")?;
    let authority = json!({
        "protocol_version": AUTHORITY_PROTOCOL,
        "revision": revision,
        "origin": field(variation, "origin")?,
        "authority": field(variation, "authority")?,
    });
    let config = field(old, "config")?.clone();
    let macro_catalog = object(field(old, "macro_catalog")?, "macro_catalog")?;
    let document = rebuilt_document(
        &config,
        ddl,
        variation,
        &revision,
        macro_catalog.get("definition_locks"),
    )?;
    let mut host = Map::new();
    host.insert("host_options".into(), field(old, "host_options")?.clone());
    let mut kept_catalog = macro_catalog.clone();
    kept_catalog.remove("definition_locks");
    host.insert("macro_catalog".into(), Value::Object(kept_catalog));
    for name in ["provider_usage", "chunk_plugin_offers"] {
        if let Some(value) = present(old, name) {
            host.insert(name.into(), value.clone());
        }
    }
    let render = render_from_defaults(field(facts, "render_defaults")?, history)?;
    let mut context = context_skeleton(
        &variation_id,
        authority,
        document,
        config,
        render,
        Value::Object(host),
    )?;
    put_records(&mut context, old);
    context.remove("image_ddl");
    if let Some(image) = stored_object(history.get("image_ddl"), "history.image_ddl")? {
        context.insert("image_ddl".into(), image);
    }
    if let Some(provenance) = present(history, "image_provenance") {
        context.insert("image_provenance".into(), provenance.clone());
    }
    if let Some(diagnostics) = present(old, "pipeline_diagnostics") {
        context.insert("diagnostics".into(), diagnostics.clone());
    }
    let fill = FillSource {
        route: text(history, "draw_route")
            .or_else(|| old["host_options"].get("route").and_then(Value::as_str))
            .map(str::to_owned),
        catalog_mode: text(history, "catalog_mode")
            .or_else(|| {
                old["host_options"]
                    .get("catalog_mode")
                    .and_then(Value::as_str)
            })
            .map(str::to_owned),
    };
    Ok((context, fill))
}

fn upgrade_android(
    old: &Map<String, Value>,
    facts: &Map<String, Value>,
    history: &Map<String, Value>,
) -> Check<(Map<String, Value>, FillSource)> {
    if text(old, "protocol_version") != Some("inku.pipeline-history-fork-context.v2")
        || !old.contains_key("authority")
        || !old.contains_key("color_maps")
    {
        return Err(invalid("protocol_version"));
    }
    let (variation_id, revision, ddl_digest) = link_of(facts)?;
    for (key, expected) in [
        ("variation_id", &variation_id),
        ("revision", &revision),
        ("ddl_digest", &ddl_digest),
    ] {
        if text(old, key) != Some(expected.as_str()) {
            return Err(refuse("link_mismatch", key));
        }
    }
    let ddl = text(history, "ddl").unwrap_or("");
    if sha256_hex(ddl.as_bytes()) != ddl_digest {
        return Err(refuse("ddl_mismatch", "history.ddl"));
    }
    let metadata = stored_object(history.get("render_metadata"), "history.render_metadata")?
        .unwrap_or_else(|| json!({}));
    let metadata = object(&metadata, "history.render_metadata")?.clone();
    let variation = object(field(facts, "variation")?, "facts.variation")?;
    let config = field(old, "config")?.clone();
    let macro_catalog = object(field(old, "macro_catalog")?, "macro_catalog")?;
    let document = rebuilt_document(
        &config,
        ddl,
        variation,
        &revision,
        macro_catalog.get("definition_locks"),
    )?;
    let mut kept_catalog = macro_catalog.clone();
    kept_catalog.remove("definition_locks");
    let host = json!({
        "host_options": field(old, "host_options")?,
        "color_maps": field(old, "color_maps")?,
        "macro_catalog": kept_catalog,
    });
    let mut ratio_source = history.clone();
    for key in ["render_canvas_aspect_ratio", "render_canvas_aspect_id"] {
        if let Some(value) = present(&metadata, key) {
            ratio_source.entry(key).or_insert_with(|| value.clone());
        }
    }
    let render = render_from_defaults(field(facts, "render_defaults")?, &ratio_source)?;
    let mut context = context_skeleton(
        &variation_id,
        field(old, "authority")?.clone(),
        document,
        config,
        render,
        host,
    )?;
    put_records(&mut context, &metadata);
    if let Some(diagnostics) = present(old, "pipeline_diagnostics") {
        context.insert("diagnostics".into(), diagnostics.clone());
    }
    let fill = FillSource {
        route: text(&metadata, "route").map(str::to_owned),
        catalog_mode: text(history, "catalog_mode")
            .or_else(|| {
                old["host_options"]
                    .get("catalog_mode")
                    .and_then(Value::as_str)
            })
            .map(str::to_owned),
    };
    Ok((context, fill))
}

fn upgrade_swift(
    old: &Map<String, Value>,
    facts: &Map<String, Value>,
    history: &Map<String, Value>,
) -> Check<(Map<String, Value>, FillSource)> {
    if text(old, "schema") != Some("inku.swift-saved-performance.v1") {
        return Err(invalid("schema"));
    }
    let variation_id = text(facts, "variation_id")
        .filter(|id| !id.is_empty())
        .ok_or_else(|| invalid("facts.variation_id"))?;
    let document = present(old, "document")
        .cloned()
        .ok_or_else(|| refuse("document_missing", "document"))?;
    let ddl = text(history, "ddl").unwrap_or("");
    if document.get("source").and_then(Value::as_str) != Some(ddl) {
        return Err(refuse("ddl_mismatch", "history.ddl"));
    }
    let mut authority = object(field(old, "authority")?, "authority")?.clone();
    authority
        .entry("protocol_version")
        .or_insert_with(|| json!(AUTHORITY_PROTOCOL));
    authority.entry("revision").or_insert_with(|| json!("1"));
    let options = object(field(old, "options")?, "options")?;
    let render = json!({"canvas": field(options, "canvas")?, "clip": field(old, "clip")?});
    let mut host = Map::new();
    for name in [
        "presentation",
        "provider_metrics",
        "provider_observation_execution_id",
        "personal_provider_context",
        "elapsed_read_and_draw_ms",
    ] {
        if let Some(value) = present(old, name) {
            host.insert(name.into(), value.clone());
        }
    }
    let mut context = context_skeleton(
        variation_id,
        Value::Object(authority),
        document,
        field(old, "configuration")?.clone(),
        render,
        Value::Object(host),
    )?;
    put_records(&mut context, old);
    if let Some(provenance) = present(old, "image_provenance") {
        context.insert("image_provenance".into(), provenance.clone());
    }
    // The redraw made from the new context must be the one the old context made.
    check_context(&Value::Object(context.clone()))?;
    let rebuilt = render_options(&Value::Object(context.clone()), history, &Map::new())?;
    let mismatched: Vec<&str> = [
        "catalog_id",
        "canvas_aspect_id",
        "canvas",
        "render_seed",
        "composition_seed",
        "wild",
        "error_policy",
        "resolved_color_map",
    ]
    .into_iter()
    .filter(|key| !same_option(options.get(*key), rebuilt.get(*key)))
    .collect();
    if !mismatched.is_empty() {
        return Err(refuse("render_options_mismatch", mismatched.join(",")));
    }
    let fill = FillSource {
        route: text(history, "draw_route")
            .or_else(|| text(old, "route"))
            .map(str::to_owned),
        catalog_mode: text(history, "catalog_mode").map(str::to_owned),
    };
    Ok((context, fill))
}

/// Seeds are compared as decimal text, numbers by value.
fn same_option(stored: Option<&Value>, rebuilt: Option<&Value>) -> bool {
    let normal = |value: Option<&Value>| match value {
        None | Some(Value::Null) => Value::Null,
        // 1000 and 1000.0 are one canvas size; seeds stay exact as decimal text.
        Some(Value::Number(n)) => match (n.as_u64(), n.as_f64()) {
            (Some(integer), _) => json!(integer.to_string()),
            (None, Some(float)) if float.fract() == 0.0 && (0.0..9.0e15).contains(&float) => {
                json!((float as u64).to_string())
            }
            _ => json!(n.as_f64()),
        },
        Some(other) => other.clone(),
    };
    let (stored, rebuilt) = (normal(stored), normal(rebuilt));
    match (&stored, &rebuilt) {
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, value)| same_option(Some(value), b.get(key)))
        }
        _ => stored == rebuilt,
    }
}

// ---------------------------------------------------------------------------
// render_request

fn seed(value: Option<&Value>, name: &str) -> Check<Value> {
    match value {
        None | Some(Value::Null) => Ok(Value::Null),
        Some(Value::String(text)) if is_decimal(text) => Ok(json!(text)),
        Some(Value::Number(n)) if n.as_u64().is_some() => Ok(json!(n.to_string())),
        _ => Err(invalid(name.to_owned())),
    }
}

/// The `PipelineRenderOptions` of a saved work, seeds as decimal text.
fn render_options(
    context: &Value,
    history: &Map<String, Value>,
    overrides: &Map<String, Value>,
) -> Check<Map<String, Value>> {
    let pick = |name: &str| overrides.get(name).or_else(|| history.get(name));
    let catalog = overrides
        .get("catalog_id")
        .and_then(Value::as_str)
        .or_else(|| text(history, "render_color_catalog_id"))
        .or_else(|| text(history, "catalog_id"))
        .or_else(|| context["config"]["compiler"]["host"]["resolved_catalog_id"].as_str())
        .ok_or_else(|| invalid("catalog_id"))?;
    let canvas_id = overrides
        .get("canvas_aspect_id")
        .and_then(Value::as_str)
        .or_else(|| text(history, "render_canvas_aspect_id"))
        .or_else(|| text(history, "render_canvas_aspect"))
        .or_else(|| context["config"]["compiler"]["host"]["canvas_format_id"].as_str())
        .ok_or_else(|| invalid("canvas_aspect_id"))?;
    let color_map = match overrides.get("color_map") {
        Some(map) => Some(map.clone()),
        None => stored_object(history.get("render_color_map"), "render_color_map")?,
    }
    .ok_or_else(|| invalid("render_color_map"))?;
    let canvas = match overrides.get("canvas_height") {
        Some(height) => {
            let height = height
                .as_f64()
                .filter(|height| height.is_finite() && *height > 0.0)
                .ok_or_else(|| invalid("canvas_height"))?;
            let format = inku_score::CANVAS_FORMAT_REGISTRY
                .iter()
                .find(|format| format.id == canvas_id)
                .ok_or_else(|| refuse("canvas_unknown", canvas_id.to_owned()))?;
            let width = (height * f64::from(format.width_units) / f64::from(format.height_units))
                .round_ties_even();
            json!({"width":width,"height":height})
        }
        None => context["render"]["canvas"].clone(),
    };
    // History stores the switch as 0/1 (text on Server, integer in a pack, boolean on Swift).
    let wild = match overrides.get("wild").or_else(|| history.get("render_wild")) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64() == Some(1),
        Some(Value::String(s)) => s == "1",
        _ => false,
    };
    let mut options = Map::new();
    options.insert("resolved_color_map".into(), color_map);
    options.insert("catalog_id".into(), json!(catalog));
    options.insert("canvas".into(), canvas);
    options.insert("canvas_aspect_id".into(), json!(canvas_id));
    options.insert(
        "svg_profile".into(),
        overrides
            .get("svg_profile")
            .cloned()
            .unwrap_or_else(|| json!("display")),
    );
    options.insert(
        "render_seed".into(),
        seed(pick("render_seed"), "render_seed")?,
    );
    options.insert(
        "composition_seed".into(),
        seed(pick("composition_seed"), "composition_seed")?,
    );
    options.insert("wild".into(), json!(wild));
    options.insert(
        "error_policy".into(),
        context["config"]["compiler"]
            .get("error_policy")
            .cloned()
            .unwrap_or_else(|| json!("omit_and_continue")),
    );
    Ok(options)
}

fn render_request(request: &Map<String, Value>) -> Check<Value> {
    let context = read_bytes(request, "bytes")?;
    let history = object(field(request, "history")?, "history")?;
    let overrides = request
        .get("overrides")
        .map(|value| object(value, "overrides").cloned())
        .transpose()?
        .unwrap_or_default();
    const OVERRIDES: [&str; 8] = [
        "render_seed",
        "composition_seed",
        "wild",
        "catalog_id",
        "color_map",
        "canvas_aspect_id",
        "canvas_height",
        "svg_profile",
    ];
    if let Some(key) = overrides
        .keys()
        .find(|key| !OVERRIDES.contains(&key.as_str()))
    {
        return Err(invalid(format!("unknown override {key}")));
    }
    if overrides.contains_key("catalog_id") != overrides.contains_key("color_map")
        || overrides.contains_key("canvas_aspect_id") != overrides.contains_key("canvas_height")
    {
        return Err(invalid("catalog and canvas overrides come in pairs"));
    }
    let mut options = render_options(&context, history, &overrides)?;
    // render_saved reads seeds as numbers on its older wire.
    for key in ["render_seed", "composition_seed"] {
        if let Some(Value::String(text)) = options.get(key) {
            let number: u64 = text.parse().map_err(|_| invalid(key))?;
            options.insert(key.into(), json!(number));
        }
    }
    let score = stored_object(history.get("score"), "history.score")?
        .ok_or_else(|| invalid("history.score"))?;
    let compiler = &context["config"]["compiler"];
    Ok(json!({
        "outcome": "ok",
        "request": {"request": {"score": score, "options": options},
            "hard_policy": compiler["hard_resource_policy"],
            "operational_budget": compiler["operational_resource_budget"],
            "clip": context["render"]["clip"]},
    }))
}

// ---------------------------------------------------------------------------
// Work packs

/// Apps older than `held` (2026-12-26) refuse a record with a state they do not
/// know: in a pack, a thing the fit left where it stood is `off`, with `held`
/// as its detail.
fn held_as_off(record: &mut Value) {
    let measures = record.pointer_mut("/composition/measures");
    for measured in measures.and_then(Value::as_array_mut).into_iter().flatten() {
        let fit = measured.get_mut("fit").and_then(Value::as_array_mut);
        for measure in fit.into_iter().flatten() {
            if measure["state"] == "held" {
                measure["state"] = json!("off");
                measure["detail"] = json!("held");
            }
        }
    }
}

fn export_refinement(request: &Map<String, Value>) -> Check<Value> {
    let context = match read_bytes(request, "bytes") {
        Ok(context) => context,
        Err(failure) => {
            if matches!(failure.code, "definition_missing" | "definition_mismatch") {
                return Err(failure);
            }
            return Ok(json!({"outcome":"omit","code":failure.code,"reason":failure.reason}));
        }
    };
    let history = object(field(request, "history")?, "history")?;
    let history_id = text(history, "id")
        .filter(|id| !id.is_empty())
        .ok_or_else(|| invalid("history.id"))?;
    let document = &context["document"];
    let mut options = Map::new();
    if let Some(mode) = text(history, "catalog_mode") {
        options.insert("catalog_mode".into(), json!(mode));
    }
    if let Some(route) = text(history, "draw_route") {
        options.insert("route".into(), json!(route));
    }
    if let Some(lang) = text(history, "ui_lang").filter(|lang| ["ja", "en"].contains(lang)) {
        options.insert("ui_lang".into(), json!(lang));
    }
    let mut record = json!({
        "history_id": history_id,
        "config": context["config"],
        "saijiki": edition_of(Some(document)),
        "options": options,
        "authority": {"authority": context["authority"]["authority"],
            "origin": context["authority"]["origin"]},
    });
    if document["macro_locks"]
        .as_array()
        .is_some_and(|locks| !locks.is_empty())
    {
        record["definition_locks"] = document["macro_locks"].clone();
    }
    for name in PACK_RECORDS {
        if let Some(value) = context.get(name) {
            record[name] = value.clone();
            // Apps older than `stops` (I-797) refuse a record that has it, and
            // the work would lose all of its refinement context.
            if ["description_ddl", "image_ddl"].contains(&name)
                && let Some(fields) = record[name].as_object_mut()
            {
                fields.remove("stops");
            }
            if name == "description_ddl" {
                held_as_off(&mut record[name]);
            }
        }
    }
    if let Some(provenance) = context.get("image_provenance") {
        record["image_provenance"] = provenance.clone();
    }
    prefer_placements(&mut record);
    Ok(json!({"outcome":"ok","record":record}))
}

/// Migrate a retired-edition document and its definitions to the current edition with
/// the core's Saijiki migrations, checked as the Swift host checked them.
fn migrate_edition(
    document: &Value,
    definitions: &Value,
    edition: &str,
    history: &Map<String, Value>,
) -> Check<(Value, Value, Value)> {
    let Some(migrate) = crate::saijiki_migration::migrator_for_edition(edition) else {
        return Err(refuse("edition_unknown", edition.to_owned()));
    };
    // The migration reads the whole DDL twice and more, about 5 s for 4 MiB; no work is
    // drawn from more than the input limit, so a longer one (only a work pack made by
    // hand has one) is not migrated. Characters are code points, as the input limit
    // counts them.
    let characters = document["source"]
        .as_str()
        .map_or(0, |ddl| ddl.chars().count());
    if !i64::try_from(characters).is_ok_and(|count| count <= INPUT_MAX_CHARACTERS) {
        return Err(refuse(
            "ddl_too_long",
            format!("ddl: {characters} characters, at most {INPUT_MAX_CHARACTERS}"),
        ));
    }
    let seed = history
        .get("composition_seed")
        .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()));
    let input = json!({"document": document, "definitions": definitions,"composition_seed":seed,"canvas_aspect_id":text(history,"render_canvas_aspect_id")});
    let output: Value = serde_json::from_slice(&migrate(
        serde_json::to_vec(&input).expect("migration input serializes"),
    ))
    .map_err(|_| refuse("edition_not_migrated", "migration output"))?;
    let refused = || refuse("edition_not_migrated", edition.to_owned());
    if output.get("error").is_some() || output["document"].get("error").is_some() {
        return Err(refused());
    }
    let migrated = output["document"]["document"].clone();
    let entries = output["definitions"].as_array().ok_or_else(refused)?;
    let recovered = output["document"]["recovered_definitions"]
        .as_array()
        .ok_or_else(refused)?;
    if migrated["saijiki"] != SAIJIKI_ASSET_ID
        || entries.len() != definitions.as_array().map_or(0, Vec::len)
    {
        return Err(refused());
    }
    let all: Vec<&Value> = entries.iter().chain(recovered).collect();
    let digests: BTreeSet<&str> = all.iter().filter_map(|e| e["digest"].as_str()).collect();
    let bodies: Vec<Value> = all
        .iter()
        .filter_map(|e| e.get("definition").cloned())
        .collect();
    if bodies.len() != all.len()
        || all.iter().any(|e| e.get("error").is_some())
        || !migrated["macro_locks"].as_array().is_some_and(|locks| {
            locks
                .iter()
                .all(|lock| lock["digest"].as_str().is_some_and(|d| digests.contains(d)))
        })
    {
        return Err(refused());
    }
    Ok((
        migrated,
        Value::Array(bodies),
        output["document"]["migration"].clone(),
    ))
}

fn import_context(
    history: &Map<String, Value>,
    refinement: &Map<String, Value>,
    variation_id: &str,
    defaults: &Value,
) -> Check<Value> {
    let edition = text(refinement, "saijiki").ok_or_else(|| refuse("no_edition", "saijiki"))?;
    let source = text(history, "ddl")
        .filter(|ddl| !ddl.trim().is_empty())
        .ok_or_else(|| refuse("no_ddl", "ddl"))?;
    let mut config = field(refinement, "config")?.clone();
    let language = text(history, "instruction_lang_resolved")
        .filter(|lang| ["ja", "en"].contains(lang))
        .map(|lang| json!(lang))
        .or_else(|| config.get("language").cloned())
        .ok_or_else(|| invalid("language"))?;
    let locks = refinement
        .get("definition_locks")
        .cloned()
        .unwrap_or_else(|| json!([]));
    let mut document = document_value(source, &language, locks, edition);
    let mut migrated_definitions = None;
    let mut migration = Value::Null;
    if edition != SAIJIKI_ASSET_ID {
        let definitions = config
            .get("definitions")
            .cloned()
            .unwrap_or_else(|| json!([]));
        let (migrated, bodies, detail) =
            migrate_edition(&document, &definitions, edition, history)?;
        migration = detail;
        document = migrated;
        config["definitions"] = bodies.clone();
        migrated_definitions = Some(bodies);
    }
    let authority_wire = object(field(refinement, "authority")?, "refinement.authority")?;
    let authority = json!({
        "protocol_version": AUTHORITY_PROTOCOL,
        "revision": "1",
        "origin": field(authority_wire, "origin")?,
        "authority": field(authority_wire, "authority")?,
    });
    let render = render_from_defaults(defaults, history)?;
    let mut context = context_skeleton(
        variation_id,
        authority.clone(),
        document.clone(),
        config,
        render,
        json!({}),
    )?;
    for name in PACK_RECORDS {
        if let Some(record) = present(refinement, name) {
            context.insert(name.into(), record.clone());
        }
    }
    if let Some(provenance) = present(refinement, "image_provenance") {
        context.insert("image_provenance".into(), provenance.clone());
    }
    let mut answer = answer_context(Value::Object(context))?;
    let state: VariationAuthorityState = typed(&authority, "authority")?;
    let document_text =
        serde_json::to_string(&document).map_err(|_| invalid("document serializes"))?;
    let new_source = document["source"].as_str().unwrap_or(source).to_owned();
    answer["variation"] = json!({
        "variation_id": variation_id,
        "protocol_version": AUTHORITY_PROTOCOL,
        "revision": "1",
        "origin": authority["origin"],
        "authority": authority["authority"],
        "source": new_source,
        "document_json": canonical_json(&document_text).map_err(|_| invalid("document"))?,
        "ddl_digest": sha256_hex(new_source.as_bytes()),
        "authority_digest": value_digest(AUTHORITY_PROTOCOL, &state).map_err(|_| invalid("authority"))?,
    });
    answer["ddl"] = json!(new_source);
    let legacy_redraw = migration["legacy_redraw"] == true;
    if legacy_redraw
        || migration["targets"]
            .as_array()
            .is_some_and(|t| !t.is_empty())
    {
        let mut words = vec![];
        for span in migration["targets"]
            .as_array()
            .ok_or_else(|| invalid("targets"))?
        {
            let start = span["start_byte"]
                .as_u64()
                .ok_or_else(|| invalid("target"))? as usize;
            let lang = typed(&language, "language")?;
            let p = inku_ddl::numeric_range::placement_phrase::at(&new_source, start, lang)
                .ok_or_else(|| invalid("target"))?;
            words.push(&new_source[p.words.start_byte..p.words.end_byte]);
        }
        answer["migration_placement"] = json!({"words":words,"consumed":false});
        if legacy_redraw {
            answer["migration_placement"]["legacy_redraw"] = json!(true);
        }
    }
    if let Some(definitions) = migrated_definitions {
        answer["definitions"] = definitions;
    }
    Ok(answer)
}

/// The map of the work's recorded catalog, as stored JSON text, when an older work left `render_color_map`
/// empty. `render_request` refuses a work without a map, and the core does not hold the catalogs, so the
/// host passes `color_maps` (catalog id to its render color map). Nothing is filled without the catalog.
fn missing_color_map(
    history: &Map<String, Value>,
    color_maps: Option<&Value>,
) -> Check<Option<Value>> {
    let empty = match history.get("render_color_map") {
        None | Some(Value::Null) => true,
        Some(Value::String(text)) => text.trim().is_empty(),
        Some(_) => false,
    };
    let Some(maps) = color_maps.filter(|maps| empty && !maps.is_null()) else {
        return Ok(None);
    };
    let maps = object(maps, "color_maps")?;
    let catalog = text(history, "render_color_catalog_id").or_else(|| text(history, "catalog_id"));
    let Some(map) = catalog.and_then(|id| maps.get(id)) else {
        return Ok(None);
    };
    if !map
        .as_object()
        .is_some_and(|map| map.values().all(Value::is_string))
    {
        return Err(invalid("color_maps entries must be objects of color text"));
    }
    // The contract's `canonical_json_object` encoding, which the pack export reads back.
    let text = serde_json::to_string(map)
        .ok()
        .and_then(|text| canonical_json(&text).ok())
        .ok_or_else(|| invalid("color_maps"))?;
    Ok(Some(json!(text)))
}

fn import_work(request: &Map<String, Value>) -> Check<Value> {
    let history = object(field(request, "history")?, "history")?;
    let refinement = request
        .get("refinement")
        .filter(|value| !value.is_null())
        .map(|value| object(value, "refinement"))
        .transpose()?;
    let options = refinement
        .and_then(|row| row.get("options"))
        .and_then(Value::as_object);
    let derived = derived_draw_facts(
        history,
        options.and_then(|o| text(o, "route")),
        options.and_then(|o| text(o, "catalog_mode")),
        refinement.and_then(|row| present(row, "description_ddl")),
        refinement.and_then(|row| row.get("config")),
        refinement.is_some_and(|row| present(row, "image_ddl").is_some()),
    );
    let mut columns = merge_draw_facts(history, &derived);
    if let Some(lang) = options
        .and_then(|o| text(o, "ui_lang"))
        .filter(|lang| ["ja", "en"].contains(lang))
    {
        columns.insert("ui_lang".into(), json!(lang));
    }
    if let Some(map) = missing_color_map(history, request.get("color_maps"))? {
        columns.insert("render_color_map".into(), map);
    }
    if let Some(row) = refinement {
        if let Some(image) = present(row, "image_ddl") {
            columns.insert("image_ddl".into(), image.clone());
        }
        if let Some(provenance) = present(row, "image_provenance") {
            columns.insert("image_provenance".into(), provenance.clone());
        }
    }
    let mut answer = json!({"outcome":"ok","context":null,"variation":null});
    match refinement {
        None => answer["context_skipped"] = json!("no_refinement"),
        Some(row) => {
            let variation_id = text(request, "variation_id")
                .filter(|id| !id.is_empty())
                .ok_or_else(|| invalid("variation_id"))?;
            match import_context(
                history,
                row,
                variation_id,
                field(request, "render_defaults")?,
            ) {
                Ok(mut built) => {
                    if let Some(ddl) = built.get("ddl").cloned()
                        && ddl.as_str() != text(history, "ddl")
                    {
                        columns.insert("ddl".into(), ddl);
                    }
                    if let Some(m) = built
                        .as_object_mut()
                        .and_then(|v| v.remove("migration_placement"))
                    {
                        answer["migration_placement"] = m;
                    }
                    answer["variation"] = built["variation"].take();
                    if let Some(definitions) = built.get_mut("definitions") {
                        answer["definitions"] = definitions.take();
                    }
                    let built = built.as_object_mut().expect("answer object");
                    built.remove("ddl");
                    built.remove("outcome");
                    built.remove("variation");
                    built.remove("definitions");
                    answer["context"] = Value::Object(built.clone());
                }
                Err(failure) => {
                    answer["context_skipped"] = json!(failure.code);
                    answer["context_skipped_reason"] = json!(failure.reason);
                }
            }
        }
    }
    answer["history"] = Value::Object(columns);
    Ok(answer)
}

// ---------------------------------------------------------------------------
// history_id_search

fn uuid_fragment(term: &str, start: usize) -> bool {
    term.chars().enumerate().all(|(offset, character)| {
        if [8, 13, 18, 23].contains(&(offset + start)) {
            character == '-'
        } else {
            character.is_ascii_hexdigit()
        }
    })
}

fn history_id_search(request: &Map<String, Value>) -> Check<Value> {
    let term = text(request, "query").ok_or_else(|| invalid("query"))?;
    let lower = term.to_ascii_lowercase();
    let length = term.chars().count();
    let uuid_prefix = (1..=36).contains(&length) && uuid_fragment(&lower, 0);
    let uuid_suffix = (1..=36).contains(&length) && uuid_fragment(&lower, 36 - length.min(36));
    static NATIVE_EXACT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new("^(?:[0-9a-f]{32}|[0-9a-f]{64})_[0-9]+$").expect("static pattern")
    });
    static NATIVE_PREFIX: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new("^[0-9a-f]{1,64}(?:_[0-9]*)?$").expect("static pattern")
    });
    static NATIVE_SUFFIX: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new("^[0-9a-f]{0,64}_[0-9]+$").expect("static pattern")
    });
    let native_exact = NATIVE_EXACT.is_match(&lower);
    let native_prefix = NATIVE_PREFIX.is_match(&lower);
    let native_suffix = NATIVE_SUFFIX.is_match(&lower);
    Ok(json!({
        "outcome": "ok",
        "exact": (length == 36 && uuid_prefix) || native_exact,
        "prefix": uuid_prefix || native_prefix,
        "suffix": uuid_suffix || native_suffix,
    }))
}

/// The one ordered definition read by both the plan and the text action.
fn library_search_fields() -> Value {
    json!([
        {"name":"id", "record":"history", "keys":["id"]},
        {"name":"description", "record":"history", "keys":["input"]},
        {"name":"ddl", "record":"history", "keys":["ddl"]},
        {"name":"render_hash", "record":"history", "keys":["render_hash"]},
        {"name":"render_hash_short", "record":"history", "keys":["render_hash"], "transform":"last_4_uppercase"},
        {"name":"stage1_model", "record":"history", "keys":["stage1_model"]},
        {"name":"stage2_model", "record":"history", "keys":["stage2_model"]},
        {"name":"color_catalog_id", "record":"history", "keys":["catalog_id"]},
        {"name":"canvas_aspect", "record":"history", "keys":["render_canvas_aspect"]},
        {"name":"annotation_note", "record":"annotation", "keys":["note"]},
        {"name":"title", "record":"history", "keys":["title"]}
    ])
}

fn library_search_rule_version(fields: &Value, unicode: (u8, u8, u8)) -> String {
    let rule = json!({
        "fields": fields,
        "missing_field": "empty_string",
        "join": "\n",
        "case": "unicode_lowercase",
        "unicode_version": [unicode.0, unicode.1, unicode.2]
    });
    let encoded = serde_json::to_vec(&rule).expect("search rule serializes");
    format!(
        "library-search-v1:unicode-{}.{}.{}:sha256:{}",
        unicode.0,
        unicode.1,
        unicode.2,
        sha256_hex(&encoded)
    )
}

fn library_search_plan(request: &Map<String, Value>) -> Check<Value> {
    let query = crate::input_whitespace::trim_input_whitespace(
        text(request, "query").ok_or_else(|| invalid("query"))?,
    )
    .to_lowercase();
    let mut id_request = Map::new();
    id_request.insert("query".into(), Value::String(query.clone()));
    let id = history_id_search(&id_request)?;
    let fields = library_search_fields();
    let rule_version = library_search_rule_version(&fields, char::UNICODE_VERSION);
    Ok(json!({
        "outcome": "ok",
        "fields": fields,
        "missing_field": "empty_string",
        "rule_version": rule_version,
        "query": query,
        "case": "unicode_lowercase",
        "match": "contains_literal",
        "id_search": {"exact": id["exact"], "prefix": id["prefix"], "suffix": id["suffix"]},
    }))
}

fn library_search_text(request: &Map<String, Value>) -> Check<Value> {
    let history = object(field(request, "history")?, "history")?;
    let annotation = match request.get("annotation") {
        None | Some(Value::Null) => None,
        Some(value) => Some(object(value, "annotation")?),
    };
    let fields = library_search_fields();
    let mut values = Vec::new();
    for descriptor in fields.as_array().expect("search fields are an array") {
        let record = match descriptor["record"].as_str().expect("record name") {
            "history" => Some(history),
            "annotation" => annotation,
            _ => unreachable!("unknown search record"),
        };
        let mut value = "";
        for key in descriptor["keys"]
            .as_array()
            .expect("search keys are an array")
        {
            match record.and_then(|record| record.get(key.as_str().expect("search key"))) {
                None | Some(Value::Null) => continue,
                Some(Value::String(text)) => {
                    value = text;
                    break;
                }
                Some(_) => return Err(invalid("search field must be a string or null")),
            }
        }
        let value = match descriptor.get("transform").and_then(Value::as_str) {
            None => value.to_owned(),
            Some("last_4_uppercase") => value
                .chars()
                .rev()
                .take(4)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<String>()
                .to_uppercase(),
            Some(_) => unreachable!("unknown search transform"),
        };
        values.push(value);
    }
    Ok(
        json!({"outcome":"ok", "text":values.join("\n").to_lowercase(),
        "rule_version":library_search_rule_version(&fields, char::UNICODE_VERSION)}),
    )
}

#[cfg(test)]
mod tests;

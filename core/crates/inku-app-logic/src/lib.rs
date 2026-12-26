//! 生成の機械の外で、全ての host が同じに振る舞うためのアプリの決まり。
//! Application rules shared by every host outside the generation machine.

#![forbid(unsafe_code)]

use std::panic::{AssertUnwindSafe, catch_unwind};

use inku_pipeline::protocol::{PROTOCOL_VERSION, ProtocolError, error_bytes};

mod authority_commit;
mod batch_lines;
mod colophon;
mod color_catalogs;
mod description_groups;
mod description_labels;
#[cfg(not(target_os = "android"))]
mod description_meter;
mod description_paints;
mod edit_decision;
mod image_provenance;
mod input_whitespace;
mod instruction_sections;
mod lineage_window;
mod macro_catalog;
mod pipeline_manifest;
mod plugin_calls;
mod plugin_diagnostics;
mod plugin_name_migration;
mod plugin_package;
mod plugin_picture;
mod plugin_work;
mod png_provenance;
mod provider_usage;
mod saijiki_migration;
mod saved_row;
mod saved_work;
mod settings_rules;
mod share_card;
pub mod shipping_defaults;
mod standalone;
mod watermark;
mod zip_reader;

pub use saved_work::{SAVED_WORK_CONTEXT_SCHEMA, saved_work, saved_work_bytes};

pub use description_labels::pipeline_description;
#[cfg(not(target_os = "android"))]
pub use description_meter::count_description_meter;
pub use macro_catalog::resolve_macro_catalog;
pub use plugin_calls::plugin_calls;
pub use plugin_diagnostics::explain_plugin_diagnostics;
pub use plugin_name_migration::migrate_plugin_names;
pub use plugin_package::plugin_package;
pub use saijiki_migration::{
    migrate_saijiki_v1, migrate_saijiki_v2, migrate_saijiki_v3, migrate_saijiki_v4,
};
pub use standalone::{
    compile_and_render_svg_limited, compile_document, line_animation, line_animation_bytes,
};

const BINDING_VERSION: &str = "1.1.0";

/// An internal panic at the shared core boundary.
#[derive(Debug)]
pub enum CoreCallFailure {
    InternalInvariant,
}

impl std::fmt::Display for CoreCallFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("the core call panicked")
    }
}

impl std::error::Error for CoreCallFailure {}

fn guarded_core_call<T>(operation: impl FnOnce() -> T) -> Result<T, CoreCallFailure> {
    catch_unwind(AssertUnwindSafe(operation)).map_err(|_| CoreCallFailure::InternalInvariant)
}

/// Advance one pipeline execution using only owned byte envelopes.
pub fn step(snapshot_bytes: Vec<u8>, input_envelope_bytes: Vec<u8>) -> Vec<u8> {
    step_bytes(&snapshot_bytes, &input_envelope_bytes)
}

/// [`step`] over borrowed bytes, for a binding that need not copy them.
pub fn step_bytes(snapshot_bytes: &[u8], input_envelope_bytes: &[u8]) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::byte_envelope::step_owned(snapshot_bytes, input_envelope_bytes)
    }))
    .unwrap_or_else(|_| error_bytes(ProtocolError::InternalInvariant))
}

/// Native hosts receive raw SVG independently of bounded metadata JSON.
/// Validate its UTF-8 size before adopting the returned snapshot or result.
#[derive(Debug)]
pub struct NativeSvgOutput {
    pub json_bytes: Vec<u8>,
    pub svg: Option<String>,
}

impl From<(Vec<u8>, Option<String>)> for NativeSvgOutput {
    fn from((json_bytes, svg): (Vec<u8>, Option<String>)) -> Self {
        Self { json_bytes, svg }
    }
}

pub(crate) fn native_svg_limit(max_svg_bytes: u64) -> Result<usize, NativeSvgOutput> {
    // A host uses its 1–32 MiB generation setting, or the separate consumer
    // envelope when recreating a stored work's export profile.
    if max_svg_bytes == 0 || max_svg_bytes > inku_svg_raster::MAX_SVG_BYTES as u64 {
        return Err(NativeSvgOutput {
            json_bytes: saved_render_refusal("invalid_svg_limit", "invalid SVG byte allowance"),
            svg: None,
        });
    }
    Ok(max_svg_bytes as usize)
}

/// Report the provider attempt in flight for a stored snapshot, so a host can
/// show retry progress. The binding version is unchanged: this only adds a call.
pub fn provider_attempt(snapshot_bytes: Vec<u8>) -> Vec<u8> {
    provider_attempt_bytes(&snapshot_bytes)
}

/// [`provider_attempt`] over borrowed bytes, for a binding that need not copy them.
pub fn provider_attempt_bytes(snapshot_bytes: &[u8]) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::byte_envelope::provider_attempt_owned(snapshot_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant"}"#.to_vec())
}

/// Read structured run progress from the sealed snapshot.
pub fn run_progress(snapshot_bytes: Vec<u8>) -> Vec<u8> {
    run_progress_bytes(&snapshot_bytes)
}

/// [`run_progress`] over borrowed bytes, for a binding that need not copy them.
pub fn run_progress_bytes(snapshot_bytes: &[u8]) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::byte_envelope::run_progress_owned(snapshot_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant"}"#.to_vec())
}

/// Another composition read from a work's visible instructions (draw-system05):
/// the request names the pipeline configuration, the source, the mode
/// (`principled` or `chance`), the seed and the work. The answer carries the
/// schema `inku.composition-recompose.v1` and either the recomposed source with
/// the moves or the reason the work stays as it is; an unreadable request is
/// `{"error": "invalid_request"}` and a panic `{"error": "internal_invariant"}`.
/// The binding version is unchanged: this only adds a call.
pub fn recompose(input_bytes: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::recompose::recompose_json(&input_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant"}"#.to_vec())
}

/// The Onpu (音譜) of a saved work (music-core S2a): the input is the
/// `render_saved` input with the work's `ddl` and `language` added
/// (`inku_onpu_compose::OnpuFromWorkInput`); the answer is the Onpu JSON
/// (`inku.onpu.v1`), or `{"error": "invalid_onpu_input" |
/// "input_budget_exceeded" | "score_unreadable" | "internal_invariant",
/// "message": …}`. A panic is `internal_invariant`. A failed geometry export
/// does not fail the call: the Onpu is made from the Score alone and its
/// diagnostics say so. The Server calls it for `GET /api/history/{id}/onpu`.
pub fn onpu_from_work(input_bytes: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_onpu_compose::onpu_from_work_bytes(input_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant","message":"panic"}"#.to_vec())
}

pub fn placement_states(input_bytes: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::placement::placement_states_json(&input_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant"}"#.to_vec())
}
pub fn placement_rewrite(input_bytes: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::placement::placement_rewrite_json(&input_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant"}"#.to_vec())
}

/// The ranges the composition writes by name (schema `inku.composition-ranges.v1`):
/// the hosts fold a written range whose words and numbers are one of them, and
/// rename numbers the author edits. The binding version is unchanged: this only
/// adds a call.
pub fn composition_ranges() -> String {
    inku_pipeline::recompose::composition_ranges_json()
}

/// Composition names and bilingual summaries.
pub fn composition_names() -> String {
    inku_pipeline::composition_names::composition_names_json()
}

/// Composition ancestry and derivation metadata.
pub fn composition_rules(input_bytes: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::composition_rules::composition_rules_json(&input_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant"}"#.to_vec())
}

/// Group visible saved works by their descriptions.
pub fn description_groups(input_bytes: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        description_groups::description_groups_json(&input_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant"}"#.to_vec())
}

/// Count ordered lineage generations and optional tree maxima.
pub fn lineage_generations(input_bytes: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::lineage_generations::lineage_generations(&input_bytes)
    }))
    .unwrap_or_else(|_| {
        br#"{"outcome":"refused","code":"invalid","reason":"internal_invariant"}"#.to_vec()
    })
}

pub fn workpack_read_line(line: Vec<u8>, line_number: u64) -> Vec<u8> {
    workpack_read_line_bytes(&line, line_number)
}

pub fn workpack_read_line_bytes(line: &[u8], line_number: u64) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::workpack::read_line(line, line_number)
    }))
    .unwrap_or_else(|_| WORKPACK_INVARIANT.to_vec())
}

const WORKPACK_INVARIANT: &[u8] =
    br#"{"outcome":"refused","code":"invalid","reason":"internal_invariant"}"#;

pub fn workpack_plan(request: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| inku_pipeline::workpack::plan(&request)))
        .unwrap_or_else(|_| WORKPACK_INVARIANT.to_vec())
}

#[derive(Debug)]
pub struct WorkpackLineOutput {
    pub line: Option<Vec<u8>>,
    pub error: Option<Vec<u8>>,
}

pub fn workpack_encode_line(request: Vec<u8>) -> WorkpackLineOutput {
    workpack_encode_line_bytes(&request)
}

pub fn workpack_encode_line_bytes(request: &[u8]) -> WorkpackLineOutput {
    let (line, error) = catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::workpack::encode_line(request)
    }))
    .unwrap_or_else(|_| (None, Some(WORKPACK_INVARIANT.to_vec())));
    WorkpackLineOutput { line, error }
}

/// One JSON answer for hosts without a two-channel record (Android's JNI):
/// `{"line":"<canonical line text>"}`, or the refusal or omit JSON as it is.
pub fn workpack_encode_line_json(request: &[u8]) -> Vec<u8> {
    let WorkpackLineOutput { line, error } = workpack_encode_line_bytes(request);
    match line {
        Some(line) => match String::from_utf8(line) {
            Ok(text) => serde_json::to_vec(&serde_json::json!({"line": text}))
                .expect("a line answer serializes"),
            Err(_) => WORKPACK_INVARIANT.to_vec(),
        },
        None => error.unwrap_or_else(|| WORKPACK_INVARIANT.to_vec()),
    }
}

/// The refinements that change one part of a saved Score (touches, support,
/// color arrangement): one JSON request with an `action`, one JSON answer
/// (`inku.saved-variants.v1`). A panic answers `{"error": "internal_invariant"}`.
pub fn saved_variants(input_bytes: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::saved_variants::saved_variants_json(&input_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant"}"#.to_vec())
}

/// One JSON request and answer (`inku.chunk-moves.v1`) for the `units`,
/// `boxes`, and `place` actions.
/// A panic answers `{"error": "internal_invariant"}`.
pub fn chunk_moves(input_bytes: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::chunk_moves::chunk_moves_json(&input_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant"}"#.to_vec())
}

/// The composition's theses to choose from (step 4 of the thesis handle,
/// 2026-11-14): one JSON request with an `action` (`request`, `answer`), one
/// JSON answer (`inku.composition-theses.v1`). The host sends the request and
/// passes the answer back. The binding version is unchanged: this only adds a
/// call. A panic answers `{"error": "internal_invariant"}`.
pub fn composition_theses(input_bytes: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::composition_theses::composition_theses_json(&input_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant"}"#.to_vec())
}

/// A provider request's bytes and what its answer says: one JSON request with
/// an `action` (`pipeline_request`, `pipeline_response`, `text_request`,
/// `text_response`), one JSON answer (`inku.provider-wire.v1`). The host adds
/// the key under the header the answer names, sends, and passes the status and
/// body back. A panic answers `{"error": "internal_invariant"}`.
pub fn provider_wire(input_bytes: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::provider_wire::provider_wire_json(&input_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant"}"#.to_vec())
}

/// Shared model catalog and selection decisions.
pub fn model_catalog(input_bytes: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::model_catalog::model_catalog_json(&input_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant"}"#.to_vec())
}

/// Host-independent provider admission decisions and state transitions.
pub fn provider_admission(input_bytes: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::provider_admission::provider_admission_json(&input_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant"}"#.to_vec())
}

/// How a host prepares the image a work is written from and the drawing it
/// shows beside it (`inku.image-input-policy.v1`, 2026-10-24). The Server's
/// CPython binding and Android's JNI call it, and macOS through UniFFI
/// (2026-10-27, for its image tab). The binding version is unchanged: this only
/// adds a call.
pub fn image_input_policy() -> String {
    inku_pipeline::image_ddl::image_input_policy_json()
}

/// The canvas of an image a host is about to send: `{"original": [width,
/// height]}` in, `inku.image-canvas.v1` (the size to send it at, the ratio its
/// DDL declares, the nearest paper) or `{"error": "invalid_request"}` out. A
/// panic answers `{"error": "internal_invariant"}`. Called as
/// [`image_input_policy`] is.
pub fn image_canvas(input_bytes: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::image_ddl::image_canvas_json(&input_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant"}"#.to_vec())
}

/// The SVG a host makes the `draw_image_review` drawing from, for a stored
/// snapshot waiting for it: `{"options", "clip", "max_svg_bytes"?}` in,
/// `{"svg"}` or `{"error"}` out. A panic answers `{"error":
/// "internal_invariant"}`. Called as [`image_input_policy`] is.
pub fn image_review_svg(snapshot_bytes: Vec<u8>, request_bytes: Vec<u8>) -> Vec<u8> {
    image_review_svg_bytes(&snapshot_bytes, &request_bytes)
}

/// [`image_review_svg`] over borrowed bytes, for a binding that need not copy them.
pub fn image_review_svg_bytes(snapshot_bytes: &[u8], request_bytes: &[u8]) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::byte_envelope::image_review_svg_owned(snapshot_bytes, request_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant"}"#.to_vec())
}

/// The experimental 3D viewer's input (`inku.ddl3d.v1`, Web `snapshot()`):
/// `{"score": "<stored Score text>", "metadata": "<stored render metadata
/// text>"}` in, `{"json": "<input>"}` or `{"error": "<reason>"}` out. A panic
/// answers `{"error": "internal_invariant"}`.
pub fn ddl3d_snapshot(input_bytes: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| {
        inku_pipeline::ddl3d::snapshot_json(&input_bytes)
    }))
    .unwrap_or_else(|_| br#"{"error":"internal_invariant"}"#.to_vec())
}

/// A description's identity `dh1`, as Server's `identity.description_hash`
/// computes it. Every host asks this one copy so stored identities agree.
pub fn description_hash(text: String) -> String {
    inku_pipeline::identity::description_hash(&text)
}

pub fn description_hash_export(text: String) -> Result<String, CoreCallFailure> {
    guarded_core_call(|| description_hash(text))
}

/// A history item's render identity `rh3`, or `None` when the item is not a
/// JSON object Python's `json.loads` would read.
pub fn render_hash(item_json: String) -> Option<String> {
    guarded_core_call(|| inku_pipeline::identity::render_hash(&item_json).ok())
        .ok()
        .flatten()
}

/// The canonical JSON Server hashes (`json.dumps(sort_keys=True,
/// separators=(",", ":"), ensure_ascii=False)`), or `None` for invalid JSON.
pub fn canonical_json(value_json: String) -> Option<String> {
    guarded_core_call(|| inku_pipeline::identity::canonical_json(&value_json).ok())
        .ok()
        .flatten()
}

/// The instruction language (`"ja"` or `"en"`) for `text`, or `None` when the
/// request or the fallback is not a supported code.
pub fn resolve_instruction_language(
    text: String,
    requested: Option<String>,
    fallback: String,
) -> Option<String> {
    guarded_core_call(|| {
        inku_ddl::resolve_instruction_language(&text, requested.as_deref(), &fallback)
            .ok()
            .map(|language| language.as_str().to_owned())
    })
    .ok()
    .flatten()
}

/// A requested language code (`"auto"`, `"ja"` or `"en"`) normalized as
/// Python's `(value or default).strip().lower()`, or `None` when unsupported.
pub fn normalize_instruction_language(
    value: Option<String>,
    default_language: String,
) -> Option<String> {
    guarded_core_call(|| {
        inku_ddl::normalize_instruction_language(value.as_deref(), &default_language)
            .ok()
            .map(|language| language.as_str().to_owned())
    })
    .ok()
    .flatten()
}

/// The description with its labels removed, as every layer reads it.
pub fn description_without_labels(text: String) -> String {
    description_labels::pipeline_description(&text)
}

pub fn description_without_labels_export(text: String) -> Result<String, CoreCallFailure> {
    guarded_core_call(|| description_without_labels(text))
}

/// The title kept for `text`, as `{"title": "..."}` or `{"title": null}` (no
/// title), or `{"error": "too_long" | "control_character"}` (2026-11-28).
pub fn work_title(text: String) -> String {
    match inku_pipeline::work_title::normalize_work_title(&text) {
        Ok(title) => serde_json::json!({ "title": title }),
        Err(error) => serde_json::json!({ "error": error }),
    }
    .to_string()
}

pub fn work_title_export(text: String) -> Result<String, CoreCallFailure> {
    guarded_core_call(|| work_title(text))
}

/// The labels' ranges as `[[start, end, kind], ...]` JSON, in Unicode scalar offsets.
pub fn description_label_spans(text: String) -> String {
    description_labels::description_label_spans(&text)
}

pub fn description_label_spans_export(text: String) -> Result<String, CoreCallFailure> {
    guarded_core_call(|| description_label_spans(text))
}

/// The library's "by description" key (`dg1:…`), or "" when nothing is left.
pub fn description_group_key(text: String) -> String {
    description_labels::description_group_key(&text)
}

/// Title lines in Unicode scalar offsets, as JSON.
pub fn ddl_title_lines(source: String) -> String {
    let mut byte_cursor = 0;
    let mut scalar_cursor = 0;
    let titles: Vec<_> = inku_ddl::ddl_title_lines(&source)
        .into_iter()
        .map(|title| {
            scalar_cursor += source[byte_cursor..title.span.start_byte].chars().count();
            let start = scalar_cursor;
            scalar_cursor += source[title.span.start_byte..title.span.end_byte]
                .chars()
                .count();
            byte_cursor = title.span.end_byte;
            serde_json::json!([start, scalar_cursor, title.name])
        })
        .collect();
    serde_json::Value::Array(titles).to_string()
}

pub fn ddl_title_lines_export(source: String) -> Result<String, CoreCallFailure> {
    guarded_core_call(|| ddl_title_lines(source))
}

/// The DDL source without its title lines.
pub fn without_ddl_title_lines(source: String) -> String {
    inku_ddl::without_ddl_title_lines(&source)
}

pub fn without_ddl_title_lines_export(source: String) -> Result<String, CoreCallFailure> {
    guarded_core_call(|| without_ddl_title_lines(source))
}

/// Source comment contents as a JSON array.
pub fn description_source_labels(text: String) -> String {
    description_labels::description_source_labels(&text)
}

pub fn description_source_labels_export(text: String) -> Result<String, CoreCallFailure> {
    guarded_core_call(|| description_source_labels(text))
}

/// Whether the words read by the pipeline differ.
pub fn description_rewords(text: String, description: String) -> bool {
    description_labels::description_rewords(&text, &description)
}

pub fn description_rewords_export(
    text: String,
    description: String,
) -> Result<bool, CoreCallFailure> {
    guarded_core_call(|| description_rewords(text, description))
}

#[cfg(test)]
mod shared_title_cases {
    #[test]
    fn title_lines_match_shared_cases() {
        let table: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../server/tests/data/ddl-title-cases.json"
        ))
        .expect("shared title cases");
        let cases = table["cases"].as_array().expect("cases");
        assert!(!cases.is_empty());
        for case in cases {
            let text = case["text"].as_str().unwrap().to_owned();
            let lines: serde_json::Value =
                serde_json::from_str(&super::ddl_title_lines(text.clone())).unwrap();
            assert_eq!(lines, case["lines"], "{}", case["why"]);
            assert_eq!(
                super::without_ddl_title_lines(text),
                case["without"].as_str().unwrap(),
                "{}",
                case["why"]
            );
        }
    }
}

/// Report the fixed binding and byte-protocol versions as stable JSON.
pub fn version_report() -> String {
    format!(r#"{{"binding_version":"{BINDING_VERSION}","protocol_version":"{PROTOCOL_VERSION}"}}"#)
}

/// The newest Score version this core reads and writes (the Server's `/api/info` `score_version`).
/// Kept out of `version_report`, which hosts compare whole.
pub fn score_version() -> String {
    inku_score::ScoreEdition::LATEST.as_str().to_owned()
}

/// The version of the sound engine the Onpu are made and played with (the
/// Server's `/api/info` `onpu_engine_version`; SPEC §2.1). 0 while
/// music-core is being built.
pub fn onpu_engine_version() -> String {
    inku_onpu_compose::ONPU_ENGINE_VERSION.to_string()
}

/// Share the canonical registry with host settings and compatibility adapters.
pub fn canvas_registry() -> String {
    let bytes = inku_score::canvas_format_registry_canonical_json_bytes()
        .expect("static canvas registry serializes");
    let registry = String::from_utf8(bytes).expect("canonical JSON is UTF-8");
    let digest =
        inku_score::canvas_format_registry_digest().expect("static canvas registry has a digest");
    format!(r#"{{"registry":{registry},"digest":"{digest}"}}"#)
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct PaletteInput {
    color_map: std::collections::BTreeMap<String, String>,
    catalog_id: String,
    render_seed: Option<String>,
    background: inku_score::Color,
}

/// Resolve host catalog data through the existing shared palette algorithm.
pub fn resolve_palette(input_bytes: Vec<u8>) -> Vec<u8> {
    fn resolve(input_bytes: &[u8]) -> Option<Vec<u8>> {
        if input_bytes.len() > 65_536 {
            return None;
        }
        let input: PaletteInput = serde_json::from_slice(input_bytes).ok()?;
        let seed = input
            .render_seed
            .map(|seed| seed.parse::<i128>())
            .transpose()
            .ok()?;
        let palette = inku_render::palette::work_palette_context(
            &input.color_map,
            seed,
            Some(&input.catalog_id),
            input.background,
        )
        .ok()?;
        let dto = |color: inku_score::ResolvedPaletteColor| {
            inku_pipeline::core_boundary::ResolvedPaletteColorDto {
                abstract_color: color.abstract_color(),
                concrete_rgb: color.concrete_rgb(),
                oklch_lightness: color.oklch_lightness(),
            }
        };
        serde_json::to_vec(&inku_pipeline::core_boundary::ResolvedPaletteDto {
            background: dto(palette.background()),
            black: dto(palette.black()),
            white: dto(palette.white()),
            observations: palette.observations().map(|colors| colors.map(dto)),
            paints: None,
        })
        .ok()
    }
    match catch_unwind(AssertUnwindSafe(|| resolve(&input_bytes))) {
        Ok(answer) => answer.unwrap_or_else(|| br#"{"error":"invalid_palette_input"}"#.to_vec()),
        Err(_) => br#"{"error":"internal_invariant"}"#.to_vec(),
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedRenderInput {
    request: SavedRenderRequest,
    hard_policy: inku_score::HardResourcePolicy,
    operational_budget: inku_score::OperationalResourceBudget,
    clip: inku_pipeline::core_boundary::ClipPolicy,
}

/// The request of a saved render. The Score stays JSON until
/// [`read_saved_score_value`] has read it: a saved Score is read through the
/// compatibility changes, and one of a newer version loses only the
/// instructions that name a value this core does not know.
#[derive(serde::Deserialize)]
struct SavedRenderRequest {
    score: serde_json::Value,
    options: inku_render::types::RenderOptions,
}

/// What reading a saved Score left out, to say in the render's warning.
struct SavedReadNotes {
    ignored_fields: Vec<String>,
    omitted: Vec<inku_score::OmittedInstruction>,
}

impl SavedRenderInput {
    /// The request with its Score read, and what the read left out.
    fn read(self) -> Result<(inku_render::types::RenderRequest, SavedReadNotes), String> {
        let read = inku_score::read_saved_score_value(self.request.score)
            .map_err(|error| error.to_string())?;
        let notes = SavedReadNotes {
            ignored_fields: read.ignored_fields,
            omitted: read.omitted_instructions,
        };
        let request = inku_render::types::RenderRequest {
            score: read.score,
            options: self.request.options,
        };
        Ok((request, notes))
    }
}

impl SavedReadNotes {
    fn hidden(&self) -> Vec<usize> {
        self.omitted.iter().map(|omitted| omitted.index).collect()
    }

    /// Put what the read left out into the version warning the render wrote.
    fn add_to(&self, output: &mut inku_render::types::RenderOutput) {
        use inku_render::types::RenderWarning;
        for warning in &mut output.metadata.render_warnings {
            match warning {
                RenderWarning::NewerScoreVersion {
                    ignored_fields,
                    omitted_instructions,
                    reason,
                    ..
                } => {
                    ignored_fields.clone_from(&self.ignored_fields);
                    *omitted_instructions = self.hidden();
                    *reason = self.omitted.first().map(|omitted| omitted.reason.clone());
                }
                RenderWarning::UnsupportedScoreVersion { ignored_fields, .. } => {
                    ignored_fields.clone_from(&self.ignored_fields);
                }
                _ => {}
            }
        }
    }
}

const MAX_SAVED_RENDER_INPUT_BYTES: usize = 16 * 1024 * 1024;
// Only the added Server transport caps metadata JSON; the old ABI is unchanged.
const MAX_SAVED_RENDER_METADATA_BYTES: usize = 64 * 1024 * 1024;

/// Every `error` code `render_saved` and its SVG-limited form can answer. The
/// hosts' copy tables must say each one; `fixtures/render-refusal-codes.json`
/// holds the same list for the Web, Android and Swift tests.
pub const SAVED_RENDER_REFUSAL_CODES: [&str; 10] = [
    "resource_authority",
    "performance_stopped",
    "invalid_score",
    "mark_too_large",
    "output_too_large",
    "svg_output_too_large",
    "non_finite_value",
    "invalid_saved_performance",
    "internal_invariant",
    "invalid_svg_limit",
];

/// The stable code a host receives when the core does not draw a saved Score.
///
/// `invalid_saved_performance` stays the code for input the core cannot read
/// or authorize, so hosts that knew only that code keep working.
fn saved_render_error_code(error: &inku_pipeline::core_boundary::BoundaryError) -> &'static str {
    use inku_pipeline::core_boundary::BoundaryError;
    use inku_render::render::RenderError;
    let BoundaryError::Render(error) = error else {
        return "invalid_saved_performance";
    };
    match error {
        RenderError::ResourceAuthority(_) => "resource_authority",
        RenderError::CheckedPerformance(_) => "performance_stopped",
        RenderError::Mark(_) | RenderError::InvalidCanvas | RenderError::InvalidScore(_) => {
            "invalid_score"
        }
        RenderError::MarkTooLarge { .. } => "mark_too_large",
        RenderError::OutputTooLarge { .. } => "output_too_large",
        RenderError::SvgOutputTooLarge { .. } => "svg_output_too_large",
        RenderError::NonFiniteSvg { .. } => "non_finite_value",
    }
}

/// Replay a saved Score using independently authorized host resource limits.
///
/// A refusal is `{"error": code, "message": reason}`: the code is stable, and
/// the message is the core's own reason, for logs. A panic becomes
/// `internal_invariant`. The binding version is unchanged: this only adds codes.
///
/// No host binding exports this unlimited form any more (UniFFI, JNI and Python
/// removed theirs on 2026-12-19; hosts call [`render_saved_svg_limited`]). It stays
/// as the baseline the SVG-limited forms are tested against.
pub fn render_saved(input_bytes: Vec<u8>) -> Vec<u8> {
    fn refusal(code: &str, message: &str) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({ "error": code, "message": message }))
            .expect("two strings serialize")
    }
    fn render(input_bytes: &[u8]) -> Vec<u8> {
        if input_bytes.len() > MAX_SAVED_RENDER_INPUT_BYTES {
            return refusal("invalid_saved_performance", "input is larger than 16 MiB");
        }
        let input: SavedRenderInput = match serde_json::from_slice(input_bytes) {
            Ok(input) => input,
            Err(error) => return refusal("invalid_saved_performance", &error.to_string()),
        };
        let (hard_policy, operational_budget, clip) = (
            input.hard_policy.clone(),
            input.operational_budget,
            input.clip,
        );
        let (request, notes) = match input.read() {
            Ok(read) => read,
            Err(error) => return refusal("invalid_saved_performance", &error),
        };
        match inku_pipeline::core_boundary::render_saved_score_hiding(
            request,
            &hard_policy,
            operational_budget,
            clip,
            None,
            &notes.hidden(),
        ) {
            Ok(mut output) => {
                notes.add_to(&mut output);
                serde_json::to_vec(&output).unwrap_or_else(|error| {
                    refusal("invalid_saved_performance", &error.to_string())
                })
            }
            Err(error) => refusal(saved_render_error_code(&error), &error.to_string()),
        }
    }
    catch_unwind(AssertUnwindSafe(|| render(&input_bytes)))
        .unwrap_or_else(|_| refusal("internal_invariant", "the core panicked"))
}

fn saved_render_refusal(code: &str, message: &str) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({ "error": code, "message": message }))
        .expect("two strings serialize")
}

fn limited_render_refusal(error: &inku_pipeline::core_boundary::BoundaryError) -> Vec<u8> {
    if let inku_pipeline::core_boundary::BoundaryError::Render(render_error) = error
        && let Some(value) = inku_render::render::svg_limit_refusal(render_error)
    {
        return serde_json::to_vec(&value).expect("SVG refusal serializes");
    }
    saved_render_refusal(saved_render_error_code(error), &error.to_string())
}

fn separated_saved_output(
    mut output: inku_render::types::RenderOutput,
    max_metadata_bytes: usize,
) -> (Vec<u8>, Option<String>) {
    let svg = std::mem::take(&mut output.svg);
    match serde_json::to_vec(&output) {
        Ok(bytes) if bytes.len() <= max_metadata_bytes => (bytes, Some(svg)),
        Ok(_) => (
            saved_render_refusal(
                "invalid_saved_performance",
                "render metadata exceeds its byte limit",
            ),
            None,
        ),
        Err(error) => (
            saved_render_refusal("invalid_saved_performance", &error.to_string()),
            None,
        ),
    }
}

/// Server replay transport keeps raw SVG outside bounded non-SVG JSON.
/// The runtime value sets the final ceiling and the minimum intermediate allowance.
pub fn render_saved_with_svg_limit(
    input_bytes: Vec<u8>,
    max_svg_bytes: usize,
) -> (Vec<u8>, Option<String>) {
    // Every entry that reaches this function gets the same range, whatever
    // host called it: the allowance also sets the intermediate budgets.
    if let Err(refusal) = native_svg_limit(max_svg_bytes as u64) {
        return (refusal.json_bytes, None);
    }
    catch_unwind(AssertUnwindSafe(|| {
        if input_bytes.len() > MAX_SAVED_RENDER_INPUT_BYTES {
            return (
                saved_render_refusal("invalid_saved_performance", "input is larger than 16 MiB"),
                None,
            );
        }
        let input: SavedRenderInput = match serde_json::from_slice(&input_bytes) {
            Ok(input) => input,
            Err(error) => {
                return (
                    saved_render_refusal("invalid_saved_performance", &error.to_string()),
                    None,
                );
            }
        };
        let (hard_policy, operational_budget, clip) = (
            input.hard_policy.clone(),
            input.operational_budget,
            input.clip,
        );
        let (request, notes) = match input.read() {
            Ok(read) => read,
            Err(error) => {
                return (
                    saved_render_refusal("invalid_saved_performance", &error),
                    None,
                );
            }
        };
        let output = inku_pipeline::core_boundary::render_saved_score_hiding(
            request,
            &hard_policy,
            operational_budget,
            clip,
            Some(max_svg_bytes),
            &notes.hidden(),
        );
        match inku_pipeline::core_boundary::finish_limited_render(output, max_svg_bytes) {
            Ok(mut output) => {
                notes.add_to(&mut output);
                separated_saved_output(output, MAX_SAVED_RENDER_METADATA_BYTES)
            }
            Err(error) => (limited_render_refusal(&error), None),
        }
    }))
    .unwrap_or_else(|_| {
        (
            saved_render_refusal("internal_invariant", "the core panicked"),
            None,
        )
    })
}

/// Replay through the same separated transport used by native pipeline steps.
pub fn render_saved_svg_limited(input_bytes: Vec<u8>, max_svg_bytes: u64) -> NativeSvgOutput {
    match native_svg_limit(max_svg_bytes) {
        Ok(limit) => render_saved_with_svg_limit(input_bytes, limit).into(),
        Err(refusal) => refusal,
    }
}

const SAVED_LAYERS_SCHEMA_ID: &str = "inku.saved-layers.v1";

/// A saved work's picture in three parts (`inku.saved-layers.v1`): what is
/// painted before the held things, the held things, and what is painted after.
/// A part that draws nothing is `None`. On a refusal every part is.
#[derive(Debug)]
pub struct NativeSavedLayers {
    pub json_bytes: Vec<u8>,
    pub below: Option<String>,
    pub held: Option<String>,
    pub above: Option<String>,
}

impl NativeSavedLayers {
    fn refused(json_bytes: Vec<u8>) -> Self {
        Self {
            json_bytes,
            below: None,
            held: None,
            above: None,
        }
    }
}

/// `render` is [`render_saved_svg_limited`]'s input, and `held` names
/// instructions of its Score.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedLayersInput {
    render: SavedRenderInput,
    held: Vec<usize>,
}

/// Replay a saved Score as three pictures split at the held instructions, so a
/// host can move the held ones without drawing again. The background is in
/// `below` only. `max_svg_bytes` bounds each picture, and a refusal is as in
/// [`render_saved_svg_limited`].
pub fn render_saved_layers(input_bytes: Vec<u8>, max_svg_bytes: u64) -> NativeSavedLayers {
    fn render(input_bytes: &[u8], limit: usize) -> Result<[Option<String>; 3], Vec<u8>> {
        use inku_render::render::LayerPart;
        let invalid = |message: &str| saved_render_refusal("invalid_saved_performance", message);
        if input_bytes.len() > MAX_SAVED_RENDER_INPUT_BYTES {
            return Err(invalid("input is larger than 16 MiB"));
        }
        let input: SavedLayersInput =
            serde_json::from_slice(input_bytes).map_err(|error| invalid(&error.to_string()))?;
        let (hard_policy, operational_budget, clip) = (
            input.render.hard_policy.clone(),
            input.render.operational_budget,
            input.render.clip,
        );
        let (request, notes) = input.render.read().map_err(|error| invalid(&error))?;
        let count = request.score.instructions.len();
        if input.held.iter().any(|index| *index >= count) {
            return Err(invalid("a held instruction is not in the Score"));
        }
        let hidden = notes.hidden();
        let layer = |part| {
            inku_pipeline::core_boundary::render_saved_score_layer(
                request.clone(),
                &hard_policy,
                operational_budget,
                clip,
                Some(limit),
                &hidden,
                &input.held,
                part,
            )
            .transpose()
            .map(|output| inku_pipeline::core_boundary::finish_limited_render(output, limit))
            .transpose()
            .map(|output| output.map(|output| output.svg))
            .map_err(|error| limited_render_refusal(&error))
        };
        Ok([
            layer(LayerPart::Below)?,
            layer(LayerPart::Held)?,
            layer(LayerPart::Above)?,
        ])
    }
    let limit = match native_svg_limit(max_svg_bytes) {
        Ok(limit) => limit,
        Err(refusal) => return NativeSavedLayers::refused(refusal.json_bytes),
    };
    match catch_unwind(AssertUnwindSafe(|| render(&input_bytes, limit))) {
        Ok(Ok([below, held, above])) => NativeSavedLayers {
            json_bytes: serde_json::to_vec(
                &serde_json::json!({"schema": SAVED_LAYERS_SCHEMA_ID, "outcome": "ok"}),
            )
            .expect("two strings serialize"),
            below,
            held,
            above,
        },
        Ok(Err(refusal)) => NativeSavedLayers::refused(refusal),
        Err(_) => NativeSavedLayers::refused(saved_render_refusal(
            "internal_invariant",
            "the core panicked",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shared boundary answers a saved work with its Onpu, and a broken
    /// input with the compose crate's code.
    #[test]
    fn onpu_from_work_answers_an_onpu_or_a_code() {
        let work = include_bytes!("../../inku-onpu-compose/tests/fixtures/reference/work.json");
        let answer: serde_json::Value =
            serde_json::from_slice(&onpu_from_work(work.to_vec())).expect("JSON answer");
        assert_eq!(answer["schema"], "inku.onpu.v1");
        // I-778's position-independent seed, also pinned by the reference work.
        assert_eq!(answer["seed"], "4587330403950937615");
        let refused: serde_json::Value =
            serde_json::from_slice(&onpu_from_work(b"[]".to_vec())).expect("JSON answer");
        assert_eq!(refused["error"], "invalid_onpu_input");
    }

    #[test]
    fn saved_render_refusal_codes_match_the_shared_fixture_and_the_source() {
        let fixture: Vec<String> = serde_json::from_str(include_str!(
            "../../../../fixtures/render-refusal-codes.json"
        ))
        .expect("fixture is a list of codes");
        assert_eq!(fixture, SAVED_RENDER_REFUSAL_CODES);

        // Every code the source can produce is in the list: the match arms of
        // `saved_render_error_code` and each direct `refusal(..)` call.
        let source = include_str!("lib.rs");
        let body = source
            .split("fn saved_render_error_code")
            .nth(1)
            .and_then(|rest| rest.split("\n}\n").next())
            .expect("the code mapping is in this file");
        let mut produced: Vec<&str> = body.split('"').skip(1).step_by(2).collect();
        for marker in ["refusal(\"", "saved_render_refusal(\""] {
            for piece in source.split(marker).skip(1) {
                produced.push(piece.split('"').next().unwrap());
            }
        }
        for code in produced {
            assert!(
                SAVED_RENDER_REFUSAL_CODES.contains(&code) || code.is_empty() || code.contains(' '),
                "{code} is not in SAVED_RENDER_REFUSAL_CODES"
            );
        }
        for code in SAVED_RENDER_REFUSAL_CODES {
            assert!(
                source.matches(&format!("\"{code}\"")).count() >= 2,
                "{code}"
            );
        }
    }

    #[test]
    fn run_progress_refuses_unreadable_snapshot_at_binding_boundary() {
        assert_eq!(
            run_progress(b"invalid".to_vec()),
            br#"{"error":"invalid_snapshot"}"#
        );
    }

    fn small_saved_input() -> Vec<u8> {
        let budget = inku_score::ResourceBudget {
            maximum: inku_score::ResourceDemand {
                primitive_marks: 400,
                object_templates: 64,
                ..inku_score::ResourceDemand::default()
            },
        };
        serde_json::to_vec(&serde_json::json!({
            "request": {
                "score": {"version": "0.12.0", "instructions": [{"primitive": "circle",
                    "center": [0.5, 0.5], "radius": 0.05}]},
                "options": {"resolved_color_map": {}, "catalog_id": null,
                    "canvas": {"width": 1000.0, "height": 1000.0},
                    "canvas_aspect_id": "square", "svg_profile": "display",
                    "render_seed": 7, "composition_seed": null, "wild": false},
            },
            "hard_policy": inku_score::HardResourcePolicy { identity: "test".to_owned(), budget },
            "operational_budget": inku_score::OperationalResourceBudget(budget),
            "clip": {"tolerance_pixels": 0.1, "max_nodes": "1000", "max_path_elements": "1000",
                "max_flattened_points": "1000", "max_work": "1000", "max_output_vertices": "1000"},
        }))
        .unwrap()
    }

    #[test]
    fn svg_limit_saved_transport_keeps_old_svg_and_metadata() {
        let input = small_saved_input();
        let old = render_saved(input.clone());
        let old_value: serde_json::Value = serde_json::from_slice(&old).unwrap();
        assert!(old_value.get("error").is_none(), "{old_value}");
        let NativeSvgOutput {
            json_bytes: bytes,
            svg,
        } = render_saved_svg_limited(input, 32 << 20);
        let mut separated: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(separated["svg"], "");
        assert_eq!(svg.as_deref(), old_value["svg"].as_str());
        separated["svg"] = serde_json::json!(svg.unwrap());
        assert_eq!(separated, old_value);
    }

    #[test]
    fn saved_layers_split_the_picture_and_refuse_as_a_saved_render_does() {
        let mut render: serde_json::Value = serde_json::from_slice(&small_saved_input()).unwrap();
        let circle =
            |x: f64| serde_json::json!({"primitive": "circle", "center": [x, 0.5], "radius": 0.05});
        render["request"]["score"]["instructions"] =
            serde_json::json!([circle(0.2), circle(0.5), circle(0.8)]);
        let ask = |held: &[usize], limit: u64| {
            let input = serde_json::json!({"render": render, "held": held});
            render_saved_layers(serde_json::to_vec(&input).unwrap(), limit)
        };
        let layers = ask(&[1], 32 << 20);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&layers.json_bytes).unwrap(),
            serde_json::json!({"schema": "inku.saved-layers.v1", "outcome": "ok"})
        );
        // The marks of the three, in order, are the whole picture's marks.
        let marks = |svg: &Option<String>| {
            let (_, content) = svg
                .as_deref()
                .unwrap()
                .split_once("<g id=\"layer_10_content\"")
                .unwrap();
            let (_, marks) = content.split_once('>').unwrap();
            marks.strip_suffix("</g></svg>").unwrap().to_owned()
        };
        let whole = render_saved_svg_limited(serde_json::to_vec(&render).unwrap(), 32 << 20).svg;
        let parts = [&layers.below, &layers.held, &layers.above].map(marks);
        assert!(parts.iter().all(|part| !part.is_empty()));
        assert_eq!(parts.concat(), marks(&whole));
        let background = |svg: &Option<String>| svg.as_deref().unwrap().matches("<rect").count();
        assert_eq!(background(&layers.below), background(&whole));
        assert_eq!(background(&layers.held), 0);
        assert_eq!(background(&layers.above), 0);
        // Nothing is painted after the last instruction.
        assert!(ask(&[2], 32 << 20).above.is_none());
        for (refused, code) in [
            (ask(&[1], 0), "invalid_svg_limit"),
            (ask(&[1], 10), "svg_output_too_large"),
            (ask(&[3], 32 << 20), "invalid_saved_performance"),
            (
                render_saved_layers(b"{".to_vec(), 32 << 20),
                "invalid_saved_performance",
            ),
        ] {
            let answer: serde_json::Value = serde_json::from_slice(&refused.json_bytes).unwrap();
            assert_eq!(answer["error"], code);
            assert!(refused.below.is_none() && refused.held.is_none() && refused.above.is_none());
        }
    }

    #[test]
    fn svg_limit_native_entries_reject_unbounded_allowances_without_svg() {
        for limit in [0, inku_svg_raster::MAX_SVG_BYTES as u64 + 1, u64::MAX] {
            let outputs = [render_saved_svg_limited(vec![], limit)];
            for output in outputs {
                assert!(output.svg.is_none());
                let value: serde_json::Value = serde_json::from_slice(&output.json_bytes).unwrap();
                assert_eq!(value["error"], "invalid_svg_limit");
            }
        }
    }

    #[test]
    fn svg_limit_saved_metadata_cap_excludes_svg_and_still_refuses_metadata() {
        let old = render_saved(small_saved_input());
        let mut output: inku_render::types::RenderOutput = serde_json::from_slice(&old).unwrap();
        let raw = "<svg data-x=\"\\\">\n墨\u{0000}</svg>".repeat(32);
        output.svg = raw.clone();
        let (bytes, svg) = separated_saved_output(output.clone(), MAX_SAVED_RENDER_METADATA_BYTES);
        assert_eq!(svg.as_deref(), Some(raw.as_str()));
        assert!(serde_json::to_vec(&output).unwrap().len() > bytes.len() + raw.len());
        assert_eq!(
            separated_saved_output(output.clone(), bytes.len()).1,
            Some(raw)
        );
        let (error, svg) = separated_saved_output(output, bytes.len() - 1);
        assert_eq!(svg, None);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&error).unwrap()["error"],
            "invalid_saved_performance"
        );
        let (error, svg) = render_saved_with_svg_limit(b"{".to_vec(), 32 << 20);
        assert_eq!(svg, None);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&error).unwrap()["error"],
            "invalid_saved_performance"
        );
    }

    #[test]
    fn a_saved_render_refusal_names_its_reason() {
        // One code for every refusal left the host unable to tell a mark too
        // large from a budget exceeded or unreadable input.
        let budget = inku_score::ResourceBudget {
            maximum: inku_score::ResourceDemand {
                primitive_marks: 400,
                object_templates: 64,
                ..inku_score::ResourceDemand::default()
            },
        };
        let input = serde_json::json!({
            "request": {
                "score": {"version": "0.12.0", "instructions": [{"primitive": "circle",
                    "center": [0.5, 0.5], "radius": 10, "surface": {"texture": "wash"}}]},
                "options": {"resolved_color_map": {}, "catalog_id": null,
                    "canvas": {"width": 1000.0, "height": 1000.0},
                    "canvas_aspect_id": "square", "svg_profile": "display",
                    "render_seed": 7, "composition_seed": null, "wild": false},
            },
            "hard_policy": inku_score::HardResourcePolicy { identity: "test".to_owned(), budget },
            "operational_budget": inku_score::OperationalResourceBudget(budget),
            "clip": {"tolerance_pixels": 0.1, "max_nodes": "1000", "max_path_elements": "1000",
                "max_flattened_points": "1000", "max_work": "1000", "max_output_vertices": "1000"},
        });
        let refusal = |bytes: Vec<u8>| {
            let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            value["error"].as_str().unwrap_or("drawn").to_owned()
        };
        assert_eq!(
            refusal(render_saved(serde_json::to_vec(&input).unwrap())),
            "mark_too_large"
        );
        assert_eq!(
            refusal(render_saved(b"{".to_vec())),
            "invalid_saved_performance"
        );
    }
}

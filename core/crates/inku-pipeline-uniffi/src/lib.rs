//! UniFFI bindings for the shared application rules and pipeline.
#[cfg(feature = "display")]
mod display;
mod onpu;
mod raster;
#[cfg(feature = "display")]
pub use display::{
    DisplayComposite, DisplayFailure, DisplayImage, DisplayLayout, DisplayRect, DisplayRegion,
    DisplayRewrites, DisplayScene, display_api_version, display_detail_region, display_layout,
    display_tiles, prepare_display_scene,
};
pub use inku_app_logic::{
    SAVED_WORK_CONTEXT_SCHEMA, ddl_title_lines, description_hash, description_label_spans,
    description_rewords, description_source_labels, description_without_labels,
    image_review_svg_bytes, line_animation_bytes, pipeline_description, provider_attempt_bytes,
    render_saved_with_svg_limit, run_progress_bytes, saved_work_bytes, step_bytes,
    without_ddl_title_lines, work_title, workpack_encode_line_bytes, workpack_encode_line_json,
    workpack_read_line_bytes,
};
pub use onpu::OnpuSynth;
pub use raster::{
    RasterFailure, RasterFonts, RasterFrame, RasterScene, prepare_raster_fonts,
    prepare_raster_scene, raster_api_version, rasterize_svg,
};
uniffi::setup_scaffolding!();
#[derive(Debug, uniffi::Error)]
pub enum CoreCallFailure {
    InternalInvariant,
    InvalidOnpu { reason: String },
}
impl std::fmt::Display for CoreCallFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InternalInvariant => f.write_str("the core call panicked"),
            Self::InvalidOnpu { reason } => f.write_str(reason),
        }
    }
}
impl std::error::Error for CoreCallFailure {}
#[derive(uniffi::Record)]
pub struct NativeSvgOutput {
    pub json_bytes: Vec<u8>,
    pub svg: Option<String>,
}
impl From<inku_app_logic::NativeSvgOutput> for NativeSvgOutput {
    fn from(value: inku_app_logic::NativeSvgOutput) -> Self {
        Self {
            json_bytes: value.json_bytes,
            svg: value.svg,
        }
    }
}
#[derive(uniffi::Record)]
pub struct NativeSavedLayers {
    pub json_bytes: Vec<u8>,
    pub below: Option<String>,
    pub held: Option<String>,
    pub above: Option<String>,
}
impl From<inku_app_logic::NativeSavedLayers> for NativeSavedLayers {
    fn from(value: inku_app_logic::NativeSavedLayers) -> Self {
        Self {
            json_bytes: value.json_bytes,
            below: value.below,
            held: value.held,
            above: value.above,
        }
    }
}
#[derive(uniffi::Record)]
pub struct WorkpackLineOutput {
    pub line: Option<Vec<u8>>,
    pub error: Option<Vec<u8>>,
}
impl From<inku_app_logic::WorkpackLineOutput> for WorkpackLineOutput {
    fn from(value: inku_app_logic::WorkpackLineOutput) -> Self {
        Self {
            line: value.line,
            error: value.error,
        }
    }
}
#[uniffi::export]
pub fn step(snapshot_bytes: Vec<u8>, input_envelope_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::step(snapshot_bytes, input_envelope_bytes)
}
#[uniffi::export]
pub fn provider_attempt(snapshot_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::provider_attempt(snapshot_bytes)
}
#[uniffi::export]
pub fn run_progress(snapshot_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::run_progress(snapshot_bytes)
}
#[uniffi::export]
pub fn recompose(input_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::recompose(input_bytes)
}
#[uniffi::export]
pub fn placement_states(input_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::placement_states(input_bytes)
}
#[uniffi::export]
pub fn placement_rewrite(input_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::placement_rewrite(input_bytes)
}
#[uniffi::export]
pub fn composition_ranges() -> String {
    inku_app_logic::composition_ranges()
}
#[uniffi::export]
pub fn composition_names() -> String {
    inku_app_logic::composition_names()
}
#[uniffi::export]
pub fn composition_rules(input_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::composition_rules(input_bytes)
}
#[uniffi::export]
pub fn description_groups(input_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::description_groups(input_bytes)
}
#[uniffi::export]
pub fn lineage_generations(input_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::lineage_generations(input_bytes)
}
#[uniffi::export]
pub fn workpack_read_line(line: Vec<u8>, line_number: u64) -> Vec<u8> {
    inku_app_logic::workpack_read_line(line, line_number)
}
#[uniffi::export]
pub fn workpack_plan(request: Vec<u8>) -> Vec<u8> {
    inku_app_logic::workpack_plan(request)
}
#[uniffi::export]
pub fn workpack_encode_line(request: Vec<u8>) -> WorkpackLineOutput {
    inku_app_logic::workpack_encode_line(request).into()
}
#[uniffi::export]
pub fn saved_variants(input_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::saved_variants(input_bytes)
}
#[uniffi::export]
pub fn chunk_moves(input_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::chunk_moves(input_bytes)
}
#[uniffi::export]
pub fn composition_theses(input_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::composition_theses(input_bytes)
}
#[uniffi::export]
pub fn provider_wire(input_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::provider_wire(input_bytes)
}
#[uniffi::export]
pub fn model_catalog(input_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::model_catalog(input_bytes)
}
#[uniffi::export]
pub fn provider_admission(input_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::provider_admission(input_bytes)
}
#[uniffi::export]
pub fn image_input_policy() -> String {
    inku_app_logic::image_input_policy()
}
#[uniffi::export]
pub fn image_canvas(input_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::image_canvas(input_bytes)
}
#[uniffi::export]
pub fn image_review_svg(snapshot_bytes: Vec<u8>, request_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::image_review_svg(snapshot_bytes, request_bytes)
}
#[uniffi::export]
pub fn ddl3d_snapshot(input_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::ddl3d_snapshot(input_bytes)
}
#[uniffi::export(name = "description_hash")]
pub fn description_hash_export(text: String) -> Result<String, CoreCallFailure> {
    inku_app_logic::description_hash_export(text).map_err(|_| CoreCallFailure::InternalInvariant)
}
#[uniffi::export]
pub fn render_hash(item_json: String) -> Option<String> {
    inku_app_logic::render_hash(item_json)
}
#[uniffi::export]
pub fn canonical_json(value_json: String) -> Option<String> {
    inku_app_logic::canonical_json(value_json)
}
#[uniffi::export]
pub fn resolve_instruction_language(
    text: String,
    requested: Option<String>,
    fallback: String,
) -> Option<String> {
    inku_app_logic::resolve_instruction_language(text, requested, fallback)
}
#[uniffi::export]
pub fn normalize_instruction_language(
    value: Option<String>,
    default_language: String,
) -> Option<String> {
    inku_app_logic::normalize_instruction_language(value, default_language)
}
#[uniffi::export(name = "description_without_labels")]
pub fn description_without_labels_export(text: String) -> Result<String, CoreCallFailure> {
    inku_app_logic::description_without_labels_export(text)
        .map_err(|_| CoreCallFailure::InternalInvariant)
}
#[uniffi::export(name = "work_title")]
pub fn work_title_export(text: String) -> Result<String, CoreCallFailure> {
    inku_app_logic::work_title_export(text).map_err(|_| CoreCallFailure::InternalInvariant)
}
#[uniffi::export(name = "description_label_spans")]
pub fn description_label_spans_export(text: String) -> Result<String, CoreCallFailure> {
    inku_app_logic::description_label_spans_export(text)
        .map_err(|_| CoreCallFailure::InternalInvariant)
}
#[uniffi::export(name = "ddl_title_lines")]
pub fn ddl_title_lines_export(source: String) -> Result<String, CoreCallFailure> {
    inku_app_logic::ddl_title_lines_export(source).map_err(|_| CoreCallFailure::InternalInvariant)
}
#[uniffi::export(name = "without_ddl_title_lines")]
pub fn without_ddl_title_lines_export(source: String) -> Result<String, CoreCallFailure> {
    inku_app_logic::without_ddl_title_lines_export(source)
        .map_err(|_| CoreCallFailure::InternalInvariant)
}
#[uniffi::export(name = "description_source_labels")]
pub fn description_source_labels_export(text: String) -> Result<String, CoreCallFailure> {
    inku_app_logic::description_source_labels_export(text)
        .map_err(|_| CoreCallFailure::InternalInvariant)
}
#[uniffi::export(name = "description_rewords")]
pub fn description_rewords_export(
    text: String,
    description: String,
) -> Result<bool, CoreCallFailure> {
    inku_app_logic::description_rewords_export(text, description)
        .map_err(|_| CoreCallFailure::InternalInvariant)
}
#[uniffi::export]
pub fn version_report() -> String {
    inku_app_logic::version_report()
}
#[uniffi::export]
pub fn score_version() -> String {
    inku_app_logic::score_version()
}
#[uniffi::export]
pub fn onpu_engine_version() -> String {
    inku_app_logic::onpu_engine_version()
}
#[uniffi::export]
pub fn canvas_registry() -> String {
    inku_app_logic::canvas_registry()
}
#[uniffi::export]
pub fn resolve_palette(input_bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::resolve_palette(input_bytes)
}
#[uniffi::export]
pub fn render_saved_svg_limited(input_bytes: Vec<u8>, max_svg_bytes: u64) -> NativeSvgOutput {
    inku_app_logic::render_saved_svg_limited(input_bytes, max_svg_bytes).into()
}
#[uniffi::export]
pub fn render_saved_layers(input_bytes: Vec<u8>, max_svg_bytes: u64) -> NativeSavedLayers {
    inku_app_logic::render_saved_layers(input_bytes, max_svg_bytes).into()
}

macro_rules! bytes_exports { ($($name:ident),* $(,)?) => { $(#[uniffi::export] pub fn $name(input_bytes: Vec<u8>) -> Vec<u8> { inku_app_logic::$name(input_bytes) })* }; }
bytes_exports!(
    saved_work,
    resolve_macro_catalog,
    explain_plugin_diagnostics,
    migrate_plugin_names,
    plugin_package,
    migrate_saijiki_v1,
    migrate_saijiki_v2,
    migrate_saijiki_v3,
    migrate_saijiki_v4,
    line_animation,
    onpu_from_work,
    compile_document
);

#[cfg(test)]
mod saved_context_compact_tests {
    #[test]
    fn compact_reaches_saved_work_export() {
        assert_eq!(
            super::saved_work(
                include_bytes!(
                    "../../../../persistence/fixtures/saved-context/v2-compact.request.json"
                )
                .to_vec()
            ),
            include_bytes!("../../../../persistence/fixtures/saved-context/v2-compact.answer.json")
        );
    }
}
#[uniffi::export]
pub fn plugin_calls(bytes: Vec<u8>) -> Vec<u8> {
    inku_app_logic::plugin_calls(bytes)
}
#[uniffi::export]
pub fn compile_and_render_svg_limited(input_bytes: Vec<u8>, max_svg_bytes: u64) -> NativeSvgOutput {
    inku_app_logic::compile_and_render_svg_limited(input_bytes, max_svg_bytes).into()
}
#[cfg(not(target_os = "android"))]
#[uniffi::export]
pub fn count_description_meter(
    text: String,
    language_code: String,
    dictionary_directory: String,
) -> Vec<u8> {
    inku_app_logic::count_description_meter(text, language_code, dictionary_directory)
}

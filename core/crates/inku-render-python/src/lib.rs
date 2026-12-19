//! Thin CPython binding for the platform-independent render core.
//!
//! Every call that renders, compiles or advances the pipeline detaches from
//! the interpreter while Rust works. The server runs these calls on worker
//! threads; holding the GIL there stopped every other Python thread, including
//! the one serving HTTP, for the whole render. Shared font databases are
//! immutable after loading and their cache is synchronized across threads.

use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};
use serde::Deserialize;

fn catch_python_panic<T>(action: impl FnOnce() -> PyResult<T>) -> PyResult<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(action)).unwrap_or_else(|_| {
        Err(PyRuntimeError::new_err(
            "native Rust panic at Python boundary",
        ))
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RenderResources {
    hard_policy: inku_score::HardResourcePolicy,
    operational_budget: inku_score::OperationalResourceBudget,
    clip_policy: ClipPolicy,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClipPolicy {
    tolerance_pixels: f64,
    max_nodes: usize,
    max_path_elements: usize,
    max_flattened_points: usize,
    max_work: usize,
    max_output_vertices: usize,
}

impl ClipPolicy {
    fn resolve(self) -> PyResult<inku_render::render::CompatFillClipPolicy> {
        if !self.tolerance_pixels.is_finite() || self.tolerance_pixels <= 0.0 {
            return Err(PyValueError::new_err(
                "invalid render resources: clip_policy tolerance_pixels must be finite and positive",
            ));
        }
        Ok(inku_render::render::CompatFillClipPolicy {
            tolerance_pixels: self.tolerance_pixels,
            limits: inku_render::compat_clip::ClipLimits {
                max_nodes: self.max_nodes,
                max_path_elements: self.max_path_elements,
                max_flattened_points: self.max_flattened_points,
                max_work: self.max_work,
                max_output_vertices: self.max_output_vertices,
            },
        })
    }
}

#[pyfunction]
fn core_api_version() -> PyResult<&'static str> {
    catch_python_panic(|| Ok(inku_render::core_api_version()))
}

#[pyfunction]
fn score_version() -> PyResult<&'static str> {
    catch_python_panic(|| Ok(inku_score::ScoreEdition::LATEST.as_str()))
}

#[pyfunction]
fn onpu_engine_version() -> PyResult<String> {
    catch_python_panic(|| Ok(inku_app_logic::onpu_engine_version()))
}

#[pyfunction]
fn render_engine_id() -> PyResult<&'static str> {
    catch_python_panic(|| Ok(inku_render::render_engine_identity().0))
}

#[pyfunction]
fn render_engine_version() -> PyResult<&'static str> {
    catch_python_panic(|| Ok(inku_render::render_engine_identity().1))
}

#[pyfunction]
fn default_color_map_json() -> PyResult<String> {
    catch_python_panic(|| {
        serde_json::to_string(&inku_render::palette::default_color_map()).map_err(|error| {
            PyValueError::new_err(format!("default color map serialization failed: {error}"))
        })
    })
}

#[pyfunction]
fn renderer_reference_json() -> PyResult<String> {
    catch_python_panic(|| {
        serde_json::to_string(&inku_render::reference::renderer_reference()).map_err(|error| {
            PyValueError::new_err(format!("renderer reference serialization failed: {error}"))
        })
    })
}

/// Render one canonical coarse request and return SVG plus JSON metadata.
#[pyfunction]
fn render(py: Python<'_>, request_json: &str) -> PyResult<(String, String)> {
    catch_python_panic(|| {
        py.detach(|| {
            let request = serde_json::from_str(request_json).map_err(|error| {
                PyValueError::new_err(format!("invalid render request: {error}"))
            })?;
            let output = inku_render::render::render(request)
                .map_err(|error| PyValueError::new_err(format!("render failed: {error}")))?;
            let metadata = serde_json::to_string(&output.metadata).map_err(|error| {
                PyValueError::new_err(format!("metadata serialization failed: {error}"))
            })?;
            Ok((output.svg, metadata))
        })
    })
}

/// Render with a final SVG byte ceiling and an intermediate allowance.
#[pyfunction]
fn render_with_svg_limit(
    py: Python<'_>,
    request_json: &str,
    max_svg_bytes: usize,
) -> PyResult<(String, String)> {
    if max_svg_bytes == 0 || max_svg_bytes > inku_svg_raster::MAX_SVG_BYTES {
        return Err(PyValueError::new_err("invalid SVG byte allowance"));
    }
    catch_python_panic(|| {
        py.detach(|| {
            let request = serde_json::from_str(request_json).map_err(|error| {
                PyValueError::new_err(format!("invalid render request: {error}"))
            })?;
            let output = inku_render::render::render_with_svg_limit(request, max_svg_bytes)
                .map_err(|error| {
                    PyValueError::new_err(
                        inku_render::render::svg_limit_refusal(&error)
                            .map(|value| value.to_string())
                            .unwrap_or_else(|| format!("render failed: {error}")),
                    )
                })?;
            let metadata = serde_json::to_string(&output.metadata).map_err(|error| {
                PyValueError::new_err(format!("metadata serialization failed: {error}"))
            })?;
            Ok((output.svg, metadata))
        })
    })
}

/// Render one canonical coarse request under independent caller-owned resource authority.
#[pyfunction]
fn render_with_resources(
    py: Python<'_>,
    request_json: &str,
    resources_json: &str,
) -> PyResult<(String, String)> {
    catch_python_panic(|| {
        py.detach(|| {
            let request = serde_json::from_str(request_json).map_err(|error| {
                PyValueError::new_err(format!("invalid render request: {error}"))
            })?;
            let resources: RenderResources =
                serde_json::from_str(resources_json).map_err(|error| {
                    PyValueError::new_err(format!("invalid render resources: {error}"))
                })?;
            let clip_policy = resources.clip_policy.resolve()?;
            let output = inku_render::render::render_with_resources(
                request,
                &resources.hard_policy,
                resources.operational_budget,
                clip_policy,
            )
            .map_err(|error| PyValueError::new_err(format!("render failed: {error}")))?;
            let metadata = serde_json::to_string(&output.metadata).map_err(|error| {
                PyValueError::new_err(format!("metadata serialization failed: {error}"))
            })?;
            Ok((output.svg, metadata))
        })
    })
}

/// Report the shared pipeline binding and byte-protocol versions.
#[pyfunction]
fn pipeline_version_report() -> PyResult<String> {
    catch_python_panic(|| Ok(inku_app_logic::version_report()))
}

/// Produce line animation frames through the same byte boundary as UniFFI.
#[pyfunction]
fn pipeline_line_animation<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes();
            let output = py.detach(|| inku_app_logic::line_animation_bytes(input));
            PyBytes::new(py, &output)
        })
    })
}

/// Share the canonical canvas registry with the Python host.
#[pyfunction]
fn pipeline_canvas_registry() -> PyResult<String> {
    catch_python_panic(|| Ok(inku_app_logic::canvas_registry()))
}

/// Advance one pipeline execution through the same owned byte boundary as Android.
#[pyfunction]
fn pipeline_step<'py>(
    py: Python<'py>,
    snapshot_bytes: &Bound<'py, PyBytes>,
    input_envelope_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let snapshot = snapshot_bytes.as_bytes();
            let input_envelope = input_envelope_bytes.as_bytes();
            let output = py.detach(|| inku_app_logic::step_bytes(snapshot, input_envelope));
            PyBytes::new(py, &output)
        })
    })
}

/// Report the provider attempt in flight for a stored pipeline snapshot.
#[pyfunction]
fn pipeline_provider_attempt<'py>(
    py: Python<'py>,
    snapshot_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let snapshot = snapshot_bytes.as_bytes();
            let output = py.detach(|| inku_app_logic::provider_attempt_bytes(snapshot));
            PyBytes::new(py, &output)
        })
    })
}

/// Read structured progress for a saved pipeline snapshot.
#[pyfunction]
fn pipeline_run_progress<'py>(
    py: Python<'py>,
    snapshot_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let snapshot = snapshot_bytes.as_bytes();
            let output = py.detach(|| inku_app_logic::run_progress_bytes(snapshot));
            PyBytes::new(py, &output)
        })
    })
}

#[pyfunction]
fn pipeline_resolve_palette<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::resolve_palette(input));
            PyBytes::new(py, &output)
        })
    })
}

#[pyfunction]
fn pipeline_resolve_macro_catalog<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::resolve_macro_catalog(input));
            PyBytes::new(py, &output)
        })
    })
}

#[pyfunction]
fn pipeline_migrate_plugin_names<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::migrate_plugin_names(input));
            PyBytes::new(py, &output)
        })
    })
}

#[pyfunction]
fn pipeline_explain_plugin_diagnostics<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::explain_plugin_diagnostics(input));
            PyBytes::new(py, &output)
        })
    })
}

#[pyfunction]
fn pipeline_plugin_calls<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::plugin_calls(input));
            PyBytes::new(py, &output)
        })
    })
}

#[pyfunction]
fn pipeline_render_saved<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::render_saved(input));
            PyBytes::new(py, &output)
        })
    })
}

#[pyfunction]
fn pipeline_render_saved_with_svg_limit<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
    max_svg_bytes: usize,
) -> PyResult<(Bound<'py, PyBytes>, Option<String>)> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let (output, svg) =
                py.detach(|| inku_app_logic::render_saved_with_svg_limit(input, max_svg_bytes));
            (PyBytes::new(py, &output), svg)
        })
    })
}

/// The Onpu (音譜) of a saved work: the `render_saved` input with the work's
/// `ddl` and `language` → the Onpu JSON, or `{"error": code, "message": …}`.
#[pyfunction]
fn onpu_from_work<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::onpu_from_work(input));
            PyBytes::new(py, &output)
        })
    })
}

/// Migrate one saved Saijiki v1 unit (a document and its definitions) for a one-time host migration.
#[pyfunction]
fn pipeline_migrate_saijiki_v1<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::migrate_saijiki_v1(input));
            PyBytes::new(py, &output)
        })
    })
}

/// Migrate one saved Saijiki v2 unit (a document and its definitions) for a one-time host
/// migration (the touch reorganisation, 2026-10-31).
#[pyfunction]
fn pipeline_migrate_saijiki_v2<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::migrate_saijiki_v2(input));
            PyBytes::new(py, &output)
        })
    })
}

/// Migrate one saved Saijiki v3 unit (a document and its definitions) for a one-time host
/// migration (Saijiki v4, 2026-11-17).
#[pyfunction]
fn pipeline_migrate_saijiki_v3<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::migrate_saijiki_v3(input));
            PyBytes::new(py, &output)
        })
    })
}

/// Move a saved Saijiki v4 unit to v5.
#[pyfunction]
fn pipeline_migrate_saijiki_v4<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::migrate_saijiki_v4(input));
            PyBytes::new(py, &output)
        })
    })
}

/// Another composition read from a work's visible instructions (draw-system05).
#[pyfunction]
fn pipeline_recompose<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::recompose(input));
            PyBytes::new(py, &output)
        })
    })
}

/// Another touch written into a work's visible instructions (the author, 2026-10-14).
#[pyfunction]
fn pipeline_retouch<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::retouch(input));
            PyBytes::new(py, &output)
        })
    })
}

/// The ranges the composition writes by name, for the host's display (draw-system05).
#[pyfunction]
fn pipeline_composition_ranges() -> PyResult<String> {
    catch_python_panic(|| Ok(inku_app_logic::composition_ranges()))
}

/// The states of a work's completion ranges, for the instruction editor (A3).
#[pyfunction]
fn pipeline_completion_range_states<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::completion_range_states(input));
            PyBytes::new(py, &output)
        })
    })
}
#[pyfunction]
fn pipeline_placement_states<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::placement_states(input));
            PyBytes::new(py, &output)
        })
    })
}
#[pyfunction]
fn pipeline_placement_rewrite<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::placement_rewrite(input));
            PyBytes::new(py, &output)
        })
    })
}

/// The saved-Score refinements (touches, support, color arrangement) from the shared core.
#[pyfunction]
fn pipeline_saved_variants<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::saved_variants(input));
            PyBytes::new(py, &output)
        })
    })
}

/// The shared core's chunk units, boxes, and author-directed placement.
#[pyfunction]
fn pipeline_chunk_moves<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::chunk_moves(input));
            PyBytes::new(py, &output)
        })
    })
}

/// Composition ancestry and derivation metadata.
#[pyfunction]
fn pipeline_composition_rules<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        let input = input_bytes.as_bytes().to_vec();
        let output = py.detach(|| inku_app_logic::composition_rules(input));
        Ok(PyBytes::new(py, &output))
    })
}

/// Group visible saved works by description.
#[pyfunction]
fn pipeline_description_groups<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        let input = input_bytes.as_bytes().to_vec();
        let output = py.detach(|| inku_app_logic::description_groups(input));
        Ok(PyBytes::new(py, &output))
    })
}

#[pyfunction]
fn pipeline_lineage_generations<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        let input = input_bytes.as_bytes().to_vec();
        let output = py.detach(|| inku_app_logic::lineage_generations(input));
        Ok(PyBytes::new(py, &output))
    })
}

/// The saved work context and work pack conversions (`persistence/saved-work-context.md`).
#[pyfunction]
fn pipeline_saved_work<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        let input = input_bytes.as_bytes().to_vec();
        let output = py.detach(|| inku_app_logic::saved_work(input));
        Ok(PyBytes::new(py, &output))
    })
}

#[pyfunction]
fn pipeline_workpack_read_line<'py>(
    py: Python<'py>,
    line: &Bound<'py, PyBytes>,
    line_number: u64,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        let line = line.as_bytes();
        let output = py.detach(|| inku_app_logic::workpack_read_line_bytes(line, line_number));
        Ok(PyBytes::new(py, &output))
    })
}

#[pyfunction]
fn pipeline_workpack_plan<'py>(
    py: Python<'py>,
    request: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        let request = request.as_bytes().to_vec();
        let output = py.detach(|| inku_app_logic::workpack_plan(request));
        Ok(PyBytes::new(py, &output))
    })
}

#[pyfunction]
fn pipeline_workpack_encode_line<'py>(
    py: Python<'py>,
    request: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyDict>> {
    catch_python_panic(|| {
        let request = request.as_bytes();
        let output = py.detach(|| inku_app_logic::workpack_encode_line_bytes(request));
        let record = PyDict::new(py);
        record.set_item(
            "line",
            output.line.as_deref().map(|line| PyBytes::new(py, line)),
        )?;
        record.set_item(
            "error",
            output.error.as_deref().map(|error| PyBytes::new(py, error)),
        )?;
        Ok(record)
    })
}

/// The composition's theses to choose from (step 4): request, answer.
#[pyfunction]
fn pipeline_composition_theses<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::composition_theses(input));
            PyBytes::new(py, &output)
        })
    })
}

/// Inspect plugin packages through the shared host-neutral JSON boundary.
#[pyfunction]
fn pipeline_plugin_package(py: Python<'_>, input_bytes: &Bound<'_, PyBytes>) -> PyResult<String> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::plugin_package(input));
            String::from_utf8(output).expect("plugin package output is UTF-8 JSON")
        })
    })
}

/// A provider request's bytes and what its answer says, from the shared core.
#[pyfunction]
fn pipeline_provider_wire<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::provider_wire(input));
            PyBytes::new(py, &output)
        })
    })
}

#[pyfunction]
fn pipeline_model_catalog<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::model_catalog(input));
            PyBytes::new(py, &output)
        })
    })
}

#[pyfunction]
fn pipeline_provider_admission<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::provider_admission(input));
            PyBytes::new(py, &output)
        })
    })
}

/// How a host prepares the image a work is written from (`inku.image-input-policy.v1`).
#[pyfunction]
fn pipeline_image_input_policy() -> PyResult<String> {
    catch_python_panic(|| Ok(inku_app_logic::image_input_policy()))
}

/// The size to send an image at, the ratio its DDL declares and the nearest paper.
#[pyfunction]
fn pipeline_image_canvas<'py>(
    py: Python<'py>,
    input_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let input = input_bytes.as_bytes().to_vec();
            let output = py.detach(|| inku_app_logic::image_canvas(input));
            PyBytes::new(py, &output)
        })
    })
}

/// The SVG of the written DDL a host shows beside the image (`draw_image_review`).
#[pyfunction]
fn pipeline_image_review_svg<'py>(
    py: Python<'py>,
    snapshot_bytes: &Bound<'py, PyBytes>,
    request_bytes: &Bound<'py, PyBytes>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        Ok({
            let snapshot = snapshot_bytes.as_bytes();
            let request = request_bytes.as_bytes();
            let output = py.detach(|| inku_app_logic::image_review_svg_bytes(snapshot, request));
            PyBytes::new(py, &output)
        })
    })
}

/// A description's identity `dh1` (`identity.description_hash`), from the shared core.
#[pyfunction]
fn pipeline_description_hash(text: &str) -> PyResult<String> {
    catch_python_panic(|| Ok(inku_app_logic::description_hash(text.to_owned())))
}

/// A history item's render identity `rh3`, or `None` when the item JSON is not an object.
#[pyfunction]
fn pipeline_render_hash(item_json: &str) -> PyResult<Option<String>> {
    catch_python_panic(|| Ok(inku_app_logic::render_hash(item_json.to_owned())))
}

/// The canonical JSON Server hashes, or `None` when the text is not JSON.
#[pyfunction]
fn pipeline_canonical_json(value_json: &str) -> PyResult<Option<String>> {
    catch_python_panic(|| Ok(inku_app_logic::canonical_json(value_json.to_owned())))
}

/// The instruction language for `text`, or `None` for an unsupported request or fallback.
#[pyfunction]
#[pyo3(signature = (text, requested, fallback))]
fn pipeline_resolve_instruction_language(
    text: &str,
    requested: Option<&str>,
    fallback: &str,
) -> PyResult<Option<String>> {
    catch_python_panic(|| {
        Ok({
            inku_app_logic::resolve_instruction_language(
                text.to_owned(),
                requested.map(str::to_owned),
                fallback.to_owned(),
            )
        })
    })
}

/// A requested language code normalized as Python's `(value or default).strip().lower()`.
#[pyfunction]
#[pyo3(signature = (value, default))]
fn pipeline_normalize_instruction_language(
    value: Option<&str>,
    default: &str,
) -> PyResult<Option<String>> {
    catch_python_panic(|| {
        Ok({
            inku_app_logic::normalize_instruction_language(
                value.map(str::to_owned),
                default.to_owned(),
            )
        })
    })
}

/// The description with its labels removed, as every layer reads it.
#[pyfunction]
fn pipeline_description_without_labels(text: &str) -> PyResult<String> {
    catch_python_panic(|| Ok(inku_app_logic::description_without_labels(text.to_owned())))
}

/// The title kept for `text` as JSON: `{"title": "..."}`, `{"title": null}`
/// (no title), or `{"error": "too_long" | "control_character"}`.
#[pyfunction]
fn pipeline_work_title(text: &str) -> PyResult<String> {
    catch_python_panic(|| Ok(inku_app_logic::work_title(text.to_owned())))
}

/// The library's "by description" key (`dg1:…`), or "" when the description
/// has nothing left once labels and whitespace are removed.
#[pyfunction]
fn pipeline_description_group_key(text: &str) -> PyResult<String> {
    catch_python_panic(|| Ok(inku_app_logic::description_group_key(text.to_owned())))
}

#[pyfunction]
fn pipeline_description_source_labels(text: &str) -> PyResult<String> {
    catch_python_panic(|| Ok(inku_app_logic::description_source_labels(text.to_owned())))
}

#[pyfunction]
fn pipeline_description_rewords(text: &str, description: &str) -> PyResult<bool> {
    catch_python_panic(|| {
        Ok(inku_app_logic::description_rewords(
            text.to_owned(),
            description.to_owned(),
        ))
    })
}

/// How the PNG's size follows the request (resvg's command line, as resvg_py
/// does): no width or height keeps the SVG's size, one of them scales the
/// other with the aspect, both fit the picture inside them.
#[derive(Clone, Copy)]
enum FitTo {
    Original,
    Width(u32),
    Height(u32),
    Size(u32, u32),
}

impl FitTo {
    fn fit_to_size(self, size: resvg::tiny_skia::IntSize) -> Option<resvg::tiny_skia::IntSize> {
        match self {
            FitTo::Original => Some(size),
            FitTo::Width(width) => size.scale_to_width(width),
            FitTo::Height(height) => size.scale_to_height(height),
            FitTo::Size(width, height) => {
                resvg::tiny_skia::IntSize::from_wh(width, height).map(|fit| size.scale_to(fit))
            }
        }
    }

    fn fit_to_transform(self, size: resvg::tiny_skia::IntSize) -> resvg::tiny_skia::Transform {
        let from = size.to_size();
        let Some(to) = self.fit_to_size(size).map(|size| size.to_size()) else {
            return resvg::tiny_skia::Transform::default();
        };
        resvg::tiny_skia::Transform::from_scale(
            to.width() / from.width(),
            to.height() / from.height(),
        )
    }
}

#[derive(Eq, Hash, PartialEq)]
struct FontFileKey {
    path: String,
    size: u64,
    modified: std::time::SystemTime,
}

type FontCache =
    std::collections::HashMap<Vec<FontFileKey>, std::sync::Arc<resvg::usvg::fontdb::Database>>;

static FONT_CACHE: std::sync::OnceLock<std::sync::Mutex<FontCache>> = std::sync::OnceLock::new();

/// One font database per font-file set, reused while the files are unchanged.
/// Only the newest database of a path set is kept: a file that changed leaves
/// no older copy of its set behind.
fn font_database(
    font_files: &[String],
) -> Result<std::sync::Arc<resvg::usvg::fontdb::Database>, String> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    let mut key = Vec::with_capacity(font_files.len());
    for (index, path) in font_files.iter().enumerate() {
        let metadata =
            std::fs::metadata(path).and_then(|metadata| Ok((metadata.len(), metadata.modified()?)));
        let (size, modified) = match metadata {
            Ok(values) => values,
            Err(error) => {
                // Preserve the first read error if an earlier path could not
                // have been read by the original sequential loader.
                for earlier in &font_files[..index] {
                    std::fs::read(earlier)
                        .map_err(|error| format!("font file {earlier}: {error}"))?;
                }
                return Err(format!("font file {path}: {error}"));
            }
        };
        key.push(FontFileKey {
            path: path.clone(),
            size,
            modified,
        });
    }
    let mut cache = FONT_CACHE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(fonts) = cache.get(&key) {
        return Ok(Arc::clone(fonts));
    }
    let mut fonts = resvg::usvg::fontdb::Database::new();
    let mut unchanged = true;
    for (path, expected) in font_files.iter().zip(&key) {
        let data = std::fs::read(path).map_err(|error| format!("font file {path}: {error}"))?;
        let metadata =
            std::fs::metadata(path).map_err(|error| format!("font file {path}: {error}"))?;
        let modified = metadata
            .modified()
            .map_err(|error| format!("font file {path}: {error}"))?;
        unchanged &= metadata.len() == expected.size && modified == expected.modified;
        fonts.load_font_data(data);
    }
    // resvg_py's names on Linux, where the Server runs.
    fonts.set_serif_family("Liberation Serif");
    fonts.set_sans_serif_family("Liberation Sans");
    fonts.set_cursive_family("Comic Neue");
    fonts.set_fantasy_family("Anton");
    fonts.set_monospace_family("Liberation Mono");
    let fonts = Arc::new(fonts);
    if unchanged {
        cache.retain(|old, _| {
            !old.iter()
                .map(|entry| &entry.path)
                .eq(key.iter().map(|entry| &entry.path))
        });
        cache.insert(key, Arc::clone(&fonts));
    }
    Ok(fonts)
}

/// The PNG of `svg`, as resvg_py 0.5.0's `svg_to_bytes` drew it for the Server
/// and the CLI, by the core's vendored resvg (whose displacement follows the
/// specification, `core/vendor/resvg/INKU_PATCHES.md`).
fn png_of(
    svg: &str,
    width: Option<u32>,
    height: Option<u32>,
    font_files: &[String],
) -> Result<Vec<u8>, String> {
    use resvg::{tiny_skia, usvg};
    if svg.len() > inku_svg_raster::MAX_SVG_BYTES {
        return Err("SVG exceeds the byte limit".to_owned());
    }
    let positive = |value: u32, name: &str| {
        if value == 0 {
            Err(format!("{name} must be positive"))
        } else {
            Ok(value)
        }
    };
    let (fit, default_size) = match (width, height) {
        (Some(width), Some(height)) => (
            FitTo::Size(positive(width, "width")?, positive(height, "height")?),
            (width as f32, height as f32),
        ),
        (Some(width), None) => (
            FitTo::Width(positive(width, "width")?),
            (width as f32, 100.0),
        ),
        (None, Some(height)) => (
            FitTo::Height(positive(height, "height")?),
            (100.0, height as f32),
        ),
        (None, None) => (FitTo::Original, (100.0, 100.0)),
    };
    let fonts = font_database(font_files)?;
    // The settings the apps' rasters share (FFI-16, I-732).
    let options = inku_svg_raster::svg_options(
        fonts,
        usvg::Size::from_wh(default_size.0, default_size.1)
            .ok_or_else(|| "invalid size".to_owned())?,
    );
    let tree =
        usvg::Tree::from_str(svg, &options).map_err(|error| format!("invalid SVG: {error}"))?;
    let size = fit
        .fit_to_size(tree.size().to_int_size())
        .ok_or_else(|| "target size is zero".to_owned())?;
    if u64::from(size.width()) * u64::from(size.height()) > 600_000_000 {
        return Err("raster exceeds the pixel limit".to_owned());
    }
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or_else(|| "cannot create pixmap".to_owned())?;
    resvg::render(
        &tree,
        fit.fit_to_transform(tree.size().to_int_size()),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().map_err(|error| error.to_string())
}

/// SVG to PNG bytes for the Server and the CLI (`inku_analysis.rasterizer`),
/// drawn as Android's raster and the screens draw it (the core's vendored
/// resvg). The size follows resvg_py's `svg_to_bytes`: no `width` or `height`
/// keeps the SVG's own size, one of them scales the other with the aspect,
/// both fit the picture inside them. Text uses only `font_files` (the host's
/// bundled faces), never the machine's fonts. A raster image embedded in the
/// SVG (PNG, JPEG) is not decoded; an embedded SVG is drawn.
#[pyfunction]
#[pyo3(signature = (svg, width=None, height=None, font_files=Vec::new()))]
fn svg_to_png<'py>(
    py: Python<'py>,
    svg: &str,
    width: Option<u32>,
    height: Option<u32>,
    font_files: Vec<String>,
) -> PyResult<Bound<'py, PyBytes>> {
    catch_python_panic(|| {
        let svg = svg.to_owned();
        let png = py
            .detach(|| png_of(&svg, width, height, &font_files))
            .map_err(PyValueError::new_err)?;
        Ok(PyBytes::new(py, &png))
    })
}

/// The resvg `svg_to_png` draws with: the vendored crate's version and the
/// count of inku patches on it (`core/vendor/resvg/INKU_PATCHES.md`). Another
/// resvg draws other pixels from the same SVG, so a host records this beside
/// the PNGs it makes (the Server's and the CLI's `rasterizer_info`).
const RASTER_IDENTITY: (&str, &str) = ("resvg", "0.50.0+inku.1");

/// `{"backend": "resvg", "version": "<vendored version>+inku.<patches>"}`.
#[pyfunction]
fn raster_identity_json() -> PyResult<String> {
    catch_python_panic(|| {
        Ok({
            serde_json::json!({"backend": RASTER_IDENTITY.0, "version": RASTER_IDENTITY.1})
                .to_string()
        })
    })
}

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(svg_to_png, module)?)?;
    module.add_function(wrap_pyfunction!(raster_identity_json, module)?)?;
    module.add_function(wrap_pyfunction!(core_api_version, module)?)?;
    module.add_function(wrap_pyfunction!(score_version, module)?)?;
    module.add_function(wrap_pyfunction!(onpu_engine_version, module)?)?;
    module.add_function(wrap_pyfunction!(render_engine_id, module)?)?;
    module.add_function(wrap_pyfunction!(render_engine_version, module)?)?;
    module.add_function(wrap_pyfunction!(default_color_map_json, module)?)?;
    module.add_function(wrap_pyfunction!(renderer_reference_json, module)?)?;
    module.add_function(wrap_pyfunction!(render, module)?)?;
    module.add_function(wrap_pyfunction!(render_with_svg_limit, module)?)?;
    module.add_function(wrap_pyfunction!(render_with_resources, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_version_report, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_line_animation, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_canvas_registry, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_step, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_provider_attempt, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_run_progress, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_resolve_palette, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_resolve_macro_catalog, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_migrate_plugin_names, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_plugin_calls, module)?)?;
    module.add_function(wrap_pyfunction!(
        pipeline_explain_plugin_diagnostics,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(pipeline_render_saved, module)?)?;
    module.add_function(wrap_pyfunction!(
        pipeline_render_saved_with_svg_limit,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(onpu_from_work, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_migrate_saijiki_v1, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_migrate_saijiki_v2, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_migrate_saijiki_v3, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_migrate_saijiki_v4, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_recompose, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_retouch, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_composition_ranges, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_completion_range_states, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_placement_states, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_placement_rewrite, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_canonical_json, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_saved_variants, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_chunk_moves, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_composition_rules, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_description_groups, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_lineage_generations, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_saved_work, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_workpack_read_line, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_workpack_plan, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_workpack_encode_line, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_composition_theses, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_plugin_package, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_provider_wire, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_model_catalog, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_provider_admission, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_image_input_policy, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_image_canvas, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_image_review_svg, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_description_hash, module)?)?;
    module.add_function(wrap_pyfunction!(
        pipeline_description_without_labels,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(pipeline_description_group_key, module)?)?;
    module.add_function(wrap_pyfunction!(pipeline_work_title, module)?)?;
    module.add_function(wrap_pyfunction!(
        pipeline_description_source_labels,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(pipeline_description_rewords, module)?)?;
    module.add_function(wrap_pyfunction!(
        pipeline_normalize_instruction_language,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(pipeline_render_hash, module)?)?;
    module.add_function(wrap_pyfunction!(
        pipeline_resolve_instruction_language,
        module
    )?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    /// A font file that changes leaves only its newest database in the cache
    /// (S7, 04:S-14).
    #[test]
    fn a_changed_font_file_replaces_its_cache_entry() {
        let directory =
            std::env::temp_dir().join(format!("inku-font-cache-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let copy = directory.join("a.ttf");
        std::fs::copy(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../server/src/inku_server/fonts/NotoSerifJP-Variable.ttf"
            ),
            &copy,
        )
        .unwrap();
        let files = [copy.to_string_lossy().into_owned()];
        let entries = || {
            super::FONT_CACHE
                .get()
                .unwrap()
                .lock()
                .unwrap()
                .keys()
                .filter(|key| key.iter().map(|entry| &entry.path).eq(files.iter()))
                .count()
        };
        let first = super::font_database(&files).unwrap();
        assert!(std::sync::Arc::ptr_eq(
            &first,
            &super::font_database(&files).unwrap()
        ));
        assert_eq!(entries(), 1);
        let mut longer = std::fs::OpenOptions::new()
            .append(true)
            .open(&copy)
            .unwrap();
        std::io::Write::write_all(&mut longer, b"\0").unwrap();
        drop(longer);
        let second = super::font_database(&files).unwrap();
        assert!(!std::sync::Arc::ptr_eq(&first, &second));
        assert_eq!(entries(), 1);
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn raster_reuses_font_database_and_keeps_png_bytes() {
        let font = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../server/src/inku_server/fonts/NotoSerifJP-Variable.ttf"
        );
        let fonts = vec![font.to_owned()];
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="48"><text x="4" y="30" font-family="Noto Serif JP" font-size="24">描画 test</text></svg>"#;
        let first_png = super::png_of(svg, None, None, &fonts).unwrap();
        let first_fonts = super::font_database(&fonts).unwrap();
        let second_png = super::png_of(svg, None, None, &fonts).unwrap();
        let second_fonts = super::font_database(&fonts).unwrap();
        assert_eq!(first_png, second_png);
        assert!(std::sync::Arc::ptr_eq(&first_fonts, &second_fonts));
    }

    #[test]
    fn p0_oversized_svg_is_rejected_before_rasterization() {
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1\" height=\"1\"></svg>{}",
            " ".repeat(64 * 1024 * 1024)
        );
        let error = super::png_of(&svg, None, None, &[]).unwrap_err();
        assert!(error.contains("SVG"), "{error}");
    }
    #[test]
    fn onpu_engine_version_is_the_cores() {
        let version = super::onpu_engine_version().unwrap();
        assert_eq!(version, inku_app_logic::onpu_engine_version());
        assert!(version.parse::<u32>().is_ok(), "{version}");
    }
    #[test]
    fn score_version_names_the_latest_supported_edition() {
        assert_eq!(super::score_version().unwrap(), "0.26.0");
        assert_eq!(
            super::score_version().unwrap(),
            inku_score::ScoreEdition::LATEST.as_str()
        );
    }

    /// The identity follows the vendored crate: its version, and one `inku.N`
    /// per local patch that INKU_PATCHES.md counts.
    #[test]
    fn raster_identity_names_the_vendored_resvg_and_its_patches() {
        let manifest = include_str!("../../../vendor/resvg/Cargo.toml");
        let version = manifest
            .lines()
            .find_map(|line| line.strip_prefix("version = \""))
            .and_then(|rest| rest.strip_suffix('"'))
            .expect("the vendored resvg names its version");
        assert_eq!(super::RASTER_IDENTITY.1, format!("{version}+inku.1"));
        let patches = include_str!("../../../vendor/resvg/INKU_PATCHES.md");
        assert!(patches.contains("There is one local patch."));
        let identity: serde_json::Value =
            serde_json::from_str(&super::raster_identity_json().unwrap()).unwrap();
        assert_eq!(
            identity,
            serde_json::json!({"backend": "resvg", "version": "0.50.0+inku.1"})
        );
    }
}

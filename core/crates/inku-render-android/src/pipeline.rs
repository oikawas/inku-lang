//! Android transport for the same owned pipeline bytes used by the Python host.

use std::ptr::null_mut;

use jni::JNIEnv;
use jni::objects::{JByteArray, JObject, JString, JValue};
use jni::sys::{jbyteArray, jlong, jobject, jstring};

use super::{BindingError, java_string, jni_boundary, new_java_string};

fn read_bytes(env: &JNIEnv<'_>, value: JByteArray<'_>) -> Result<Vec<u8>, BindingError> {
    env.convert_byte_array(value)
        .map_err(|error| BindingError::invalid(format!("invalid pipeline bytes: {error}")))
}

fn write_bytes(env: &JNIEnv<'_>, value: &[u8]) -> Result<jbyteArray, BindingError> {
    env.byte_array_from_slice(value)
        .map(JByteArray::into_raw)
        .map_err(|error| BindingError::state(format!("pipeline byte allocation failed: {error}")))
}

fn optional_java_string(
    env: &mut JNIEnv<'_>,
    value: JString<'_>,
) -> Result<Option<String>, BindingError> {
    if value.is_null() {
        Ok(None)
    } else {
        java_string(env, value).map(Some)
    }
}

fn optional_jstring(env: &mut JNIEnv<'_>, value: Option<String>) -> Result<jstring, BindingError> {
    match value {
        Some(value) => new_java_string(env, &value),
        None => Ok(null_mut()),
    }
}

fn svg_object<'local>(
    env: &mut JNIEnv<'local>,
    svg: Option<String>,
) -> Result<JObject<'local>, BindingError> {
    match svg {
        Some(svg) => env
            .new_string(svg)
            .map(JObject::from)
            .map_err(|error| BindingError::state(format!("SVG allocation failed: {error}"))),
        None => Ok(JObject::null()),
    }
}

fn native_svg_output(
    env: &mut JNIEnv<'_>,
    output: inku_app_logic::NativeSvgOutput,
) -> Result<jobject, BindingError> {
    let json = env
        .byte_array_from_slice(&output.json_bytes)
        .map_err(|error| {
            BindingError::state(format!("pipeline byte allocation failed: {error}"))
        })?;
    let json_object = JObject::from(json);
    let svg_object = svg_object(env, output.svg)?;
    env.new_object(
        "app/inku/mobile/pipeline/NativeSvgOutput",
        "([BLjava/lang/String;)V",
        &[JValue::Object(&json_object), JValue::Object(&svg_object)],
    )
    .map(JObject::into_raw)
    .map_err(|error| BindingError::state(format!("NativeSvgOutput construction failed: {error}")))
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_renderSavedSvgLimited(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
    max_svg_bytes: jlong,
) -> jobject {
    jni_boundary(env, null_mut(), |env| {
        let input = read_bytes(env, input)?;
        let output = inku_app_logic::render_saved_svg_limited(input, max_svg_bytes as u64);
        native_svg_output(env, output)
    })
}

/// A saved work's picture in three parts, split at the held instructions (`render_saved_layers`).
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_renderSavedLayers(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
    max_svg_bytes: jlong,
) -> jobject {
    jni_boundary(env, null_mut(), |env| {
        let input = read_bytes(env, input)?;
        let output = inku_app_logic::render_saved_layers(input, max_svg_bytes as u64);
        let json = env
            .byte_array_from_slice(&output.json_bytes)
            .map_err(|error| {
                BindingError::state(format!("pipeline byte allocation failed: {error}"))
            })?;
        let json = JObject::from(json);
        let below = svg_object(env, output.below)?;
        let held = svg_object(env, output.held)?;
        let above = svg_object(env, output.above)?;
        env.new_object(
            "app/inku/mobile/pipeline/NativeSavedLayers",
            "([BLjava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
            &[
                JValue::Object(&json),
                JValue::Object(&below),
                JValue::Object(&held),
                JValue::Object(&above),
            ],
        )
        .map(JObject::into_raw)
        .map_err(|error| {
            BindingError::state(format!("NativeSavedLayers construction failed: {error}"))
        })
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_versionReport(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        new_java_string(env, &inku_app_logic::version_report())
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_canvasRegistry(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        new_java_string(env, &inku_app_logic::canvas_registry())
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_compositionRanges(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        new_java_string(env, &inku_app_logic::composition_ranges())
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_compositionNames(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        new_java_string(env, &inku_app_logic::composition_names())
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_step(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    snapshot: JByteArray<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    jni_boundary(env, null_mut(), |env| {
        let snapshot = read_bytes(env, snapshot)?;
        let input = read_bytes(env, input)?;
        write_bytes(env, &inku_app_logic::step(snapshot, input))
    })
}

fn unary_bytes(
    env: JNIEnv<'_>,
    input: JByteArray<'_>,
    operation: fn(Vec<u8>) -> Vec<u8>,
) -> jbyteArray {
    jni_boundary(env, null_mut(), |env| {
        let input = read_bytes(env, input)?;
        write_bytes(env, &operation(input))
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_onpuFromWork(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::onpu_from_work)
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_resolvePalette(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::resolve_palette)
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_resolveMacroCatalog(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::resolve_macro_catalog)
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_explainPluginDiagnostics(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::explain_plugin_diagnostics)
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_migratePluginNames(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::migrate_plugin_names)
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_pluginPackage(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::plugin_package)
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_pluginCalls(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::plugin_calls)
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_recompose(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::recompose)
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_chunkMoves(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::chunk_moves)
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_compositionRules(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::composition_rules)
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_descriptionGroups(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::description_groups)
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_savedVariants(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::saved_variants)
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_modelCatalog(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::model_catalog)
}

/// The frames of a saved work being put together, one for each Score instruction (`line_animation`).
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_lineAnimation(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::line_animation)
}

/// The composition's theses to choose from (`composition_theses`).
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_compositionTheses(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::composition_theses)
}

const LINEAGE_GENERATIONS: fn(Vec<u8>) -> Vec<u8> = inku_app_logic::lineage_generations;

const SAVED_WORK: fn(Vec<u8>) -> Vec<u8> = inku_app_logic::saved_work;

/// Work pack line validation (`persistence/workpack.md`); `line` excludes the newline.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_workpackReadLine(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    line: JByteArray<'_>,
    line_number: jlong,
) -> jbyteArray {
    jni_boundary(env, null_mut(), |env| {
        let line = read_bytes(env, line)?;
        let number = u64::try_from(line_number).unwrap_or(0);
        write_bytes(
            env,
            &inku_app_logic::workpack_read_line_bytes(&line, number),
        )
    })
}

/// Work pack import selection and lineage roots.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_workpackPlan(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    request: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, request, inku_app_logic::workpack_plan)
}

/// A canonical work pack line, as `{"line":"..."}` or the refusal or omit JSON.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_workpackEncodeLine(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    request: JByteArray<'_>,
) -> jbyteArray {
    jni_boundary(env, null_mut(), |env| {
        let request = read_bytes(env, request)?;
        write_bytes(env, &inku_app_logic::workpack_encode_line_json(&request))
    })
}

/// The saved work context and work pack conversions (`persistence/saved-work-context.md`).
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_savedWork(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, SAVED_WORK)
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_lineageGenerations(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, LINEAGE_GENERATIONS)
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_providerAdmission(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::provider_admission)
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_providerWire(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::provider_wire)
}

/// How a host prepares the image a work is written from (`inku.image-input-policy.v1`).
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_imageInputPolicy(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        new_java_string(env, &inku_app_logic::image_input_policy())
    })
}

/// The size to send an image at, the ratio its DDL declares and the nearest paper.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_imageCanvas(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::image_canvas)
}

/// The SVG of the written DDL a host shows beside the image (`draw_image_review`).
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_imageReviewSvg(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    snapshot: JByteArray<'_>,
    request: JByteArray<'_>,
) -> jbyteArray {
    jni_boundary(env, null_mut(), |env| {
        let snapshot = read_bytes(env, snapshot)?;
        let request = read_bytes(env, request)?;
        write_bytes(env, &inku_app_logic::image_review_svg(snapshot, request))
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_placementStates(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::placement_states)
}
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_placementRewrite(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::placement_rewrite)
}

/// The experimental 3D viewer's input for one saved work.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_ddl3dSnapshot(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::ddl3d_snapshot)
}

/// The one-time Saijiki v1 migration of one saved unit, for the startup migration.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_migrateSaijikiV1(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::migrate_saijiki_v1)
}

/// The one-time Saijiki v2 migration of one saved unit (the touch reorganisation, 2026-10-31).
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_migrateSaijikiV2(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::migrate_saijiki_v2)
}

/// The one-time Saijiki v3 migration of one saved unit (Saijiki v4, 2026-11-17).
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_migrateSaijikiV3(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::migrate_saijiki_v3)
}

/// Move a saved Saijiki v4 unit to v5.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_migrateSaijikiV4(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, input, inku_app_logic::migrate_saijiki_v4)
}

/// The provider attempt in flight for a stored snapshot, for the running row.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_providerAttempt(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    snapshot: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, snapshot, inku_app_logic::provider_attempt)
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_runProgress(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    snapshot: JByteArray<'_>,
) -> jbyteArray {
    unary_bytes(env, snapshot, inku_app_logic::run_progress)
}

/// The description every layer reads: Server's label cut, from the one shared copy.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_pipelineDescription(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    text: JString<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        let text = java_string(env, text)?;
        new_java_string(env, &inku_app_logic::pipeline_description(&text))
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_ddlTitleLines(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    text: JString<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        let text = java_string(env, text)?;
        new_java_string(env, &inku_app_logic::ddl_title_lines(text))
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_withoutDdlTitleLines(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    text: JString<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        let text = java_string(env, text)?;
        new_java_string(env, &inku_app_logic::without_ddl_title_lines(text))
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_descriptionSourceLabels(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    text: JString<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        let text = java_string(env, text)?;
        new_java_string(env, &inku_app_logic::description_source_labels(text))
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_descriptionHash(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    text: JString<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        let text = java_string(env, text)?;
        new_java_string(env, &inku_app_logic::description_hash(text))
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_renderHash(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    item_json: JString<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        let item_json = java_string(env, item_json)?;
        optional_jstring(env, inku_app_logic::render_hash(item_json))
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_canonicalJson(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    value_json: JString<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        let value_json = java_string(env, value_json)?;
        optional_jstring(env, inku_app_logic::canonical_json(value_json))
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_resolveInstructionLanguage(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    text: JString<'_>,
    requested: JString<'_>,
    fallback: JString<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        let text = java_string(env, text)?;
        let requested = optional_java_string(env, requested)?;
        let fallback = java_string(env, fallback)?;
        optional_jstring(
            env,
            inku_app_logic::resolve_instruction_language(text, requested, fallback),
        )
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_normalizeInstructionLanguage(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    value: JString<'_>,
    default: JString<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        let value = optional_java_string(env, value)?;
        let default = java_string(env, default)?;
        optional_jstring(
            env,
            inku_app_logic::normalize_instruction_language(value, default),
        )
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn lineage_jni_payload_matches_fixture() {
        let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
            "../../../../persistence/fixtures/lineage-generations.json"
        ))
        .unwrap();
        let case = cases
            .iter()
            .find(|case| case["name"] == "multiple_tree_maxima")
            .unwrap();
        let output = super::LINEAGE_GENERATIONS(serde_json::to_vec(&case["input"]).unwrap());
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&output).unwrap(),
            case["expected"]
        );
    }

    #[test]
    fn workpack_jni_answers_wrap_the_core_lines() {
        let line = include_str!("../../../../persistence/fixtures/workpack-minimal.inkupack")
            .lines()
            .nth(2)
            .unwrap();
        let read: serde_json::Value = serde_json::from_slice(
            &inku_app_logic::workpack_read_line_bytes(line.as_bytes(), 3),
        )
        .unwrap();
        assert_eq!(read["outcome"], "record");
        let mut record: serde_json::Value = serde_json::from_str(line).unwrap();
        let kind = record.as_object_mut().unwrap().remove("kind").unwrap();
        let request = serde_json::json!({"kind": kind, "record": record});
        let answer: serde_json::Value = serde_json::from_slice(
            &inku_app_logic::workpack_encode_line_json(&serde_json::to_vec(&request).unwrap()),
        )
        .unwrap();
        let direct =
            inku_app_logic::workpack_encode_line_bytes(&serde_json::to_vec(&request).unwrap());
        let text = String::from_utf8(direct.line.unwrap()).unwrap();
        assert_eq!(answer, serde_json::json!({"line": text}));
        let omitted: serde_json::Value = serde_json::from_slice(
            &inku_app_logic::workpack_encode_line_json(
                br#"{"kind":"annotation","record":{"history_id":"a","note":null,"for_revision":0}}"#,
            ),
        )
        .unwrap();
        assert_eq!(omitted, serde_json::json!({"outcome":"omit"}));
    }

    #[test]
    fn saved_work_jni_payload_matches_fixture() {
        let output = super::SAVED_WORK(
            include_bytes!(
                "../../../../persistence/fixtures/saved-context/search-native-full.request.json"
            )
            .to_vec(),
        );
        assert_eq!(
            output,
            include_bytes!(
                "../../../../persistence/fixtures/saved-context/search-native-full.answer.json"
            )
        );
    }

    #[test]
    fn saved_work_compact_jni_payload_matches_fixture() {
        assert_eq!(
            super::SAVED_WORK(
                include_bytes!(
                    "../../../../persistence/fixtures/saved-context/v2-compact.request.json"
                )
                .to_vec()
            ),
            include_bytes!("../../../../persistence/fixtures/saved-context/v2-compact.answer.json")
        );
    }
}

//! Thin synchronous JNI transport for the shared render and raster cores.

#[cfg(any(target_os = "android", test))]
mod bitmap;
#[cfg(all(feature = "display", target_os = "android"))]
mod display;
mod handles;
mod onpu;
mod pipeline;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::null_mut;

use inku_render::types::RenderRequest;
use inku_svg_raster::RasterOptions;
use jni::JNIEnv;
use jni::objects::{JObject, JObjectArray, JString, JValue};
use jni::sys::{jlong, jobject, jstring};

const RENDER_OUTPUT_CLASS: &str = "app/inku/mobile/render/NativeRenderOutput";
const RENDER_OUTPUT_SIGNATURE: &str = "(Ljava/lang/String;Ljava/lang/String;)V";
const RASTER_OUTPUT_CLASS: &str = "app/inku/mobile/render/NativeRasterOutput";
const RASTER_OUTPUT_SIGNATURE: &str = "(IIILjava/lang/String;[B)V";

#[derive(Debug)]
struct BindingError {
    exception_class: &'static str,
    message: String,
}

impl BindingError {
    fn invalid(message: impl Into<String>) -> Self {
        Self {
            exception_class: "java/lang/IllegalArgumentException",
            message: message.into(),
        }
    }

    fn state(message: impl Into<String>) -> Self {
        Self {
            exception_class: "java/lang/IllegalStateException",
            message: message.into(),
        }
    }
}

fn jni_boundary<T>(
    mut env: JNIEnv<'_>,
    failure_value: T,
    action: impl FnOnce(&mut JNIEnv<'_>) -> Result<T, BindingError>,
) -> T {
    match catch_unwind(AssertUnwindSafe(|| action(&mut env))) {
        Ok(Ok(value)) => value,
        Ok(Err(error)) => {
            if matches!(env.exception_check(), Ok(false)) {
                let _ = env.throw_new(error.exception_class, error.message);
            }
            failure_value
        }
        Err(_) => {
            if matches!(env.exception_check(), Ok(false)) {
                let _ = env.throw_new(
                    "java/lang/IllegalStateException",
                    "native Rust panic at JNI boundary",
                );
            }
            failure_value
        }
    }
}

fn java_string(env: &mut JNIEnv<'_>, value: JString<'_>) -> Result<String, BindingError> {
    env.get_string(&value)
        .map(Into::into)
        .map_err(|error| BindingError::invalid(format!("invalid Java string: {error}")))
}

fn new_java_string(env: &mut JNIEnv<'_>, value: &str) -> Result<jstring, BindingError> {
    env.new_string(value)
        .map(JString::into_raw)
        .map_err(|error| BindingError::state(format!("Java string allocation failed: {error}")))
}

fn parse_render_request(request_json: &str) -> Result<RenderRequest, BindingError> {
    serde_json::from_str(request_json)
        .map_err(|error| BindingError::invalid(format!("invalid render request: {error}")))
}

fn parse_raster_options(options_json: &str) -> Result<RasterOptions, BindingError> {
    serde_json::from_str(options_json)
        .map_err(|error| BindingError::invalid(format!("invalid raster options: {error}")))
}

/// Return the shared Render Core host-boundary version.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeRenderBridge_coreApiVersion(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        new_java_string(env, inku_render::core_api_version())
    })
}

/// Return the shared raster boundary version.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeRenderBridge_rasterApiVersion(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        new_java_string(env, inku_svg_raster::raster_api_version())
    })
}

/// Return the engine id from the canonical Rust owner.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeRenderBridge_renderEngineId(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        new_java_string(env, inku_render::render_engine_identity().0)
    })
}

/// Return the engine version from the canonical Rust owner.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeRenderBridge_renderEngineVersion(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        new_java_string(env, inku_render::render_engine_identity().1)
    })
}

/// Return the sound engine version from the same core that plays Onpu.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeRenderBridge_onpuEngineVersion(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        new_java_string(env, &inku_onpu::ONPU_ENGINE_VERSION.to_string())
    })
}

/// Serialize renderer-owned reference data from the canonical Rust owner.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeRenderBridge_rendererReferenceJson(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        let json = serde_json::to_string(&inku_render::reference::renderer_reference()).map_err(
            |error| {
                BindingError::state(format!("renderer reference serialization failed: {error}"))
            },
        )?;
        new_java_string(env, &json)
    })
}

/// Render one canonical request and return SVG plus metadata in one JNI call.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeRenderBridge_render(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    request_json: JString<'_>,
) -> jobject {
    render_java_request(env, request_json, None)
}

/// Render with the current host setting as the final SVG ceiling and allowance.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeRenderBridge_renderWithSvgLimit(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    request_json: JString<'_>,
    max_svg_bytes: jlong,
) -> jobject {
    render_java_request(env, request_json, Some(max_svg_bytes))
}

fn render_java_request(
    env: JNIEnv<'_>,
    request_json: JString<'_>,
    max_svg_bytes: Option<jlong>,
) -> jobject {
    jni_boundary(env, null_mut(), |env| {
        let request_json = java_string(env, request_json)?;
        let request = parse_render_request(&request_json)?;
        let output = match max_svg_bytes {
            Some(limit) if limit > 0 && limit as u64 <= inku_svg_raster::MAX_SVG_BYTES as u64 => {
                inku_render::render::render_with_svg_limit(request, limit as usize)
            }
            Some(_) => return Err(BindingError::invalid("invalid SVG byte allowance")),
            None => inku_render::render::render(request),
        }
        .map_err(|error| {
            BindingError::state(
                inku_render::render::svg_limit_refusal(&error)
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| format!("render failed: {error}")),
            )
        })?;
        let metadata_json = serde_json::to_string(&output.metadata).map_err(|error| {
            BindingError::state(format!("metadata serialization failed: {error}"))
        })?;

        let svg = env.new_string(output.svg).map_err(|error| {
            BindingError::state(format!("SVG Java string allocation failed: {error}"))
        })?;
        let metadata = env.new_string(metadata_json).map_err(|error| {
            BindingError::state(format!("metadata Java string allocation failed: {error}"))
        })?;
        let svg_object = JObject::from(svg);
        let metadata_object = JObject::from(metadata);
        env.new_object(
            RENDER_OUTPUT_CLASS,
            RENDER_OUTPUT_SIGNATURE,
            &[
                JValue::Object(&svg_object),
                JValue::Object(&metadata_object),
            ],
        )
        .map(JObject::into_raw)
        .map_err(|error| {
            BindingError::state(format!("NativeRenderOutput construction failed: {error}"))
        })
    })
}

fn raster_output_object(
    env: &mut JNIEnv<'_>,
    output: &inku_svg_raster::RasterOutput,
) -> Result<jobject, BindingError> {
    let pixel_format = env.new_string(output.pixel_format).map_err(|error| {
        BindingError::state(format!(
            "pixel format Java string allocation failed: {error}"
        ))
    })?;
    let pixels = env.byte_array_from_slice(&output.pixels).map_err(|error| {
        BindingError::state(format!("pixel byte array allocation failed: {error}"))
    })?;
    let pixel_format_object = JObject::from(pixel_format);
    let pixels_object = JObject::from(pixels);
    env.new_object(
        RASTER_OUTPUT_CLASS,
        RASTER_OUTPUT_SIGNATURE,
        &[
            JValue::Int(output.width as i32),
            JValue::Int(output.height as i32),
            JValue::Int(output.stride as i32),
            JValue::Object(&pixel_format_object),
            JValue::Object(&pixels_object),
        ],
    )
    .map(JObject::into_raw)
    .map_err(|error| {
        BindingError::state(format!("NativeRasterOutput construction failed: {error}"))
    })
}

type FontCacheKey = Vec<(String, u64, std::time::SystemTime)>;
type FontCache =
    std::collections::HashMap<FontCacheKey, std::sync::Arc<inku_svg_raster::PreparedFonts>>;

static FONT_CACHE: std::sync::OnceLock<std::sync::Mutex<FontCache>> = std::sync::OnceLock::new();

/// One prepared font database per font-file set, reused while the files are
/// unchanged (the Server's `font_database` cache, by path, size and mtime).
/// Only the newest database of a path set is kept: a file that changed leaves
/// no older copy of its set behind.
fn cached_fonts(
    font_files: &[String],
) -> Result<std::sync::Arc<inku_svg_raster::PreparedFonts>, BindingError> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    let mut key = Vec::with_capacity(font_files.len());
    for path in font_files {
        let (size, modified) = std::fs::metadata(path)
            .and_then(|metadata| Ok((metadata.len(), metadata.modified()?)))
            .map_err(|error| BindingError::invalid(format!("font file {path}: {error}")))?;
        key.push((path.clone(), size, modified));
    }
    let cache = FONT_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(found) = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&key)
    {
        return Ok(Arc::clone(found));
    }
    let fonts = Arc::new(
        inku_svg_raster::prepare_fonts(font_files)
            .map_err(|error| BindingError::invalid(format!("font preparation failed: {error}")))?,
    );
    let mut cache = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    cache.retain(|old, _| {
        !old.iter()
            .map(|entry| &entry.0)
            .eq(key.iter().map(|entry| &entry.0))
    });
    cache.insert(key, Arc::clone(&fonts));
    Ok(fonts)
}

fn java_string_array(
    env: &mut JNIEnv<'_>,
    array: &JObjectArray<'_>,
) -> Result<Vec<String>, BindingError> {
    let length = env
        .get_array_length(array)
        .map_err(|error| BindingError::invalid(format!("invalid font path array: {error}")))?;
    let mut paths = Vec::with_capacity(length.max(0) as usize);
    for index in 0..length {
        let element = env
            .get_object_array_element(array, index)
            .map_err(|error| BindingError::invalid(format!("invalid font path: {error}")))?;
        paths.push(java_string(env, JString::from(element))?);
    }
    Ok(paths)
}

/// Rasterize with text drawn from the named font files only (no system fonts).
fn rasterize_with_font_files(
    svg: &str,
    options: RasterOptions,
    font_files: &[String],
) -> Result<inku_svg_raster::RasterOutput, BindingError> {
    let fonts = cached_fonts(font_files)?;
    inku_svg_raster::prepare_scene_with_fonts(svg, &fonts)
        .and_then(|scene| scene.rasterize(options))
        .map_err(|error| BindingError::invalid(format!("rasterize failed: {error}")))
}

/// Rasterize one SVG artifact with text drawn from the named font files only.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeRenderBridge_rasterizeWithFonts(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    svg: JString<'_>,
    raster_options_json: JString<'_>,
    font_paths: JObjectArray<'_>,
) -> jobject {
    jni_boundary(env, null_mut(), |env| {
        let svg = java_string(env, svg)?;
        let raster_options_json = java_string(env, raster_options_json)?;
        let options = parse_raster_options(&raster_options_json)?;
        let font_files = java_string_array(env, &font_paths)?;
        let output = rasterize_with_font_files(&svg, options, &font_files)?;
        raster_output_object(env, &output)
    })
}

/// Rasterize one immutable SVG artifact into one explicit raw-pixel result.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeRenderBridge_rasterize(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    svg: JString<'_>,
    raster_options_json: JString<'_>,
) -> jobject {
    jni_boundary(env, null_mut(), |env| {
        let svg = java_string(env, svg)?;
        let raster_options_json = java_string(env, raster_options_json)?;
        let options = parse_raster_options(&raster_options_json)?;
        let output = inku_svg_raster::rasterize(&svg, options)
            .map_err(|error| BindingError::invalid(format!("rasterize failed: {error}")))?;

        raster_output_object(env, &output)
    })
}

/// Rasterize directly into an Android Bitmap without a Java pixel array.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeRenderBridge_rasterizeBitmap(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    svg: JString<'_>,
    raster_options_json: JString<'_>,
) -> jobject {
    jni_boundary(env, null_mut(), |env| {
        let svg = java_string(env, svg)?;
        let raster_options_json = java_string(env, raster_options_json)?;
        let options = parse_raster_options(&raster_options_json)?;
        let output = inku_svg_raster::rasterize(&svg, options)
            .map_err(|error| BindingError::invalid(format!("rasterize failed: {error}")))?;
        bitmap::bitmap_from_raster(env, &output)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noto_serif() -> String {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../server/src/inku_server/fonts/NotoSerifJP-Variable.ttf")
            .to_string_lossy()
            .into_owned()
    }

    /// A font file that changes leaves only its newest database in the cache
    /// (S7, 04:S-14).
    #[test]
    fn a_changed_font_file_replaces_its_cache_entry() {
        let directory =
            std::env::temp_dir().join(format!("inku-font-cache-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let copy = directory.join("a.ttf");
        std::fs::copy(noto_serif(), &copy).unwrap();
        let files = [copy.to_string_lossy().into_owned()];
        let entries = || {
            FONT_CACHE
                .get()
                .unwrap()
                .lock()
                .unwrap()
                .keys()
                .filter(|key| key.iter().map(|entry| &entry.0).eq(files.iter()))
                .count()
        };
        let first = cached_fonts(&files).unwrap();
        assert!(std::sync::Arc::ptr_eq(
            &first,
            &cached_fonts(&files).unwrap()
        ));
        assert_eq!(entries(), 1);
        let mut longer = std::fs::OpenOptions::new()
            .append(true)
            .open(&copy)
            .unwrap();
        std::io::Write::write_all(&mut longer, b"\0").unwrap();
        drop(longer);
        let second = cached_fonts(&files).unwrap();
        assert!(!std::sync::Arc::ptr_eq(&first, &second));
        assert_eq!(entries(), 1);
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn font_files_draw_text_that_the_fontless_raster_leaves_out() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="80"><text x="4" y="55" font-size="36" font-family="Noto Serif JP">文字 Hello</text></svg>"#;
        let options = || RasterOptions {
            target_width: None,
            target_height: Some(80),
        };
        let fonts = [noto_serif()];
        let with = rasterize_with_font_files(svg, options(), &fonts).expect("with fonts");
        let again = rasterize_with_font_files(svg, options(), &fonts).expect("cached fonts");
        let without = inku_svg_raster::rasterize(svg, options()).expect("without fonts");
        assert!(with.pixels.iter().any(|byte| *byte != 0));
        assert_eq!(with.pixels, again.pixels);
        assert!(without.pixels.iter().all(|byte| *byte == 0));
        assert!(rasterize_with_font_files(svg, options(), &["/no/such.ttf".into()]).is_err());
    }

    fn request_json(render_seed: &str, composition_seed: &str) -> String {
        format!(
            r#"{{"score":{{"instructions":[]}},"options":{{"resolved_color_map":{{}},"catalog_id":null,"canvas":{{"width":1000.0,"height":1000.0}},"canvas_aspect_id":"square","svg_profile":"display","render_seed":{render_seed},"composition_seed":{composition_seed},"wild":true}}}}"#
        )
    }

    #[test]
    fn actual_json_parser_preserves_null_and_zero_seeds() {
        let null_request = parse_render_request(&request_json("null", "null")).expect("request");
        let zero_request = parse_render_request(&request_json("0", "0")).expect("request");
        assert_eq!(null_request.options.render_seed, None);
        assert_eq!(null_request.options.composition_seed, None);
        assert_eq!(zero_request.options.render_seed, Some(0));
        assert_eq!(zero_request.options.composition_seed, Some(0));
    }

    #[test]
    fn actual_json_parser_preserves_unsigned_u64_number_token() {
        let request = parse_render_request(&request_json("18446744073709551615", "0"))
            .expect("unsigned historical seed");
        assert_eq!(
            request.options.render_seed,
            Some(18_446_744_073_709_551_615_i128)
        );
        assert_eq!(request.options.composition_seed, Some(0));
        assert!(request.options.wild);
    }

    #[test]
    fn actual_json_parser_preserves_normal_and_signed_max_seeds() {
        let normal =
            parse_render_request(&request_json("9007199254740991", "null")).expect("normal seed");
        let signed_max = parse_render_request(&request_json("9223372036854775807", "null"))
            .expect("signed max seed");
        assert_eq!(normal.options.render_seed, Some(9_007_199_254_740_991));
        assert_eq!(signed_max.options.render_seed, Some(i128::from(i64::MAX)));
    }

    #[test]
    fn raster_options_use_the_frozen_optional_dimensions() {
        assert_eq!(
            parse_raster_options(r#"{"target_width":320,"target_height":null}"#).expect("options"),
            RasterOptions {
                target_width: Some(320),
                target_height: None,
            }
        );
    }
}

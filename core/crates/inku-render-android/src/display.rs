//! Display JNI only transports the shared API and borrows its raster buffers.

use std::ptr::null_mut;
use std::sync::{Arc, Mutex, OnceLock};

use inku_display::{
    DisplayComposite, DisplayError, DisplayScene, RasterOptions, RasterRegionOptions,
};
use jni::JNIEnv;
use jni::objects::{JObject, JString, JValue};
use jni::sys::{jdouble, jint, jlong, jobject, jstring};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::bitmap::bitmap_from_raster;
use crate::handles::Handles;
use crate::{BindingError, java_string, jni_boundary, new_java_string};

enum Record {
    Scene(Arc<DisplayScene>),
    Composite {
        composite: Arc<DisplayComposite>,
        window: DisplayRegion,
    },
}
static HANDLES: OnceLock<Mutex<Handles<Record>>> = OnceLock::new();

fn table() -> &'static Mutex<Handles<Record>> {
    HANDLES.get_or_init(|| Mutex::new(Handles::default()))
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct DisplayRegion {
    full_width: u32,
    full_height: u32,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}
impl From<DisplayRegion> for RasterRegionOptions {
    fn from(r: DisplayRegion) -> Self {
        Self {
            full_width: r.full_width,
            full_height: r.full_height,
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        }
    }
}
impl From<RasterRegionOptions> for DisplayRegion {
    fn from(r: RasterRegionOptions) -> Self {
        Self {
            full_width: r.full_width,
            full_height: r.full_height,
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        }
    }
}
#[derive(Deserialize)]
struct DisplayRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}
impl From<DisplayRect> for inku_display::geometry::Rect {
    fn from(r: DisplayRect) -> Self {
        Self {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        }
    }
}
#[derive(Serialize, Deserialize)]
struct DisplayLayout {
    coarse_side: u32,
    tile_side: u32,
    max_window_side: u32,
    max_window_pixels: u64,
    max_canvas_side: u32,
}
fn display_layout() -> DisplayLayout {
    inku_display::geometry::layout().into()
}
fn display_tiles(window: DisplayRegion, side: u32) -> Vec<DisplayRegion> {
    inku_display::geometry::display_tiles(window, side)
}
fn display_detail_region(
    zoomed: DisplayRect,
    visible: DisplayRect,
    pixel_scale: f64,
    limits: DisplayLayout,
) -> Option<DisplayRegion> {
    inku_display::geometry::display_detail_region(zoomed, visible, pixel_scale, limits)
}
impl From<inku_display::geometry::Layout> for DisplayLayout {
    fn from(layout: inku_display::geometry::Layout) -> Self {
        Self {
            coarse_side: layout.coarse_side,
            tile_side: layout.tile_side,
            max_window_side: layout.max_window_side,
            max_window_pixels: layout.max_window_pixels,
            max_canvas_side: layout.max_canvas_side,
        }
    }
}

impl From<DisplayLayout> for inku_display::geometry::Layout {
    fn from(layout: DisplayLayout) -> Self {
        Self {
            coarse_side: layout.coarse_side,
            tile_side: layout.tile_side,
            max_window_side: layout.max_window_side,
            max_window_pixels: layout.max_window_pixels,
            max_canvas_side: layout.max_canvas_side,
        }
    }
}

fn display_failure(kind: &str, code: &str, message: &str) -> BindingError {
    BindingError {
        exception_class: "app/inku/mobile/render/NativeDisplayException",
        message: serde_json::json!({"kind": kind, "code": code, "message": message}).to_string(),
    }
}
fn failure(error: DisplayError) -> BindingError {
    display_failure("refused", error.code(), &error.to_string())
}
fn prepare_failure(error: DisplayError) -> BindingError {
    let kind = match error.preparation_kind() {
        inku_display::PreparationFailureKind::Unsupported => "unsupported",
        inku_display::PreparationFailureKind::Refused => "refused",
    };
    display_failure(kind, error.code(), &error.to_string())
}
fn core_call<T>(
    operation: impl FnOnce() -> Result<T, DisplayError>,
    classify: fn(DisplayError) -> BindingError,
) -> Result<T, BindingError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(operation))
        .map_err(|_| {
            display_failure(
                "internal_invariant",
                "internal_invariant",
                "the display core panicked",
            )
        })?
        .map_err(classify)
}

fn refused(code: &str) -> BindingError {
    display_failure("refused", code, code)
}

fn insert(record: Record) -> Result<i64, BindingError> {
    table()
        .lock()
        .map_err(|_| BindingError::state("display handle lock poisoned"))?
        .insert(record)
        .map_err(refused)
}

fn record(id: i64) -> Result<Arc<Record>, BindingError> {
    table()
        .lock()
        .map_err(|_| BindingError::state("display handle lock poisoned"))?
        .get(id)
        .ok_or_else(|| refused("closed_handle"))
}

fn scene(id: i64) -> Result<Arc<DisplayScene>, BindingError> {
    match record(id)?.as_ref() {
        Record::Scene(scene) => Ok(Arc::clone(scene)),
        _ => Err(refused("invalid_handle_kind")),
    }
}

fn composite(id: i64) -> Result<Arc<DisplayComposite>, BindingError> {
    match record(id)?.as_ref() {
        Record::Composite { composite, .. } => Ok(Arc::clone(composite)),
        _ => Err(refused("invalid_handle_kind")),
    }
}

fn json<T: DeserializeOwned>(env: &mut JNIEnv<'_>, value: JString<'_>) -> Result<T, BindingError> {
    serde_json::from_str(&java_string(env, value)?)
        .map_err(|error| BindingError::invalid(format!("invalid display request: {error}")))
}

fn dimension(value: jint) -> Result<u32, BindingError> {
    u32::try_from(value)
        .ok()
        .filter(|&n| n > 0)
        .ok_or_else(|| refused("invalid_target_dimension"))
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeDisplayBridge_apiVersion(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        new_java_string(env, inku_display::display_api_version())
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeDisplayBridge_layout(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        new_java_string(
            env,
            &serde_json::to_string(&display_layout())
                .map_err(|e| BindingError::state(e.to_string()))?,
        )
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeDisplayBridge_prepare(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    svg: JString<'_>,
) -> jobject {
    jni_boundary(env, null_mut(), |env| {
        let svg = java_string(env, svg)?;
        let scene = Arc::new(core_call(
            || inku_display::prepare_scene(&svg),
            prepare_failure,
        )?);
        let (width, height, source, picture) = (
            scene.intrinsic_width(),
            scene.intrinsic_height(),
            scene.source_bytes(),
            scene.picture_bytes(),
        );
        let id = insert(Record::Scene(scene))?;
        let result = env
            .new_object(
                "app/inku/mobile/render/NativeDisplayScene",
                "(JDDJJ)V",
                &[
                    JValue::Long(id),
                    JValue::Double(width),
                    JValue::Double(height),
                    JValue::Long(source as i64),
                    JValue::Long(picture as i64),
                ],
            )
            .map(JObject::into_raw)
            .map_err(|error| {
                BindingError::state(format!("display scene construction failed: {error}"))
            });
        if result.is_err() {
            if let Ok(mut table) = table().lock() {
                table.remove(id);
            }
        }
        result
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeDisplayBridge_close(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    id: jlong,
) {
    jni_boundary(env, (), |_| {
        if table()
            .lock()
            .map_err(|_| BindingError::state("display handle lock poisoned"))?
            .remove(id)
        {
            Ok(())
        } else {
            Err(refused("closed_handle"))
        }
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeDisplayBridge_liveHandles(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
) -> jint {
    jni_boundary(env, -1, |_| {
        Ok(table()
            .lock()
            .map_err(|_| BindingError::state("display handle lock poisoned"))?
            .len() as i32)
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeDisplayBridge_whole(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    id: jlong,
    width: jint,
    height: jint,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        let options = RasterOptions {
            target_width: Some(dimension(width)?),
            target_height: Some(dimension(height)?),
        };
        let scene = scene(id)?;
        let region = DisplayRegion::from(core_call(|| scene.whole(options), failure)?);
        new_java_string(
            env,
            &serde_json::to_string(&region).map_err(|e| BindingError::state(e.to_string()))?,
        )
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeDisplayBridge_tiles(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    id: jlong,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        let kept = record(id)?;
        // The shared composite constructor has already validated this window.
        let Record::Composite { window, .. } = kept.as_ref() else {
            return Err(refused("invalid_handle_kind"));
        };
        new_java_string(
            env,
            &serde_json::to_string(&display_tiles(*window, display_layout().tile_side))
                .map_err(|e| BindingError::state(e.to_string()))?,
        )
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeDisplayBridge_detailRegion(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    zoomed: JString<'_>,
    visible: JString<'_>,
    pixel_scale: jdouble,
    limits: JString<'_>,
) -> jstring {
    jni_boundary(env, null_mut(), |env| {
        let zoomed: DisplayRect = json(env, zoomed)?;
        let visible: DisplayRect = json(env, visible)?;
        let limits: DisplayLayout = json(env, limits)?;
        match display_detail_region(zoomed, visible, pixel_scale, limits) {
            Some(region) => new_java_string(
                env,
                &serde_json::to_string(&region).map_err(|e| BindingError::state(e.to_string()))?,
            ),
            None => Ok(null_mut()),
        }
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeDisplayBridge_begin(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    id: jlong,
    region: JString<'_>,
) -> jlong {
    jni_boundary(env, 0, |env| {
        let window: DisplayRegion = json(env, region)?;
        let scene = scene(id)?;
        insert(Record::Composite {
            composite: Arc::new(core_call(
                || DisplayComposite::new(scene, window.into()),
                failure,
            )?),
            window,
        })
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeDisplayBridge_renderTile(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    id: jlong,
    region: JString<'_>,
) {
    jni_boundary(env, (), |env| {
        let composite = composite(id)?;
        let region = json::<DisplayRegion>(env, region)?;
        core_call(|| composite.render_tile(region.into()), failure)
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeDisplayBridge_snapshot(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    id: jlong,
) -> jobject {
    jni_boundary(env, null_mut(), |env| {
        let composite = composite(id)?;
        bitmap_from_raster(env, &core_call(|| composite.snapshot(), failure)?)
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeDisplayBridge_finish(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    id: jlong,
) -> jobject {
    jni_boundary(env, null_mut(), |env| {
        let composite = composite(id)?;
        bitmap_from_raster(env, &core_call(|| composite.finish(), failure)?)
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_render_NativeDisplayBridge_rasterize(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    id: jlong,
    width: jint,
    height: jint,
) -> jobject {
    jni_boundary(env, null_mut(), |env| {
        let scene = scene(id)?;
        let options = RasterOptions {
            target_width: Some(dimension(width)?),
            target_height: Some(dimension(height)?),
        };
        let frame = core_call(|| scene.rasterize(options), failure)?;
        bitmap_from_raster(env, &frame)
    })
}

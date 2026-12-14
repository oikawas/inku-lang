use std::sync::{Arc, Mutex, OnceLock};

use inku_onpu::{Onpu, Synth};
use jni::JNIEnv;
use jni::objects::{JByteArray, JFloatArray, JObject, ReleaseMode};
use jni::sys::{jint, jlong};

use crate::handles::Handles;
use crate::{BindingError, jni_boundary};

static SYNTHS: OnceLock<Mutex<Handles<Mutex<Synth>>>> = OnceLock::new();

fn table() -> &'static Mutex<Handles<Mutex<Synth>>> {
    SYNTHS.get_or_init(|| Mutex::new(Handles::default()))
}

fn get(handle: jlong) -> Result<Arc<Mutex<Synth>>, BindingError> {
    table()
        .lock()
        .map_err(|_| BindingError::state("onpu handle lock failed"))?
        .get(handle)
        .ok_or_else(|| BindingError::invalid("unknown onpu handle"))
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_onpuSynthNew(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    input: JByteArray<'_>,
) -> jlong {
    jni_boundary(env, 0, |env| {
        let bytes = env
            .convert_byte_array(input)
            .map_err(|error| BindingError::invalid(error.to_string()))?;
        let onpu: Onpu = serde_json::from_slice(&bytes)
            .map_err(|error| BindingError::invalid(error.to_string()))?;
        let synth = Synth::new(&onpu).map_err(|error| BindingError::invalid(error.to_string()))?;
        table()
            .lock()
            .map_err(|_| BindingError::state("onpu handle lock failed"))?
            .insert(Mutex::new(synth))
            .map_err(BindingError::state)
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_onpuSynthRender(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    handle: jlong,
    output: JFloatArray<'_>,
) {
    jni_boundary(env, (), |env| {
        let length = env
            .get_array_length(&output)
            .map_err(|error| BindingError::invalid(error.to_string()))?;
        if length % 2 != 0 || length > 2_304_000 {
            return Err(BindingError::invalid("invalid onpu output length"));
        }
        let synth = get(handle)?;
        let mut synth = synth
            .lock()
            .map_err(|_| BindingError::state("onpu synth lock failed"))?;
        // JNI releases the array before this call returns, copying back when needed.
        let mut samples = unsafe { env.get_array_elements(&output, ReleaseMode::CopyBack) }
            .map_err(|error| BindingError::state(error.to_string()))?;
        synth.render(&mut samples);
        Ok(())
    });
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_onpuSynthFade(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    handle: jlong,
    kind: jint,
    frames: jint,
) {
    jni_boundary(env, (), |_| {
        if frames < 0 || !(0..=1).contains(&kind) {
            return Err(BindingError::invalid("invalid onpu fade"));
        }
        let synth = get(handle)?;
        let mut synth = synth
            .lock()
            .map_err(|_| BindingError::state("onpu synth lock failed"))?;
        if kind == 0 {
            synth.fade_in(frames as u32)
        } else {
            synth.fade_out(frames as u32)
        }
        Ok(())
    });
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_onpuSynthPosition(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    handle: jlong,
) -> jlong {
    jni_boundary(env, -1, |_| {
        let synth = get(handle)?;
        let synth = synth
            .lock()
            .map_err(|_| BindingError::state("onpu synth lock failed"))?;
        Ok(synth.cycle_position() as jlong)
    })
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "system" fn Java_app_inku_mobile_pipeline_NativePipelineBridge_onpuSynthFree(
    env: JNIEnv<'_>,
    _receiver: JObject<'_>,
    handle: jlong,
) {
    jni_boundary(env, (), |_| {
        if !table()
            .lock()
            .map_err(|_| BindingError::state("onpu handle lock failed"))?
            .remove(handle)
        {
            return Err(BindingError::invalid("unknown onpu handle"));
        }
        Ok(())
    });
}

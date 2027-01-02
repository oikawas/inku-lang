//! The Onpu synthesizer for the browser (`wasm32-unknown-unknown`).
//!
//! A hand-written C ABI (no wasm-bindgen): the Worker copies the Onpu JSON
//! into memory from `onpu_alloc`, makes a synthesizer with `onpu_synth_new`
//! and reads interleaved stereo f32 from the pointer `onpu_synth_render`
//! returns. Handles are small integers; 0 is a failure, explained by
//! `onpu_last_error`. The `unsafe` of raw pointers stays in this crate.

use std::sync::Mutex;

use inku_onpu::{Onpu, Synth};

struct Entry {
    synth: Synth,
    out: Vec<f32>,
}

static SYNTHS: Mutex<Vec<Option<Entry>>> = Mutex::new(Vec::new());
static LAST_ERROR: Mutex<String> = Mutex::new(String::new());
static WAV: Mutex<Vec<u8>> = Mutex::new(Vec::new());

// One private instance per exhibition, separate from the audio Worker.
static SHOW: Mutex<Option<inku_onpu::museum::Exhibition>> = Mutex::new(None);
static FINISHES: Mutex<Vec<[f32; 8]>> = Mutex::new(Vec::new());

fn finish(mark: &inku_score::Instruction) -> [f32; 8] {
    use inku_score::{SurfaceDirection as D, SurfaceIntensity as I};
    let [kind, rough, metal, transmit] = inku_onpu::museum::material(mark.weight.as_str());
    let mut values = [
        kind,
        rough,
        metal,
        transmit,
        0.,
        0.,
        48.,
        match mark.surface_intensity {
            I::Normal => 1.,
            I::Dense => 1.2,
            I::Faint => 0.55,
        },
    ];
    if let Some(s) = &mark.surface {
        values[4] = match s.texture.as_str() {
            "stipple" | "grain" | "aquatint" | "paper_grain" => 1.,
            "hatch" => 2.,
            "crosshatch" => 3.,
            "sweep" | "brushmarks" => 4.,
            "wash" | "bleed" => 5.,
            _ => 0.,
        };
        values[5] = match s.direction {
            D::Vertical => std::f32::consts::FRAC_PI_2,
            D::DiagonalRising => std::f32::consts::FRAC_PI_4,
            D::DiagonalFalling => -std::f32::consts::FRAC_PI_4,
            _ => 0.,
        };
        values[6] =
            (16. + 64. * s.density.clamp(0., 1.) + 32. * (1. - s.scale.clamp(0., 1.))) as f32;
        values[7] *= (0.6 + s.opacity.clamp(0., 1.) * 0.65) as f32;
    }
    values
}

/// # Safety
/// Both buffers must be live allocations of the given byte lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn museum_prepare(
    music: *const u8,
    n: u32,
    drawing: *const u8,
    m: u32,
) -> u32 {
    if music.is_null()
        || drawing.is_null()
        || n as usize > inku_onpu::MAX_ONPU_JSON_BYTES
        || m > 16 * 1024 * 1024
    {
        return 0;
    }
    let Ok(onpu) =
        serde_json::from_slice::<Onpu>(unsafe { std::slice::from_raw_parts(music, n as usize) })
    else {
        return 0;
    };
    let Ok(score) = inku_score::read_saved_score_json(unsafe {
        std::slice::from_raw_parts(drawing, m as usize)
    }) else {
        return 0;
    };
    if inku_score::canonical_score_digest(&score).ok().as_ref()
        != Some(&onpu.provenance.score_digest)
    {
        return 0;
    }
    let Ok(mut show) = SHOW.lock() else { return 0 };
    let Ok(mut finishes) = FINISHES.lock() else {
        return 0;
    };
    *finishes = score.instructions.iter().map(finish).collect();
    *show = inku_onpu::museum::Exhibition::prepare(&onpu);
    u32::from(show.is_some())
}

/// # Safety
/// Output points to 24 writable bytes. Values are six little-endian floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn museum_frame(time: u32, output: *mut u8) {
    if let Ok(show) = SHOW.lock()
        && let Some(show) = show.as_ref()
    {
        let p = show.evaluate(u64::from(time));
        let values = [
            p.open,
            p.yaw,
            p.pitch,
            p.zoom_in,
            p.solo.map_or(-1., |v| v as f32),
            p.light,
        ];
        unsafe { std::ptr::copy_nonoverlapping(values.as_ptr().cast::<u8>(), output, 24) };
    }
}

/// The first three floats receive the camera targets and interpolation.
/// Each subsequent source ID is replaced by its current pulse.
/// # Safety
/// Buffer contains 3 + count readable and writable f32 values, aligned to 4.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn museum_motion(time: u32, buffer: *mut f32, count: u32) {
    if let Ok(show) = SHOW.lock()
        && let Some(show) = show.as_ref()
    {
        let data = unsafe { std::slice::from_raw_parts_mut(buffer, count as usize + 3) };
        let t = u64::from(time);
        let p = show.evaluate(t);
        data[0] = p.focus[0].map_or(-1., |v| v as f32);
        data[1] = p.focus[1].map_or(-1., |v| v as f32);
        data[2] = p.blend;
        for value in &mut data[3..] {
            *value = show.pulse(t, *value as u32);
        }
    }
}

/// Replace each source ID with its fraction of withdrawn paint.
/// # Safety
/// Buffer contains count readable and writable f32 values aligned to 4.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn museum_brush(time: u32, buffer: *mut f32, count: u32) {
    if let Ok(show) = SHOW.lock()
        && let Some(show) = show.as_ref()
    {
        for value in unsafe { std::slice::from_raw_parts_mut(buffer, count as usize) } {
            *value = show.withdrawal(u64::from(time), *value as u32);
        }
    }
}

/// # Safety
/// Eight writable floats at output, aligned to four bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn museum_finish(source: u32, output: *mut f32) {
    let values = FINISHES
        .lock()
        .ok()
        .and_then(|m| m.get(source as usize).copied())
        .unwrap_or_default();
    unsafe { std::ptr::copy_nonoverlapping(values.as_ptr(), output, 8) };
}

/// # Safety
/// Eight header floats then count four-float records. The first slot in each
/// record holds its source on input. All slots must be initialized and aligned.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn museum_light(time: u32, output: *mut f32, count: u32) {
    if count > 1024 {
        return;
    }
    if let Ok(show) = SHOW.lock()
        && let Some(show) = show.as_ref()
    {
        let data = unsafe { std::slice::from_raw_parts_mut(output, 8 + 4 * count as usize) };
        data[..8].copy_from_slice(&show.illumination(time.into()));
        for item in data[8..].as_chunks_mut::<4>().0 {
            let id = item[0] as u32;
            item.copy_from_slice(&show.resonance(time.into(), id));
        }
    }
}

/// # Safety
/// Output points to 24 writable floats aligned to four bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn museum_dialogue(time: u32, output: *mut f32) {
    let frame = SHOW
        .lock()
        .ok()
        .and_then(|s| s.as_ref().map(|show| show.dialogue(time.into())))
        .unwrap_or_default();
    unsafe { std::ptr::copy_nonoverlapping(frame.as_ptr(), output, 24) };
}

/// # Safety
/// Output points to 24 writable floats aligned to four bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn museum_counterpoint(time: u32, output: *mut f32) {
    let frame = SHOW
        .lock()
        .ok()
        .and_then(|s| s.as_ref().map(|show| show.counterpoint(time.into())))
        .unwrap_or_default();
    unsafe { std::ptr::copy_nonoverlapping(frame.as_ptr(), output, 24) };
}

fn set_error(message: impl Into<String>) {
    if let Ok(mut last) = LAST_ERROR.lock() {
        *last = message.into();
    }
}

/// Render an Onpu JSON to WAV. The returned pointer remains valid until the
/// next call. Read its length with `onpu_wav_len`.
///
/// # Safety
/// `json_ptr` points at `json_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn onpu_steady_cycle_wav(json_ptr: *const u8, json_len: u32) -> *const u8 {
    if json_ptr.is_null() {
        set_error("invalid: no JSON");
        return std::ptr::null();
    }
    let bytes = unsafe { std::slice::from_raw_parts(json_ptr, json_len as usize) };
    let onpu: Onpu = match serde_json::from_slice(bytes) {
        Ok(onpu) => onpu,
        Err(error) => {
            set_error(format!("invalid: {error}"));
            return std::ptr::null();
        }
    };
    let wav = match inku_onpu::wav::steady_cycle_wav(&onpu) {
        Ok(wav) => wav,
        Err(error) => {
            set_error(error.to_string());
            return std::ptr::null();
        }
    };
    match WAV.lock() {
        Ok(mut output) => {
            *output = wav;
            output.as_ptr()
        }
        Err(_) => {
            set_error("WAV buffer unavailable");
            std::ptr::null()
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn onpu_wav_len() -> u32 {
    WAV.lock()
        .ok()
        .and_then(|wav| u32::try_from(wav.len()).ok())
        .unwrap_or(0)
}

fn with_entry<T>(handle: u32, action: impl FnOnce(&mut Entry) -> T) -> Option<T> {
    let mut synths = SYNTHS.lock().ok()?;
    let index = usize::try_from(handle).ok()?.checked_sub(1)?;
    synths.get_mut(index)?.as_mut().map(action)
}

/// Memory of `len` bytes for the caller to fill; give it back with
/// `onpu_dealloc(ptr, len)`.
#[unsafe(no_mangle)]
pub extern "C" fn onpu_alloc(len: u32) -> *mut u8 {
    let mut bytes = Vec::<u8>::with_capacity(len as usize);
    let pointer = bytes.as_mut_ptr();
    std::mem::forget(bytes);
    pointer
}

/// # Safety
/// `ptr` and `len` come from one `onpu_alloc` call, and are given back once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn onpu_dealloc(ptr: *mut u8, len: u32) {
    if !ptr.is_null() {
        drop(unsafe { Vec::from_raw_parts(ptr, 0, len as usize) });
    }
}

/// A synthesizer for the Onpu JSON at `json_ptr`; its handle, or 0.
///
/// # Safety
/// `json_ptr` points at `json_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn onpu_synth_new(json_ptr: *const u8, json_len: u32) -> u32 {
    if json_ptr.is_null() {
        set_error("invalid: no JSON");
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(json_ptr, json_len as usize) };
    let onpu: Onpu = match serde_json::from_slice(bytes) {
        Ok(onpu) => onpu,
        Err(error) => {
            set_error(format!("invalid: {error}"));
            return 0;
        }
    };
    let synth = match Synth::new(&onpu) {
        Ok(synth) => synth,
        Err(error) => {
            set_error(error.to_string());
            return 0;
        }
    };
    let Ok(mut synths) = SYNTHS.lock() else {
        return 0;
    };
    let entry = Some(Entry {
        synth,
        out: Vec::new(),
    });
    let index = match synths.iter().position(Option::is_none) {
        Some(free) => {
            synths[free] = entry;
            free
        }
        None => {
            synths.push(entry);
            synths.len() - 1
        }
    };
    u32::try_from(index + 1).unwrap_or(0)
}

/// Render `frames` frames; the pointer holds `2 * frames` f32 (L, R, …) and
/// stays valid until the next call with this handle. Null for a bad handle.
#[unsafe(no_mangle)]
pub extern "C" fn onpu_synth_render(handle: u32, frames: u32) -> *const f32 {
    with_entry(handle, |entry| {
        let length = 2 * frames as usize;
        if entry.out.len() != length {
            entry.out.resize(length, 0.0);
        }
        entry.synth.render(&mut entry.out);
        entry.out.as_ptr()
    })
    .unwrap_or(std::ptr::null())
}

/// Go forward to where the loop next comes to `target` (0..L), rendering only
/// the last seconds before it (`Synth::seek`).
#[unsafe(no_mangle)]
pub extern "C" fn onpu_synth_seek(handle: u32, target: u32) {
    with_entry(handle, |entry| entry.synth.seek(u64::from(target)));
}

/// `kind` 0 fades in, 1 fades out (then silence) over `frames`.
#[unsafe(no_mangle)]
pub extern "C" fn onpu_synth_fade(handle: u32, kind: u32, frames: u32) {
    with_entry(handle, |entry| match kind {
        0 => entry.synth.fade_in(frames),
        _ => entry.synth.fade_out(frames),
    });
}

/// The loop position of the next frame (0..L), as f64 (no BigInt in JS).
#[unsafe(no_mangle)]
pub extern "C" fn onpu_synth_position(handle: u32) -> f64 {
    with_entry(handle, |entry| entry.synth.cycle_position() as f64).unwrap_or(-1.0)
}

#[unsafe(no_mangle)]
pub extern "C" fn onpu_synth_free(handle: u32) {
    if let Ok(mut synths) = SYNTHS.lock()
        && let Some(slot) = usize::try_from(handle)
            .ok()
            .and_then(|handle| handle.checked_sub(1))
            .and_then(|index| synths.get_mut(index))
    {
        *slot = None;
    }
}

/// Copy the last error (UTF-8) into `out_ptr` up to `cap` bytes; returns its
/// whole length.
///
/// # Safety
/// `out_ptr` points at `cap` writable bytes (or is null with `cap` 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn onpu_last_error(out_ptr: *mut u8, cap: u32) -> u32 {
    let Ok(last) = LAST_ERROR.lock() else {
        return 0;
    };
    let bytes = last.as_bytes();
    let count = bytes.len().min(cap as usize);
    if count > 0 && !out_ptr.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out_ptr, count) };
    }
    u32::try_from(bytes.len()).unwrap_or(u32::MAX)
}

/// Arrange an exhibition from v1 music and painted bounds. Returns the
/// byte count written, or zero when the original should be kept.
/// # Safety
/// The two inputs and the separate writable output must be valid for the
/// specified byte counts throughout the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn museum_arrange(
    music: *const u8,
    n: u32,
    marks: *const u8,
    m: u32,
    out: *mut u8,
    cap: u32,
) -> u32 {
    if music.is_null()
        || marks.is_null()
        || out.is_null()
        || n as usize > inku_onpu::MAX_ONPU_JSON_BYTES
        || m > 256 * 1024
    {
        return 0;
    }
    let Ok(score) =
        serde_json::from_slice(unsafe { std::slice::from_raw_parts(music, n as usize) })
    else {
        return 0;
    };
    let input = unsafe { std::slice::from_raw_parts(marks, m as usize) };
    let arranged =
        if let Ok(bounds) = serde_json::from_slice::<Vec<inku_onpu::chamber::Mark>>(input) {
            inku_onpu::chamber::arrange(score, &bounds)
        } else if let Ok(paint) =
            serde_json::from_slice::<Vec<inku_onpu::chamber::painting::Pigment>>(input)
        {
            inku_onpu::chamber::painting::compose(score, &paint)
        } else {
            None
        };
    let Some(arranged) = arranged else {
        return 0;
    };
    let Ok(bytes) = serde_json::to_vec(&arranged) else {
        return 0;
    };
    if bytes.len() > cap as usize || bytes.len() > inku_onpu::MAX_ONPU_JSON_BYTES {
        return 0;
    }
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()) };
    bytes.len() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(format!(
            "{}/../inku-onpu/tests/fixtures/onpu/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    /// Through the C ABI on the host: the same samples as the synthesizer,
    /// the handle freed and reused, an error for a bad Onpu.
    #[test]
    fn the_abi_gives_the_synthesizer_samples() {
        let json = fixture("seam_hits");
        let pointer = onpu_alloc(json.len() as u32);
        unsafe { std::ptr::copy_nonoverlapping(json.as_ptr(), pointer, json.len()) };
        let handle = unsafe { onpu_synth_new(pointer, json.len() as u32) };
        unsafe { onpu_dealloc(pointer, json.len() as u32) };
        assert_ne!(handle, 0);
        let mut direct = Synth::new(&serde_json::from_slice(&json).unwrap()).unwrap();
        for frames in [1_u32, 333, 4800] {
            let through = onpu_synth_render(handle, frames);
            let through = unsafe { std::slice::from_raw_parts(through, 2 * frames as usize) };
            let mut expected = vec![0.0; 2 * frames as usize];
            direct.render(&mut expected);
            assert_eq!(through, expected.as_slice());
        }
        assert_eq!(onpu_synth_position(handle), 5134.0);
        onpu_synth_fade(handle, 1, 10);
        onpu_synth_free(handle);
        assert!(onpu_synth_render(handle, 10).is_null());

        let bad = br#"{"schema":"inku.onpu.v0"}"#;
        assert_eq!(unsafe { onpu_synth_new(bad.as_ptr(), bad.len() as u32) }, 0);
        let mut message = [0_u8; 256];
        let length = unsafe { onpu_last_error(message.as_mut_ptr(), 256) } as usize;
        assert!(
            std::str::from_utf8(&message[..length])
                .unwrap()
                .starts_with("invalid")
        );
    }
}

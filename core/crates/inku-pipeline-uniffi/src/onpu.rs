use std::sync::{Arc, Mutex};

use inku_onpu::{Onpu, Synth, SynthError, wav::steady_cycle_wav};

use crate::CoreCallFailure;

// Bound caller-owned buffers. This covers the longest published PCM fixture;
// playback normally requests only 8192 frames.
const MAX_RENDER_FRAMES: u32 = 1_152_000;

fn parse(onpu_json: &[u8]) -> Result<Onpu, CoreCallFailure> {
    serde_json::from_slice(onpu_json).map_err(|error| CoreCallFailure::InvalidOnpu {
        reason: format!("invalid: {error}"),
    })
}

fn refused(error: SynthError) -> CoreCallFailure {
    CoreCallFailure::InvalidOnpu {
        reason: error.to_string(),
    }
}

/// One steady cycle as a loopable 24-bit stereo WAV at 48 kHz, the bytes the
/// Web saves. It renders the whole cycle, so call it off the main thread.
#[uniffi::export]
pub fn onpu_steady_cycle_wav(onpu_json: Vec<u8>) -> Result<Vec<u8>, CoreCallFailure> {
    steady_cycle_wav(&parse(&onpu_json)?).map_err(refused)
}

#[derive(uniffi::Object)]
pub struct OnpuSynth {
    inner: Mutex<Synth>,
}

#[uniffi::export]
impl OnpuSynth {
    #[uniffi::constructor]
    pub fn new(onpu_json: Vec<u8>) -> Result<Arc<Self>, CoreCallFailure> {
        let synth = Synth::new(&parse(&onpu_json)?).map_err(refused)?;
        Ok(Arc::new(Self {
            inner: Mutex::new(synth),
        }))
    }

    /// Owned, interleaved little-endian stereo f32 at 48 kHz. An oversized
    /// request or a poisoned synthesizer returns no samples.
    pub fn render(&self, frames: u32) -> Vec<u8> {
        if frames > MAX_RENDER_FRAMES {
            return Vec::new();
        }
        let Ok(mut synth) = self.inner.lock() else {
            return Vec::new();
        };
        let mut stereo = vec![0.0; frames as usize * 2];
        synth.render(&mut stereo);
        stereo.into_iter().flat_map(f32::to_le_bytes).collect()
    }

    /// As in the Web ABI, kind 0 fades in and every other value fades out.
    pub fn fade(&self, kind: u32, frames: u32) {
        if let Ok(mut synth) = self.inner.lock() {
            match kind {
                0 => synth.fade_in(frames),
                _ => synth.fade_out(frames),
            }
        }
    }

    pub fn cycle_position(&self) -> f64 {
        self.inner
            .lock()
            .map_or(-1.0, |synth| synth.cycle_position() as f64)
    }
}

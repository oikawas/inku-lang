//! A steady Onpu cycle as a loopable 24-bit PCM WAV.

use crate::{Onpu, SynthError, render_steady_cycle};

/// Render a steady cycle at 48 kHz, with an inclusive forward-loop marker.
pub fn steady_cycle_wav(onpu: &Onpu) -> Result<Vec<u8>, SynthError> {
    let samples = render_steady_cycle(onpu)?;
    let frames = samples.len() / 2;
    let data_len = samples.len() * 3;
    let mut out = Vec::with_capacity(112 + data_len);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((104 + data_len) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&48_000_u32.to_le_bytes());
    out.extend_from_slice(&288_000_u32.to_le_bytes());
    out.extend_from_slice(&6_u16.to_le_bytes());
    out.extend_from_slice(&24_u16.to_le_bytes());
    out.extend_from_slice(b"smpl");
    out.extend_from_slice(&60_u32.to_le_bytes());
    for value in [
        0_u32,
        0,
        20_833,
        60,
        0,
        0,
        0,
        1,
        0,
        0,
        0,
        0,
        (frames - 1) as u32,
        0,
        0,
    ] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_len as u32).to_le_bytes());
    for sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
        out.extend_from_slice(&value.to_le_bytes()[..3]);
    }
    Ok(out)
}

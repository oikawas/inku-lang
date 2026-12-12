//! An Onpu JSON → a 16-bit 48 kHz stereo WAV of its steady turn (the first
//! turn discarded, so the file loops without a seam), with the loudness and
//! the speed on stderr.
//!
//! ```text
//! cargo run --release -p inku-onpu --example render_wav -- onpu.json out.wav
//! cargo run --release -p inku-onpu --example render_wav -- onpu.json out.wav --turns 3
//! ```
//!
//! `--turns N` writes the first N turns from the start instead (the first
//! turn has no tails at its head).

use std::io::Write;
use std::time::Instant;

use inku_onpu::{Onpu, Synth};

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments.len() < 3 {
        eprintln!("usage: render_wav <onpu.json> <out.wav> [--turns N]");
        std::process::exit(2);
    }
    let onpu: Onpu = serde_json::from_slice(&std::fs::read(&arguments[1]).expect("read the Onpu"))
        .expect("an Onpu JSON");
    let turns: Option<u64> = arguments
        .iter()
        .position(|argument| argument == "--turns")
        .and_then(|position| arguments.get(position + 1))
        .and_then(|count| count.parse().ok());
    let mut synth = Synth::new(&onpu).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1);
    });
    let length = synth.cycle_length() as usize;
    let mut turn = vec![0.0_f32; 2 * length];
    let started = Instant::now();
    let mut samples = Vec::new();
    match turns {
        Some(count) => {
            for _ in 0..count {
                synth.render(&mut turn);
                samples.extend_from_slice(&turn);
            }
        }
        None => {
            synth.render(&mut turn);
            synth.render(&mut turn);
            samples = turn;
        }
    }
    let seconds = started.elapsed().as_secs_f64();
    let rendered = (synth.absolute_frames() as f64) / 48_000.0;
    let loudness = synth.loudness();
    let stats = synth.stats();
    eprintln!(
        "{}: loop {:.2} s, rendered {:.1} s in {:.2} s ({:.0}x real time); dry bound {:.4}, estimated rms {:.5}, peak {:.5}, master {:.4}, peak dry {:.4}, peak out {:.4}, limited {}, steals {}, voices {:?}",
        arguments[1],
        length as f64 / 48_000.0,
        rendered,
        seconds,
        rendered / seconds,
        loudness.dry_bound,
        loudness.estimated_rms,
        loudness.estimated_peak,
        loudness.master_gain,
        stats.peak_dry,
        stats.peak_output,
        stats.limited_samples,
        stats.steals,
        synth.voices(),
    );
    write_wav(&arguments[2], &samples);
}

fn write_wav(path: &str, samples: &[f32]) {
    let data_bytes = (samples.len() * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + data_bytes as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&2_u16.to_le_bytes()); // stereo
    bytes.extend_from_slice(&48_000_u32.to_le_bytes());
    bytes.extend_from_slice(&(48_000_u32 * 4).to_le_bytes());
    bytes.extend_from_slice(&4_u16.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_bytes.to_le_bytes());
    for sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * 32_767.0).round() as i16;
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    std::fs::File::create(path)
        .and_then(|mut file| file.write_all(&bytes))
        .expect("write the WAV");
}

//! T-RT-1 and T-RT-2: the synthesizer is far faster than real time. Run by
//! hand in release (`cargo test --release -p inku-onpu --test synth_speed --
//! --ignored --nocapture --test-threads=1`); the debug-built test suite does
//! not time.

mod common;

use std::time::Instant;

use common::{WORKS, WORST, onpu, render, synth};
use inku_onpu::Synth;
use serde::Deserialize;

/// Real-time factors measured on the developer Mac: see S3a/RESULT.md and
/// S3b/RESULT.md. The thresholds are PLAN §14's.
const WORKS_FACTOR: f64 = 20.0;
const WORST_FACTOR: f64 = 20.0;

#[derive(Deserialize)]
struct Method {
    algorithm: String,
    voice: String,
}

fn factor(synth: &mut Synth, seconds: f64) -> f64 {
    let frames = (seconds * 48_000.0) as usize;
    let started = Instant::now();
    let _ = render(synth, frames, 24_000);
    seconds / started.elapsed().as_secs_f64()
}

/// T-RT-1: one turn of each of the twelve works.
#[test]
#[ignore = "timing; run with --release"]
fn t_rt_1_the_works_render_faster_than_real_time() {
    for name in WORKS {
        let mut synth = synth(name);
        let seconds = synth.cycle_length() as f64 / 48_000.0;
        let factor = factor(&mut synth, seconds);
        println!("{name}: {factor:.0}x real time");
        assert!(factor > WORKS_FACTOR, "{name}: {factor:.1}x");
    }
}

/// T-RT-2 (S3b: every method): 48 notes held at once with the reverb, the
/// tape delay and a Shepard glide, played by the heaviest voice of each of
/// the ten methods (`worst_methods.json`), one minute each.
#[test]
#[ignore = "timing; run with --release"]
fn t_rt_2_the_worst_case_of_every_method_renders_faster_than_real_time() {
    let methods: Vec<Method> =
        serde_json::from_slice(&std::fs::read(common::fixture_path("worst_methods")).unwrap())
            .unwrap();
    assert_eq!(methods.len(), 10);
    let mut slowest = f64::INFINITY;
    for method in &methods {
        let mut value = onpu(WORST);
        for layer in &mut value.layers {
            if layer.procedural.is_none() {
                layer.voice_id.clone_from(&method.voice);
            }
        }
        let factor = factor(&mut Synth::new(&value).unwrap(), 60.0);
        println!(
            "{WORST} as {} ({}): {factor:.0}x real time",
            method.algorithm, method.voice
        );
        slowest = slowest.min(factor);
    }
    assert!(slowest > WORST_FACTOR, "{slowest:.1}x");
}

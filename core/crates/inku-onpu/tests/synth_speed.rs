//! T-RT-1 and T-RT-2: the synthesizer is far faster than real time. Run by
//! hand in release (`cargo test --release -p inku-onpu --test synth_speed --
//! --ignored --nocapture`); the debug-built test suite does not time.

mod common;

use std::time::Instant;

use common::{WORKS, WORST, render, synth};

/// Real-time factors measured on the developer Mac (S3a, 2026-12-11):
/// see S3a/RESULT.md. The thresholds are PLAN §14's.
const WORKS_FACTOR: f64 = 20.0;
const WORST_FACTOR: f64 = 20.0;

fn factor(name: &str, seconds: f64) -> f64 {
    let mut synth = synth(name);
    let frames = (seconds * 48_000.0) as usize;
    let started = Instant::now();
    let _ = render(&mut synth, frames, 24_000);
    seconds / started.elapsed().as_secs_f64()
}

/// T-RT-1: one turn of each of the twelve works.
#[test]
#[ignore = "timing; run with --release"]
fn t_rt_1_the_works_render_faster_than_real_time() {
    for name in WORKS {
        let seconds = synth(name).cycle_length() as f64 / 48_000.0;
        let factor = factor(name, seconds);
        println!("{name}: {factor:.0}x real time");
        assert!(factor > WORKS_FACTOR, "{name}: {factor:.1}x");
    }
}

/// T-RT-2: 48 notes of eight partials with the reverb, one minute.
#[test]
#[ignore = "timing; run with --release"]
fn t_rt_2_the_worst_case_renders_faster_than_real_time() {
    let factor = factor(WORST, 60.0);
    println!("{WORST}: {factor:.0}x real time");
    assert!(factor > WORST_FACTOR, "{factor:.1}x");
}

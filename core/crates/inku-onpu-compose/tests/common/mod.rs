//! Checks shared by the test files.

use inku_onpu::{LayerRole, Onpu, Procedural};
use inku_onpu_compose::form::seam_bars;

/// T-LOOP-1 on one Onpu: every note inside the loop; every period L/k with
/// k ≥ 1; grid layers on a divisor of the bars; the swell closes; the ground
/// sounds throughout and only the ground in the seam margins; every repeating
/// layer is the same a period later, across the seam too. S2c adds the
/// Shepard layer (its rise has the period L/k of the layer) and the key
/// changes (ascending, inside the loop, on bar heads, the last back to 0,
/// and that return where no layer but the ground sounds), and the tape
/// delay's wobble (a period L/k).
pub fn check_loop(key: &str, onpu: &Onpu) {
    let length = onpu.cycle.length_samples;
    assert_eq!(
        length,
        u64::from(onpu.cycle.beat_samples)
            * u64::from(onpu.cycle.beats_per_bar)
            * u64::from(onpu.cycle.bars),
        "{key}"
    );
    let seconds = length as f64 / 48_000.0;
    assert!((165.0..=195.0).contains(&seconds), "{key}: {seconds}");
    for layer in &onpu.layers {
        assert!(layer.cycles_per_loop >= 1, "{key}");
        for event in &layer.events {
            assert!(event.at < length && event.dur > 0, "{key}");
        }
        if matches!(layer.role, LayerRole::Pulse | LayerRole::Ostinato) {
            assert_eq!(
                u32::from(onpu.cycle.bars) % layer.cycles_per_loop,
                0,
                "{key}"
            );
        }
        let [enter, leave] = layer.window;
        if layer.origin.instruction_index.is_none() {
            assert_eq!(layer.window, [0, length], "{key}");
        } else {
            assert!(enter < leave, "{key}");
            // Inside the seam margins (S6a: 3% of the loop, whole bars).
            let (first, last) = seam_bars(u64::from(onpu.cycle.bars));
            let bar = u64::from(onpu.cycle.beat_samples) * u64::from(onpu.cycle.beats_per_bar);
            assert!(
                enter >= first * bar && leave <= last * bar,
                "{key}: {enter} {leave} {length}"
            );
            assert!(
                u64::from(layer.window_fade_samples) * 2 <= leave - enter,
                "{key}"
            );
        }
    }
    // The polymeter closes in the loop: its product divides the bars, so
    // both meters are at their start again at the seam.
    if let Some([a, b]) = onpu.form.polymeter {
        assert_eq!(
            u32::from(onpu.cycle.bars) % (u32::from(a) * u32::from(b)),
            0,
            "{key}"
        );
    }
    assert!(
        onpu.diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code != "polymeter_bars_unaligned"),
        "{key}"
    );
    // Every repeating layer is the same one period later, across the seam
    // too (a note of the last period continues as one of the first). In
    // a rest layer's window (`process.reserved`, S2b) the hocket takes
    // out every second note on purpose; those positions are not checked.
    // The rest windows keep off the seam margins, so the seam is checked.
    let rests: Vec<[u64; 2]> = onpu
        .layers
        .iter()
        .filter(|layer| layer.role == LayerRole::Rest)
        .map(|layer| layer.window)
        .collect();
    let in_rest = |at: u64| {
        rests
            .iter()
            .any(|&[enter, leave]| (enter..=leave).contains(&at))
    };
    for layer in &onpu.layers {
        if layer.cycles_per_loop < 2 || layer.events.is_empty() {
            continue;
        }
        let period = length as f64 / f64::from(layer.cycles_per_loop);
        for event in &layer.events {
            let next = (event.at as f64 + period).round() as u64 % length;
            if in_rest(event.at) || in_rest(next) {
                continue;
            }
            assert!(
                layer.events.iter().any(|other| {
                    let gap = next.abs_diff(other.at);
                    gap.min(length - gap) <= 1 && other.degree == event.degree
                }),
                "{key}: layer {} at {}",
                layer.id,
                event.at
            );
        }
    }
    let swell = &onpu.swell;
    assert_eq!(swell.first().unwrap().at_milli, 0, "{key}");
    assert_eq!(swell.last().unwrap().at_milli, 1000, "{key}");
    assert_eq!(
        swell.first().unwrap().gain_milli,
        swell.last().unwrap().gain_milli,
        "{key}"
    );
    if let Some(last) = onpu.tonic_shifts.last() {
        assert_eq!(last.cents_x100, 0, "{key}");
    }
    for layer in &onpu.layers {
        if let Some(Procedural::Shepard {
            cycles_per_loop,
            octaves,
            ..
        }) = &layer.procedural
        {
            assert_eq!(layer.role, LayerRole::Shepard, "{key}");
            assert!(*cycles_per_loop >= 1, "{key}");
            assert_eq!(*cycles_per_loop, layer.cycles_per_loop, "{key}");
            assert!(*octaves >= 1 && layer.events.is_empty(), "{key}");
        }
    }
    if let Some(delay) = &onpu.space.delay {
        assert!(delay.wobble_cycles_per_loop >= 1, "{key}");
        assert!((500..=700).contains(&delay.feedback_milli), "{key}");
    }
    let shifts = &onpu.tonic_shifts;
    let bar = u64::from(onpu.cycle.beat_samples) * u64::from(onpu.cycle.beats_per_bar);
    assert!(
        shifts.windows(2).all(|pair| pair[0].at < pair[1].at),
        "{key}"
    );
    for shift in shifts {
        assert!(shift.at < length && shift.at % bar == 0, "{key}");
    }
    if let Some(back) = shifts.last() {
        assert_eq!(back.cents_x100, 0, "{key}");
        for layer in &onpu.layers {
            if layer.origin.instruction_index.is_some() {
                assert!(layer.window[1] <= back.at, "{key}: layer {}", layer.id);
            }
        }
    }
}

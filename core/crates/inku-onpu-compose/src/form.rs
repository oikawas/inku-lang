//! The form of the loop (PLAN §6.1, §6.5, §7.4): the technique weights, the
//! tempo and loop length, the windows of the layers, the swell and the gain.

use inku_onpu::{Cycle, SAMPLE_RATE, SwellPoint};
use inku_score::math::DetFloat;

use crate::material::OnpuMaterial;
use crate::tables::MappingAsset;

/// Tempi whose beat is a whole number of samples at 48 kHz.
pub const TEMPO_CANDIDATES: [u32; 9] = [60, 64, 72, 75, 80, 90, 96, 100, 120];
/// The target loop length and its accepted range, seconds.
pub const LOOP_SECONDS: f64 = 180.0;
pub const LOOP_SECONDS_RANGE: (f64, f64) = (165.0, 195.0);
/// The share of the loop at each end where only the ground sounds (S6a:
/// 0.10 → 0.03, so the ground-only span across the seam is 11–17 s, not
/// 36–40 s, and the first window opens within 10 s; 0.04 left three bars,
/// 10 s, at the head of a 54-bar loop).
pub const SEAM_MARGIN: f64 = 0.03;

/// The first and the last bar a layer may sound in: the margin rounded to
/// whole bars inward (`ceil(M·bars)`, `floor((1−M)·bars)`).
#[must_use]
pub fn seam_bars(bars: u64) -> (u64, u64) {
    let bars = bars as f64;
    (
        (SEAM_MARGIN * bars).ceil() as u64,
        ((1.0 - SEAM_MARGIN) * bars).floor() as u64,
    )
}

/// The weights of the three techniques: phase loops, build, sequenced scales.
#[must_use]
pub fn technique_weights(material: &OnpuMaterial, mapping: &MappingAsset) -> [f64; 3] {
    let instructions = &material.instructions;
    let mean = |test: &dyn Fn(&crate::material::MaterialInstruction) -> bool| {
        if instructions.is_empty() {
            0.0
        } else {
            instructions.iter().filter(|i| test(i)).count() as f64 / instructions.len() as f64
        }
    };
    let [a, b, c] = mapping
        .technique_weights
        .term_milli
        .map(|milli| f64::from(milli) / 1000.0);
    let absorb = f64::from(material.absorb_milli) / 1000.0;
    let presence_intensity = material.presence.as_ref().map_or(0.0, |presence| {
        match (presence.kind.as_str(), presence.intensity.as_str()) {
            ("none", _) => 0.0,
            (_, "low") => 0.33,
            (_, "medium") => 0.66,
            (_, "high") => 1.0,
            _ => 0.0,
        }
    });
    let sung = material
        .presence
        .as_ref()
        .is_some_and(|presence| matches!(presence.kind.as_str(), "figure_like" | "group_like"));
    let phase = a * mean(&|i| matches!(i.weight.as_str(), "watercolor" | "silverpoint"))
        + b * mean(&|i| i.layout.as_deref() == Some("scatter") || i.primitive == "point")
        + c * ((absorb - 0.2) / 2.0).clamp(0.0, 1.0);
    let build = a * mean(&|i| {
        matches!(i.thinness.as_deref(), Some("thick" | "extra_thick"))
            || matches!(i.weight.as_str(), "oil_paint" | "painting_knife")
    }) + b * mean(&|i| {
        i.surface
            .as_ref()
            .is_some_and(|s| matches!(s.texture.as_str(), "hatch" | "crosshatch" | "brushmarks"))
    }) + c * presence_intensity;
    let sequence = a * mean(&|i| matches!(i.weight.as_str(), "computer" | "pen" | "etching"))
        + b * mean(&|i| {
            i.layout.as_deref() == Some("grid")
                || matches!(i.primitive.as_str(), "square" | "triangle" | "polygon")
        })
        + c * if sung { 1.0 } else { 0.0 };
    let floor = f64::from(mapping.technique_weights.floor_milli) / 1000.0;
    let scores = [phase + floor, build + floor, sequence + floor];
    let total: f64 = scores.iter().sum();
    scores.map(|score| score / total)
}

/// The two numbers of the polymeter, or `None` for a 1:1 canvas.
#[must_use]
pub fn polymeter(material: &OnpuMaterial) -> Option<[u8; 2]> {
    let [a, b] = material.canvas_ratio;
    (a != b).then_some([a as u8, b as u8])
}

/// The loop of one tempo: the bars, a multiple of `multiple`, whose loop is
/// nearest 180 s within 165–195 s, or `None` when no multiple is in range.
fn bars_within_range(bpm: u32, beats_per_bar: u8, multiple: u32) -> Option<(f64, u32)> {
    let beat_samples = 2_880_000 / bpm;
    let bar_seconds = f64::from(beat_samples) * f64::from(beats_per_bar) / f64::from(SAMPLE_RATE);
    let mut best: Option<(f64, u32)> = None;
    let mut k = 1;
    while f64::from(k * multiple) * bar_seconds <= LOOP_SECONDS_RANGE.1 {
        let bars = k * multiple;
        let seconds = f64::from(bars) * bar_seconds;
        if seconds >= LOOP_SECONDS_RANGE.0 {
            let distance = (seconds - LOOP_SECONDS).abs();
            if best.is_none_or(|(known, _)| distance < known) {
                best = Some((distance, bars));
            }
        }
        k += 1;
    }
    best
}

fn beats_per_bar(polymeter: Option<[u8; 2]>) -> u8 {
    match polymeter {
        Some(pair) if pair.contains(&3) => 3,
        Some(pair) if pair.contains(&5) => 5,
        Some(pair) if pair.contains(&7) => 7,
        _ => 4,
    }
}

/// The loop's form (PLAN §6.1).
#[derive(Clone, Debug, PartialEq)]
pub struct LoopForm {
    pub cycle: Cycle,
    pub bpm: u32,
    /// The polymeter kept, `None` for 1:1 or when it was dropped.
    pub polymeter: Option<[u8; 2]>,
    /// The canvas asked for a polymeter no tempo could close in 165–195 s.
    pub polymeter_dropped: bool,
}

/// PLAN §6.1 with the parent's ruling of 2026-12-11: the loop closes every
/// period, so its bars are always a multiple of the polymeter's product and
/// the loop stays within 165–195 s. The tempo is the candidate nearest the
/// techniques' target among those whose loop can close so; when none can,
/// the polymeter is dropped (1:1, four beats) and the nearest tempo is used.
#[must_use]
pub fn loop_form(weights: [f64; 3], polymeter: Option<[u8; 2]>) -> LoopForm {
    let target = 60.0 * weights[0] + 84.0 * weights[1] + 112.0 * weights[2];
    let by_nearness = |left: &u32, right: &u32| {
        (f64::from(*left) - target)
            .abs()
            .total_cmp(&(f64::from(*right) - target).abs())
            .then(left.cmp(right))
    };
    let mut tempi = TEMPO_CANDIDATES;
    tempi.sort_by(by_nearness);
    let fit = |polymeter: Option<[u8; 2]>| {
        let beats = beats_per_bar(polymeter);
        let multiple = polymeter
            .map_or(1, |[a, b]| u32::from(a) * u32::from(b))
            .max(1);
        tempi.iter().find_map(|&bpm| {
            bars_within_range(bpm, beats, multiple).map(|(_, bars)| (bpm, beats, bars))
        })
    };
    let (kept, dropped, (bpm, beats, bars)) = match fit(polymeter) {
        Some(found) => (polymeter, false, found),
        None => (
            None,
            polymeter.is_some(),
            fit(None).expect("four beats at a candidate tempo always close in 165–195 s"),
        ),
    };
    let beat_samples = 2_880_000 / bpm;
    let bars = bars.min(u32::from(u16::MAX)) as u16;
    LoopForm {
        cycle: Cycle {
            sample_rate: SAMPLE_RATE,
            beat_samples,
            beats_per_bar: beats,
            bars,
            length_samples: u64::from(beat_samples) * u64::from(beats) * u64::from(bars),
        },
        bpm,
        polymeter: kept,
        polymeter_dropped: dropped,
    }
}

/// Jo-ha-kyu when the build technique weighs 0.40 or more or the presence is
/// strong; otherwise the circle.
#[must_use]
pub fn form_kind(weights: [f64; 3], material: &OnpuMaterial) -> &'static str {
    let strong = material
        .presence
        .as_ref()
        .is_some_and(|presence| presence.kind != "none" && presence.intensity == "high");
    if weights[1] >= 0.40 || strong {
        "jo_ha_kyu"
    } else {
        "circle"
    }
}

/// The window of non-ground layer `index` of `count`, as samples on bar
/// heads, always inside the seam margins (enter rounded up, leave down).
/// A single window (one part, or one chunk) spans the margins (S6a: it
/// was the middle 42–80% of the loop, so up to 80 s sounded only the
/// ground).
#[must_use]
pub fn window(
    kind: &str,
    index: usize,
    count: usize,
    phase_weight: f64,
    cycle: &Cycle,
) -> [u64; 2] {
    let n = count.max(1) as f64;
    let i = index as f64;
    let margin = SEAM_MARGIN;
    let (enter, leave) = if count <= 1 {
        (margin, 1.0 - margin)
    } else if kind == "jo_ha_kyu" {
        (
            margin + 0.50 * i / n,
            0.72 + (1.0 - margin - 0.72) * (1.0 - i / n),
        )
    } else {
        let center = margin + (1.0 - 2.0 * margin) * (i + 0.5) / n;
        let half = 0.25 + 0.15 * phase_weight;
        (center - half, center + half)
    };
    let bars = f64::from(cycle.bars);
    let (first, last) = seam_bars(u64::from(cycle.bars));
    let (first, last) = (first as f64, last as f64);
    let enter_bar = (enter * bars).ceil().clamp(first, last);
    let mut leave_bar = (leave * bars).floor().clamp(first, last);
    if leave_bar <= enter_bar {
        leave_bar = (enter_bar + 1.0).min(last);
    }
    let bar_samples = u64::from(cycle.beat_samples) * u64::from(cycle.beats_per_bar);
    [
        enter_bar as u64 * bar_samples,
        leave_bar as u64 * bar_samples,
    ]
}

/// The swell (loudness arc) of the form.
#[must_use]
pub fn swell(kind: &str, peak_milli: u16, phase_weight: f64) -> Vec<SwellPoint> {
    let point = |at_milli, gain_milli| SwellPoint {
        at_milli,
        gain_milli,
    };
    if kind == "jo_ha_kyu" {
        vec![
            point(0, 550),
            point(100, 550),
            point(380, 780),
            point(530, 680),
            point(660, peak_milli),
            point(840, 660),
            point(960, 550),
            point(1000, 550),
        ]
    } else {
        let rise = (200.0 * phase_weight).round() as u16;
        let share = |percent| 700 + (rise * percent + 50) / 100;
        vec![
            point(0, 700),
            point(220, share(55)),
            point(380, share(25)),
            point(500, 700 + rise),
            point(760, share(35)),
            point(900, 700),
            point(1000, 700),
        ]
    }
}

/// The most layers sounding at once, given each layer's window (`[0, L]` for
/// the ground; enter > leave wraps over the seam).
#[must_use]
pub fn most_at_once(windows: &[[u64; 2]], length: u64) -> usize {
    let mut events: Vec<(u64, i64)> = Vec::new();
    for &[enter, leave] in windows {
        if enter <= leave {
            events.push((enter, 1));
            events.push((leave, -1));
        } else {
            events.push((enter, 1));
            events.push((length, -1));
            events.push((0, 1));
            events.push((leave, -1));
        }
    }
    // Ends before starts at the same position.
    events.sort_by_key(|&(at, step)| (at, step));
    let (mut now, mut most) = (0_i64, 0_i64);
    for (_, step) in events {
        now += step;
        most = most.max(now);
    }
    most.max(0) as usize
}

/// PLAN §6.5 `form.gain_pan`: −12 dB less 10·log10 of the most layers at once.
#[must_use]
pub fn gain_cdb(most: usize) -> i16 {
    let most = most.max(1) as f64;
    (-1200.0 - (1000.0 * most.dln() / std::f64::consts::LN_10).round()) as i16
}
